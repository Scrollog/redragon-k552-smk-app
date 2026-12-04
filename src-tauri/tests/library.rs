//! Profile and backup files.

use k552_app::finder::SimFinder;
use k552_app::library::{Choice, Library, Source};
use k552_app::view::{AppState, Failure, Preview};
use k552_app::worker::{Command, Worker};
use k552_core::lights::Lights;
use k552_core::macros::Step;
use k552_core::profile::{Backup, FILE_MAX, Profile};
use k552_core::sim::SimKeyboard;
use k552_core::{Session, keycode};
use std::fs;
use std::path::PathBuf;
use std::sync::mpsc::{self, Sender};
use tempfile::TempDir;

struct Bench {
    folder: TempDir,
    library: Library,
    keyboard: SimKeyboard,
    worker: Worker<SimFinder>,
}

fn bench() -> Bench {
    let folder = tempfile::tempdir().unwrap();
    let library = Library { profiles: folder.path().join("profiles"), backups: folder.path().join("backups") };
    let keyboard = SimKeyboard::new();
    let finder = SimFinder { keyboards: vec![keyboard.clone()] };
    let mut worker = Worker::new(finder, library.backups.clone(), Box::new(|_| {}));
    worker.tick();
    Bench { folder, library, keyboard, worker }
}

fn ask<T>(b: &mut Bench, command: impl FnOnce(Sender<Result<T, Failure>>) -> Command) -> Result<T, String> {
    let (reply, answer) = mpsc::channel();
    b.worker.handle(command(reply));
    answer.recv().unwrap().map_err(|f| f.code)
}

fn code<T: std::fmt::Debug>(result: Result<T, Failure>) -> String {
    result.unwrap_err().code
}

/// A profile that changes a key, a color, the lights and a macro.
fn profile(name: &str) -> Profile {
    let mut session = Session::connect(SimKeyboard::new().open()).unwrap();
    session.set_key(0, "pause", keycode::macro_code(0)).unwrap();
    session.set_color("a", [255, 0, 0]).unwrap();
    session.set_lights(Lights { brightness: 100, ..session.lights() }).unwrap();
    session.set_macros(&[vec![Step::Tap(4)]]).unwrap();
    session.profile(name).unwrap()
}

fn chosen(file: &str) -> Choice {
    Choice::Profile { file: file.into() }
}

#[test]
fn a_profile_is_stored_previewed_loaded_and_undone() {
    let mut b = bench();
    let before = b.keyboard.state().ram.clone();
    let file = b.library.add(&profile("Jogos")).unwrap();
    let source = Box::new(b.library.open(&chosen(&file)).unwrap());

    let preview = ask(&mut b, |r| Command::Preview(source.clone(), r)).unwrap();
    let Preview { keys, colors, lights, macros, all_macros } = preview;
    assert_eq!((keys, colors, lights, macros, all_macros.len()), (1, 1, true, true, 16));
    assert_eq!(all_macros[0], [Step::Tap(4)]);
    assert_eq!(b.keyboard.state().ram, before, "a preview sends nothing");

    ask(&mut b, |r| Command::Load(source.clone(), r)).unwrap();
    let AppState::Connected { keyboard } = b.worker.state() else { panic!() };
    assert_eq!((keyboard.layers[0]["pause"], keyboard.lights.brightness), (keycode::macro_code(0), 100));
    let again = ask(&mut b, |r| Command::Preview(source, r)).unwrap();
    assert_eq!((again.keys, again.colors, again.lights, again.macros), (0, 0, false, false));
    let stored = ask(&mut b, |r| Command::CurrentProfile("Jogos".into(), r)).unwrap();
    assert_eq!(stored, profile("Jogos"));

    ask(&mut b, Command::Discard).unwrap();
    assert_eq!(b.keyboard.state().ram, before);
    assert_eq!(b.keyboard.state().flash_writes, [0; 4]);
}

#[test]
fn a_bad_profile_changes_nothing() {
    let mut b = bench();
    let before = b.keyboard.state().ram.clone();
    let mut bad = profile("x");
    bad.layers[0].insert("fn".into(), 4);
    let source = Box::new(Source::Profile(bad));
    assert_eq!(ask(&mut b, |r| Command::Preview(source.clone(), r)), Err("no_fn_key".into()));
    assert_eq!(ask(&mut b, |r| Command::Load(source, r)), Err("no_fn_key".into()));
    assert_eq!(b.keyboard.state().ram, before);
}

#[test]
fn a_backup_goes_back_to_what_it_kept() {
    let mut b = bench();
    let kept = b.keyboard.state().ram.clone();
    ask(&mut b, |r| Command::Load(Box::new(Source::Profile(profile("x"))), r)).unwrap();
    let file = b.library.list().backups[0].file.clone();
    let source = Box::new(b.library.open(&Choice::Backup { file }).unwrap());
    assert_eq!(ask(&mut b, |r| Command::Preview(source.clone(), r)).unwrap().keys, 1);
    ask(&mut b, |r| Command::Load(source, r)).unwrap();
    assert_eq!(b.keyboard.state().ram, kept);
}

#[test]
fn a_backup_never_changes_reserved_bytes_and_must_fit() {
    let mut b = bench();
    let mut backup = ask(&mut b, Command::CurrentBackup).unwrap();
    let mut regions = backup.regions().unwrap();
    regions.settings[4] = 99;
    regions.settings[1] = 100;
    let info = Session::connect(SimKeyboard::new().open()).unwrap().info().clone();
    backup = Backup::new("x", &info, &regions);
    let before = b.keyboard.state().ram[0].clone();
    ask(&mut b, |r| Command::Load(Box::new(Source::Backup(backup.clone())), r)).unwrap();
    let after = b.keyboard.state().ram[0].clone();
    assert_eq!((after[4], after[1]), (before[4], 100));
    backup.regions[1].truncate(8);
    assert_eq!(ask(&mut b, |r| Command::Load(Box::new(Source::Backup(backup)), r)), Err("unsupported".into()));
}

#[test]
fn backups_are_listed_newest_first() {
    let mut b = bench();
    let mut backup = ask(&mut b, Command::CurrentBackup).unwrap();
    for created in ["2030-01-01T00-00-00Z", "2031-01-01T00-00-00Z"] {
        backup.created = created.into();
        b.library.add_backup(&backup).unwrap();
    }
    fs::write(b.library.backups.join("backup-broken.json"), "{").unwrap();
    let created: Vec<_> = b.library.list().backups.into_iter().map(|b| b.created).collect();
    assert_eq!((created.len(), created[0].as_str()), (3, "2031-01-01T00-00-00Z"));
}

#[test]
fn names_are_cleaned_and_unique() {
    let b = bench();
    assert_eq!(code(b.library.free_name("  \n ")), "invalid_name");
    assert_eq!(b.library.free_name(&format!(" a\tb{}", "x".repeat(60))).unwrap().chars().count(), 40);
    b.library.add(&profile("Ação")).unwrap();
    assert_eq!(code(b.library.free_name("aÇÃO ")), "name_taken");
    // different names that would give the same file
    let one = b.library.add(&profile("ab/")).unwrap();
    let two = b.library.add(&profile("ab?")).unwrap();
    assert_eq!((one.as_str(), two.as_str()), ("profile-ab-.json", "profile-ab--2.json"));
    let names: Vec<_> = b.library.list().profiles.into_iter().map(|p| p.name.unwrap()).collect();
    assert_eq!(names, ["ab/", "ab?", "Ação"]);
}

#[test]
fn replace_keeps_the_name_and_remove_deletes_only_that_file() {
    let b = bench();
    let one = b.library.add(&profile("um")).unwrap();
    let two = b.library.add(&profile("dois")).unwrap();
    let mut new = profile("outro");
    new.lights.brightness = 200;
    b.library.replace(&one, new).unwrap();
    let Source::Profile(stored) = b.library.open(&chosen(&one)).unwrap() else { panic!() };
    assert_eq!((stored.name.as_str(), stored.lights.brightness), ("um", 200));
    b.library.remove(&one).unwrap();
    let files: Vec<_> = b.library.list().profiles.into_iter().map(|p| p.file).collect();
    assert_eq!(files, [two]);
    assert_eq!(fs::read_dir(&b.library.profiles).unwrap().count(), 1, "nothing is left behind");
}

#[test]
fn only_listed_files_can_be_touched() {
    let b = bench();
    b.library.add(&profile("x")).unwrap();
    let outside = b.folder.path().join("outside.json");
    fs::write(&outside, profile("y").to_json()).unwrap();
    for file in ["../outside.json", r"..\outside.json", outside.to_str().unwrap(), "", "nope.json"] {
        assert_eq!(code(b.library.open(&chosen(file))), "unknown_file");
        assert_eq!(code(b.library.remove(file)), "unknown_file");
        assert_eq!(code(b.library.replace(file, profile("z"))), "unknown_file");
    }
    assert!(outside.exists());
}

#[test]
fn import_and_export() {
    let b = bench();
    let file = b.library.add(&profile("Jogos: 1/2")).unwrap();
    assert_eq!(b.library.export_name(&file).unwrap(), "K552 Jogos- 1-2.json");
    let out: PathBuf = b.folder.path().join("out.json");
    fs::write(&out, "old").unwrap();
    b.library.export(&file, &out).unwrap();
    let back = b.library.read_import(&out).unwrap();
    assert_eq!(back.name, "Jogos: 1/2 (2)", "the first name is taken");
    assert_eq!(back.macros, profile("x").macros);
    // saved by an editor that marks the start of the file
    fs::write(&out, format!("\u{feff}{}", profile("y").to_json())).unwrap();
    assert_eq!(b.library.read_import(&out).unwrap().name, "y");

    fs::write(&out, " ".repeat(FILE_MAX + 1)).unwrap();
    assert_eq!(code(b.library.read_import(&out)), "file_too_large");
    fs::write(&out, [0xff, 0xfe]).unwrap();
    assert_eq!(code(b.library.read_import(&out)), "invalid_file");
    fs::write(&out, profile("z").to_json().replace("k552", "k551")).unwrap();
    assert_eq!(code(b.library.read_import(&out)), "other_keyboard");
    assert_eq!(code(b.library.read_import(&b.folder.path().join("none.json"))), "file_error");
}

#[test]
fn a_damaged_profile_is_listed_without_a_name() {
    let b = bench();
    fs::create_dir_all(&b.library.profiles).unwrap();
    fs::write(b.library.profiles.join("profile-x.json"), "{").unwrap();
    assert_eq!(b.library.list().profiles[0].name, None);
    assert_eq!(code(b.library.open(&chosen("profile-x.json"))), "invalid_file");
    b.library.remove("profile-x.json").unwrap();
}
