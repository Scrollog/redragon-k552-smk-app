//! Changes the lights of the real keyboard for 5 seconds and puts them back.
//! Temporary: never sends SAVE. Close the app first, and do not touch the Fn light keys.
//! Usage: cargo run -p k552-usb --example lights_check

use k552_core::Session;
use k552_core::lights::{EFFECT_SOLID, Lights};
use k552_usb::Usb;
use std::time::{Duration, Instant};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut usb = Usb::new()?;
    let found = usb.candidates()?;
    let [only] = found.as_slice() else {
        return Err(format!("expected one keyboard, found {}", found.len()).into());
    };
    let start = Instant::now();
    let mut session = Session::connect(usb.open(only)?)?;
    println!("read everything in {:?}", start.elapsed());
    let before = session.device().settings.clone();
    println!("before:   {before:?}");

    let red = Lights { effect: EFFECT_SOLID, brightness: 200, speed: 9, on: true, color: [255, 0, 0] };
    session.set_lights(red)?;
    let start = Instant::now();
    let changed = session.apply();
    println!("change:   {changed:?} in {:?}, {:?}", start.elapsed(), session.device().settings);
    std::thread::sleep(Duration::from_secs(5));

    session.discard()?;
    println!("restored: {:?}", session.device().settings);
    println!("changed by something else meanwhile: {}", session.refresh_lights()?);
    assert_eq!(session.device().settings, before, "the lights did not go back");
    changed?;
    println!("ok");
    Ok(())
}
