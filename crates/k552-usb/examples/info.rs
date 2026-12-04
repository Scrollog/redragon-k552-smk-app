//! Asks the keyboard who it is. Sends only INFO, which changes nothing.
//! Usage: cargo run -p k552-usb --example info

use k552_core::Client;
use k552_usb::Usb;
use std::time::Instant;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut usb = Usb::new()?;
    let found = usb.candidates()?;
    println!("candidates: {}", found.len());
    for candidate in &found {
        println!("- {}", candidate.product);
        let mut client = Client::new(usb.open(candidate)?);
        let start = Instant::now();
        match client.info() {
            Ok(info) => println!("  {info:#?}\n  answered in {:?}", start.elapsed()),
            Err(error) => println!("  failed: {} ({error}) after {:?}", error.code(), start.elapsed()),
        }
    }
    Ok(())
}
