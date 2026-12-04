//! Changes the Scroll Lock key of the real keyboard to F13 for 5 seconds, and back.
//! Temporary: never sends SAVE. Close the app first.
//! Usage: cargo run -p k552-usb --example keys_check

use k552_core::Session;
use k552_usb::Usb;
use std::time::{Duration, Instant};

const KEY: &str = "scroll_lock";
const F13: u16 = 0x68;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut usb = Usb::new()?;
    let found = usb.candidates()?;
    let [only] = found.as_slice() else {
        return Err(format!("expected one keyboard, found {}", found.len()).into());
    };
    let mut session = Session::connect(usb.open(only)?)?;
    let before = session.device().keymap.clone();

    session.set_key(0, KEY, F13)?;
    let start = Instant::now();
    let changed = session.apply();
    let differ = session.device().keymap.iter().zip(&before).filter(|(a, b)| a != b).count();
    println!("change: {changed:?} in {:?}, {differ} byte(s) differ", start.elapsed());
    std::thread::sleep(Duration::from_secs(5));
    session.discard()?;

    // a new connection reads everything again
    drop(session);
    let session = Session::connect(usb.open(only)?)?;
    assert_eq!(session.device().keymap, before, "the keys did not go back");
    changed?;
    println!("restored: ok");
    Ok(())
}
