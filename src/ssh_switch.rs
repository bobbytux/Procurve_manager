// ssh_switch.rs
use std::io::{self, ErrorKind, Read, Write};
use std::net::{Shutdown, TcpStream, ToSocketAddrs};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use ssh2::{Channel, Session};

use crate::connection::Connection;

fn other<E: ToString>(e: E) -> io::Error {
    io::Error::new(ErrorKind::Other, e.to_string())
}

// Le canal est partagé entre le thread de lecture et l'écriture.
// La session est en mode non bloquant : le verrou n'est tenu que quelques microsecondes.
struct SshReader(Arc<Mutex<Channel>>);
struct SshWriter(Arc<Mutex<Channel>>);

impl Read for SshReader {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        // Renvoie WouldBlock s'il n'y a rien : la boucle de lecture de Connection l'attend 5 ms
        self.0.lock().unwrap().read(buf)
    }
}

impl Write for SshWriter {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        loop {
            let res = self.0.lock().unwrap().write(data);
            match res {
                Err(e) if e.kind() == ErrorKind::WouldBlock => thread::sleep(Duration::from_millis(2)),
                other => return other,
            }
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        loop {
            let res = self.0.lock().unwrap().flush();
            match res {
                Err(e) if e.kind() == ErrorKind::WouldBlock => thread::sleep(Duration::from_millis(2)),
                other => return other,
            }
        }
    }
}

pub fn connect(
    host: &str,
    port: u16,
    username: &str,
    password: Option<&str>,
    on_data: impl Fn() + Send + 'static,
) -> io::Result<Connection> {
    let addr = (host, port)
        .to_socket_addrs()?
        .next()
        .ok_or_else(|| io::Error::new(ErrorKind::InvalidInput, "adresse introuvable"))?;

    let tcp = TcpStream::connect_timeout(&addr, Duration::from_secs(3))?;
    tcp.set_nodelay(true)?;

    let mut sess = Session::new().map_err(other)?;
    sess.set_timeout(10_000); // évite un blocage pendant le handshake et l'authentification
    sess.set_tcp_stream(tcp.try_clone()?);
    sess.handshake().map_err(other)?;
    // TODO : vérifier la clé du serveur (sess.known_hosts() / sess.host_key())

    match password {
        Some(pwd) => sess.userauth_password(username, pwd).map_err(other)?,
        None => sess.userauth_agent(username).map_err(other)?,
    }
    if !sess.authenticated() {
        return Err(io::Error::new(ErrorKind::PermissionDenied, "Échec de l'authentification SSH"));
    }

    let mut channel = sess.channel_session().map_err(other)?;
    channel.request_pty("vt100", None, Some((80, 24, 0, 0))).map_err(other)?;
    channel.shell().map_err(other)?;

    sess.set_blocking(false); // seulement après la phase de connexion

    let channel = Arc::new(Mutex::new(channel));
    let channel_for_close = Arc::clone(&channel);

    Ok(Connection::start(
        Box::new(SshReader(Arc::clone(&channel))),
        Box::new(SshWriter(channel)),
        Box::new(move || {
            let _ = channel_for_close.lock().unwrap().close();
            let _ = tcp.shutdown(Shutdown::Both);
        }),
        on_data,
    ))
}