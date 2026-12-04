//! PERMANENT. Saves one key (the comma as F13), restarts, checks that it stayed, then
//! erases the saved keys and restarts again. Only with the owner's approval.
//! Stops before changing anything if a key is not the factory one, or without a backup.
//! Usage: cargo run -p k552-usb --example save_check -- <new backup file> <date> [--sim]

use k552_core::profile::Backup;
use k552_core::sim::SimKeyboard;
use k552_core::transport::Transport;
use k552_core::{Region, Regions, Session, defaults};
use k552_usb::Usb;
use std::error::Error;
use std::fs::OpenOptions;
use std::io::Write;
use std::thread::sleep;
use std::time::{Duration, Instant};

const KEY: &str = "comma";
const F13: u16 = 0x68;
const PAUSE: Duration = Duration::from_secs(2);
const LIMIT: Duration = Duration::from_secs(10);

type Link = Box<dyn Transport>;
type Open = Box<dyn FnMut() -> Result<Link, Box<dyn Error>>>;

fn usb_open() -> Result<Open, Box<dyn Error>> {
    let mut usb = Usb::new()?;
    Ok(Box::new(move || {
        let found = usb.candidates()?;
        let [only] = found.as_slice() else {
            return Err(format!("expected one keyboard, found {}", found.len()).into());
        };
        Ok(Box::new(usb.open(only)?))
    }))
}

fn restart(session: Session<Link>, open: &mut Open) -> Result<Session<Link>, Box<dyn Error>> {
    let start = Instant::now();
    session.restart()?;
    sleep(PAUSE);
    loop {
        let back = open().and_then(|link| Ok(Session::connect(link)?));
        match back {
            Ok(session) => {
                println!("restart: back and read after {:?}", start.elapsed());
                return Ok(session);
            }
            Err(error) if start.elapsed() > LIMIT => return Err(format!("not back: {error}").into()),
            Err(_) => sleep(Duration::from_millis(300)),
        }
    }
}

fn differences(a: &Regions, b: &Regions) -> Vec<Region> {
    Region::ALL.into_iter().filter(|r| a.get(*r) != b.get(*r)).collect()
}

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [file, date, rest @ ..] = args.as_slice() else { return Err("missing arguments".into()) };
    let mut open: Open = if rest.iter().any(|a| a == "--sim") {
        let keyboard = SimKeyboard::v2();
        Box::new(move || Ok(Box::new(keyboard.open())))
    } else {
        usb_open()?
    };

    let mut session = Session::connect(open()?)?;
    let before = session.device().clone();
    if before.keymap != defaults::keymap_bytes(k552_core::keymap::layers(&before.keymap)) {
        return Err("some key is not the factory one: nothing was changed".into());
    }
    let backup = session.backup(date).to_json();
    let mut out = OpenOptions::new().write(true).create_new(true).open(file)?;
    out.write_all(backup.as_bytes())?;
    out.sync_all()?;
    let kept = Backup::from_json(&std::fs::read_to_string(file)?)?.regions()?;
    if kept != before {
        return Err("the backup is not right: nothing was changed".into());
    }
    println!("backup: ok");

    session.set_key(0, KEY, F13)?;
    let wanted = session.draft().keymap.clone();
    let start = Instant::now();
    let saved = session.save();
    println!("save: {saved:?} in {:?}", start.elapsed());
    let told = session.refresh_status().map(|_| session.status());
    println!("the keyboard says: {told:?}");

    // whatever happened above, the saved keys are erased below
    let mut session = restart(session, &mut open)?;
    let stayed = session.device().keymap == wanted;
    println!("the saved key stayed: {stayed}");

    let start = Instant::now();
    let reset = session.factory_reset(Region::Keymap.mask());
    println!("reset of the keys: {reset:?} in {:?}", start.elapsed());

    let session = restart(session, &mut open)?;
    let differ = differences(session.device(), &before);
    println!("regions that differ from the start: {differ:?}");
    println!("the keyboard says: {:?}", session.status());
    saved?;
    reset?;
    if !stayed || !differ.is_empty() {
        return Err("FAILED".into());
    }
    println!("all ok");
    Ok(())
}
