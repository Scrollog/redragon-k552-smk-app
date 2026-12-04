//! Temporary changes of everything that protocol 2 has, read back and undone. Nothing is saved.
//! Usage: cargo run -p k552-usb --example v2_check [-- --sim]

use k552_core::layout::KEYS;
use k552_core::lights::Lights;
use k552_core::macros::Step;
use k552_core::sim::SimKeyboard;
use k552_core::{Region, Result, Session, Transport, keycode};
use k552_usb::Usb;
use std::thread::sleep;
use std::time::{Duration, Instant};

/// Sends the edits, and checks what the keyboard says is not saved.
fn send<T: Transport>(s: &mut Session<T>, name: &str, changed: &[Region]) -> Result<bool> {
    let start = Instant::now();
    s.apply()?; // reads back what it wrote
    let took = start.elapsed();
    s.refresh_status()?;
    let unsaved = s.status().map(|x| x.unsaved);
    let ok = unsaved == Some(changed.iter().fold(0, |m, r| m | r.mask()));
    println!("{name}: {took:?}, unsaved {unsaved:?}: {}", if ok { "ok" } else { "WRONG" });
    Ok(ok)
}

fn change<T: Transport>(s: &mut Session<T>, pause: Duration) -> Result<bool> {
    use Region::*;
    let mut ok = true;
    for effect in 0..s.info().effects {
        let lights = Lights { effect, brightness: 200, speed: 6, on: true, color: [0, 120, 255] };
        s.set_lights(lights)?;
        ok &= send(s, &format!("effect {effect}"), &[Settings])?;
        sleep(pause);
    }
    s.set_key(0, "menu", keycode::FN_2)?;
    s.set_key(0, "alt_gr", keycode::FN_3)?;
    s.set_key(2, "a", 0xA8)?;
    s.set_key(3, "a", 0x05)?;
    ok &= send(s, "layers", &[Settings, Keymap])?;
    s.set_colors(KEYS.iter().map(|k| (k.id, [255, 0, 0])))?;
    ok &= send(s, "colors", &[Settings, Keymap, Colors])?;
    sleep(pause);
    s.set_macros(&[
        vec![Step::Repeat(1), Step::Media(0xA9)],
        vec![Step::Repeat(2), Step::Tap(4), Step::Wait(50)],
        vec![Step::Down(0xE0), Step::Tap(6), Step::Up(0xE0)],
    ])?;
    ok &= send(s, "macros", &[Settings, Keymap, Colors, Macros])?;
    Ok(ok)
}

fn check<T: Transport>(transport: T, pause: Duration) -> Result<()> {
    let mut s = Session::connect(transport)?;
    if !s.info().is_v2() || s.status().is_some_and(|x| x.unsaved != 0) {
        println!("needs protocol 2, and nothing unsaved: nothing was changed");
        return Ok(());
    }
    let before = s.device().clone();
    let result = change(&mut s, pause);
    // always undone, also after a failure
    let start = Instant::now();
    s.discard()?;
    println!("undone in {:?}", start.elapsed());
    s.refresh_lights()?;
    s.refresh_status()?;
    let back = s.device() == &before && s.status().is_some_and(|x| x.unsaved == 0);
    println!("back to what it was: {back}");
    println!("all ok: {}", result? && back);
    Ok(())
}

fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    if std::env::args().any(|a| a == "--sim") {
        return Ok(check(SimKeyboard::v2().open(), Duration::ZERO)?);
    }
    let mut usb = Usb::new()?;
    let found = usb.candidates()?;
    let [only] = found.as_slice() else { return Err(format!("{} keyboards found", found.len()).into()) };
    Ok(check(usb.open(only)?, Duration::from_millis(1500))?)
}
