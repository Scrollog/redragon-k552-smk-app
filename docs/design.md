# K552 app: design

A Windows desktop app (Tauri) to configure a Redragon K552 ABNT2 keyboard that runs the
SMK firmware. This file is the agreed plan. Build steps 1 to 9 and 11 are done, and
step 10 except the checklist that a person does on the real keyboard. **Protocol 2 was tested
on the real keyboard for reading, temporary changes, and saving the keys.** That firmware was flashed
on 2026-12-04. The app then read the real keyboard: protocol 2, firmware 2.0, everything equal to
the factory values in 1.1 s, STATUS clean, and no slow reply in 100 rounds (0.1 s at most). The
8 effects, the new layers, colors, and media and repeat macros were then written for a moment,
read back and undone, with STATUS right at every step (macros 0.6 s, undoing 1.3 s). With the
keys only: saving took 0.6 s, the key stayed after a restart, the reset took 1.0 s, and the
keyboard was back and read 5 seconds after each restart, equal to the start. On the same
day the user confirmed by hand, with protocol 2: normal typing, the 8 effects with no flicker, the
colors of WASD, A on Caps Lock, Mute on Fn 2 + A, a repeating volume macro, and undoing. Not done
with protocol 2: SAVE and RESET of lights, colors and macros, and NUMBER.

- USB protocol (the contract): [redragon-k552-app.md](https://github.com/Scrollog/redragon-k552-smk-firmware/blob/main/docs/keyboards/redragon-k552-app.md)
- Firmware changes wanted later: [firmware-v2.md](firmware-v2.md)

**On the real keyboard, every command has been tested** (SAVE and RESET with the keys only).
On 2026-12-03 INFO answered in about 10-60 ms, with SignalRGB open: protocol 1, firmware 1.0,
and the expected sizes. The app then read everything in about 2.3 s: factory values in all four
regions. Every temporary change was read back and undone.

## 1. Scope

| First version | Later |
|---|---|
| Change keys on the normal and Fn layers | Record a macro by typing |
| Effect, solid color, brightness, speed, LEDs on/off | Turn text into a macro |
| One color per key | Change profile when a program opens |
| Build macros step by step (16 macros) | Tray icon, start with Windows |
| Profiles on the PC, import and export | Animated effects made by the PC (live colors) |
| Save to keyboard, factory reset, restart | Linux |
| Detect connect and disconnect | More languages |
| Portuguese and English | More than 16 macros or 480 bytes |

## 2. Layers

```
Screens (Svelte) <-> Tauri commands and events <-> Core rules (Rust) <-> Device thread <-> Keyboard
```

| Layer | Job | Choice |
|---|---|---|
| Screens | Draw the keyboard, take clicks | Svelte 5, TypeScript, Vite, SVG. Small and little code |
| Bridge | Pass requests and events | Tauri 2. Types generated from Rust with `ts-rs` |
| Core | State, rules, encoding, profiles | Rust crate with no Tauri and no USB, so it is easy to test |
| Device thread | One request at a time | Rust thread that owns the open device |
| Transport | Send and receive 32-byte packets | A Rust trait: real keyboard (`hidapi`) or simulator |

The Rust side owns the truth. Screens only ask for changes and show the result. Rust
returns error codes, not text, so every message can be translated.

### Finding the keyboard

1. List devices with VID `0x1209`, PID `0x5552`, usage page `0xFF55`, usage `1`.
   The NuPhy Air60 has the same VID and PID, so they are not enough.
2. Send INFO.
3. Accept only protocol versions 1 and 2, with sizes that match the layout: 6 rows,
   17 columns, keymap = layers x 204, colors = 306. Version 2 must also say the model `K552`.
4. If anything differs, show "not supported" and send nothing else.

While disconnected, the app looks for the keyboard every 2 seconds. While connected, a
read or write error means it was unplugged.

If more than one compatible keyboard is found, the app asks which one to use.

### Tauri commands and events

| Commands | Events |
|---|---|
| get state, connect, refresh | connected, disconnected |
| set keys, set colors, set macros, set lights | state changed |
| save, discard, factory reset, restart | operation progress |
| list, load, store, delete, import, export profiles | warning (SignalRGB open, Fn changed lights) |

## 3. Data

### Keys

The layout file lists each of the 89 real keys: name, position on the screen, size,
printed label and a list of **cells**. A cell is the electrical row and column.

- The matrix has 102 cells. Some have no key, and some repeat a key.
- It is unknown which of the two cells is the real Esc, and only a code comment says Up is
  at `(4,14)`. So Esc uses cells `(0,0)` and `(0,1)`, and Up uses `(4,14)`, `(4,15)` and
  `(4,16)`. The app changes all cells of a key together. This also covers the LED.
- The `\|` key is at column 11 of row 4, but sits next to left Shift on the screen.
- Cells that are not a real key are left as they are: `(2,13)`, `(3,14)` to `(3,16)`,
  and row 5 columns 3, 4, 6, 7, 11, 12.

| Row | Key sizes, left to right (1 = a letter key). To confirm on the keyboard |
|---|---|
| 0 | Esc, F1 to F12, PrtSc, ScrLk, Pause: all 1 |
| 1 | 13 keys of 1, Backspace 2 |
| 2 | Tab 1.5, 12 keys of 1, upper part of Enter |
| 3 | Caps 1.75, 12 keys of 1, Enter (ISO shape) |
| 4 | Shift 1.25, `\|` 1, ten keys of 1, `/?` 1, Shift 1.75 |
| 5 | Ctrl, Win, Alt 1.25 each, Space 6.25, AltGr, Fn, Menu, Ctrl 1.25 each |

Navigation keys and arrows are on the right, 1 each.

### State

| Copy | Meaning |
|---|---|
| `snapshot` | What was read on connect. "Discard" goes back to it. It is replaced after a successful save or factory reset. Light changes made with Fn keys update it too |
| `device` | What the app believes is in the keyboard now |
| `draft` | What the user sees and edits |

Unsaved changes = `device` differs from `snapshot`. On protocol 1 the keyboard cannot
tell if its own temporary data is saved. If another app changed something earlier, this
app cannot know. On protocol 2 the Device screen shows what the keyboard says is not saved.

### Profiles and backups

- One JSON file per profile in the app data folder, with a format version, keyboard
  model, keymap, colors, macros and lights. Unknown versions are refused.
- A backup is made on the first connection and before every factory reset. It is stored
  by date and never overwritten. It also keeps the raw bytes of each region.
- The profile only stores text and numbers; it is never run as code.
- Import checks everything first and **shows the macros** before applying, because a macro
  can type commands.
- Imports over 1 MB are refused. An import is only stored in the list, after the connected
  keyboard's rules accept it. Applying is another step, which shows what changes.
- A backup made with 2 layers fits a keyboard with 4: the others become empty. A profile
  leaves the layers that it does not mention as they are. A file with 4 layers is refused on a
  keyboard with 2.
- A keyboard with a number has its own first backup, and the changes kept when its cable was
  pulled are offered only to it.
- A backup can be applied too. The reserved settings bytes stay as they are.
- The screens name a file only by its entry in the list, never by a path. The Windows file
  windows are opened by the Rust side, so the screens need no file permission.

### Languages

All screen text lives in `src/i18n/<language>.json`: Portuguese (`pt-BR`) and English (`en`).
The app uses the first Windows language it has (any `pt` gives Portuguese, any `en` gives
English), and English for any other. Device → Language can pick one instead; the choice is kept
in the window's local storage, and the screens reload in the new language.

Tests fail if a text is missing in a language, or if its blanks (such as `{n}`) differ. The
screen tests always run in Portuguese (`src/test-setup.ts`). Adding a language means adding
its file to `src/i18n/index.ts`. Key labels follow the keyboard layout, not the screen
language.

## 4. Protocol rules

### Every request

- One request at a time. Wait up to 2 seconds. Ignore replies with another `cmd` or `seq`.
- Empty old replies from the queue before sending. Start `seq` at a random number.
- READ and INFO: retry up to 2 times.
- WRITE: after a timeout, read back first and repeat only if needed.
- SAVE: after a timeout, read back first. Repeat once only if the data is right. The
  firmware skips the flash write when nothing changed.
- RESET: never repeat by itself. Read back and show the result.
- STATUS: retry up to 2 times. Asked on connect, after a save or reset, and every 2 seconds
  while the Lights or Device screen is open.
- NUMBER: only when the person asks, only if there is none, and never repeated by itself. INFO
  confirms it.
- RESTART: no reply is expected. Wait up to 10 seconds for the keyboard to come back.

### Writing

| Rule | Why |
|---|---|
| WRITE only what changed | Faster and safer |
| Send 24 bytes at most, not 25 | Never cuts a key code (2 bytes) or a color (3 bytes) in half |
| Read back what was written | Confirms it arrived |
| Macros: check all, write the whole region, then SAVE | Required by the protocol |
| Each macro ends with `0`, and all 16 are always present | Keeps macro numbers right |
| Brightness 31 to 255, speed 1 to 16, effect within INFO | The firmware does not limit brightness |
| Never write settings bytes 3 to 5 | Reserved |
| Only write key codes from the protocol list | Unknown codes read from the keyboard are kept and shown as "unknown" |
| Never use `0x0001` (layer below) on layer 0 | There is no layer below |

Protocol 2 adds media keys (step `5`) and the repeat mode (step `6`, only first, modes 1 and
2). Both are refused on protocol 1, also in imported files.

The macro region has 480 bytes, but 16 are end marks. That leaves **232 steps** for all
macros together. A macro may hold at most 8 keys at once.

### Fn key

- The other layers (protocol 2) open with Fn 2 (`0x5222`) and Fn 3 (`0x5223`), which may be
  missing. The app says when no key opens a layer.
- At least one real key on layer 0 must be Fn (`0x5221`). Every write and import checks it.
- When Fn moves, write the new Fn first and remove the old one after.
- The firmware ignores layer 1 at the Fn position, so the app locks that key there.

### Saving

- WRITE is temporary. SAVE happens only when the user clicks Save.
- Save only the changed regions, after reading them back and comparing.
- Factory reset and restart ask for confirmation. Reset says exactly what is erased.
  Restart warns that unsaved changes are lost.
- **Fn light keys:** about 2 seconds after one is used, protocol 1 saves all settings. This
  includes settings the app was only testing, and the app says so. Protocol 2 saves only what
  the key changed.
- While a screen shows lights, settings are read again every 2 seconds to follow the Fn
  keys. If the user is moving a slider, the app waits.

### Closing and restarting

- Closing waits for what is being written, for at most 10 seconds. Then it asks about unsaved
  changes: save, undo, or leave as it is.
- "Save all" stores every region, for what was changed before the app was opened. The firmware
  skips the flash of what is already there.
- A factory reset erases only the chosen regions, and is refused if the backup cannot be made.
- After a restart the app waits 2 seconds before searching, and up to 10 for the keyboard.

### Recovery help

The app explains: plug in the cable while holding **Backspace**. This restores the
factory defaults and erases saved settings, keys, colors and macros. Then load the backup.

## 5. SignalRGB

- The first version **never sends live colors** (report 8). It does not compete with
  SignalRGB and the limit of about 12 frames per second does not apply.
- Per-key colors are written to region 2 and shown with effect 4.
- Each color change sends only the changed keys. While dragging, changes are grouped to at
  most 10 per second.
- If SignalRGB is open, its colors cover the app's. The app warns, but does not block.
  Detection uses the program name (`SignalRgb.exe`), so it is only a hint. On protocol 2
  the keyboard itself says when a program is sending colors.
- About 4 seconds after SignalRGB stops, all LEDs go dark and stay dark (firmware v2 flashed
  late on 2026-12-04; older builds showed the keyboard's own effect again). New PC colors, an Fn
  light key, a change of light settings from the app, or a restart bring them back. STATUS does
  not say when the LEDs are dark this way, so the Keys screen still draws the effect.
- While the PC sleeps with USB power on, all LEDs are dark.
- Live colors, if added later, are off by default and refused while SignalRGB is sending.

## 6. Errors, safety and tests

| Problem | What the app does |
|---|---|
| No reply | Follows the rules above, then shows "keyboard not answering" |
| Unplugged | Keeps the draft. On return, reads everything and asks whether to reapply |
| Keyboard refuses a value (status 2) | Shows the error and reads the region again |
| Read back differs | Stops, shows which region, does not save |
| App closes with unsaved changes | Asks: save, discard or leave temporary |
| App opened twice | Brings the first window to the front |
| Wireless switch position | Explains that the keyboard does not type over USB there |

Security: no network access, strict content policy, and only the needed Tauri permissions.

| Test | What it covers | When |
|---|---|---|
| Core unit tests | Encoding, macros, Fn rule, chunks, profiles | Always |
| Simulator | Same 32-byte protocol, temporary and saved memory, lost replies, wrong `seq`, unplug | Always |
| Screen tests | Screens with a fake backend | Always |
| Firmware emulator | A small bridge to `smk/tools/emulador_k552`; checks the simulator against the real firmware | By hand, before a release |
| Real keyboard | Short checklist, each step approved by the user | At steps 2 and 10 |

On 2026-12-04 the emulator check passed with the protocol 1 build (`smk/build_redragon-k552`), in
about 2 minutes: 364 requests had the same answer in the firmware and in the simulator, and
remapped keys, a macro, undo, save, restart and factory reset did what the app expects. One
request was lost and repeated: the known fault of protocol 1.

On the same day it passed with the protocol 2 build (`smk/build_k552_v2`): 379 requests with the
same answer and none lost, and also the other layers, media and repeat in macros, the new
effects, STATUS, the number, and the Fn light keys. `K552_BUILD` chooses the build.

The real keyboard list is in [keyboard-checklist.md](keyboard-checklist.md).

The installer must not hold the name of the Windows user, which Rust keeps in source paths.
`scripts/installer.mjs` replaces those paths and checks the result. Built on
2026-12-04 (2.3 MB): the unpacked contents hold no user name, e-mail, computer name or project
path, and the built program opens on the real keyboard. The installer itself has not been run.
It is not signed, so Windows may warn before running it.

The emulator is slow, so it is never part of the normal tests. The bridge lives here and
does not change `smk`.

## 7. Screens and folders

| Screen | Content |
|---|---|
| Keys | Keyboard drawing, layer choice, list of actions |
| Lights | Effect, color, brightness, speed, on/off, color per key |
| Macros | 16 macros, steps, space used |
| Profiles | Load, store, import, export, backups |
| Device | Version, connection, restart, factory reset, recovery help |

The side menu chooses the screen and shows the connection. While there are unsaved changes,
the top bar shows Save and Discard.

Look: shades of gray like Claude Desktop, with the top bar in the same color as the
background. Settings are lists with the name on the left and the control on the right.
Animations are short, made with CSS, and off when Windows asks for less motion.

```
k552-app/
  docs/              this design
  crates/k552-core/  protocol, layout, rules, profiles, simulator
  crates/k552-usb/   hidapi transport, and the INFO example
  src-tauri/         Tauri commands, device thread
  src/               Svelte screens
    i18n/            screen texts
  tests/emulator/    bridge to the firmware emulator
```

## 8. Build order

1. `k552-core`: protocol, layout, rules and simulator, with tests. No screens.
2. A tiny program that sends **INFO only** to the real keyboard. Needs the user's approval.
   It also confirms this PC reaches the right device.
3. Connection, keyboard drawing and reading everything. First backup.
4. Lights.
5. Keys and Fn layer.
6. Color per key.
7. Macros.
8. Profiles, import and export.
9. Save, discard, reset, restart.
10. Emulator check, real keyboard checklist, installer.
11. New firmware features (below).

The new firmware can be made in another session any time after step 2 succeeds.

## 9. Firmware limits

| Limit today | Decision |
|---|---|
| 2 layers | 4 layers in firmware v2 |
| 5 effects | More effects in firmware v2 |
| Macros play once | Repeat modes in firmware v2 |
| Macros cannot use media keys | Firmware v2 |
| Keyboard does not say what is unsaved, if the PC is sending colors, or if the Windows key is locked | Firmware v2 |
| No model or own number | Firmware v2 |
| Fn light keys also save what the app is testing | Firmware v2 |
| 16 macros, 480 bytes in total | **Kept for now** |
| LED frames ignored for 18 s after power up | A counting mistake in the firmware. The next v2 build waits about 1 s (not flashed yet) |
| About 12 color frames per second | Kept. Not needed |
| VID and PID shared with the Air60 | Kept. The model in INFO is enough |

The app supports protocols 1 and 2, and hides what the keyboard does not have.

## 10. Still to confirm on the real keyboard

- SAVE and RESET of lights, colors and macros. With the keys, on 2026-12-04, saving took 0.9 s,
  a saved key survived a restart, and the reset brought the factory keys back. The keyboard was
  back and fully read 3 to 4 seconds after each restart.
- Writing the macros takes about 2 seconds, because the whole region is written and read back.
  Closing the app waits for it.
- A restart asked from the app's own screen (the test used a small program).
- Unplugging and plugging the cable with the app open.
- Which cell is the real Esc, and which is the real Up.
- The key sizes in the drawing.
- What the app sees when the switch is in the wireless position.
