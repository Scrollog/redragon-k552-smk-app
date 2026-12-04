//! Core of the K552 app: protocol, rules, profiles and a simulated keyboard.
//! It knows nothing about Tauri or USB. See `docs/design.md`.

pub mod client;
pub mod colors;
pub mod defaults;
pub mod error;
pub mod keycode;
pub mod keymap;
pub mod layout;
pub mod lights;
pub mod macros;
pub mod profile;
pub mod protocol;
pub mod rules;
pub mod session;
pub mod sim;
pub mod transport;

pub use client::Client;
pub use error::{Error, Result, RuleError};
pub use protocol::{Info, Region};
pub use session::{Regions, Session};
pub use transport::{Transport, TransportError};
