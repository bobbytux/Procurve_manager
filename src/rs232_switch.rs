// rs232_switch.rs
use std::io;
use std::time::Duration;

use serialport::{DataBits, FlowControl, Parity, StopBits};

use crate::connection::Connection;

fn other<E: ToString>(e: E) -> io::Error {
    io::Error::new(io::ErrorKind::Other, e.to_string())
}

/// Ouvre la connexion RS232 à partir des paramètres du fichier `switches.toml`
pub fn connect(
    interface: &str,
    baud_rate: u32,
    data_bits: u8,
    stop_bits: u8,
    parity: &str,
    on_data: impl Fn() + Send + 'static,
) -> io::Result<Connection> {
    let data_bits = match data_bits {
        5 => DataBits::Five,
        6 => DataBits::Six,
        7 => DataBits::Seven,
        _ => DataBits::Eight,
    };

    let stop_bits = match stop_bits {
        2 => StopBits::Two,
        _ => StopBits::One,
    };

    let parity = match parity.to_lowercase().as_str() {
        "even" => Parity::Even,
        "odd" => Parity::Odd,
        _ => Parity::None,
    };

    let port = serialport::new(interface, baud_rate)
        .data_bits(data_bits)
        .stop_bits(stop_bits)
        .parity(parity)
        .flow_control(FlowControl::None)
        // Simple « réveil » du thread de lecture pour tester l'arrêt :
        // read() rend la main dès qu'un octet arrive, ce délai n'ajoute aucune latence.
        .timeout(Duration::from_millis(500))
        .open()
        .map_err(other)?;

    let reader = port.try_clone().map_err(other)?;

    Ok(Connection::start(
        Box::new(reader),
        Box::new(port),
        Box::new(|| {}), // rien à débloquer : le timeout de 500 ms suffit
        on_data,
    ))
}