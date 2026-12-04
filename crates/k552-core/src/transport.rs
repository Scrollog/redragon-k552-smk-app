//! The only door to a keyboard, real or simulated.

use std::time::Duration;

pub const PACKET_SIZE: usize = 32;
pub type Packet = [u8; PACKET_SIZE];

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TransportError {
    #[error("the keyboard was disconnected")]
    Disconnected,
    #[error("USB error: {0}")]
    Io(String),
}

pub trait Transport {
    fn send(&mut self, packet: &Packet) -> Result<(), TransportError>;

    /// Waits for one packet. `None` means that the whole timeout has passed.
    fn recv(&mut self, timeout: Duration) -> Result<Option<Packet>, TransportError>;
}

impl<T: Transport + ?Sized> Transport for Box<T> {
    fn send(&mut self, packet: &Packet) -> Result<(), TransportError> {
        (**self).send(packet)
    }

    fn recv(&mut self, timeout: Duration) -> Result<Option<Packet>, TransportError> {
        (**self).recv(timeout)
    }
}
