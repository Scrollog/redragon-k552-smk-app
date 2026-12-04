//! The app core against the real firmware, in the emulator of the `smk` folder.
//! Slow, so it only runs when asked:
//!   cargo test -p k552-core --test emulator -- --ignored --nocapture
//! `K552_SMK` and `K552_BUILD` choose other folders. Both protocols work: the build decides.

use k552_core::layout::{self, KEYS};
use k552_core::lights::Lights;
use k552_core::macros::Step;
use k552_core::protocol::*;
use k552_core::sim::SimKeyboard;
use k552_core::transport::{Packet, Transport, TransportError};
use k552_core::{Session, keycode};
use std::collections::VecDeque;
use std::env;
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

struct Bridge {
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
}

impl Bridge {
    fn start() -> Bridge {
        let here = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let smk = env::var_os("K552_SMK").map(PathBuf::from).unwrap_or(here.join("../smk"));
        let build = env::var_os("K552_BUILD").map(PathBuf::from).unwrap_or(smk.join("build_redragon-k552"));
        let mut child = Command::new("python")
            .arg(here.join("tests/emulator/bridge.py"))
            .args([&smk, &build])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("python");
        let input = child.stdin.take().unwrap();
        let output = BufReader::new(child.stdout.take().unwrap());
        let mut bridge = Bridge { child, input, output };
        assert_eq!(bridge.answer(), "ready");
        bridge
    }

    fn answer(&mut self) -> String {
        let mut line = String::new();
        self.output.read_line(&mut line).expect("bridge");
        assert!(!line.is_empty(), "the bridge stopped");
        line.trim().to_string()
    }

    fn ask(&mut self, line: &str) -> String {
        writeln!(self.input, "{line}").expect("bridge");
        self.answer()
    }
}

impl Drop for Bridge {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[derive(Clone)]
struct Emulator(Arc<Mutex<Bridge>>);

impl Emulator {
    fn ask(&self, line: &str) -> String {
        self.0.lock().unwrap().ask(line)
    }

    fn open(&self) -> Link {
        Link { emulator: self.clone(), replies: VecDeque::new(), gone: false }
    }

    /// Presses a key, and returns the reports that the PC gets.
    fn press(&self, key: &str) -> Vec<String> {
        self.press_all(&[key])
    }

    /// One after the other, and released together.
    fn press_all(&self, keys: &[&str]) -> Vec<String> {
        let cells = keys.iter().map(|k| layout::find(k).unwrap().main_cell());
        let cells: String = cells.map(|c| format!(" {} {}", c.row, c.col)).collect();
        let answer = self.ask(&format!("key 300{cells}"));
        answer.split(' ').filter(|r| *r != "none").map(Into::into).collect()
    }
}

struct Link {
    emulator: Emulator,
    replies: VecDeque<Packet>,
    gone: bool,
}

impl Transport for Link {
    fn send(&mut self, packet: &Packet) -> Result<(), TransportError> {
        if self.gone {
            return Err(TransportError::Disconnected);
        }
        let hex: String = packet.iter().map(|b| format!("{b:02x}")).collect();
        match self.emulator.ask(&format!("send {hex}")).as_str() {
            "none" => {}
            "halt" => self.gone = true,
            reply => {
                let mut out: Packet = [0; 32];
                for (i, byte) in out.iter_mut().enumerate() {
                    *byte = u8::from_str_radix(&reply[i * 2..i * 2 + 2], 16).unwrap();
                }
                self.replies.push_back(out);
            }
        }
        Ok(())
    }

    fn recv(&mut self, _timeout: Duration) -> Result<Option<Packet>, TransportError> {
        Ok(self.replies.pop_front())
    }
}

fn request(link: &mut impl Transport, seq: u8, cmd: u8, args: &[u8]) -> Option<Packet> {
    let mut packet: Packet = [0; 32];
    packet[..3].copy_from_slice(&[REPORT_ID, cmd, seq]);
    packet[3..3 + args.len()].copy_from_slice(args);
    link.send(&packet).unwrap();
    link.recv(Duration::from_secs(2)).unwrap()
}

/// The simulator must answer exactly as the firmware does.
fn compare(emulator: &Emulator) {
    let mut real = emulator.open();
    let v2 = request(&mut real, 255, CMD_INFO, &[]).expect("INFO")[4] == 2;
    let mut simulated = if v2 { SimKeyboard::v2() } else { SimKeyboard::new() }.open();
    let sizes = [10u16, if v2 { 816 } else { 408 }, 306, 480];
    println!("protocol {}", if v2 { 2 } else { 1 });
    let mut list: Vec<(u8, Vec<u8>)> = vec![(CMD_INFO, vec![]), (0x77, vec![]), (0, vec![])];
    let at = |region: u8, offset: u16, len: u8| vec![region, offset as u8, (offset >> 8) as u8, len];
    for (region, size) in (0u8..).zip(sizes) {
        for (offset, len) in [(0, 0), (0, 1), (0, 28), (0, 29), (size - 1, 1), (size - 1, 2), (size, 1), (0xffff, 2)] {
            list.push((CMD_READ, at(region, offset, len)));
        }
        for (offset, len) in [(0, 0), (0, 26), (size - 1, 2), (size, 1), (0xffff, 2), (size - 1, 1)] {
            let mut args = at(region, offset, len);
            args.extend(std::iter::repeat_n(0x15, (len as usize).min(25)));
            list.push((CMD_WRITE, args));
        }
    }
    list.push((CMD_READ, at(4, 0, 1)));
    list.push((CMD_READ, at(255, 0, 1)));
    list.push((CMD_WRITE, [at(4, 0, 1), vec![1]].concat()));
    // values out of range in the settings
    for byte in 0..10u16 {
        for value in [0u8, 1, 2, 4, 5, 6, 7, 8, 9, 16, 17, 255] {
            list.push((CMD_WRITE, [at(0, byte, 1), vec![value]].concat()));
            list.push((CMD_READ, at(0, 0, 10)));
        }
    }
    // both are unknown commands in protocol 1
    let number = |text: &[u8], n: [u8; 4]| (CMD_NUMBER, [text, &n[..]].concat());
    list.push((CMD_STATUS, vec![]));
    list.push(number(b"ID", [0; 4]));
    list.push(number(b"IX", [1, 2, 3, 4]));
    list.push(number(b"ID", [1, 0, 0xFE, 0x99]));
    list.push((CMD_INFO, vec![]));
    list.push((CMD_SAVE, vec![1]));
    list.push((CMD_STATUS, vec![]));
    list.push((CMD_RESET, vec![0, 15]));
    list.push((CMD_RESTART, b"RSX".to_vec()));
    list.push((CMD_SAVE, vec![0]));
    list.push((CMD_SAVE, vec![5]));
    list.push((CMD_RESET, vec![RESET_GUARD, 0]));
    list.push((CMD_RESET, vec![RESET_GUARD, 2]));
    list.push((CMD_STATUS, vec![]));
    list.push((CMD_RESET, vec![RESET_GUARD, 15]));
    list.push((CMD_STATUS, vec![]));
    list.push((CMD_INFO, vec![]));
    for (region, size) in (0u8..).zip(sizes) {
        for offset in (0..size).step_by(28) {
            list.push((CMD_READ, at(region, offset, (size - offset).min(28) as u8)));
        }
    }
    let (mut wrong, mut lost) = (0, 0);
    for (i, (cmd, args)) in list.iter().enumerate() {
        // only INFO, STATUS and READ return data, and only when they work
        let useful = |p: Packet| match (*cmd, p[3]) {
            (CMD_INFO | CMD_STATUS, STATUS_OK) => p.to_vec(),
            (CMD_READ, STATUS_OK) => p[..4 + args[3] as usize].to_vec(),
            _ => p[..4].to_vec(),
        };
        let mut a = request(&mut real, i as u8, *cmd, args);
        // known fault of protocol 1: a request right after a reply may be lost
        if a.is_none() {
            println!("LOST request {i}: cmd {cmd} args {args:?}, after {:?}", list[i.saturating_sub(1)]);
            lost += 1;
            a = request(&mut real, i as u8, *cmd, args);
        }
        let a = a.map(useful);
        let b = request(&mut simulated, i as u8, *cmd, args).map(useful);
        if a != b {
            wrong += 1;
            println!("DIFFERENT cmd {cmd} args {args:?}\n  firmware  {a:?}\n  simulator {b:?}");
        }
    }
    println!("{} requests compared, {wrong} different, {lost} lost and repeated", list.len());
    assert_eq!(wrong, 0);
    assert!(lost <= if v2 { 0 } else { 3 }, "too many lost requests");
}

const NOTHING: &str = "0000000000000000";

/// What the app does, up to what the PC receives from the keys.
fn use_it(emulator: &Emulator) {
    let mut session = Session::connect(emulator.open()).unwrap();
    let before = session.device().clone();
    session.set_key(0, "a", 0x05).unwrap();
    session.set_key(0, "pause", keycode::macro_code(0)).unwrap();
    session.swap_keys(0, "caps_lock", "ctrl_left").unwrap();
    session.set_colors(KEYS.iter().map(|k| (k.id, [1, 2, 3]))).unwrap();
    session.set_lights(Lights { effect: 3, brightness: 100, speed: 7, on: true, color: [9, 8, 7] }).unwrap();
    // Ctrl+C, then "oi"
    let keys = [Step::Down(0xE0), Step::Tap(6), Step::Up(0xE0), Step::Wait(3), Step::Tap(0x12), Step::Tap(0x0C)];
    session.set_macros(&[keys.to_vec()]).unwrap();
    session.apply().unwrap();
    println!("changes applied");

    assert_eq!(emulator.press("a"), ["0000050000000000", NOTHING]);
    assert_eq!(emulator.press("caps_lock"), ["0100000000000000", NOTHING]);
    assert_eq!(
        emulator.press("pause"),
        [
            "0100000000000000",
            "0100060000000000",
            "0100000000000000",
            NOTHING,
            "0000120000000000",
            NOTHING,
            "00000c0000000000",
            NOTHING
        ]
    );
    println!("keys and macro: ok");

    session.discard().unwrap();
    assert_eq!(session.device(), &before);
    assert_eq!(emulator.press("a"), ["0000040000000000", NOTHING]);
    println!("discard: ok");

    session.set_key(0, "a", 0x05).unwrap();
    session.set_macros(&[keys.to_vec()]).unwrap();
    session.save().unwrap();
    session.set_key(0, "s", 0x05).unwrap(); // not saved
    session.apply().unwrap();
    let saved = session.draft().macros.clone();
    session.restart().unwrap();
    assert_eq!(emulator.ask("power"), "ready");
    let mut session = Session::connect(emulator.open()).unwrap();
    assert_eq!(session.device().macros, saved);
    assert_eq!(emulator.press("a"), ["0000050000000000", NOTHING]);
    assert_eq!(emulator.press("s"), ["0000160000000000", NOTHING]);
    println!("save and restart: ok");

    session.factory_reset(Region::Keymap.mask()).unwrap();
    assert_eq!((&session.device().keymap, &session.device().macros), (&before.keymap, &saved));
    session.factory_reset(15).unwrap();
    assert_eq!(session.device(), &before);
    assert_eq!(emulator.ask("power"), "ready");
    assert_eq!(Session::connect(emulator.open()).unwrap().device(), &before);
    println!("factory reset: ok");
}

/// What only protocol 2 does.
fn use_v2(emulator: &Emulator) {
    let mut session = Session::connect(emulator.open()).unwrap();
    if !session.info().is_v2() {
        return;
    }
    let before = session.device().clone();
    // the number given while comparing survived the resets
    assert_eq!(session.info().number, Some([1, 0, 0xFE, 0x99]));
    session.set_number([1, 2, 3, 4]).unwrap();

    session.set_key(0, "menu", keycode::FN_2).unwrap();
    session.set_key(0, "alt_gr", keycode::FN_3).unwrap();
    session.set_key(2, "a", 0x05).unwrap();
    session.set_key(3, "a", 0x06).unwrap();
    session.set_key(0, "pause", keycode::macro_code(0)).unwrap();
    session.set_macros(&[vec![Step::Repeat(1), Step::Media(0xA9), Step::Tap(4)]]).unwrap();
    for effect in 5..8 {
        let lights = Lights { effect, ..session.lights() };
        session.set_lights(lights).unwrap();
        session.apply().unwrap();
    }
    assert!(session.refresh_status().unwrap());
    let changed = Region::Settings.mask() | Region::Keymap.mask() | Region::Macros.mask();
    assert_eq!(session.status().unwrap().unsaved, changed);

    assert_eq!(emulator.press("a"), ["0000040000000000", NOTHING]);
    assert_eq!(emulator.press_all(&["menu", "a"]), ["0000050000000000", NOTHING]);
    assert_eq!(emulator.press_all(&["alt_gr", "a"]), ["0000060000000000", NOTHING]);
    let played = emulator.press("pause");
    assert_eq!(played[..2], ["02e900", "020000"]);
    assert_eq!(played.last().unwrap().trim_start_matches("02").trim_matches('0'), "", "nothing stays held");
    println!("layers and macro: ok");

    session.save().unwrap();
    session.refresh_status().unwrap();
    assert_eq!(session.status().unwrap().unsaved, 0);
    let saved = session.device().clone();
    assert_eq!(emulator.ask("power"), "ready");
    let mut session = Session::connect(emulator.open()).unwrap();
    assert_eq!((session.device(), session.info().number), (&saved, Some([1, 2, 3, 4])));
    assert_eq!(emulator.press_all(&["alt_gr", "a"]), ["0000060000000000", NOTHING]);
    println!("save and power cycle: ok");

    // a Fn light key saves only what it changes
    let lights = Lights { speed: 9, ..session.lights() };
    session.set_lights(lights).unwrap();
    session.apply().unwrap();
    emulator.press_all(&["fn", "down"]);
    assert!(session.refresh_lights().unwrap());
    assert_eq!(session.lights(), Lights { brightness: session.lights().brightness, ..lights });
    assert_ne!(session.lights().brightness, lights.brightness);
    session.discard().unwrap();
    session.refresh_status().unwrap();
    assert_eq!(session.status().unwrap().unsaved, 0);
    println!("Fn light keys: ok");

    session.factory_reset(15).unwrap();
    assert_eq!(session.device(), &before);
    assert_eq!(Session::connect(emulator.open()).unwrap().info().number, Some([1, 2, 3, 4]));
    println!("factory reset keeps the number: ok");
}

#[test]
#[ignore = "slow, and needs the smk folder"]
fn the_firmware_agrees() {
    let start = Instant::now();
    let emulator = Emulator(Arc::new(Mutex::new(Bridge::start())));
    println!("started after {:?}", start.elapsed());
    compare(&emulator);
    println!("compared after {:?}", start.elapsed());
    assert_eq!(emulator.ask("power"), "ready");
    use_it(&emulator);
    use_v2(&emulator);
    assert_eq!(emulator.ask("fails"), "0", "wrong flash writes");
    println!("done after {:?}", start.elapsed());
}
