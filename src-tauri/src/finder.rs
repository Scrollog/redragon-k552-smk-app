//! Where keyboards come from: the USB port, or a simulator.

use crate::view::Device;
use k552_core::transport::{Transport, TransportError};
use k552_usb::{Candidate, Usb};

pub type Connection = Box<dyn Transport + Send>;

pub trait Finder: Send {
    fn list(&mut self) -> Result<Vec<Device>, TransportError>;
    fn open(&mut self, id: &str) -> Result<Connection, TransportError>;
}

#[derive(Default)]
pub struct UsbFinder {
    usb: Option<Usb>,
    found: Vec<Candidate>,
}

fn id(candidate: &Candidate) -> String {
    candidate.path.to_string_lossy().into_owned()
}

impl Finder for UsbFinder {
    fn list(&mut self) -> Result<Vec<Device>, TransportError> {
        let usb = match &mut self.usb {
            Some(usb) => usb,
            none => none.insert(Usb::new()?),
        };
        self.found = usb.candidates()?;
        self.found.sort_by_key(id);
        Ok(self.found.iter().map(|c| Device { id: id(c), name: c.product.clone() }).collect())
    }

    fn open(&mut self, wanted: &str) -> Result<Connection, TransportError> {
        let candidate = self.found.iter().find(|c| id(c) == wanted).ok_or(TransportError::Disconnected)?;
        let usb = self.usb.as_ref().ok_or(TransportError::Disconnected)?;
        Ok(Box::new(usb.open(candidate)?))
    }
}

/// Used by the tests, and by `K552_SIM=1` in development builds.
#[derive(Clone, Default)]
pub struct SimFinder {
    pub keyboards: Vec<k552_core::sim::SimKeyboard>,
}

impl Finder for SimFinder {
    fn list(&mut self) -> Result<Vec<Device>, TransportError> {
        let plugged = self.keyboards.iter().enumerate().filter(|(_, k)| k.state().is_plugged());
        Ok(plugged.map(|(i, _)| Device { id: i.to_string(), name: format!("Simulator {i}") }).collect())
    }

    fn open(&mut self, id: &str) -> Result<Connection, TransportError> {
        let keyboard = id.parse().ok().and_then(|i: usize| self.keyboards.get(i));
        Ok(Box::new(keyboard.ok_or(TransportError::Disconnected)?.open()))
    }
}
