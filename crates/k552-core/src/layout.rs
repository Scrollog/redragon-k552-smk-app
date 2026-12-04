//! The 89 real keys of the K552 ABNT2: where they are on screen and in the matrix.

use crate::protocol::{COLS, ROWS};
use serde::Serialize;
use std::sync::LazyLock;

/// Electrical position.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct Cell {
    pub row: u8,
    pub col: u8,
}

impl Cell {
    pub fn index(self) -> usize {
        self.row as usize * COLS + self.col as usize
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct Key {
    /// Stable name, used in profiles.
    pub id: &'static str,
    /// Text printed on the key.
    pub label: &'static str,
    /// Position and size; 1 is a letter key.
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    /// A key may own more than one cell: see `docs/design.md`.
    pub cells: Vec<Cell>,
}

impl Key {
    /// The cell whose value represents the key.
    pub fn main_cell(&self) -> Cell {
        self.cells[0]
    }
}

pub static KEYS: LazyLock<Vec<Key>> = LazyLock::new(build);

pub fn find(id: &str) -> Option<&'static Key> {
    KEYS.iter().find(|k| k.id == id)
}

/// The key that owns each cell, if any.
pub static CELL_OWNER: LazyLock<Vec<Option<&'static Key>>> = LazyLock::new(|| {
    let mut owner = vec![None; ROWS * COLS];
    for key in KEYS.iter() {
        for cell in &key.cells {
            owner[cell.index()] = Some(key);
        }
    }
    owner
});

/// Where the navigation keys start.
const NAV_X: f32 = 15.25;

#[rustfmt::skip]
const ROW0: [(&str, &str); 12] = [
    ("f1", "F1"), ("f2", "F2"), ("f3", "F3"), ("f4", "F4"), ("f5", "F5"), ("f6", "F6"),
    ("f7", "F7"), ("f8", "F8"), ("f9", "F9"), ("f10", "F10"), ("f11", "F11"), ("f12", "F12"),
];
#[rustfmt::skip]
const ROW1: [(&str, &str); 13] = [
    ("quote", "' \""), ("1", "1"), ("2", "2"), ("3", "3"), ("4", "4"), ("5", "5"), ("6", "6"),
    ("7", "7"), ("8", "8"), ("9", "9"), ("0", "0"), ("minus", "- _"), ("equal", "= +"),
];
#[rustfmt::skip]
const ROW2: [(&str, &str); 12] = [
    ("q", "Q"), ("w", "W"), ("e", "E"), ("r", "R"), ("t", "T"), ("y", "Y"), ("u", "U"),
    ("i", "I"), ("o", "O"), ("p", "P"), ("acute", "´ `"), ("bracket_left", "[ {"),
];
#[rustfmt::skip]
const ROW3: [(&str, &str); 12] = [
    ("a", "A"), ("s", "S"), ("d", "D"), ("f", "F"), ("g", "G"), ("h", "H"), ("j", "J"),
    ("k", "K"), ("l", "L"), ("cedilla", "Ç"), ("tilde", "~ ^"), ("bracket_right", "] }"),
];
#[rustfmt::skip]
const ROW4: [(&str, &str); 10] = [
    ("z", "Z"), ("x", "X"), ("c", "C"), ("v", "V"), ("b", "B"), ("n", "N"), ("m", "M"),
    ("comma", ", <"), ("period", ". >"), ("semicolon", "; :"),
];

fn build() -> Vec<Key> {
    let mut keys = Vec::new();
    let mut add = |id, label, x, row: u8, w, cols: &[u8]| {
        let y = if row == 0 { 0.0 } else { row as f32 + 0.25 };
        let cells = cols.iter().map(|&col| Cell { row, col }).collect();
        keys.push(Key { id, label, x, y, w, h: 1.0, cells });
    };

    add("esc", "Esc", 0.0, 0, 1.0, &[0, 1]);
    for (i, (id, label)) in ROW0.into_iter().enumerate() {
        add(id, label, 2.0 + i as f32 + (i / 4) as f32 * 0.5, 0, 1.0, &[i as u8 + 2]);
    }

    for (i, (id, label)) in ROW1.into_iter().enumerate() {
        add(id, label, i as f32, 1, 1.0, &[i as u8]);
    }
    add("backspace", "Backspace", 13.0, 1, 2.0, &[13]);

    add("tab", "Tab", 0.0, 2, 1.5, &[0]);
    for (i, (id, label)) in ROW2.into_iter().enumerate() {
        add(id, label, 1.5 + i as f32, 2, 1.0, &[i as u8 + 1]);
    }

    add("caps_lock", "Caps", 0.0, 3, 1.75, &[0]);
    for (i, (id, label)) in ROW3.into_iter().enumerate() {
        add(id, label, 1.75 + i as f32, 3, 1.0, &[i as u8 + 1]);
    }
    add("enter", "Enter", 13.5, 3, 1.5, &[13]);

    // the \| key is on column 11, but sits next to left Shift
    add("shift_left", "Shift", 0.0, 4, 1.25, &[0]);
    add("backslash", "\\ |", 1.25, 4, 1.0, &[11]);
    for (i, (id, label)) in ROW4.into_iter().enumerate() {
        add(id, label, 2.25 + i as f32, 4, 1.0, &[i as u8 + 1]);
    }
    add("slash", "/ ?", 12.25, 4, 1.0, &[12]);
    add("shift_right", "Shift", 13.25, 4, 1.75, &[13]);

    add("ctrl_left", "Ctrl", 0.0, 5, 1.25, &[0]);
    add("win_left", "Win", 1.25, 5, 1.25, &[1]);
    add("alt_left", "Alt", 2.5, 5, 1.25, &[2]);
    add("space", "", 3.75, 5, 6.25, &[5]);
    add("alt_gr", "AltGr", 10.0, 5, 1.25, &[8]);
    add("fn", "Fn", 11.25, 5, 1.25, &[9]);
    add("menu", "Menu", 12.5, 5, 1.25, &[10]);
    add("ctrl_right", "Ctrl", 13.75, 5, 1.25, &[13]);

    let nav = [
        (0, [("print_screen", "PrtSc"), ("scroll_lock", "ScrLk"), ("pause", "Pause")]),
        (1, [("insert", "Ins"), ("home", "Home"), ("page_up", "PgUp")]),
        (2, [("delete", "Del"), ("end", "End"), ("page_down", "PgDn")]),
        (5, [("left", "←"), ("down", "↓"), ("right", "→")]),
    ];
    for (row, group) in nav {
        for (i, (id, label)) in group.into_iter().enumerate() {
            add(id, label, NAV_X + i as f32, row, 1.0, &[14 + i as u8]);
        }
    }
    add("up", "↑", NAV_X + 1.0, 4, 1.0, &[14, 15, 16]);

    // Enter covers rows 2 and 3 (the screen draws its ISO shape)
    let enter = keys.iter_mut().find(|k| k.id == "enter").expect("enter");
    enter.y -= 1.0;
    enter.h = 2.0;
    keys
}
