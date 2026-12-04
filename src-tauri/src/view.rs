//! What the screens receive. The TypeScript types are generated from here.

use k552_core::layout::{KEYS, Key};
use k552_core::lights::Lights;
use k552_core::macros::{self, Macro};
use k552_core::transport::Transport;
use k552_core::{Error, Region, Regions, Session, colors, keymap};
use serde::Serialize;
use std::collections::BTreeMap;
use ts_rs::TS;

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(tag = "status", rename_all = "snake_case")]
#[ts(export)]
pub enum AppState {
    Searching,
    Reading,
    /// Asked to restart, and not back yet.
    Restarting,
    /// More than one keyboard found.
    Choose {
        devices: Vec<Device>,
    },
    Connected {
        keyboard: Box<Keyboard>,
    },
    /// `code` is translated by the screens; `detail` is for a bug report.
    Failed {
        code: String,
        detail: String,
    },
}

impl AppState {
    pub fn failed(error: &Error) -> AppState {
        AppState::Failed { code: error.code().into(), detail: error.to_string() }
    }
}

/// Why a request from the screens did not work.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct Failure {
    pub code: String,
    pub detail: String,
}

impl From<Error> for Failure {
    fn from(error: Error) -> Failure {
        Failure { code: error.code().into(), detail: error.to_string() }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct Device {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct Keyboard {
    pub protocol: u8,
    pub firmware: String,
    pub effects: u8,
    /// One entry per layer: key name to key code.
    pub layers: Vec<BTreeMap<String, u16>>,
    /// Key name to `#RRGGBB`.
    pub colors: BTreeMap<String, String>,
    pub lights: Lights,
    /// `null` when the keyboard has macros that this app cannot understand.
    pub macros: Option<Vec<Macro>>,
    pub macro_bytes: usize,
    /// `null` on protocol 1, or when the keyboard has none.
    pub number: Option<String>,
    /// `null` on protocol 1.
    pub status: Option<KeyboardStatus>,
    /// Changes that a power cut would lose.
    pub unsaved: bool,
    /// Changes from before the cable was pulled can be sent again.
    pub restorable: bool,
    pub backup: BackupState,
}

/// What the keyboard says about itself.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct KeyboardStatus {
    /// Mask of the parts that a power cut would lose, also from before this app was opened.
    pub unsaved: u8,
    /// A program on this PC is sending colors, which cover those of the keyboard.
    pub pc_colors: bool,
    pub win_locked: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "state", rename_all = "snake_case")]
#[ts(export)]
pub enum BackupState {
    /// Made now.
    Created {
        file: String,
    },
    /// There was already one.
    Exists,
    Failed {
        detail: String,
    },
}

/// What opening a profile or backup would change, compared with the screens.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct Preview {
    /// How many keys change, on all layers together.
    pub keys: usize,
    pub colors: usize,
    pub lights: bool,
    pub macros: bool,
    /// All of them, to read before accepting: a macro can type commands.
    pub all_macros: Vec<Macro>,
}

impl Preview {
    pub fn new<T: Transport>(session: &Session<T>, new: &Regions) -> Result<Preview, Error> {
        let old = session.draft();
        let count = session.info().macros as usize;
        let all_macros = macros::parse(&new.macros, count)?;
        let changed = |l| move |k: &&Key| keymap::key_code(&old.keymap, l, k) != keymap::key_code(&new.keymap, l, k);
        Ok(Preview {
            keys: (0..keymap::layers(&new.keymap)).map(|l| KEYS.iter().filter(changed(l)).count()).sum(),
            colors: KEYS.iter().filter(|k| colors::get(&old.colors, k) != colors::get(&new.colors, k)).count(),
            lights: Lights::read(&old.settings) != Lights::read(&new.settings),
            macros: macros::parse(&old.macros, count).ok().as_ref() != Some(&all_macros),
            all_macros,
        })
    }
}

pub type Layers = Vec<BTreeMap<String, u16>>;

pub fn layers(keymap: &[u8]) -> Layers {
    let layer = |l| KEYS.iter().map(|k| (k.id.into(), keymap::key_code(keymap, l, k))).collect();
    (0..keymap::layers(keymap)).map(layer).collect()
}

impl Keyboard {
    pub fn new<T: Transport>(session: &Session<T>, backup: BackupState, restorable: bool) -> Keyboard {
        let info = session.info();
        let draft = session.draft();
        Keyboard {
            protocol: info.protocol,
            firmware: format!("{}.{}", info.firmware.0, info.firmware.1),
            effects: info.effects,
            layers: layers(&draft.keymap),
            colors: KEYS.iter().map(|k| (k.id.into(), colors::to_hex(colors::get(&draft.colors, k)))).collect(),
            lights: session.lights(),
            macros: session.macros().ok(),
            macro_bytes: info.size(Region::Macros),
            number: info.number.map(|n| n.iter().map(|b| format!("{b:02X}")).collect()),
            status: session.status().map(|s| KeyboardStatus {
                unsaved: s.unsaved,
                pc_colors: s.pc_colors,
                win_locked: s.win_locked,
            }),
            unsaved: session.unsaved() != 0,
            restorable,
            backup,
        }
    }
}
