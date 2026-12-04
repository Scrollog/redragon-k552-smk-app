//! Checks a change before anything is sent, and splits it into safe packets.

use crate::error::RuleError;
use crate::keycode;
use crate::layout::CELL_OWNER;
use crate::lights::{self, BRIGHTNESS_MIN, SPEED_MAX, SPEED_MIN};
use crate::protocol::{CELLS, Info, Region, WRITE_MAX};
use crate::session::Regions;
use crate::{keymap, macros};

/// `new` may always keep, or return to, a value that came from the keyboard.
/// Only new values are judged.
pub fn check(new: &Regions, device: &Regions, snapshot: &Regions, info: &Info) -> Result<(), RuleError> {
    check_settings(&new.settings, &device.settings, &snapshot.settings, info)?;
    check_keymap(&new.keymap, &device.keymap, &snapshot.keymap, info)?;
    if new.macros != device.macros && new.macros != snapshot.macros {
        macros::validate(&macros::parse(&new.macros, info.macros as usize)?, info)?;
    }
    Ok(())
}

fn check_settings(new: &[u8], device: &[u8], snapshot: &[u8], info: &Info) -> Result<(), RuleError> {
    for (i, &value) in new.iter().enumerate() {
        if value == device[i] || value == snapshot[i] {
            continue;
        }
        match i {
            0 if value >= info.effects => return Err(RuleError::OutOfRange("effect")),
            1 if value < BRIGHTNESS_MIN => return Err(RuleError::OutOfRange("brightness")),
            2 if !(SPEED_MIN..=SPEED_MAX).contains(&value) => return Err(RuleError::OutOfRange("speed")),
            6 if value > 1 => return Err(RuleError::OutOfRange("on")),
            _ if lights::RESERVED.contains(&i) => return Err(RuleError::ReservedByte),
            _ => {}
        }
    }
    Ok(())
}

fn check_keymap(new: &[u8], device: &[u8], snapshot: &[u8], info: &Info) -> Result<(), RuleError> {
    if new == device || new == snapshot {
        return Ok(());
    }
    for layer in 0..keymap::layers(new) {
        for (cell, owner) in CELL_OWNER.iter().enumerate() {
            let code = keymap::get(new, layer, cell);
            if code == keymap::get(device, layer, cell) || code == keymap::get(snapshot, layer, cell) {
                continue;
            }
            if owner.is_none() {
                return Err(RuleError::NotARealKey);
            }
            if !keycode::is_allowed(code, layer, info) {
                return Err(RuleError::KeycodeNotAllowed(code));
            }
        }
    }
    if !keymap::has_fn(new) {
        return Err(RuleError::NoFnKey);
    }
    Ok(())
}

/// The pieces of `new` to send, in a safe order.
pub fn chunks(region: Region, old: &[u8], new: &[u8]) -> Vec<(usize, Vec<u8>)> {
    if old == new {
        return Vec::new();
    }
    let unit = region.unit();
    let starts = || (0..new.len()).step_by(unit);
    match region {
        // macros only make sense as a whole
        Region::Macros => pack(new, unit, starts()),
        // Keys that become Fn go first, so there is an Fn key at every moment.
        Region::Keymap => {
            let changed: Vec<usize> = starts().filter(|&at| old[at..at + unit] != new[at..at + unit]).collect();
            let becomes_fn = |at: &usize| *at < CELLS * 2 && new[*at..*at + 2] == keycode::FN.to_le_bytes();
            let (first, rest): (Vec<usize>, Vec<usize>) = changed.iter().partition(|at| becomes_fn(at));
            let mut out = pack(new, unit, first);
            out.extend(pack(new, unit, rest));
            out
        }
        _ => pack(new, unit, starts().filter(|&at| old[at..at + unit] != new[at..at + unit])),
    }
}

/// Joins neighbors into packets, never cutting a unit in half.
fn pack(new: &[u8], unit: usize, starts: impl IntoIterator<Item = usize>) -> Vec<(usize, Vec<u8>)> {
    let mut out: Vec<(usize, Vec<u8>)> = Vec::new();
    for at in starts {
        let piece = &new[at..at + unit];
        match out.last_mut() {
            Some((start, data)) if *start + data.len() == at && data.len() + unit <= WRITE_MAX => {
                data.extend_from_slice(piece)
            }
            _ => out.push((at, piece.to_vec())),
        }
    }
    out
}
