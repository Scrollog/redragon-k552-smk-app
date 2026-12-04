//! Numbers of the USB protocol (`redragon-k552-app.md` in the firmware repository).

use crate::error::{Error, Result};

pub const VENDOR_ID: u16 = 0x1209;
pub const PRODUCT_ID: u16 = 0x5552;
pub const USAGE_PAGE: u16 = 0xFF55;
pub const USAGE: u16 = 0x01;
pub const REPORT_ID: u8 = 9;

pub const ROWS: usize = 6;
pub const COLS: usize = 17;
pub const CELLS: usize = ROWS * COLS;

pub const READ_MAX: usize = 28;
/// The firmware takes up to 25 bytes. 24 never cuts a key code or a color in half.
pub const WRITE_MAX: usize = 24;

pub const CMD_INFO: u8 = 1;
pub const CMD_READ: u8 = 2;
pub const CMD_WRITE: u8 = 3;
pub const CMD_SAVE: u8 = 4;
pub const CMD_RESET: u8 = 5;
pub const CMD_RESTART: u8 = 6;
/// Protocol 2.
pub const CMD_STATUS: u8 = 7;
/// Protocol 2.
pub const CMD_NUMBER: u8 = 8;

pub const STATUS_OK: u8 = 0;
pub const STATUS_UNKNOWN_COMMAND: u8 = 1;
pub const STATUS_BAD_ARGUMENT: u8 = 2;

pub const RESET_GUARD: u8 = 0xA5;

pub const SUPPORTED_VERSIONS: &[u8] = &[1, 2];
/// Protocol 2 says the model, because the VID and PID are shared with another keyboard.
pub const MODEL: &[u8; 4] = b"K552";
/// Layers of an old keymap, and of protocol 1.
pub const OLD_LAYERS: usize = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Region {
    Settings = 0,
    Keymap = 1,
    Colors = 2,
    Macros = 3,
}

impl Region {
    pub const ALL: [Region; 4] = [Region::Settings, Region::Keymap, Region::Colors, Region::Macros];

    pub fn id(self) -> u8 {
        self as u8
    }

    pub fn mask(self) -> u8 {
        1 << self.id()
    }

    /// Bytes that must travel together.
    pub fn unit(self) -> usize {
        match self {
            Region::Settings => 1,
            Region::Keymap => 2,
            Region::Colors => 3,
            Region::Macros => 1,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Info {
    pub protocol: u8,
    pub firmware: (u8, u8),
    pub rows: u8,
    pub cols: u8,
    pub layers: u8,
    pub macros: u8,
    pub effects: u8,
    /// Size of each region, in region order.
    pub sizes: [usize; 4],
    /// Protocol 2.
    pub model: [u8; 4],
    /// Protocol 2, once the person gave the keyboard a number.
    pub number: Option<Number>,
}

/// Tells one keyboard from another.
pub type Number = [u8; 4];

/// What the keyboard says about itself (protocol 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Status {
    /// Mask of the regions that a power cut would lose.
    pub unsaved: u8,
    /// A program on the PC is sending colors.
    pub pc_colors: bool,
    pub win_locked: bool,
}

impl Status {
    pub fn parse(data: &[u8; READ_MAX]) -> Status {
        Status { unsaved: data[0], pc_colors: data[1] & 1 != 0, win_locked: data[1] & 2 != 0 }
    }
}

impl Info {
    pub fn parse(data: &[u8; READ_MAX]) -> Info {
        let size = |i: usize| u16::from_le_bytes([data[8 + i * 2], data[9 + i * 2]]) as usize;
        let number: Number = data[20..24].try_into().expect("4 bytes");
        Info {
            protocol: data[0],
            firmware: (data[1], data[2]),
            rows: data[3],
            cols: data[4],
            layers: data[5],
            macros: data[6],
            effects: data[7],
            sizes: [size(0), size(1), size(2), size(3)],
            model: data[16..20].try_into().expect("4 bytes"),
            number: (data[0] >= 2 && number != [0; 4]).then_some(number),
        }
    }

    /// Refuses any keyboard that is not exactly what this app knows.
    pub fn check(&self) -> Result<()> {
        let bad = |why| Err(Error::Unsupported(why));
        if !SUPPORTED_VERSIONS.contains(&self.protocol) {
            return bad("protocol version");
        }
        if self.is_v2() && &self.model != MODEL {
            return bad("model");
        }
        if self.rows as usize != ROWS || self.cols as usize != COLS {
            return bad("key matrix");
        }
        if !(2..=4).contains(&self.layers) || self.size(Region::Keymap) != self.layers as usize * CELLS * 2 {
            return bad("keymap size");
        }
        if self.size(Region::Colors) != CELLS * 3 {
            return bad("colors size");
        }
        if self.size(Region::Settings) != 10 {
            return bad("settings size");
        }
        if self.macros == 0 || self.macros > 16 || self.effects < 5 {
            return bad("macros or effects");
        }
        if !(self.macros as usize..=4096).contains(&self.size(Region::Macros)) {
            return bad("macros size");
        }
        Ok(())
    }

    pub fn is_v2(&self) -> bool {
        self.protocol >= 2
    }

    pub fn size(&self, region: Region) -> usize {
        self.sizes[region as usize]
    }
}
