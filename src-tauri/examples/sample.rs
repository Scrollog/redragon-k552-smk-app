//! Writes the layout and connected states for the fake backend of the screens.
//! Usage: cargo run -p k552-app --example sample > src/lib/sample.json

use k552_app::view::{AppState, BackupState, Keyboard, layers};
use k552_core::layout::KEYS;
use k552_core::sim::SimKeyboard;
use k552_core::{Session, defaults, keycode, macros::Step};

fn state(keyboard: SimKeyboard) -> AppState {
    let mut session = Session::connect(keyboard.open()).expect("simulator");
    session.set_macros(&[vec![Step::Down(0xE0), Step::Tap(6), Step::Up(0xE0)]]).expect("macro");
    session.set_key(0, "pause", keycode::macro_code(0)).expect("key");
    for (id, color) in [("w", [255, 60, 60]), ("a", [255, 60, 60]), ("s", [255, 60, 60]), ("d", [255, 60, 60])] {
        session.set_color(id, color).expect("color");
    }
    session.save().expect("save");
    AppState::Connected { keyboard: Box::new(Keyboard::new(&session, BackupState::Exists, false)) }
}

fn main() {
    let sample = serde_json::json!({
        "layout": *KEYS,
        "factory": layers(&defaults::keymap_bytes(4)),
        "state": state(SimKeyboard::new()),
        "stateV2": state(SimKeyboard::v2()),
    });
    println!("{}", serde_json::to_string_pretty(&sample).expect("plain data"));
}
