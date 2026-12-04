//! Reading and changing the keymap bytes (region 1).

use crate::error::RuleError;
use crate::keycode;
use crate::layout::{self, Key};
use crate::protocol::CELLS;

pub fn get(bytes: &[u8], layer: usize, cell: usize) -> u16 {
    let at = (layer * CELLS + cell) * 2;
    u16::from_le_bytes([bytes[at], bytes[at + 1]])
}

pub fn set(bytes: &mut [u8], layer: usize, cell: usize, code: u16) {
    let at = (layer * CELLS + cell) * 2;
    bytes[at..at + 2].copy_from_slice(&code.to_le_bytes());
}

/// Adds empty layers to an older keymap.
pub fn add_layers(bytes: &mut Vec<u8>, size: usize) {
    while bytes.len() < size {
        bytes.extend_from_slice(&keycode::TRANSPARENT.to_le_bytes());
    }
}

pub fn layers(bytes: &[u8]) -> usize {
    bytes.len() / (CELLS * 2)
}

pub fn key(id: &str) -> Result<&'static Key, RuleError> {
    layout::find(id).ok_or_else(|| RuleError::UnknownKey(id.to_string()))
}

pub fn key_code(bytes: &[u8], layer: usize, key: &Key) -> u16 {
    get(bytes, layer, key.main_cell().index())
}

/// A key works as Fn only if all of its cells are Fn.
pub fn is_fn(bytes: &[u8], key: &Key) -> bool {
    key.cells.iter().all(|c| get(bytes, 0, c.index()) == keycode::FN)
}

/// Fn, Fn 2 or Fn 3 on the normal layer.
fn opens_layer(bytes: &[u8], key: &Key) -> bool {
    keycode::is_layer_key(key_code(bytes, 0, key))
}

pub fn has_fn(bytes: &[u8]) -> bool {
    layout::KEYS.iter().any(|k| is_fn(bytes, k))
}

pub fn set_key(bytes: &mut [u8], layer: usize, key: &Key, code: u16) -> Result<(), RuleError> {
    if layer >= layers(bytes) {
        return Err(RuleError::UnknownLayer(layer));
    }
    // the firmware ignores the other layers where layer 0 has an Fn key
    if layer > 0 && opens_layer(bytes, key) {
        return Err(RuleError::FnPositionLocked);
    }
    for cell in &key.cells {
        set(bytes, layer, cell.index(), code);
    }
    Ok(())
}

pub fn swap_keys(bytes: &mut [u8], layer: usize, a: &Key, b: &Key) -> Result<(), RuleError> {
    if layer >= layers(bytes) {
        return Err(RuleError::UnknownLayer(layer));
    }
    let (code_a, code_b) = (key_code(bytes, layer, a), key_code(bytes, layer, b));
    set_key(bytes, layer, a, code_b)?;
    set_key(bytes, layer, b, code_a)
}
