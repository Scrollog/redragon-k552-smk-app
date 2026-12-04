//! The device thread against simulated keyboards, one step at a time.

use k552_app::backups;
use k552_app::finder::SimFinder;
use k552_app::view::{AppState, BackupState, Keyboard, KeyboardStatus};
use k552_app::worker::{Command, Reply, Worker};
use k552_core::lights::Lights;
use k552_core::macros::Step;
use k552_core::profile::Backup;
use k552_core::protocol::{CMD_INFO, CMD_READ, CMD_RESET, CMD_SAVE, CMD_WRITE};
use k552_core::sim::{Fault, SimKeyboard};
use std::fs;
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;
use tempfile::TempDir;

struct Bench {
    worker: Worker<SimFinder>,
    keyboards: Vec<SimKeyboard>,
    events: Receiver<AppState>,
    folder: TempDir,
}

fn bench(count: usize) -> Bench {
    bench_with((0..count).map(|_| SimKeyboard::new()).collect())
}

fn bench_with(keyboards: Vec<SimKeyboard>) -> Bench {
    let folder = tempfile::tempdir().unwrap();
    let (sender, events) = mpsc::channel();
    let notify = Box::new(move |s: &AppState| sender.send(s.clone()).unwrap());
    let finder = SimFinder { keyboards: keyboards.clone() };
    Bench { worker: Worker::new(finder, folder.path().join("backups"), notify), keyboards, events, folder }
}

fn keyboard(worker: &Worker<SimFinder>) -> &Keyboard {
    match worker.state() {
        AppState::Connected { keyboard } => keyboard,
        other => panic!("{other:?}"),
    }
}

fn info_count(k: &SimKeyboard) -> usize {
    k.state().log.iter().filter(|p| p[1] == CMD_INFO).count()
}

#[test]
fn connects_and_only_reads() {
    let mut b = bench(1);
    b.worker.tick();
    let k = keyboard(&b.worker);
    assert_eq!((k.firmware.as_str(), k.layers.len(), k.layers[0]["a"]), ("1.0", 2, 4));
    assert_eq!((k.colors["a"].as_str(), k.macros.as_ref().unwrap().len()), ("#FFFFFF", 16));
    let events: Vec<_> = b.events.try_iter().collect();
    assert!(matches!(events[..], [AppState::Reading, AppState::Connected { .. }]));
    let sent = b.keyboards[0].state().log.len();
    b.worker.tick();
    b.worker.tick();
    let log = &b.keyboards[0].state().log;
    assert_eq!(log.len(), sent, "nothing is sent while idle");
    assert!(log.iter().all(|p| [CMD_INFO, CMD_READ].contains(&p[1])));
}

#[test]
fn follows_unplug_and_plug() {
    let mut b = bench(1);
    b.worker.tick();
    b.keyboards[0].unplug();
    b.worker.tick();
    assert_eq!(b.worker.state(), &AppState::Searching);
    b.worker.tick();
    assert_eq!(b.worker.state(), &AppState::Searching);
    b.keyboards[0].plug();
    b.worker.tick();
    keyboard(&b.worker);
}

#[test]
fn first_backup_is_made_once() {
    let mut b = bench(1);
    b.worker.tick();
    let folder = b.folder.path().join("backups");
    let BackupState::Created { file } = keyboard(&b.worker).backup.clone() else { panic!() };
    let text = fs::read_to_string(folder.join(file)).unwrap();
    assert_eq!(Backup::from_json(&text).unwrap().regions().unwrap().keymap, b.keyboards[0].state().ram[1]);
    b.worker.handle(Command::Reload);
    assert_eq!(keyboard(&b.worker).backup, BackupState::Exists);
    assert_eq!(fs::read_dir(folder).unwrap().count(), 1);
}

#[test]
fn a_damaged_backup_does_not_count_and_is_kept() {
    let mut b = bench(1);
    let folder = b.folder.path().join("backups");
    fs::create_dir(&folder).unwrap();
    fs::write(folder.join("backup-old.json"), "{").unwrap();
    b.worker.tick();
    assert!(matches!(keyboard(&b.worker).backup, BackupState::Created { .. }));
    assert_eq!(fs::read_to_string(folder.join("backup-old.json")).unwrap(), "{");
}

#[test]
fn backups_are_never_overwritten() {
    let b = bench(1);
    let session = k552_core::Session::connect(b.keyboards[0].open()).unwrap();
    let backup = session.backup("same");
    assert_eq!(backups::store(b.folder.path(), &backup).unwrap(), "backup-same.json");
    assert_eq!(backups::store(b.folder.path(), &backup).unwrap(), "backup-same-2.json");
}

#[test]
fn a_backup_that_cannot_be_written_does_not_block_the_keyboard() {
    let mut b = bench(1);
    fs::write(b.folder.path().join("backups"), "a file where the folder should be").unwrap();
    b.worker.tick();
    assert!(matches!(keyboard(&b.worker).backup, BackupState::Failed { .. }));
}

#[test]
fn an_unsupported_keyboard_is_asked_only_once() {
    let mut b = bench(1);
    b.keyboards[0].state().info[0] = 9;
    for _ in 0..4 {
        b.worker.tick();
    }
    assert!(matches!(b.worker.state(), AppState::Failed { code, .. } if code == "unsupported"));
    assert_eq!(info_count(&b.keyboards[0]), 1);
    b.worker.handle(Command::Reload);
    assert_eq!(info_count(&b.keyboards[0]), 2);
}

#[test]
fn a_silent_keyboard_can_be_tried_again() {
    let mut b = bench(1);
    for _ in 0..3 {
        b.keyboards[0].fault(CMD_INFO, Fault::DropRequest);
    }
    b.worker.tick();
    assert!(matches!(b.worker.state(), AppState::Failed { code, .. } if code == "timeout"));
    b.worker.handle(Command::Reload);
    keyboard(&b.worker);
}

#[test]
fn unplugging_while_reading_recovers() {
    let mut b = bench(1);
    b.keyboards[0].fault(CMD_READ, Fault::Unplug);
    b.worker.tick();
    assert!(matches!(b.worker.state(), AppState::Failed { code, .. } if code == "disconnected"));
    b.worker.tick();
    assert_eq!(b.worker.state(), &AppState::Searching);
    b.keyboards[0].plug();
    b.worker.tick();
    keyboard(&b.worker);
}

#[test]
fn asks_which_keyboard_to_use() {
    let mut b = bench(2);
    b.worker.tick();
    assert!(matches!(b.worker.state(), AppState::Choose { devices } if devices.len() == 2));
    assert_eq!(info_count(&b.keyboards[0]) + info_count(&b.keyboards[1]), 0);
    b.worker.handle(Command::Choose("not on screen".into()));
    assert!(matches!(b.worker.state(), AppState::Choose { .. }));
    b.worker.handle(Command::Choose("1".into()));
    keyboard(&b.worker);
    assert_eq!((info_count(&b.keyboards[0]), info_count(&b.keyboards[1])), (0, 1));
}

// ------------------------------------------------------------------ lights

fn ask(b: &mut Bench, command: impl FnOnce(Reply) -> Command) -> Result<(), String> {
    let (sender, answer) = mpsc::channel();
    b.worker.handle(command(sender));
    answer.recv().unwrap().map_err(|f| f.code)
}

const RED: Lights = Lights { effect: 3, brightness: 200, speed: 8, on: true, color: [255, 0, 0] };

#[test]
fn lights_change_at_once_but_are_not_saved() {
    let mut b = bench(1);
    b.worker.tick();
    ask(&mut b, |r| Command::SetLights(RED, r)).unwrap();
    assert_eq!(b.keyboards[0].state().ram[0], [3, 200, 8, 0, 255, 1, 1, 255, 0, 0]);
    assert_eq!((keyboard(&b.worker).lights, keyboard(&b.worker).unsaved), (RED, true));
    ask(&mut b, Command::Discard).unwrap();
    assert_eq!(b.keyboards[0].state().ram[0], k552_core::defaults::SETTINGS);
    assert!(!keyboard(&b.worker).unsaved);
    let s = b.keyboards[0].state();
    assert_eq!(s.flash_writes, [0; 4]);
    assert!(s.log.iter().all(|p| [CMD_INFO, CMD_READ, CMD_WRITE].contains(&p[1])));
}

#[test]
fn refused_lights_change_nothing() {
    let mut b = bench(1);
    b.worker.tick();
    let dark = Lights { brightness: 5, ..RED };
    assert_eq!(ask(&mut b, |r| Command::SetLights(dark, r)), Err("out_of_range".into()));
    assert!(!keyboard(&b.worker).unsaved);
    assert_eq!(b.keyboards[0].state().ram[0], k552_core::defaults::SETTINGS);
}

#[test]
fn without_a_keyboard_the_answer_is_disconnected() {
    let mut b = bench(0);
    b.worker.tick();
    assert_eq!(ask(&mut b, |r| Command::SetLights(RED, r)), Err("disconnected".into()));
    assert_eq!(ask(&mut b, Command::Discard), Err("disconnected".into()));
}

#[test]
fn a_failed_change_shows_what_is_really_there() {
    let mut b = bench(1);
    b.worker.tick();
    b.keyboards[0].fault(CMD_WRITE, Fault::CorruptWrite);
    assert_eq!(ask(&mut b, |r| Command::SetLights(RED, r)), Err("verify_mismatch".into()));
    let ram = b.keyboards[0].state().ram[0].clone();
    assert_eq!(keyboard(&b.worker).lights, Lights::read(&ram));
}

#[test]
fn unplugging_keeps_the_change_and_offers_it_again() {
    for wanted in [true, false] {
        let mut b = bench(1);
        b.worker.tick();
        ask(&mut b, |r| Command::SetLights(RED, r)).unwrap();
        b.keyboards[0].unplug();
        b.worker.tick();
        b.keyboards[0].plug();
        b.worker.tick();
        assert!(keyboard(&b.worker).restorable);
        assert_eq!(b.keyboards[0].state().ram[0], k552_core::defaults::SETTINGS, "nothing sent without asking");
        ask(&mut b, |r| Command::Restore(wanted, r)).unwrap();
        assert!(!keyboard(&b.worker).restorable);
        assert_eq!(keyboard(&b.worker).lights == RED, wanted);
    }
}

#[test]
fn unplugging_in_the_middle_of_a_change_keeps_it() {
    let mut b = bench(1);
    b.worker.tick();
    b.keyboards[0].fault(CMD_WRITE, Fault::Unplug);
    assert_eq!(ask(&mut b, |r| Command::SetLights(RED, r)), Err("disconnected".into()));
    b.keyboards[0].plug();
    b.worker.tick();
    ask(&mut b, |r| Command::Restore(true, r)).unwrap();
    assert_eq!(keyboard(&b.worker).lights, RED);
}

#[test]
fn follows_the_fn_keys_only_while_watching() {
    let mut b = bench(1);
    b.worker.read_lights_every = Duration::ZERO;
    b.worker.tick();
    b.keyboards[0].press_fn_light(1, 223);
    b.worker.tick();
    assert_eq!(keyboard(&b.worker).lights.brightness, 255);
    b.worker.handle(Command::WatchLights(true));
    b.worker.tick();
    assert_eq!(keyboard(&b.worker).lights.brightness, 223);
    assert!(!keyboard(&b.worker).unsaved, "the keyboard saved it by itself");
    b.worker.handle(Command::WatchLights(false));
    let sent = b.keyboards[0].state().log.len();
    b.worker.tick();
    assert_eq!(b.keyboards[0].state().log.len(), sent);
}

// -------------------------------------------------------------------- keys

fn set_key(b: &mut Bench, layer: usize, key: &str, code: u16) -> Result<(), String> {
    ask(b, |reply| Command::SetKey { layer, key: key.into(), code, reply })
}

#[test]
fn keys_change_swap_and_go_back() {
    let mut b = bench(1);
    b.worker.tick();
    set_key(&mut b, 1, "a", 0xA8).unwrap();
    ask(&mut b, |reply| Command::SwapKeys { layer: 0, a: "caps_lock".into(), b: "ctrl_left".into(), reply }).unwrap();
    let k = keyboard(&b.worker);
    assert_eq!((k.layers[1]["a"], k.layers[0]["caps_lock"], k.layers[0]["ctrl_left"]), (0xA8, 0xE0, 0x39));
    assert!(k.unsaved);
    ask(&mut b, Command::Discard).unwrap();
    assert_eq!(b.keyboards[0].state().ram[1], k552_core::defaults::keymap_bytes(2));
    assert_eq!(b.keyboards[0].state().flash_writes, [0; 4]);
}

#[test]
fn the_last_fn_key_and_unknown_names_are_refused() {
    let mut b = bench(1);
    b.worker.tick();
    assert_eq!(set_key(&mut b, 0, "fn", 4), Err("no_fn_key".into()));
    assert_eq!(set_key(&mut b, 1, "fn", 4), Err("fn_position_locked".into()));
    assert_eq!(set_key(&mut b, 0, "nope", 4), Err("unknown_key".into()));
    assert_eq!(set_key(&mut b, 9, "a", 4), Err("unknown_layer".into()));
    assert!(!keyboard(&b.worker).unsaved);
}

/// Every action that the screen offers must be accepted.
#[test]
fn every_action_of_the_screen_is_allowed() {
    let groups: serde_json::Value = serde_json::from_str(include_str!("../../src/lib/actions.json")).unwrap();
    let codes = groups.as_array().unwrap().iter().flat_map(|g| g["codes"].as_array().unwrap());
    let codes: Vec<u16> = codes.map(|c| c.as_u64().unwrap() as u16).collect();
    assert_eq!(codes.iter().collect::<std::collections::HashSet<_>>().len(), codes.len(), "repeated");
    let mut session = k552_core::Session::connect(SimKeyboard::v2().open()).unwrap();
    for code in codes {
        // "layer below" needs a layer below; Fn only exists on the normal layer
        let layer = if code == 1 { 1 } else { 0 };
        session.set_key(layer, "a", code).unwrap();
    }
}

// ------------------------------------------------------------------ colors

fn set_colors(b: &mut Bench, list: &[(&str, &str)]) -> Result<(), String> {
    let list = list.iter().map(|(key, color)| (key.to_string(), color.to_string())).collect();
    ask(b, |reply| Command::SetColors(list, reply))
}

#[test]
fn colors_change_together_turn_on_their_effect_and_go_back() {
    let mut b = bench(1);
    b.worker.tick();
    let before = b.keyboards[0].state().ram.clone();
    set_colors(&mut b, &[("a", "#FF0000"), ("up", "#0000ff")]).unwrap();
    let k = keyboard(&b.worker);
    assert_eq!(
        (k.colors["a"].as_str(), k.colors["up"].as_str(), k.colors["b"].as_str()),
        ("#FF0000", "#0000FF", "#FFFFFF")
    );
    assert_eq!((k.lights.effect, k.unsaved), (4, true));
    ask(&mut b, Command::Discard).unwrap();
    assert_eq!(b.keyboards[0].state().ram, before);
    assert_eq!(b.keyboards[0].state().flash_writes, [0; 4]);
}

#[test]
fn one_bad_color_or_key_refuses_the_whole_change() {
    let mut b = bench(1);
    b.worker.tick();
    let before = b.keyboards[0].state().ram.clone();
    assert_eq!(set_colors(&mut b, &[("a", "#FF0000"), ("b", "red")]), Err("out_of_range".into()));
    assert_eq!(set_colors(&mut b, &[("a", "#FF0000"), ("nope", "#FF0000")]), Err("unknown_key".into()));
    assert_eq!(b.keyboards[0].state().ram, before);
    assert!(!keyboard(&b.worker).unsaved);
}

// ------------------------------------------------------------------ macros

fn set_macros(b: &mut Bench, list: Vec<Vec<Step>>) -> Result<(), String> {
    ask(b, |reply| Command::SetMacros(list, reply))
}

#[test]
fn macros_change_and_go_back() {
    let mut b = bench(1);
    b.worker.tick();
    let before = b.keyboards[0].state().ram.clone();
    let copy = vec![Step::Down(0xE0), Step::Tap(6), Step::Up(0xE0)];
    set_macros(&mut b, vec![vec![], copy.clone()]).unwrap();
    let k = keyboard(&b.worker);
    assert_eq!((k.macros.as_ref().unwrap().len(), &k.macros.as_ref().unwrap()[1], k.unsaved), (16, &copy, true));
    assert_eq!(b.keyboards[0].state().ram[3][..8], [0, 1, 0xE0, 3, 6, 2, 0xE0, 0]);
    ask(&mut b, Command::Discard).unwrap();
    assert_eq!(b.keyboards[0].state().ram, before);
    assert_eq!(b.keyboards[0].state().flash_writes, [0; 4]);
}

#[test]
fn a_bad_macro_refuses_the_whole_change() {
    let mut b = bench(1);
    b.worker.tick();
    let before = b.keyboards[0].state().ram.clone();
    let good = vec![Step::Tap(4)];
    assert_eq!(set_macros(&mut b, vec![good.clone(), vec![Step::Tap(0xA8)]]), Err("macro_key".into()));
    assert_eq!(set_macros(&mut b, vec![good.clone(), vec![Step::Wait(1); 240]]), Err("macros_too_large".into()));
    assert_eq!(set_macros(&mut b, vec![good; 17]), Err("unknown_macro".into()));
    assert_eq!(b.keyboards[0].state().ram, before);
    assert!(!keyboard(&b.worker).unsaved);
}

/// The keys that the macro screen offers are the regular ones of `actions.json`.
#[test]
fn every_regular_action_fits_in_a_macro() {
    let groups: serde_json::Value = serde_json::from_str(include_str!("../../src/lib/actions.json")).unwrap();
    let offered = ["letters", "numbers", "function", "control", "navigation", "numpad"];
    let media = ["media", "programs"];
    let info = k552_core::Session::connect(SimKeyboard::v2().open()).unwrap().info().clone();
    for group in groups.as_array().unwrap() {
        let id = group["id"].as_str().unwrap();
        for code in group["codes"].as_array().unwrap() {
            let code = code.as_u64().unwrap() as u8;
            let step = match id {
                _ if offered.contains(&id) => Step::Tap(code),
                _ if media.contains(&id) => Step::Media(code),
                _ => continue,
            };
            k552_core::macros::validate(&[vec![step]], &info).unwrap();
        }
    }
}

// -------------------------------------------------- save, reset, restart, close

const COMMA: u16 = 0x36;

fn restarting_bench() -> Bench {
    let mut b = bench(1);
    b.worker.restart_pause = Duration::ZERO;
    b.worker.tick();
    b
}

fn backup_count(b: &Bench) -> usize {
    fs::read_dir(b.folder.path().join("backups")).unwrap().count()
}

#[test]
fn saved_changes_survive_the_cable() {
    let mut b = bench(1);
    b.worker.tick();
    set_key(&mut b, 0, "a", COMMA).unwrap();
    ask(&mut b, |r| Command::Save(false, r)).unwrap();
    assert!(!keyboard(&b.worker).unsaved);
    assert_eq!(b.keyboards[0].state().flash_writes, [0, 1, 0, 0]);
    b.keyboards[0].unplug();
    b.worker.tick();
    b.keyboards[0].plug();
    b.worker.tick();
    let k = keyboard(&b.worker);
    assert_eq!((k.layers[0]["a"], k.restorable), (COMMA, false));
}

#[test]
fn changes_left_by_an_earlier_session_can_be_saved() {
    let mut b = bench(1);
    b.worker.tick();
    set_key(&mut b, 0, "a", COMMA).unwrap();
    // the app is opened again: it cannot know that this is temporary
    let mut b2 = Bench {
        worker: Worker::new(SimFinder { keyboards: b.keyboards.clone() }, b.folder.path().join("x"), Box::new(|_| {})),
        ..b
    };
    b2.worker.tick();
    assert!(!keyboard(&b2.worker).unsaved);
    ask(&mut b2, |r| Command::Save(false, r)).unwrap();
    assert_eq!(b2.keyboards[0].state().flash_writes, [0; 4]);
    for _ in 0..2 {
        ask(&mut b2, |r| Command::Save(true, r)).unwrap();
    }
    assert_eq!(b2.keyboards[0].state().flash_writes, [1; 4], "the same data is not written twice");
}

#[test]
fn a_failed_save_stays_unsaved() {
    let mut b = bench(1);
    b.worker.tick();
    set_key(&mut b, 0, "a", COMMA).unwrap();
    for _ in 0..2 {
        b.keyboards[0].fault(CMD_SAVE, Fault::DropRequest);
    }
    assert_eq!(ask(&mut b, |r| Command::Save(false, r)), Err("timeout".into()));
    assert!(keyboard(&b.worker).unsaved);
    ask(&mut b, |r| Command::Save(false, r)).unwrap();
    assert!(!keyboard(&b.worker).unsaved);
}

#[test]
fn a_factory_reset_makes_a_backup_and_erases_only_what_was_asked() {
    let mut b = bench(1);
    b.worker.tick();
    set_key(&mut b, 0, "a", COMMA).unwrap();
    set_colors(&mut b, &[("a", "#FF0000")]).unwrap();
    ask(&mut b, |r| Command::Save(false, r)).unwrap();
    assert_eq!(ask(&mut b, |r| Command::FactoryReset(0, r)), Err("out_of_range".into()));
    assert_eq!(ask(&mut b, |r| Command::FactoryReset(16, r)), Err("out_of_range".into()));
    let before = backup_count(&b);
    ask(&mut b, |r| Command::FactoryReset(2, r)).unwrap();
    let k = keyboard(&b.worker);
    assert_eq!((k.layers[0]["a"], k.colors["a"].as_str(), k.unsaved), (4, "#FF0000", false));
    assert_eq!(backup_count(&b), before + 1);
    let kept = fs::read_dir(b.folder.path().join("backups")).unwrap().flatten().any(|f| {
        let backup = Backup::from_json(&fs::read_to_string(f.path()).unwrap()).unwrap();
        backup.regions().unwrap().keymap != k552_core::defaults::keymap_bytes(2)
    });
    assert!(kept, "the saved keys are in a backup");
}

#[test]
fn without_a_backup_there_is_no_factory_reset() {
    let mut b = bench(1);
    fs::write(b.folder.path().join("backups"), "a file where the folder should be").unwrap();
    b.worker.tick();
    assert_eq!(ask(&mut b, |r| Command::FactoryReset(15, r)), Err("file_error".into()));
    assert!(b.keyboards[0].state().log.iter().all(|p| p[1] != CMD_RESET));
}

#[test]
fn a_restart_loses_what_was_not_saved_and_connects_again() {
    let mut b = restarting_bench();
    set_key(&mut b, 0, "a", COMMA).unwrap();
    ask(&mut b, Command::Restart).unwrap();
    assert_eq!((b.worker.state(), b.keyboards[0].state().restarts), (&AppState::Restarting, 1));
    b.worker.tick();
    let k = keyboard(&b.worker);
    assert_eq!((k.layers[0]["a"], k.unsaved, k.restorable), (4, false, false));
}

#[test]
fn a_restart_waits_and_then_gives_up() {
    let mut b = restarting_bench();
    ask(&mut b, Command::Restart).unwrap();
    b.keyboards[0].unplug();
    b.worker.tick();
    assert_eq!(b.worker.state(), &AppState::Restarting);
    // listed, but not ready
    b.keyboards[0].plug();
    b.keyboards[0].fault(CMD_INFO, Fault::Unplug);
    b.worker.tick();
    assert_eq!(b.worker.state(), &AppState::Restarting);
    b.worker.restart_limit = Duration::ZERO;
    b.worker.tick();
    assert_eq!(b.worker.state(), &AppState::Searching);
    b.keyboards[0].plug();
    b.worker.tick();
    keyboard(&b.worker);
}

#[test]
fn right_after_a_restart_the_old_connection_is_not_used() {
    let mut b = bench(1);
    b.worker.tick();
    ask(&mut b, Command::Restart).unwrap();
    let sent = b.keyboards[0].state().log.len();
    b.worker.tick();
    assert_eq!((b.worker.state(), b.keyboards[0].state().log.len()), (&AppState::Restarting, sent));
}

#[test]
fn closing_asks_only_when_something_is_not_saved() {
    let mut b = bench(1);
    let close = |b: &mut Bench| {
        let (reply, answer) = mpsc::channel();
        let goes_on = b.worker.handle(Command::Close(reply));
        (answer.recv().unwrap(), goes_on)
    };
    assert_eq!(close(&mut b), (false, false), "no keyboard");
    b.worker.tick();
    assert_eq!(close(&mut b), (false, false));
    set_key(&mut b, 0, "a", COMMA).unwrap();
    assert_eq!(close(&mut b), (true, true));
    let (reply, answer) = mpsc::channel();
    assert!(!b.worker.handle(Command::Stop(reply)));
    answer.recv().unwrap();
}

// -------------------------------------------------------------- protocol 2

#[test]
fn shows_what_protocol_2_says() {
    let k = SimKeyboard::v2();
    k.state().ram[2][0] = 7;
    k.state().win_locked = true;
    let mut b = bench_with(vec![k]);
    b.worker.tick();
    let shown = keyboard(&b.worker);
    assert_eq!((shown.protocol, shown.layers.len(), shown.effects, shown.unsaved), (2, 4, 8, false));
    let status = KeyboardStatus { unsaved: 4, pc_colors: false, win_locked: true };
    assert_eq!((shown.status.as_ref(), &shown.number), (Some(&status), &None));
    // saving everything shows at once, without waiting for the next look
    ask(&mut b, |reply| Command::Save(true, reply)).unwrap();
    assert_eq!(keyboard(&b.worker).status.as_ref().unwrap().unsaved, 0);

    let mut old = bench(1);
    old.worker.tick();
    assert_eq!((&keyboard(&old.worker).status, &keyboard(&old.worker).number), (&None, &None));
}

#[test]
fn follows_the_status_only_while_watching() {
    let mut b = bench_with(vec![SimKeyboard::v2()]);
    b.worker.read_lights_every = Duration::ZERO;
    b.worker.tick();
    b.keyboards[0].state().pc_colors = true;
    b.worker.tick();
    assert!(!keyboard(&b.worker).status.as_ref().unwrap().pc_colors);
    b.worker.handle(Command::WatchLights(true));
    b.worker.tick();
    assert!(keyboard(&b.worker).status.as_ref().unwrap().pc_colors);
}

#[test]
fn the_number_is_given_only_once() {
    let mut b = bench_with(vec![SimKeyboard::v2()]);
    b.worker.tick();
    ask(&mut b, Command::GiveNumber).unwrap();
    let number = keyboard(&b.worker).number.clone().unwrap();
    assert_eq!(number.len(), 8);
    ask(&mut b, Command::GiveNumber).unwrap();
    assert_eq!(keyboard(&b.worker).number, Some(number));
    assert_eq!(b.keyboards[0].state().number_writes, 1);
    // a numbered keyboard has its own first backup
    b.worker.handle(Command::Reload);
    assert!(matches!(keyboard(&b.worker).backup, BackupState::Created { .. }));
    b.worker.handle(Command::Reload);
    assert_eq!(keyboard(&b.worker).backup, BackupState::Exists);

    let mut old = bench(1);
    old.worker.tick();
    assert_eq!(ask(&mut old, Command::GiveNumber), Err("bad_argument".into()));
}

#[test]
fn changes_of_one_keyboard_are_not_offered_to_another() {
    let numbered = |n: u8| {
        let k = SimKeyboard::v2();
        k.state().info[20..24].copy_from_slice(&[n; 4]);
        k
    };
    let mut b = bench_with(vec![numbered(1), numbered(2)]);
    b.keyboards[1].unplug();
    b.worker.tick();
    set_key(&mut b, 0, "a", 5).unwrap();
    b.keyboards[0].unplug();
    b.worker.tick();
    b.keyboards[1].plug();
    b.worker.tick();
    assert!(!keyboard(&b.worker).restorable);
    ask(&mut b, |reply| Command::Restore(true, reply)).unwrap();
    assert!(!keyboard(&b.worker).unsaved);
}
