//! Macros (region 3): one after the other, each ending with a 0.

use crate::error::RuleError;
use crate::keycode;
use crate::protocol::Info;
use serde::{Deserialize, Serialize};

pub const HELD_MAX: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
#[serde(tag = "do", content = "value", rename_all = "lowercase")]
pub enum Step {
    /// Press and hold.
    Down(u8),
    /// Release.
    Up(u8),
    /// Press and release.
    Tap(u8),
    /// Wait, in units of 10 ms (approximate).
    Wait(u8),
    /// Press and release a media key (protocol 2).
    Media(u8),
    /// How the macro repeats; only as the first step (protocol 2).
    Repeat(u8),
}

/// Repeats while the key is held.
pub const REPEAT_HELD: u8 = 1;
/// Repeats until a macro key is pressed again.
pub const REPEAT_TOGGLE: u8 = 2;

pub type Macro = Vec<Step>;

pub fn parse(bytes: &[u8], count: usize) -> Result<Vec<Macro>, RuleError> {
    let mut out = Vec::with_capacity(count);
    let mut at = 0;
    while out.len() < count {
        let mut steps = Vec::new();
        loop {
            match bytes.get(at) {
                None => break,
                Some(0) => {
                    at += 1;
                    break;
                }
                Some(&op) => {
                    let arg = *bytes.get(at + 1).ok_or(RuleError::MacrosUnreadable)?;
                    steps.push(match op {
                        1 => Step::Down(arg),
                        2 => Step::Up(arg),
                        3 => Step::Tap(arg),
                        4 => Step::Wait(arg),
                        5 => Step::Media(arg),
                        6 => Step::Repeat(arg),
                        _ => return Err(RuleError::MacrosUnreadable),
                    });
                    at += 2;
                }
            }
        }
        out.push(steps);
    }
    Ok(out)
}

/// Bytes needed, with the end mark of every macro.
pub fn used(macros: &[Macro], count: usize) -> usize {
    macros.iter().map(|m| m.len() * 2).sum::<usize>() + count
}

pub fn encode(macros: &[Macro], count: usize, size: usize) -> Result<Vec<u8>, RuleError> {
    if macros.len() > count {
        return Err(RuleError::UnknownMacro(count));
    }
    let used = used(macros, count);
    if used > size {
        return Err(RuleError::MacrosTooLarge { used, max: size });
    }
    let mut out = Vec::with_capacity(size);
    for steps in macros {
        for step in steps {
            out.extend(match *step {
                Step::Down(k) => [1, k],
                Step::Up(k) => [2, k],
                Step::Tap(k) => [3, k],
                Step::Wait(n) => [4, n],
                Step::Media(k) => [5, k],
                Step::Repeat(mode) => [6, mode],
            });
        }
        out.push(0);
    }
    out.resize(size, 0);
    Ok(out)
}

pub fn validate(macros: &[Macro], info: &Info) -> Result<(), RuleError> {
    macros.iter().enumerate().try_for_each(|(i, steps)| validate_one(i, steps, info))
}

fn validate_one(macro_index: usize, steps: &[Step], info: &Info) -> Result<(), RuleError> {
    let mut held: Vec<u8> = Vec::new();
    for (at, step) in steps.iter().enumerate() {
        match *step {
            Step::Media(_) | Step::Repeat(_) if !info.is_v2() => return Err(RuleError::MacroNeedsV2(macro_index)),
            Step::Media(key) if !keycode::is_media(key as u16) => {
                return Err(RuleError::MacroKey { macro_index, key });
            }
            Step::Repeat(mode) if at > 0 || !(REPEAT_HELD..=REPEAT_TOGGLE).contains(&mode) => {
                return Err(RuleError::MacroRepeat(macro_index));
            }
            _ => {}
        }
        if let Step::Down(key) | Step::Up(key) | Step::Tap(key) = *step
            && !keycode::is_regular(key as u16)
        {
            return Err(RuleError::MacroKey { macro_index, key });
        }
        match *step {
            Step::Down(key) | Step::Tap(key) => {
                if !held.contains(&key) {
                    held.push(key);
                }
                if held.len() > HELD_MAX {
                    return Err(RuleError::MacroTooManyHeld(macro_index));
                }
                if matches!(step, Step::Tap(_)) {
                    held.retain(|k| *k != key);
                }
            }
            Step::Up(key) => held.retain(|k| *k != key),
            Step::Wait(_) | Step::Media(_) | Step::Repeat(_) => {}
        }
    }
    Ok(())
}
