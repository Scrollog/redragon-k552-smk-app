//! Paints W, A, S and D red on the real keyboard for 5 seconds, and goes back.
//! Temporary: never sends SAVE. Close the app first.
//! Usage: cargo run -p k552-usb --example colors_check

use k552_core::Session;
use k552_usb::Usb;
use std::time::{Duration, Instant};

const RED: [u8; 3] = [255, 0, 0];

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut usb = Usb::new()?;
    let found = usb.candidates()?;
    let [only] = found.as_slice() else {
        return Err(format!("expected one keyboard, found {}", found.len()).into());
    };
    let mut session = Session::connect(usb.open(only)?)?;
    let before = session.device().clone();
    println!("before: {:?}", session.lights());

    session.set_colors(["w", "a", "s", "d"].map(|key| (key, RED)))?;
    let start = Instant::now();
    let changed = session.apply();
    let differ = session.device().colors.iter().zip(&before.colors).filter(|(a, b)| a != b).count();
    println!("change: {changed:?} in {:?}, {differ} color byte(s) differ", start.elapsed());
    std::thread::sleep(Duration::from_secs(5));
    session.discard()?;

    // a new connection reads everything again
    drop(session);
    let session = Session::connect(usb.open(only)?)?;
    assert_eq!(session.device(), &before, "the keyboard did not go back");
    changed?;
    println!("restored: ok");
    Ok(())
}
