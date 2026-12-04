// Names of the key codes, as printed on an ABNT2 keyboard.
import { t, tOr, type TextKey } from "../i18n";
import actions from "./actions.json";
import type { Step } from "./bindings/Step";

const plain = new Map<number, string>();

function range(first: number, names: string[]) {
  names.forEach((name, i) => plain.set(first + i, name));
}

range(0x04, [..."ABCDEFGHIJKLMNOPQRSTUVWXYZ"]);
range(0x1e, [..."1234567890"]);
range(0x28, ["Enter", "Esc", "Backspace", "Tab"]);
range(0x2d, ["-", "=", "´", "[", "]", "]", "Ç", "~", "'", ",", ".", ";", "Caps"]);
range(0x3a, Array.from({ length: 12 }, (_, i) => `F${i + 1}`));
range(0x46, ["PrtSc", "ScrLk", "Pause", "Ins", "Home", "PgUp", "Del", "End", "PgDn", "→", "←", "↓", "↑", "NumLk"]);
range(0x54, ["Num /", "Num *", "Num −", "Num +", "Num Enter"]);
range(0x59, [..."1234567890."].map((n) => `Num ${n}`));
range(0x64, ["\\", "Menu"]);
range(0x68, Array.from({ length: 12 }, (_, i) => `F${i + 13}`));
range(0x87, ["/"]);
range(0xe0, ["Ctrl", "Shift", "Alt", "Win", "Ctrl →", "Shift →", "AltGr", "Win →"]);

const named = new Map<number, string>([
  [0xa8, "mute"],
  [0xa9, "volume_up"],
  [0xaa, "volume_down"],
  [0xab, "next"],
  [0xac, "previous"],
  [0xad, "stop"],
  [0xae, "play"],
  [0xaf, "player"],
  [0xb1, "mail"],
  [0xb2, "calculator"],
  [0xb3, "explorer"],
  [0xb5, "browser"],
  [0x7e44, "effect_next"],
  [0x7e45, "effect_previous"],
  [0x7e46, "brightness_up"],
  [0x7e47, "brightness_down"],
  [0x7e48, "faster"],
  [0x7e49, "slower"],
  [0x7e4d, "lights"],
  [0x7e4e, "win_lock"],
  [0x7e4f, "restart"],
]);

/** What the screen offers, in groups. A Rust test checks every code. */
export const actionGroups: ActionGroup[] = actions;

export interface ActionGroup {
  id: string;
  codes: number[];
}

const regular = (code: number) => (code >= 0x04 && code <= 0xa4) || (code >= 0xe0 && code <= 0xe7);

const media = (code: number) => code >= 0xa8 && code <= 0xb5;

/** What a macro can press as a media key (protocol 2). */
export const mediaGroups: ActionGroup[] = actionGroups.filter((g) => g.codes.every(media));

/** What a macro can press. */
export const macroGroups: ActionGroup[] = actionGroups.filter((g) => g.codes.every(regular));

const MACRO_0 = 0x7e50;
const MACRO_LAST = 0x7e5f;
export const TRANSPARENT = 0x0001;
export const FN = 0x5221;
export const FN_LAST = 0x5223;

/** Fn, Fn 2 or Fn 3. */
export const isFn = (code: number) => code >= FN && code <= FN_LAST;

/** The layer that this Fn key opens. */
export const fnLayer = (code: number) => code - FN + 1;

function hex(code: number): string {
  return "0x" + code.toString(16).toUpperCase().padStart(4, "0");
}

/** A macro step in few characters. */
export function stepText(step: Step): string {
  if (step.do === "wait") return t("macro.ms", { n: step.value * 10 });
  if (step.do === "repeat") return tOr(`step.repeat.${step.value}`, t("step.repeat.other"));
  if (step.do === "tap" || step.do === "media") return codeName(step.value);
  return t(step.do === "down" ? "step.down" : "step.up", { key: codeName(step.value) });
}

export const macroCode = (index: number) => MACRO_0 + index;

export const layerName = (n: number) => tOr(`keys.layer.${n}`, t("keys.layer.other", { n: n + 1 }));

const fnName = (code: number) => (code === FN ? t("code.fn") : t("code.fn.other", { n: fnLayer(code) }));

/** Full name, for lists and details. */
export function codeName(code: number): string {
  if (code === 0) return t("code.none");
  if (code === TRANSPARENT) return t("code.transparent");
  if (isFn(code)) return fnName(code);
  if (code === 0x2c) return t("code.space");
  if (code >= MACRO_0 && code <= MACRO_LAST) return t("code.macro", { n: code - MACRO_0 + 1 });
  const name = named.get(code);
  if (name) return t(`code.${name}` as TextKey);
  return plain.get(code) ?? t("code.unknown", { code: hex(code) });
}

/** Short name, to fit on the drawing. */
export function codeCap(code: number): string {
  if (code === 0 || code === TRANSPARENT || code === 0x2c) return "";
  if (code >= MACRO_0 && code <= MACRO_LAST) return t("cap.macro", { n: code - MACRO_0 + 1 });
  const name = named.get(code);
  if (name) return t(`cap.${name}` as TextKey);
  if (isFn(code)) return fnName(code);
  return plain.get(code) ?? hex(code);
}
