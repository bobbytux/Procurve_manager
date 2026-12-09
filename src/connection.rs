// connection.rs
use std::io::{self, ErrorKind, Read, Write};
use std::sync::{atomic::{AtomicBool, Ordering}, mpsc::{self, Receiver, RecvTimeoutError}, Arc};
use std::thread;
use std::time::{Duration, Instant};

const SETTLE: Duration = Duration::from_millis(120);     // silence exigé après le prompt
const DRAIN_QUIET: Duration = Duration::from_millis(50); // silence exigé avant d'envoyer
const DRAIN_MAX: Duration = Duration::from_millis(1500); // plafond du vidage

pub enum ConnEvent {
    Data(Vec<u8>),
    Closed,
    Error(io::Error),
}

/// Remplace ESC E (NEL) par CR LF, même si ESC et E arrivent dans deux lectures.
#[derive(Default)]
struct NelFilter {
    pending_esc: bool,
}

impl NelFilter {
    fn feed(&mut self, input: &[u8], out: &mut Vec<u8>) {
        for &b in input {
            if self.pending_esc {
                self.pending_esc = false;
                if b == b'E' {
                    out.extend_from_slice(b"\r\n");
                    continue;
                }
                out.push(0x1B);
            }
            if b == 0x1B {
                self.pending_esc = true;
            } else {
                out.push(b);
            }
        }
    }
}

pub struct Connection {
    writer: Box<dyn Write + Send>,
    rx: Receiver<ConnEvent>,
    running: Arc<AtomicBool>,
    shutdown: Box<dyn Fn() + Send>,
}

impl Connection {
    /// `on_data` est appelé à chaque évènement (ex. `move || ctx.request_repaint()`).
    pub fn start(
        mut reader: Box<dyn Read + Send>,
        writer: Box<dyn Write + Send>,
        shutdown: Box<dyn Fn() + Send>,
        on_data: impl Fn() + Send + 'static,
    ) -> Self {
        let (tx, rx) = mpsc::channel();
        let running = Arc::new(AtomicBool::new(true));
        let flag = Arc::clone(&running);

        thread::spawn(move || {
            let mut nel = NelFilter::default();
            let mut buf = [0u8; 4096];
            while flag.load(Ordering::Relaxed) {
                match reader.read(&mut buf) {
                    Ok(0) => {
                        let _ = tx.send(ConnEvent::Closed);
                        on_data();
                        break;
                    }
                    Ok(n) => {
                        let mut out = Vec::with_capacity(n + 1);
                        nel.feed(&buf[..n], &mut out);
                        if !out.is_empty() {
                            if tx.send(ConnEvent::Data(out)).is_err() { break; }
                            on_data();
                        }
                    }
                    Err(e) => match e.kind() {
                        ErrorKind::TimedOut | ErrorKind::Interrupted => continue,
                        ErrorKind::WouldBlock => thread::sleep(Duration::from_millis(5)),
                        _ => {
                            if flag.load(Ordering::Relaxed) {
                                let _ = tx.send(ConnEvent::Error(e));
                                on_data();
                            }
                            break;
                        }
                    },
                }
            }
        });

        Self { writer, rx, running, shutdown }
    }

    pub fn send(&mut self, data: &[u8]) -> io::Result<()> {
        self.writer.write_all(data)?;
        self.writer.flush()
    }

    /// Pour le terminal : non bloquant.
    pub fn try_recv(&self) -> Option<ConnEvent> {
        self.rx.try_recv().ok()
    }

    // /// Renvoie (texte, prompt_vu). Timeout sans prompt => Ok((texte_partiel, false)).
    // pub fn read_until_prompt(&self, timeout: Duration) -> io::Result<(String, bool)> {
    //     let deadline = Instant::now() + timeout;
    //     let mut out = Vec::new();
    //     loop {
    //         let left = deadline.saturating_duration_since(Instant::now());
    //         match self.rx.recv_timeout(left) {
    //             Ok(ConnEvent::Data(d)) => {
    //                 out.extend_from_slice(&d);
    //                 // if ends_with_prompt(&out) { return Ok((strip_ansi(&out), true)); }
    //                 if ends_with_prompt(&out) {
    //                     eprintln!("[RAW prompt] {:?}", String::from_utf8_lossy(&out));
    //                     return Ok((strip_ansi(&out), true));
    //                 }
    //             }
    //             Ok(ConnEvent::Closed) => return Err(io::Error::new(ErrorKind::UnexpectedEof, "connexion fermée")),
    //             Ok(ConnEvent::Error(e)) => return Err(e),
    //             // Err(RecvTimeoutError::Timeout) => return Ok((strip_ansi(&out), false)),
    //             Err(RecvTimeoutError::Timeout) => {
    //                 eprintln!("[RAW timeout] {:?}", String::from_utf8_lossy(&out));
    //                 return Ok((strip_ansi(&out), false));
    //             }
    //             Err(RecvTimeoutError::Disconnected) => return Err(io::Error::new(ErrorKind::BrokenPipe, "lecteur arrêté")),
    //         }
    //     }
    // }

    // pub fn request(&mut self, cmd: &str, timeout: Duration) -> io::Result<(String, bool)> {
    //     // Jette les données périmées, mais remonte une fermeture de connexion
    //     loop {
    //         match self.rx.try_recv() {
    //             Ok(ConnEvent::Data(_)) => continue,
    //             Ok(ConnEvent::Closed) => return Err(io::Error::new(ErrorKind::UnexpectedEof, "connexion fermée")),
    //             Ok(ConnEvent::Error(e)) => return Err(e),
    //             Err(_) => break,
    //         }
    //     }
    //     self.send(cmd.as_bytes())?;
    //     self.read_until_prompt(timeout)
    // }
    /// Renvoie (texte, prompt_vu). Le prompt n'est validé qu'après un court silence.
pub fn read_until_prompt(&self, timeout: Duration) -> io::Result<(String, bool)> {
    let deadline = Instant::now() + timeout;
    let mut out = Vec::new();
    let mut prompt_seen = false;
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        let wait = if prompt_seen { left.min(SETTLE) } else { left };
        match self.rx.recv_timeout(wait) {
            Ok(ConnEvent::Data(d)) => {
                out.extend_from_slice(&d);
                prompt_seen = ends_with_prompt(&out);
            }
            Ok(ConnEvent::Closed) => return Err(io::Error::new(ErrorKind::UnexpectedEof, "connexion fermée")),
            Ok(ConnEvent::Error(e)) => return Err(e),
            Err(RecvTimeoutError::Timeout) => return Ok((strip_ansi(&out), prompt_seen)),
            Err(RecvTimeoutError::Disconnected) => return Err(io::Error::new(ErrorKind::BrokenPipe, "lecteur arrêté")),
        }
    }
}

/// Jette ce qui arrive encore (restes de la commande précédente) avant d'envoyer.
fn drain_quiet(&self) -> io::Result<()> {
    let limit = Instant::now() + DRAIN_MAX;
    while Instant::now() < limit {
        match self.rx.recv_timeout(DRAIN_QUIET) {
            Ok(ConnEvent::Data(_)) => continue,
            Ok(ConnEvent::Closed) => return Err(io::Error::new(ErrorKind::UnexpectedEof, "connexion fermée")),
            Ok(ConnEvent::Error(e)) => return Err(e),
            Err(RecvTimeoutError::Timeout) => return Ok(()),
            Err(RecvTimeoutError::Disconnected) => return Err(io::Error::new(ErrorKind::BrokenPipe, "lecteur arrêté")),
        }
    }
    Ok(())
}

pub fn request(&mut self, cmd: &str, timeout: Duration) -> io::Result<(String, bool)> {
    self.drain_quiet()?;
    self.send(cmd.as_bytes())?;
    self.read_until_prompt(timeout)
}
}

impl Drop for Connection {
    fn drop(&mut self) {
        self.running.store(false, Ordering::Relaxed);
        (self.shutdown)();
    }
}

// fn ends_with_prompt(buf: &[u8]) -> bool {
//     matches!(buf.trim_ascii_end().last(), Some(b'#' | b'>'))
// }

fn ends_with_prompt(raw: &[u8]) -> bool {
    let tail = &raw[raw.len().saturating_sub(512)..];
    matches!(strip_ansi(tail).trim_end().chars().last(), Some('#' | '>'))
}

/// Retire les séquences ESC… et les caractères de contrôle.
pub fn strip_ansi(input: &[u8]) -> String {
    let text = String::from_utf8_lossy(input);
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c == '\x1B' {
            for n in chars.by_ref() {
                if n.is_ascii_alphabetic() { break; }
            }
        } else if matches!(c, '\n' | '\r' | '\t') || (c >= ' ' && c != '\x7F') {
            out.push(c);
        }
    }
    out
}