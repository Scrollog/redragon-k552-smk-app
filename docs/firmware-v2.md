# Firmware v2: request list

Changes wanted in the K552 firmware (`smk`), to be made **in one single flash**.

**Status: made, built, tested in the emulator, and flashed on 2026-12-04 (read back and equal to
the file). The user tried the main functions on the
real keyboard, and they work; the complete checklist is not reported yet.** The exact protocol, approved by the user, is in
[redragon-k552-app.md](https://github.com/Scrollog/redragon-k552-smk-firmware/blob/main/docs/keyboards/redragon-k552-app.md),
in the [firmware repository](https://github.com/Scrollog/redragon-k552-smk-firmware) (merged into main on 2026-12-04). The build is in
`smk/build_k552_v2`.

## Room used

| Memory | v1 | v2 | Limit | Free |
|---|---|---|---|---|
| Program | 24,971 bytes | 28,283 | 57,856 | 29,573 |
| External RAM | 3,072 bytes | 3,716 | 4,096 | 380 |
| Internal RAM | full | full | | 0 |

## Changes

| # | Change | How it was made |
|---|---|---|
| 1 | Model in INFO | `K552` in INFO bytes 16 to 19 |
| 2 | Own number per keyboard | Command 8; shown in INFO bytes 20 to 23 |
| 3 | Status command | Command 7 |
| 4 | Media keys in macros | Macro step `5` |
| 5 | Macro modes | Macro step `6`, first in the macro. Once stays the default |
| 6 | 4 layers | Keymap of 816 bytes. Fn codes `0x5221` to `0x5223` |
| 7 | More effects | 5 breathing, 6 wave, 7 reaction to key press |
| 8 | Fn light keys save only what they change | A saved copy of the settings, apart from the live one |

Added later, on request: the Caps Lock and Scroll Lock LEDs are dark while those are off,
and the Windows key LED is dark while that key is locked. This works in every effect and with SignalRGB
colors. INFO and STATUS did not change.

Also changed: when the PC stops sending colors, the lights go dark after ~4 s and stay
dark, instead of showing the keyboard's own effect. A Fn light key, a WRITE to region 0
or new PC colors bring them back. While the PC is asleep (USB suspend) all lights are dark.

Also changed: PC colors (SignalRGB) are accepted about 1 s after power up instead of 18 s.
The 18 s came from a counting mistake (4,000 full scans of ~4.5 ms, meant as ~4 s).

Also fixed: a request sent in the instant after a reply could be lost (already in v1).

**Not wanted now:** more than 16 macros, or more macro space.

## Care needed

- Protocol version becomes 2. New key codes only at the end of the list.
- One flash record holds at most 506 bytes, so the 816-byte keymap uses two sectors
  (`0xEA00` and `0xE400`). The number is at `0xE200`, which is now the linker limit. Never
  erase the sector at `0xEFFC`.
- Number 2 must survive factory reset. The PC backup covers the rest.
- A macro in "repeat" or "on/off" mode must always be possible to stop, and must release
  every key when it stops, when the cable is plugged again, or when macros are rewritten.
- New variables go in `__xdata`. No new math in interrupts, because of the earlier ghost
  keys. Check ghost keys and LED flicker on the real keyboard.
- Keep holding Backspace at plug-in as the recovery.
- Flashing erases what was saved. Make a backup with the app first.

## Done when

- [x] The emulator tests pass, with new ones for each change (`test_v2.py`).
- [x] It is flashed once.
- [ ] The real keyboard checklist passes.
