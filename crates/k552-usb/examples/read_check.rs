//! Reads everything from the keyboard and compares it with the factory values. Changes nothing.
//! Usage: cargo run -p k552-usb --example read_check

use k552_core::{Region, Session, defaults};
use k552_usb::Usb;
use std::time::{Duration, Instant};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut usb = Usb::new()?;
    let found = usb.candidates()?;
    let [only] = found.as_slice() else { return Err(format!("{} keyboards found", found.len()).into()) };
    let start = Instant::now();
    let mut session = Session::connect(usb.open(only)?)?;
    println!("read in {:?}", start.elapsed());

    let info = session.info().clone();
    println!(
        "firmware {:?}, {} layers, {} effects, number {:?}",
        info.firmware, info.layers, info.effects, info.number
    );
    let device = session.device();
    let expected = |region| match region {
        Region::Settings => defaults::SETTINGS.to_vec(),
        Region::Keymap => defaults::keymap_bytes(info.layers as usize),
        Region::Colors => vec![255; info.size(region)],
        Region::Macros => vec![0; info.size(region)],
    };
    for region in Region::ALL {
        let data = device.get(region);
        let different = data.iter().zip(expected(region)).filter(|(a, b)| **a != *b).count();
        println!("{region:?}: {} bytes, {different} different from the factory", data.len());
    }
    println!("{:?}", session.lights());
    println!("macros understood: {}", session.macros().is_ok());

    // a request that was lost and repeated takes more than 2 seconds
    let (mut slowest, mut slow) = (Duration::ZERO, 0);
    let mut seen = Vec::new();
    for _ in 0..50 {
        let start = Instant::now();
        session.refresh_status()?;
        session.refresh_lights()?;
        slowest = slowest.max(start.elapsed());
        slow += (start.elapsed() > Duration::from_secs(1)) as usize;
        if seen.last() != Some(&session.status()) {
            seen.push(session.status());
        }
    }
    println!("status and lights, 50 times: slowest {slowest:?}, {slow} slow\n{seen:?}");
    Ok(())
}
