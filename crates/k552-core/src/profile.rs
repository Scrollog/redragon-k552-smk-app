//! Profile and backup files (JSON). Only data: nothing here is ever executed.

use crate::error::RuleError;
use crate::layout::KEYS;
use crate::lights::Lights;
use crate::macros::{self, Macro};
use crate::protocol::{Info, Number, Region};
use crate::session::Regions;
use crate::{colors, keymap};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const FORMAT: u64 = 1;
pub const MODEL: &str = "redragon-k552-abnt2";
pub const FILE_MAX: usize = 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    pub format: u64,
    pub model: String,
    pub name: String,
    /// One entry per layer: key name to key code.
    pub layers: Vec<BTreeMap<String, u16>>,
    /// Key name to `#RRGGBB`.
    pub colors: BTreeMap<String, String>,
    pub macros: Vec<Macro>,
    pub lights: Lights,
}

impl Profile {
    pub fn from_regions(name: &str, r: &Regions, info: &Info) -> Result<Profile, RuleError> {
        let layer = |l| KEYS.iter().map(|k| (k.id.into(), keymap::key_code(&r.keymap, l, k))).collect();
        Ok(Profile {
            format: FORMAT,
            model: MODEL.into(),
            name: name.into(),
            layers: (0..keymap::layers(&r.keymap)).map(layer).collect(),
            colors: KEYS.iter().map(|k| (k.id.into(), colors::to_hex(colors::get(&r.colors, k)))).collect(),
            macros: macros::parse(&r.macros, info.macros as usize)?,
            lights: Lights::read(&r.settings),
        })
    }

    /// Keys and layers that the profile does not mention stay as they are.
    pub fn write_to(&self, r: &mut Regions, info: &Info) -> Result<(), RuleError> {
        for (layer, codes) in self.layers.iter().enumerate() {
            if layer >= keymap::layers(&r.keymap) {
                return Err(RuleError::UnknownLayer(layer));
            }
            for (id, code) in codes {
                // not `set_key`: a profile also stores what is under the Fn key
                for cell in &keymap::key(id)?.cells {
                    keymap::set(&mut r.keymap, layer, cell.index(), *code);
                }
            }
        }
        for (id, text) in &self.colors {
            let color = colors::from_hex(text).ok_or(RuleError::OutOfRange("color"))?;
            colors::set(&mut r.colors, keymap::key(id)?, color);
        }
        macros::validate(&self.macros, info)?;
        r.macros = macros::encode(&self.macros, info.macros as usize, info.size(Region::Macros))?;
        self.lights.write(&mut r.settings);
        Ok(())
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("plain data")
    }

    pub fn from_json(text: &str) -> Result<Profile, RuleError> {
        parse(text)
    }
}

/// Exact copy of the keyboard memory.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Backup {
    pub format: u64,
    pub model: String,
    /// Date given by the caller.
    pub created: String,
    pub protocol: u8,
    pub firmware: (u8, u8),
    /// Which keyboard it came from, if that keyboard has a number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub number: Option<Number>,
    /// Hexadecimal bytes of each region, in region order.
    pub regions: [String; 4],
}

impl Backup {
    pub fn new(created: &str, info: &Info, r: &Regions) -> Backup {
        Backup {
            format: FORMAT,
            model: MODEL.into(),
            created: created.into(),
            protocol: info.protocol,
            firmware: info.firmware,
            number: info.number,
            regions: Region::ALL.map(|x| r.get(x).iter().map(|b| format!("{b:02x}")).collect()),
        }
    }

    pub fn regions(&self) -> Result<Regions, RuleError> {
        let read = |region: Region| -> Result<Vec<u8>, RuleError> {
            let bad = || RuleError::InvalidFile("region bytes".into());
            let text = &self.regions[region as usize];
            if !text.len().is_multiple_of(2) || !text.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err(bad());
            }
            (0..text.len()).step_by(2).map(|i| u8::from_str_radix(&text[i..i + 2], 16).map_err(|_| bad())).collect()
        };
        Ok(Regions {
            settings: read(Region::Settings)?,
            keymap: read(Region::Keymap)?,
            colors: read(Region::Colors)?,
            macros: read(Region::Macros)?,
        })
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("plain data")
    }

    pub fn from_json(text: &str) -> Result<Backup, RuleError> {
        parse(text)
    }
}

/// Checks size, format and model before reading the rest.
fn parse<T: DeserializeOwned>(text: &str) -> Result<T, RuleError> {
    if text.len() > FILE_MAX {
        return Err(RuleError::FileTooLarge);
    }
    let invalid = |e: serde_json::Error| RuleError::InvalidFile(e.to_string());
    let value: serde_json::Value = serde_json::from_str(text).map_err(invalid)?;
    match value["format"].as_u64() {
        Some(FORMAT) => {}
        Some(other) => return Err(RuleError::UnknownFormat(other)),
        None => return Err(RuleError::InvalidFile("format".into())),
    }
    if value["model"] != MODEL {
        return Err(RuleError::OtherKeyboard);
    }
    serde_json::from_value(value).map_err(invalid)
}
