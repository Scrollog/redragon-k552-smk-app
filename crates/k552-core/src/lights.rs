//! Light settings (region 0).

use crate::colors::{self, Rgb};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

pub const BRIGHTNESS_MIN: u8 = 31;
pub const SPEED_MIN: u8 = 1;
pub const SPEED_MAX: u8 = 16;
pub const EFFECT_SOLID: u8 = 3;
pub const EFFECT_PER_KEY: u8 = 4;
/// Bytes that the app never changes.
pub const RESERVED: std::ops::Range<usize> = 3..6;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
#[serde(deny_unknown_fields)]
pub struct Lights {
    pub effect: u8,
    pub brightness: u8,
    pub speed: u8,
    pub on: bool,
    #[ts(type = "string")]
    #[serde(serialize_with = "write_color", deserialize_with = "read_color")]
    pub color: Rgb,
}

impl Lights {
    pub fn read(bytes: &[u8]) -> Lights {
        Lights {
            effect: bytes[0],
            brightness: bytes[1],
            speed: bytes[2],
            on: bytes[6] != 0,
            color: [bytes[7], bytes[8], bytes[9]],
        }
    }

    /// Leaves the reserved bytes as they are.
    pub fn write(&self, bytes: &mut [u8]) {
        bytes[0] = self.effect;
        bytes[1] = self.brightness;
        bytes[2] = self.speed;
        bytes[6] = self.on as u8;
        bytes[7..10].copy_from_slice(&self.color);
    }
}

fn write_color<S: Serializer>(color: &Rgb, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_str(&colors::to_hex(*color))
}

fn read_color<'de, D: Deserializer<'de>>(d: D) -> Result<Rgb, D::Error> {
    let text = String::deserialize(d)?;
    colors::from_hex(&text).ok_or_else(|| serde::de::Error::custom("invalid color"))
}
