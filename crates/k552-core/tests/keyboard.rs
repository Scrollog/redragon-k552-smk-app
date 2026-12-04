//! Session against the simulated keyboard, including failures.

use k552_core::macros::Step;
use k552_core::protocol::*;
use k552_core::sim::{Fault, SimKeyboard, SimTransport};
use k552_core::{Error, Region, RuleError, Session, TransportError, keycode, keymap, layout};

fn connect() -> (SimKeyboard, Session<SimTransport>) {
    let keyboard = SimKeyboard::new();
    let session = Session::connect(keyboard.open()).unwrap();
    (keyboard, session)
}

fn code(keyboard: &SimKeyboard, layer: usize, key: &str) -> u16 {
    keymap::key_code(&keyboard.state().ram[1], layer, layout::find(key).unwrap())
}

fn commands(keyboard: &SimKeyboard) -> Vec<u8> {
    keyboard.state().log.iter().map(|p| p[1]).collect()
}

fn clear_log(keyboard: &SimKeyboard) {
    keyboard.state().log.clear();
}

fn writes(keyboard: &SimKeyboard) -> Vec<[u8; 32]> {
    keyboard.state().log.iter().filter(|p| p[1] == CMD_WRITE).copied().collect()
}

#[test]
fn connecting_only_reads() {
    let (keyboard, session) = connect();
    assert!(commands(&keyboard).iter().all(|c| [CMD_INFO, CMD_READ].contains(c)));
    assert_eq!((session.pending(), session.unsaved()), (0, 0));
    assert_eq!(session.info().firmware, (1, 0));
}

#[test]
fn other_keyboards_are_refused_after_info() {
    // position in INFO, wrong value: version, rows, layers, effects, sizes
    for (at, value) in [(0, 3), (3, 5), (5, 3), (7, 4), (8, 9), (10, 0), (12, 0), (14, 0)] {
        let keyboard = SimKeyboard::new();
        keyboard.state().info[at] = value;
        if at == 14 {
            keyboard.state().info[15] = 0;
        }
        let error = Session::connect(keyboard.open()).err().unwrap();
        assert!(matches!(error, Error::Unsupported(_)), "{at}: {error:?}");
        assert_eq!(commands(&keyboard), [CMD_INFO]);
    }
}

#[test]
fn a_key_changes_for_now_and_is_lost_without_save() {
    let (keyboard, mut session) = connect();
    session.set_key(0, "a", 0x05).unwrap();
    assert_eq!(code(&keyboard, 0, "a"), 0x04);
    session.apply().unwrap();
    assert_eq!(code(&keyboard, 0, "a"), 0x05);
    assert_eq!(session.unsaved(), Region::Keymap.mask());
    assert_eq!(keyboard.state().flash_writes, [0; 4]);
    keyboard.unplug();
    keyboard.plug();
    assert_eq!(code(&keyboard, 0, "a"), 0x04);
}

#[test]
fn save_stores_only_what_changed_and_only_once() {
    let (keyboard, mut session) = connect();
    session.swap_keys(0, "a", "s").unwrap();
    assert_eq!(session.save().unwrap(), Region::Keymap.mask());
    assert_eq!(session.save().unwrap(), 0);
    assert_eq!(keyboard.state().flash_writes, [0, 1, 0, 0]);
    assert_eq!(session.unsaved(), 0);
    keyboard.unplug();
    keyboard.plug();
    assert_eq!((code(&keyboard, 0, "a"), code(&keyboard, 0, "s")), (0x16, 0x04));
}

#[test]
fn discard_goes_back() {
    let (keyboard, mut session) = connect();
    let before = keyboard.state().ram.clone();
    session.set_key(0, "a", 0x05).unwrap();
    session.set_color("q", [1, 2, 3]).unwrap();
    session.set_macros(&[vec![Step::Tap(4)]]).unwrap();
    session.apply().unwrap();
    assert_ne!(keyboard.state().ram, before);
    session.discard().unwrap();
    assert_eq!(keyboard.state().ram, before);
    assert_eq!(keyboard.state().flash_writes, [0; 4]);
}

#[test]
fn keys_with_several_cells_change_together() {
    let (keyboard, mut session) = connect();
    session.set_key(0, "esc", 0x39).unwrap();
    session.set_key(0, "up", 0x05).unwrap();
    session.set_color("up", [9, 8, 7]).unwrap();
    session.apply().unwrap();
    let s = keyboard.state();
    for (row, col, want) in [(0, 0, 0x39), (0, 1, 0x39), (4, 14, 5), (4, 15, 5), (4, 16, 5)] {
        assert_eq!(keymap::get(&s.ram[1], 0, row * COLS + col), want);
    }
    for col in 14..17 {
        let at = (4 * COLS + col) * 3;
        assert_eq!(s.ram[2][at..at + 3], [9, 8, 7]);
    }
}

#[test]
fn there_is_always_an_fn_key() {
    let (_, mut session) = connect();
    let no_fn = Error::Rule(RuleError::NoFnKey);
    assert_eq!(session.set_key(0, "fn", 0x04), Err(no_fn.clone()));
    assert_eq!(session.pending(), 0);
    session.set_key(0, "menu", keycode::FN).unwrap();
    session.set_key(0, "fn", 0x65).unwrap();
    assert_eq!(session.set_key(0, "menu", 0x04), Err(no_fn));
}

#[test]
fn moving_fn_never_leaves_the_keyboard_without_it() {
    // to another key before and after the old one, and to a key with several cells
    for target in ["a", "esc", "up", "right", "menu", "alt_gr"] {
        let (keyboard, mut session) = connect();
        session.swap_keys(0, "fn", target).unwrap();
        clear_log(&keyboard);
        session.apply().unwrap();
        let mut ram = SimKeyboard::new().state().ram[1].clone();
        let sent = writes(&keyboard);
        assert!(!sent.is_empty());
        for p in sent {
            let at = u16::from_le_bytes([p[4], p[5]]) as usize;
            ram[at..at + p[6] as usize].copy_from_slice(&p[7..7 + p[6] as usize]);
            assert!(keymap::has_fn(&ram), "{target}");
        }
        assert_eq!(ram, keyboard.state().ram[1]);
    }
}

#[test]
fn fn_position_is_locked_on_the_fn_layer() {
    let (_, mut session) = connect();
    assert_eq!(session.set_key(1, "fn", 0x04), Err(Error::Rule(RuleError::FnPositionLocked)));
    session.set_key(1, "a", 0x04).unwrap();
}

#[test]
fn bad_key_codes_are_refused() {
    let (keyboard, mut session) = connect();
    for (layer, bad) in
        [(0, 0x0001), (0, 0x0003), (0, 0x00A5), (0, 0x00B0), (0, 0x7E4A), (0, 0x7E60), (0, 0x5222), (1, 0x5221)]
    {
        assert_eq!(session.set_key(layer, "a", bad), Err(Error::Rule(RuleError::KeycodeNotAllowed(bad))));
    }
    assert!(matches!(session.set_key(2, "a", 4), Err(Error::Rule(RuleError::UnknownLayer(2)))));
    assert!(matches!(session.set_key(0, "nope", 4), Err(Error::Rule(RuleError::UnknownKey(_)))));
    for good in [0x0000, 0x0004, 0x00A8, 0x00E7, 0x7E5F] {
        session.set_key(0, "a", good).unwrap();
    }
    assert!(writes(&keyboard).is_empty());
}

#[test]
fn unknown_codes_already_in_the_keyboard_are_kept() {
    let keyboard = SimKeyboard::new();
    keymap::set(&mut keyboard.state().ram[1], 0, layout::find("a").unwrap().main_cell().index(), 0x1234);
    let mut session = Session::connect(keyboard.open()).unwrap();
    session.set_key(0, "s", 0x05).unwrap();
    session.apply().unwrap();
    assert_eq!(code(&keyboard, 0, "a"), 0x1234);
}

#[test]
fn lights_are_limited_and_reserved_bytes_untouched() {
    let (keyboard, mut session) = connect();
    let good = session.lights();
    for bad in [
        k552_core::lights::Lights { brightness: 30, ..good },
        k552_core::lights::Lights { speed: 0, ..good },
        k552_core::lights::Lights { speed: 17, ..good },
        k552_core::lights::Lights { effect: 5, ..good },
    ] {
        assert!(matches!(session.set_lights(bad), Err(Error::Rule(RuleError::OutOfRange(_)))));
    }
    session
        .set_lights(k552_core::lights::Lights { effect: 3, brightness: 31, speed: 16, on: false, color: [1, 2, 3] })
        .unwrap();
    session.apply().unwrap();
    assert_eq!(keyboard.state().ram[0], [3, 31, 16, 0, 255, 1, 0, 1, 2, 3]);
    for p in writes(&keyboard) {
        let start = p[4] as usize;
        assert!(start + p[6] as usize <= 3 || start >= 6);
    }
}

#[test]
fn only_changed_bytes_are_sent_and_never_cut() {
    let (keyboard, mut session) = connect();
    clear_log(&keyboard);
    session.set_color("q", [1, 2, 3]).unwrap();
    session.apply().unwrap();
    let sent = writes(&keyboard);
    assert_eq!(sent.len(), 2); // one color, and the effect
    assert_eq!(sent[0][6], 3);

    clear_log(&keyboard);
    for key in layout::KEYS.iter() {
        session.set_color(key.id, [5, 6, 7]).unwrap();
    }
    session.apply().unwrap();
    for p in writes(&keyboard) {
        let at = u16::from_le_bytes([p[4], p[5]]) as usize;
        assert!(p[6] <= 24 && p[6] % 3 == 0 && at.is_multiple_of(3));
    }
}

#[test]
fn macros_go_whole_and_before_the_keys() {
    let (keyboard, mut session) = connect();
    clear_log(&keyboard);
    session.set_key(0, "pause", keycode::macro_code(1)).unwrap();
    session
        .set_macros(&[vec![Step::Down(0xE0), Step::Tap(6), Step::Up(0xE0)], vec![Step::Tap(0x12), Step::Tap(0x0C)]])
        .unwrap();
    session.apply().unwrap();
    let sent = writes(&keyboard);
    assert!(sent[..20].iter().all(|p| p[3] == 3), "480 bytes in 20 packets, first");
    assert!(sent[20..].iter().all(|p| p[3] == 1));
    // the example of the protocol document
    let want = [1, 0xE0, 3, 6, 2, 0xE0, 0, 3, 0x12, 3, 0x0C, 0];
    assert_eq!(keyboard.state().ram[3][..12], want);
    assert_eq!(session.macros().unwrap().len(), 16);
}

#[test]
fn lost_packets_are_recovered() {
    for cmd in [CMD_INFO, CMD_READ] {
        for fault in [Fault::DropRequest, Fault::DropReply, Fault::WrongSeq, Fault::LateReply] {
            let keyboard = SimKeyboard::new();
            keyboard.fault(cmd, fault);
            keyboard.fault(cmd, fault);
            Session::connect(keyboard.open()).unwrap();
        }
    }
    for fault in [Fault::DropRequest, Fault::DropReply, Fault::WrongSeq, Fault::LateReply] {
        let (keyboard, mut session) = connect();
        keyboard.fault(CMD_WRITE, fault);
        keyboard.fault(CMD_SAVE, fault);
        session.set_key(0, "a", 0x05).unwrap();
        session.save().unwrap();
        assert_eq!(code(&keyboard, 0, "a"), 0x05);
        assert_eq!(keyboard.state().flash_writes, [0, 1, 0, 0], "{fault:?}");
    }
}

#[test]
fn a_silent_keyboard_gives_up() {
    let keyboard = SimKeyboard::new();
    for _ in 0..3 {
        keyboard.fault(CMD_INFO, Fault::DropRequest);
    }
    assert_eq!(Session::connect(keyboard.open()).err(), Some(Error::Timeout));
}

#[test]
fn a_wrong_byte_stops_before_saving() {
    let (keyboard, mut session) = connect();
    keyboard.fault(CMD_WRITE, Fault::CorruptWrite);
    session.set_key(0, "a", 0x06).unwrap();
    assert_eq!(session.save(), Err(Error::VerifyMismatch(Region::Keymap)));
    assert_eq!(keyboard.state().flash_writes, [0; 4]);
    assert_eq!(session.pending(), Region::Keymap.mask());
    // the session learned what is really there, so trying again works
    session.save().unwrap();
    assert_eq!(code(&keyboard, 0, "a"), 0x06);
}

#[test]
fn data_changed_behind_our_back_is_not_saved() {
    let (keyboard, mut session) = connect();
    session.set_key(0, "a", 0x06).unwrap();
    session.apply().unwrap();
    keyboard.state().ram[1][0] ^= 1;
    assert_eq!(session.save(), Err(Error::VerifyMismatch(Region::Keymap)));
    assert_eq!(keyboard.state().flash_writes, [0; 4]);
}

#[test]
fn unplugging_keeps_the_edits() {
    let (keyboard, mut session) = connect();
    session.set_key(0, "a", 0x06).unwrap();
    keyboard.fault(CMD_WRITE, Fault::Unplug);
    assert_eq!(session.apply(), Err(Error::Transport(TransportError::Disconnected)));
    let draft = session.draft().clone();

    assert_eq!(Session::connect(keyboard.open()).err(), Some(Error::Transport(TransportError::Disconnected)));
    keyboard.plug();
    let mut again = Session::connect(keyboard.open()).unwrap();
    again.adopt_draft(&draft).unwrap();
    again.apply().unwrap();
    assert_eq!(code(&keyboard, 0, "a"), 0x06);
}

#[test]
fn fn_keys_are_followed_without_losing_edits() {
    let (keyboard, mut session) = connect();
    let lights = k552_core::lights::Lights { speed: 9, ..session.lights() };
    session.set_lights(lights).unwrap(); // not sent yet
    keyboard.press_fn_light(1, 223);
    assert!(session.refresh_lights().unwrap());
    assert_eq!((session.lights().brightness, session.lights().speed), (223, 9));
    assert!(!session.refresh_lights().unwrap());
    session.save().unwrap();
    assert_eq!(keyboard.state().flash[0].as_ref().unwrap()[..3], [0, 223, 9]);
}

#[test]
fn factory_reset_is_never_repeated() {
    let (keyboard, mut session) = connect();
    session.set_key(0, "a", 0x06).unwrap();
    session.set_color("a", [1, 1, 1]).unwrap();
    session.save().unwrap();
    clear_log(&keyboard);
    session.factory_reset(Region::Keymap.mask()).unwrap();
    assert_eq!(code(&keyboard, 0, "a"), 0x04);
    assert!(keyboard.state().flash[1].is_none() && keyboard.state().flash[2].is_some());
    assert_eq!((session.pending(), session.unsaved()), (0, 0));

    keyboard.fault(CMD_RESET, Fault::DropReply);
    clear_log(&keyboard);
    assert_eq!(session.factory_reset(15), Err(Error::Timeout));
    assert_eq!(commands(&keyboard).iter().filter(|c| **c == CMD_RESET).count(), 1);
    assert_eq!(session.device().colors, keyboard.state().ram[2]);
}

#[test]
fn restart_loses_what_was_not_saved() {
    let (keyboard, mut session) = connect();
    session.set_key(0, "a", 0x06).unwrap();
    session.apply().unwrap();
    session.restart().unwrap();
    assert_eq!(keyboard.state().restarts, 1);
    let session = Session::connect(keyboard.open()).unwrap();
    assert_eq!(session.unsaved(), 0);
    assert_eq!(code(&keyboard, 0, "a"), 0x04);
}

#[test]
fn backspace_at_plug_in_restores_the_factory_state() {
    let (keyboard, mut session) = connect();
    session.set_key(0, "a", 0x06).unwrap();
    session.save().unwrap();
    let backup = session.backup("2026-12-03").regions().unwrap();
    keyboard.unplug();
    keyboard.plug_holding_backspace();
    assert_eq!(code(&keyboard, 0, "a"), 0x04);
    let mut session = Session::connect(keyboard.open()).unwrap();
    session.adopt_draft(&backup).unwrap();
    session.apply().unwrap();
    assert_eq!(code(&keyboard, 0, "a"), 0x06);
}

// -------------------------------------------------------------- protocol 2

fn connect_v2() -> (SimKeyboard, Session<SimTransport>) {
    let keyboard = SimKeyboard::v2();
    let session = Session::connect(keyboard.open()).unwrap();
    (keyboard, session)
}

#[test]
fn connecting_to_protocol_2_only_reads() {
    let (keyboard, session) = connect_v2();
    assert!(commands(&keyboard).iter().all(|c| [CMD_INFO, CMD_READ, CMD_STATUS].contains(c)));
    let info = session.info();
    assert_eq!((info.firmware, info.layers, info.effects, info.number), ((2, 0), 4, 8, None));
}

#[test]
fn protocol_2_must_say_the_model() {
    let keyboard = SimKeyboard::v2();
    keyboard.state().info[16] = b'A';
    assert!(matches!(Session::connect(keyboard.open()), Err(Error::Unsupported("model"))));
    assert_eq!(commands(&keyboard), [CMD_INFO]);
}

#[test]
fn protocol_1_is_never_asked_for_what_it_does_not_have() {
    let (keyboard, mut session) = connect();
    assert!(!session.refresh_status().unwrap());
    assert_eq!(session.status(), None);
    assert_eq!(session.set_number([1, 2, 3, 4]), Err(Error::BadArgument));
    assert!(!commands(&keyboard).iter().any(|c| [CMD_STATUS, CMD_NUMBER].contains(c)));
}

#[test]
fn the_keyboard_tells_what_is_not_saved() {
    let keyboard = SimKeyboard::v2();
    keyboard.state().ram[2][0] = 7; // left by another program
    let mut session = Session::connect(keyboard.open()).unwrap();
    let unsaved = |s: &Session<SimTransport>| s.status().unwrap().unsaved;
    assert_eq!((unsaved(&session), session.unsaved()), (Region::Colors.mask(), 0));
    session.save_all().unwrap();
    keyboard.state().pc_colors = true;
    assert!(session.refresh_status().unwrap());
    assert!(!session.refresh_status().unwrap());
    assert_eq!(session.status().unwrap(), Status { unsaved: 0, pc_colors: true, win_locked: false });
    keyboard.state().win_locked = true;
    session.refresh_status().unwrap();
    assert!(session.status().unwrap().win_locked);
}

#[test]
fn other_layers_and_their_fn_keys() {
    let (keyboard, mut session) = connect_v2();
    session.set_key(0, "menu", keycode::FN_2).unwrap();
    session.set_key(0, "alt_gr", keycode::FN_3).unwrap();
    session.set_key(2, "a", 0x05).unwrap();
    session.set_key(3, "a", 0x06).unwrap();
    session.apply().unwrap();
    assert_eq!((code(&keyboard, 2, "a"), code(&keyboard, 3, "a")), (5, 6));
    for (layer, key) in [(1, "menu"), (2, "fn"), (3, "alt_gr")] {
        assert_eq!(session.set_key(layer, key, 4), Err(Error::Rule(RuleError::FnPositionLocked)));
    }
    for (layer, code) in [(2, keycode::FN_2), (0, 0x5224), (0, 0x5220)] {
        assert_eq!(session.set_key(layer, "a", code), Err(Error::Rule(RuleError::KeycodeNotAllowed(code))));
    }
    // the first Fn stays required
    assert_eq!(session.set_key(0, "fn", 4), Err(Error::Rule(RuleError::NoFnKey)));
    session.save().unwrap();
    keyboard.unplug();
    keyboard.plug();
    assert_eq!(code(&keyboard, 3, "a"), 6);
}

#[test]
fn new_effects_are_accepted() {
    let (_, mut session) = connect_v2();
    let lights = session.lights();
    session.set_lights(k552_core::lights::Lights { effect: 7, ..lights }).unwrap();
    let bad = session.set_lights(k552_core::lights::Lights { effect: 8, ..lights });
    assert!(matches!(bad, Err(Error::Rule(RuleError::OutOfRange(_)))));
}

#[test]
fn fn_light_keys_of_protocol_2_save_only_what_they_change() {
    let (keyboard, mut session) = connect_v2();
    let lights = k552_core::lights::Lights { speed: 9, ..session.lights() };
    session.set_lights(lights).unwrap();
    session.apply().unwrap();
    keyboard.press_fn_light(1, 223);
    assert!(session.refresh_lights().unwrap());
    assert_eq!((session.lights().brightness, session.lights().speed), (223, 9));
    assert_eq!(session.unsaved(), Region::Settings.mask(), "the speed is not saved yet");
    session.discard().unwrap();
    assert_eq!((session.lights().brightness, session.lights().speed), (223, 4));
    session.refresh_status().unwrap();
    assert_eq!(session.status().unwrap().unsaved, 0);
}

#[test]
fn the_number_is_given_once_and_checked() {
    for fault in [None, Some(Fault::DropReply), Some(Fault::LateReply)] {
        let (keyboard, mut session) = connect_v2();
        if let Some(fault) = fault {
            keyboard.fault(CMD_NUMBER, fault);
        }
        assert_eq!(session.set_number([0; 4]), Err(Error::BadArgument));
        session.set_number([1, 2, 3, 4]).unwrap();
        assert_eq!((session.info().number, keyboard.state().number_writes), (Some([1, 2, 3, 4]), 1));
        session.factory_reset(15).unwrap();
        assert_eq!(Session::connect(keyboard.open()).unwrap().info().number, Some([1, 2, 3, 4]));
    }
    let (keyboard, mut session) = connect_v2();
    keyboard.fault(CMD_NUMBER, Fault::DropRequest);
    assert_eq!(session.set_number([1, 2, 3, 4]), Err(Error::Timeout));
    assert_eq!((session.info().number, keyboard.state().number_writes), (None, 0));
}
