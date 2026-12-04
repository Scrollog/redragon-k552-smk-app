//! Key codes that the app may write (list in the protocol document).

use crate::protocol::Info;

pub const NONE: u16 = 0x0000;
/// Uses the key of the layer below.
pub const TRANSPARENT: u16 = 0x0001;
pub const FN: u16 = 0x5221;
/// Protocol 2.
pub const FN_2: u16 = 0x5222;
/// Protocol 2.
pub const FN_3: u16 = 0x5223;
pub const MACRO_0: u16 = 0x7E50;

/// A regular key, which may also be used in macros.
pub fn is_regular(code: u16) -> bool {
    matches!(code, 0x04..=0xA4 | 0xE0..=0xE7)
}

pub fn is_media(code: u16) -> bool {
    matches!(code, 0xA8..=0xAF | 0xB1 | 0xB2 | 0xB3 | 0xB5)
}

/// Lights, Windows lock and restart.
pub fn is_keyboard_control(code: u16) -> bool {
    matches!(code, 0x7E44..=0x7E49 | 0x7E4D..=0x7E4F)
}

/// Holding this key opens another layer.
pub fn is_layer_key(code: u16) -> bool {
    (FN..=FN_3).contains(&code)
}

pub fn macro_code(index: usize) -> u16 {
    MACRO_0 + index as u16
}

pub fn is_allowed(code: u16, layer: usize, info: &Info) -> bool {
    match code {
        NONE => true,
        TRANSPARENT => layer > 0,
        // only layer 0 may choose a layer
        FN..=FN_3 => layer == 0 && code - FN + 1 < info.layers as u16,
        _ if code >= MACRO_0 => code - MACRO_0 < info.macros as u16,
        _ => is_regular(code) || is_media(code) || is_keyboard_control(code),
    }
}
