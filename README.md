# Redragon K552 SMK app

A Windows desktop app to set up the **Redragon K552 ABNT2** keyboard running the SMK firmware.
Change what each key does, the lights, the color of each key and the macros, without a driver.

> **Firmware:** this app needs the keyboard to run the SMK firmware from
> [redragon-k552-smk-firmware](https://github.com/Scrollog/redragon-k552-smk-firmware). That repository has the firmware, how to flash it, and
> the USB protocol the app uses.

![Keys screen](docs/screenshots/keys.png)

## What it does

- **Keys:** give any key another function, on the normal layer and on up to three Fn layers.
  Media keys, programs, light keys and macros are included.
- **Lights:** 8 effects (radial, horizontal, vertical, single color, one color per key,
  breathing, wave, on key press), with brightness, speed and color. Only the settings the effect
  uses are shown.
- **Color of each key:** paint keys one by one, by dragging the mouse, or in groups (letters,
  F1 to F12, WASD and more).
- **Macros:** 16 macros built step by step: press, hold, release, wait, and media keys. A macro
  can play once, repeat while its key is held, or repeat until it is pressed again.
- **Profiles:** store what is in the app as a profile on the PC, open it later, export it to a
  file and import it on another PC.
- **Safe changes:** every change is temporary until you click Save. Undo all puts everything
  back. The app makes a backup of the keyboard the first time it connects.
- **Device:** firmware version, Windows key lock, restart, factory reset, and the screen
  language (Portuguese or English, the same as Windows by default).

The Keys screen also shows the current light effect, a padlock on the Windows key when it is
locked, and a green dot on Caps Lock and Scroll Lock when they are on.

| Lights | Color of each key |
|---|---|
| ![Lights screen](docs/screenshots/lights.png) | ![Color of each key](docs/screenshots/colors.png) |
| **Macros** | **Profiles** |
| ![Macros screen](docs/screenshots/macros.png) | ![Profiles screen](docs/screenshots/profiles.png) |

![Device screen](docs/screenshots/device.png)

## What you need

- A Redragon K552 ABNT2 with the [SMK firmware](https://github.com/Scrollog/redragon-k552-smk-firmware). Firmware 1 works; firmware 2 adds the Fn 2 and
  Fn 3 layers, three more effects, macro modes, media keys in macros and the keyboard status.
- The USB cable, with the keyboard switch on USB (not wireless).
- Windows 10 or 11.

If the keyboard ever gets stuck, unplug it and plug it in again while holding Backspace: it goes
back to the factory state.

## Install

There is no download yet. To make the installer, see [Development](#development) and run
`npm run installer`. It is written to `target/installer/release/bundle/nsis/`.

## Development

Needs Node.js, Rust and the [Tauri requirements for Windows](https://tauri.app/start/prerequisites/).

| Command | Use |
|---|---|
| `npm install` | first time only |
| `npm run tauri dev` | open the app |
| `npm run dev` | work on the screens in a browser, with sample data (add `?v2` for firmware 2) |
| `cargo test` | Rust tests; also generates the TypeScript types |
| `npm test` | screen tests |
| `npm run check` | check the types |
| `npm run installer` | make the Windows installer |
| `npm run screenshots` | retake the README screenshots (with `npm run dev` running) |
| `cargo test -p k552-core --test emulator -- --ignored --nocapture` | check against the firmware emulator (slow, needs the `smk` folder next to this one) |

With `K552_SIM=1`, a development build uses a simulated keyboard (`K552_SIM=2`: firmware 2).

### Layout

| Folder | What is in it |
|---|---|
| `crates/k552-core` | protocol, keymap, colors, macros and profiles, with no USB |
| `crates/k552-usb` | talks to the keyboard over USB HID |
| `src-tauri` | the desktop app: window, background worker, files on the PC |
| `src` | the screens (Svelte), texts in `src/i18n` |
| `tests/emulator` | bridge to the firmware emulator of the `smk` folder |
| `scripts` | installer and screenshots |
| `docs` | design, firmware notes and the real keyboard checklist |

### Docs

- [Design](docs/design.md): how the app works, the protocol rules and the decisions.
- [Firmware 2](docs/firmware-v2.md): what changed in the firmware for this app.
- [Real keyboard checklist](docs/keyboard-checklist.md): what to try by hand before a release.
