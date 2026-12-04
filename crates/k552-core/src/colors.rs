//! Reading and changing the color of each key (region 2).

use crate::layout::Key;

pub type Rgb = [u8; 3];

pub fn get(bytes: &[u8], key: &Key) -> Rgb {
    let at = key.main_cell().index() * 3;
    [bytes[at], bytes[at + 1], bytes[at + 2]]
}

pub fn set(bytes: &mut [u8], key: &Key, color: Rgb) {
    for cell in &key.cells {
        let at = cell.index() * 3;
        bytes[at..at + 3].copy_from_slice(&color);
    }
}

pub fn to_hex(color: Rgb) -> String {
    format!("#{:02X}{:02X}{:02X}", color[0], color[1], color[2])
}

pub fn from_hex(text: &str) -> Option<Rgb> {
    let hex = text.strip_prefix('#')?;
    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let n = u32::from_str_radix(hex, 16).ok()?;
    Some([(n >> 16) as u8, (n >> 8) as u8, n as u8])
}
