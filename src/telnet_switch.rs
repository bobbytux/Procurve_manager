// telnet_switch.rs
use std::io::{self, Read, Write};
use std::net::{Shutdown, TcpStream, ToSocketAddrs};
use std::time::Duration;

use crate::connection::Connection;

const IAC: u8 = 255;

#[derive(Clone, Copy)]
enum St {
    Data,
    Cmd,
    Opt(u8),
    Sub,
    SubIac,
}

/// Lecteur qui filtre les commandes Telnet (IAC) et y répond.
struct TelnetReader {
    inner: TcpStream,
    reply: TcpStream,
    st: St,
}

impl Read for TelnetReader {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        let mut raw = [0u8; 2048];
        let max = out.len().min(raw.len());
        loop {
            let n = self.inner.read(&mut raw[..max])?;
            if n == 0 {
                return Ok(0);
            }
            let mut k = 0;
            for &b in &raw[..n] {
                self.st = match self.st {
                    St::Data if b == IAC => St::Cmd,
                    St::Data => {
                        out[k] = b;
                        k += 1;
                        St::Data
                    }
                    St::Cmd => match b {
                        IAC => {
                            out[k] = IAC;
                            k += 1;
                            St::Data
                        }
                        251..=254 => St::Opt(b), // WILL, WONT, DO, DONT
                        250 => St::Sub,
                        _ => St::Data,
                    },
                    St::Opt(cmd) => {
                        let answer = match (cmd, b) {
                            (251, 1 | 3) => Some(253), // WILL ECHO/SGA -> DO
                            (251, _) => Some(254),     // WILL autre    -> DONT
                            (253, _) => Some(252),     // DO ...        -> WONT
                            _ => None,
                        };
                        if let Some(a) = answer {
                            let _ = self.reply.write_all(&[IAC, a, b]);
                        }
                        St::Data
                    }
                    St::Sub if b == IAC => St::SubIac,
                    St::Sub => St::Sub,
                    St::SubIac if b == 240 => St::Data, // SE
                    St::SubIac => St::Sub,
                };
            }
            if k > 0 {
                return Ok(k);
            }
            // Que du contrôle Telnet : on relit
        }
    }
}

pub fn connect(host: &str, port: u16, on_data: impl Fn() + Send + 'static) -> io::Result<Connection> {
    let addr = (host, port)
        .to_socket_addrs()?
        .next()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "adresse introuvable"))?;

    let stream = TcpStream::connect_timeout(&addr, Duration::from_secs(3))?;
    stream.set_nodelay(true)?;
    stream.set_write_timeout(Some(Duration::from_secs(2)))?;
    // Lecture : bloquante, volontairement sans timeout

    let reader = TelnetReader {
        inner: stream.try_clone()?,
        reply: stream.try_clone()?,
        st: St::Data,
    };
    let writer = stream.try_clone()?;

    Ok(Connection::start(
        Box::new(reader),
        Box::new(writer),
        Box::new(move || {
            let _ = stream.shutdown(Shutdown::Both); // débloque le read du thread
        }),
        on_data,
    ))
}