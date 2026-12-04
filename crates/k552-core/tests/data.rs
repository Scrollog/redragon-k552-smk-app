//! Layout, macros and files, with no keyboard.

use k552_core::macros::{self, Step};
use k552_core::profile::{Backup, FILE_MAX, Profile};
use k552_core::protocol::*;
use k552_core::sim::{SimKeyboard, SimTransport};
use k552_core::{Error, RuleError, Session, keycode, layout};
use std::collections::HashSet;

fn connect() -> (SimKeyboard, Session<SimTransport>) {
    let keyboard = SimKeyboard::new();
    let session = Session::connect(keyboard.open()).unwrap();
    (keyboard, session)
}

fn v1() -> Info {
    connect().1.info().clone()
}

fn connect_v2() -> (SimKeyboard, Session<SimTransport>) {
    let keyboard = SimKeyboard::v2();
    let session = Session::connect(keyboard.open()).unwrap();
    (keyboard, session)
}

#[test]
fn layout_has_89_keys_without_repeats() {
    assert_eq!(layout::KEYS.len(), 89);
    assert_eq!(layout::KEYS.iter().map(|k| k.id).collect::<HashSet<_>>().len(), 89);
    let cells: Vec<_> = layout::KEYS.iter().flat_map(|k| &k.cells).collect();
    assert_eq!(cells.iter().collect::<HashSet<_>>().len(), cells.len());
    // cells with no real key, as listed in the design
    let free: Vec<_> = (0..CELLS).filter(|c| layout::CELL_OWNER[*c].is_none()).map(|c| (c / COLS, c % COLS)).collect();
    assert_eq!(free, [(2, 13), (3, 14), (3, 15), (3, 16), (5, 3), (5, 4), (5, 6), (5, 7), (5, 11), (5, 12)]);
}

#[test]
fn keys_do_not_overlap_on_screen() {
    for (i, a) in layout::KEYS.iter().enumerate() {
        for b in &layout::KEYS[i + 1..] {
            if a.id == "enter" || b.id == "enter" {
                continue; // not a rectangle
            }
            let apart = a.x + a.w <= b.x || b.x + b.w <= a.x || a.y + a.h <= b.y || b.y + b.h <= a.y;
            assert!(apart, "{} {}", a.id, b.id);
        }
    }
}

#[test]
fn macros_survive_a_round_trip() {
    let list = vec![vec![Step::Down(0xE1), Step::Tap(4), Step::Up(0xE1)], vec![], vec![Step::Wait(0), Step::Tap(5)]];
    let bytes = macros::encode(&list, 16, 480).unwrap();
    let back = macros::parse(&bytes, 16).unwrap();
    assert_eq!(back[..3], list[..]);
    assert!(back[3..].iter().all(|m| m.is_empty()));
}

#[test]
fn macro_space_is_232_steps() {
    let fits = vec![vec![Step::Tap(4); 232]];
    assert_eq!(macros::encode(&fits, 16, 480).unwrap().len(), 480);
    let too_many = vec![vec![Step::Tap(4); 233]];
    assert_eq!(macros::encode(&too_many, 16, 480), Err(RuleError::MacrosTooLarge { used: 482, max: 480 }));
    assert_eq!(macros::encode(&vec![vec![]; 17], 16, 480), Err(RuleError::UnknownMacro(16)));
}

#[test]
fn macro_keys_are_checked() {
    for key in [0x00, 0x03, 0xA5, 0xA8, 0xDF, 0xE8] {
        assert_eq!(macros::validate(&[vec![Step::Tap(key)]], &v1()), Err(RuleError::MacroKey { macro_index: 0, key }));
    }
    let hold = |n: u8| (0..n).map(|i| Step::Down(4 + i)).collect::<Vec<_>>();
    macros::validate(&[hold(8)], &v1()).unwrap();
    assert_eq!(macros::validate(&[hold(9)], &v1()), Err(RuleError::MacroTooManyHeld(0)));
    let mut tap_while_full = hold(8);
    tap_while_full.push(Step::Tap(0x20));
    assert_eq!(macros::validate(&[tap_while_full], &v1()), Err(RuleError::MacroTooManyHeld(0)));
}

#[test]
fn unreadable_macros_do_not_block_the_rest() {
    let keyboard = SimKeyboard::new();
    keyboard.state().ram[3][0] = 9;
    let mut session = Session::connect(keyboard.open()).unwrap();
    assert_eq!(session.macros(), Err(Error::Rule(RuleError::MacrosUnreadable)));
    session.set_key(0, "a", 5).unwrap();
    session.apply().unwrap();
    session.set_macros(&[]).unwrap();
    session.apply().unwrap();
    assert_eq!(keyboard.state().ram[3], vec![0; 480]);
}

#[test]
fn profile_round_trip() {
    let (_, mut session) = connect();
    session.set_key(0, "a", keycode::macro_code(0)).unwrap();
    session.set_color("a", [0xAB, 0, 1]).unwrap();
    session.set_macros(&[vec![Step::Tap(4), Step::Wait(5)]]).unwrap();
    let json = session.profile("jogos").unwrap().to_json();

    let (_, mut other) = connect();
    other.load_profile(&Profile::from_json(&json).unwrap()).unwrap();
    assert_eq!(other.draft(), session.draft());
}

#[test]
fn bad_profiles_change_nothing() {
    let (_, mut session) = connect();
    let good = session.profile("x").unwrap();
    let mut cases = Vec::new();
    let mut p = good.clone();
    p.layers[0].insert("fn".into(), 4);
    cases.push(p);
    let mut p = good.clone();
    p.layers[0].insert("nope".into(), 4);
    cases.push(p);
    let mut p = good.clone();
    p.layers.resize(5, Default::default());
    p.layers[4].insert("a".into(), 4);
    cases.push(p);
    let mut p = good.clone();
    p.colors.insert("a".into(), "#12345é".into());
    cases.push(p);
    let mut p = good.clone();
    p.macros[0] = vec![Step::Tap(0xFF)];
    cases.push(p);
    let mut p = good.clone();
    p.lights.brightness = 0;
    cases.push(p);
    for p in cases {
        assert!(session.load_profile(&p).is_err());
        assert_eq!((session.pending(), session.unsaved()), (0, 0));
    }
    session.load_profile(&good).unwrap();
}

#[test]
fn bad_files_are_refused() {
    let (_, session) = connect();
    let json = session.profile("x").unwrap().to_json();
    let parse = |text: &str| Profile::from_json(text).unwrap_err();
    assert_eq!(parse(&" ".repeat(FILE_MAX + 1)), RuleError::FileTooLarge);
    assert!(matches!(parse("not json"), RuleError::InvalidFile(_)));
    assert!(matches!(parse("[]"), RuleError::InvalidFile(_)));
    assert_eq!(parse(&json.replace("\"format\": 1", "\"format\": 2")), RuleError::UnknownFormat(2));
    assert_eq!(parse(&json.replace("k552", "k551")), RuleError::OtherKeyboard);
    assert!(matches!(parse(&json.replace("\"name\"", "\"nome\"")), RuleError::InvalidFile(_)));
}

#[test]
fn backup_round_trip() {
    let (_, session) = connect();
    let backup = Backup::from_json(&session.backup("2026-12-03").to_json()).unwrap();
    assert_eq!(&backup.regions().unwrap(), session.device());
    let mut broken = backup.clone();
    broken.regions[0].push('g');
    assert!(broken.regions().is_err());
    // right format, wrong size
    let mut short = backup;
    short.regions[2].truncate(4);
    let (_, mut session) = connect();
    assert!(session.adopt_draft(&short.regions().unwrap()).is_err());
}

// -------------------------------------------------------------- protocol 2

#[test]
fn media_and_repeat_need_the_new_firmware() {
    let list = vec![vec![Step::Repeat(1), Step::Media(0xA9)], vec![], vec![Step::Repeat(2), Step::Tap(4)]];
    let bytes = macros::encode(&list, 16, 480).unwrap();
    // the example of the protocol document
    assert_eq!(bytes[..5], [6, 1, 5, 0xA9, 0]);
    assert_eq!(macros::parse(&bytes, 16).unwrap()[..3], list[..]);

    let (_, mut old) = connect();
    assert_eq!(old.set_macros(&list), Err(Error::Rule(RuleError::MacroNeedsV2(0))));
    let (_, mut new) = connect_v2();
    new.set_macros(&list).unwrap();
    for bad in [vec![Step::Repeat(0)], vec![Step::Repeat(3)], vec![Step::Tap(4), Step::Repeat(1)]] {
        assert_eq!(new.set_macros(&[vec![], bad]), Err(Error::Rule(RuleError::MacroRepeat(1))));
    }
    for key in [4, 0xA7, 0xB0] {
        let bad = Err(Error::Rule(RuleError::MacroKey { macro_index: 0, key }));
        assert_eq!(new.set_macros(&[vec![Step::Media(key)]]), bad);
    }
}

#[test]
fn old_files_fit_in_the_new_firmware() {
    let (_, mut old) = connect();
    old.set_key(1, "a", 5).unwrap();
    let (profile, draft) = (old.profile("x").unwrap(), old.draft().clone());
    let backup = Backup::new("x", old.info(), &draft);

    let (_, mut new) = connect_v2();
    new.set_key(2, "b", 6).unwrap();
    new.load_profile(&profile).unwrap();
    assert_eq!(new.draft().keymap[..408], draft.keymap);
    let key =
        |s: &Session<SimTransport>, l| k552_core::keymap::key_code(&s.draft().keymap, l, layout::find("b").unwrap());
    assert_eq!(key(&new, 2), 6, "a profile keeps what it does not mention");
    new.load_backup(&backup).unwrap();
    assert_eq!(key(&new, 2), 1, "a backup goes back to exactly what it kept");
    new.apply().unwrap();

    // and not the other way around
    let backup = new.backup("y");
    assert!(matches!(old.load_backup(&backup), Err(Error::Unsupported(_))));
    let profile = new.profile("y").unwrap();
    assert_eq!(old.load_profile(&profile), Err(Error::Rule(RuleError::UnknownLayer(2))));
    assert_eq!(old.draft(), &draft);
}

#[test]
fn a_backup_keeps_the_number_and_old_backups_have_none() {
    let (_, mut session) = connect_v2();
    assert!(!session.backup("x").to_json().contains("number"));
    session.set_number([1, 2, 3, 4]).unwrap();
    let backup = Backup::from_json(&session.backup("x").to_json()).unwrap();
    assert_eq!(backup.number, Some([1, 2, 3, 4]));
}
