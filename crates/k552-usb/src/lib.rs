//! Finds the K552 among the USB devices and exchanges packets with it.

use hidapi::{DeviceInfo, HidApi, HidDevice};
use k552_core::protocol::{PRODUCT_ID, USAGE, USAGE_PAGE, VENDOR_ID};
use k552_core::transport::{PACKET_SIZE, Packet, Transport, TransportError};
use std::ffi::CString;
use std::time::Duration;

/// A device that may be a K552. Other keyboards use the same numbers, so only INFO can
/// confirm it.
#[derive(Debug, Clone)]
pub struct Candidate {
    pub path: CString,
    pub product: String,
}

pub struct Usb(HidApi);

impl Usb {
    pub fn new() -> Result<Usb, TransportError> {
        HidApi::new().map(Usb).map_err(io)
    }

    /// Lists the devices again. Opens nothing for writing and sends nothing.
    pub fn candidates(&mut self) -> Result<Vec<Candidate>, TransportError> {
        self.0.refresh_devices().map_err(io)?;
        Ok(self
            .0
            .device_list()
            .filter(|d| is_candidate(d))
            .map(|d| Candidate {
                path: d.path().to_owned(),
                product: d.product_string().unwrap_or_default().to_owned(),
            })
            .collect())
    }

    pub fn open(&self, candidate: &Candidate) -> Result<UsbTransport, TransportError> {
        self.0.open_path(&candidate.path).map(UsbTransport).map_err(io)
    }
}

fn is_candidate(d: &DeviceInfo) -> bool {
    d.vendor_id() == VENDOR_ID && d.product_id() == PRODUCT_ID && d.usage_page() == USAGE_PAGE && d.usage() == USAGE
}

fn io(error: hidapi::HidError) -> TransportError {
    TransportError::Io(error.to_string())
}

pub struct UsbTransport(HidDevice);

impl Transport for UsbTransport {
    fn send(&mut self, packet: &Packet) -> Result<(), TransportError> {
        match self.0.write(packet) {
            Ok(PACKET_SIZE) => Ok(()),
            Ok(n) => Err(TransportError::Io(format!("only {n} bytes sent"))),
            Err(error) => Err(io(error)),
        }
    }

    fn recv(&mut self, timeout: Duration) -> Result<Option<Packet>, TransportError> {
        let mut packet: Packet = [0; PACKET_SIZE];
        let n = self.0.read_timeout(&mut packet, timeout.as_millis() as i32).map_err(io)?;
        // a shorter packet is kept, filled with zeros: the caller ignores what is not its reply
        Ok((n > 0).then_some(packet))
    }
}
