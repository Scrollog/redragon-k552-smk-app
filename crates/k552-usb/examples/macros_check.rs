//! Writes a macro to the real keyboard, reads it back, and goes back.
//! Temporary: never sends SAVE, and no key plays the macro. Close the app first.
//! Usage: cargo run -p k552-usb --example macros_check

use k552_core::Session;
use k552_core::macros::Step;
use k552_usb::Usb;
use std::time::Instant;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut usb = Usb::new()?;
    let found = usb.candidates()?;
    let [only] = found.as_slice() else {
        return Err(format!("expected one keyboard, found {}", found.len()).into());
    };
    let mut session = Session::connect(usb.open(only)?)?;
    let before = session.device().clone();
    let mut macros = session.macros()?;
    println!("macros in use before: {}", macros.iter().filter(|m| !m.is_empty()).count());

    // the last one, "oi", so that the others keep their places
    let last = macros.len() - 1;
    macros[last] = vec![Step::Tap(0x12), Step::Wait(5), Step::Tap(0x0C)];
    session.set_macros(&macros)?;
    let start = Instant::now();
    let changed = session.apply();
    let differ = session.device().macros.iter().zip(&before.macros).filter(|(a, b)| a != b).count();
    println!("change: {changed:?} in {:?}, {differ} byte(s) differ", start.elapsed());
    session.discard()?;

    // a new connection reads everything again
    drop(session);
    let session = Session::connect(usb.open(only)?)?;
    assert_eq!(session.device(), &before, "the keyboard did not go back");
    changed?;
    println!("restored: ok");
    Ok(())
}
