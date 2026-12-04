// The only file that talks to the Rust side.
import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import type { AppState } from "./bindings/AppState";
import type { Choice } from "./bindings/Choice";
import type { Failure } from "./bindings/Failure";
import type { Files } from "./bindings/Files";
import type { Key } from "./bindings/Key";
import type { Lights } from "./bindings/Lights";
import type { Preview } from "./bindings/Preview";
import type { Step } from "./bindings/Step";

/** Keys that Windows switches on and off. */
export interface ToggleKeys {
  caps: boolean;
  scroll: boolean;
}

export type WindowAction = "minimize" | "toggleMaximize" | "close";

export interface Backend {
  layout(): Promise<Key[]>;
  /** What each key does from the factory, per layer. */
  factory(): Promise<Record<string, number>[]>;
  state(): Promise<AppState>;
  onState(callback: (state: AppState) => void): Promise<() => void>;
  chooseDevice(id: string): Promise<void>;
  reload(): Promise<void>;
  watchLights(on: boolean): Promise<void>;
  /** The calls below reject with a `Failure`. */
  setLights(lights: Lights): Promise<void>;
  setKey(layer: number, key: string, code: number): Promise<void>;
  swapKeys(layer: number, a: string, b: string): Promise<void>;
  /** Key name to `#RRGGBB`. Also turns on the "one color per key" effect. */
  setColors(colors: Record<string, string>): Promise<void>;
  /** All the macros, in order. */
  setMacros(macros: Step[][]): Promise<void>;
  /** Permanent. `all` also stores what was changed before this session. */
  save(all: boolean): Promise<void>;
  /** The bits of the mask: lights, keys, colors, macros. A backup is made first. */
  factoryReset(mask: number): Promise<void>;
  /** Permanent. Protocol 2. */
  giveNumber(): Promise<void>;
  restart(): Promise<void>;
  /** Closes the app and leaves the keyboard as it is. */
  quit(): Promise<void>;
  /** The app wants to close, and there are unsaved changes. */
  onAskClose(callback: () => void): Promise<() => void>;
  listFiles(): Promise<Files>;
  /** What opening a file would change. */
  previewFile(choice: Choice): Promise<Preview>;
  loadFile(choice: Choice): Promise<void>;
  addProfile(name: string): Promise<void>;
  replaceProfile(file: string): Promise<void>;
  removeProfile(file: string): Promise<void>;
  addBackup(): Promise<void>;
  /** Asks for a file; the new file in the list, or `null` if the person gave up. */
  importProfile(): Promise<string | null>;
  /** Asks where; whether the file was written. */
  exportProfile(file: string): Promise<boolean>;
  discard(): Promise<void>;
  restore(wanted: boolean): Promise<void>;
  signalrgbOpen(): Promise<boolean>;
  /** Windows keeps this state, not the keyboard. */
  /** Caps Lock and Scroll Lock, as Windows has them. */
  toggleKeys(): Promise<ToggleKeys>;
  window(action: WindowAction): Promise<void>;
}

export const tauriBackend: Backend = {
  layout: () => invoke("get_layout"),
  factory: () => invoke("get_factory"),
  state: () => invoke("get_state"),
  onState: (callback) => listen<AppState>("state", (event) => callback(event.payload)),
  chooseDevice: (id) => invoke("choose_device", { id }),
  reload: () => invoke("reload"),
  watchLights: (on) => invoke("watch_lights", { on }),
  setLights: (lights) => invoke("set_lights", { lights }),
  setKey: (layer, key, code) => invoke("set_key", { layer, key, code }),
  swapKeys: (layer, a, b) => invoke("swap_keys", { layer, a, b }),
  setColors: (colors) => invoke("set_colors", { colors }),
  setMacros: (macros) => invoke("set_macros", { macros }),
  save: (all) => invoke("save", { all }),
  factoryReset: (mask) => invoke("factory_reset", { mask }),
  giveNumber: () => invoke("give_number"),
  restart: () => invoke("restart"),
  quit: () => invoke("quit"),
  onAskClose: (callback) => listen("ask_close", () => callback()),
  listFiles: () => invoke("list_files"),
  previewFile: (choice) => invoke("preview_file", { choice }),
  loadFile: (choice) => invoke("load_file", { choice }),
  addProfile: (name) => invoke("add_profile", { name }),
  replaceProfile: (file) => invoke("replace_profile", { file }),
  removeProfile: (file) => invoke("remove_profile", { file }),
  addBackup: () => invoke("add_backup"),
  importProfile: () => invoke("import_profile"),
  exportProfile: (file) => invoke("export_profile", { file }),
  discard: () => invoke("discard"),
  restore: (wanted) => invoke("restore", { wanted }),
  signalrgbOpen: () => invoke("signalrgb_open"),
  toggleKeys: () => invoke("toggle_keys"),
  window: (action) => getCurrentWindow()[action](),
};

export function asFailure(error: unknown): Failure {
  if (typeof error === "object" && error !== null && "code" in error && "detail" in error) return error as Failure;
  return { code: "unknown", detail: String(error) };
}

/** In a plain browser there is no Rust side: development only. */
export async function pickBackend(): Promise<Backend> {
  if (import.meta.env.DEV && !isTauri()) {
    // `?v2` shows firmware 2, with the Windows key locked and Caps Lock and Scroll Lock on
    const { fakeBackend, sampleStateV2 } = await import("./fake");
    if (!location.search.includes("v2")) return fakeBackend();
    if (sampleStateV2.status !== "connected") throw new Error("sample");
    const status = { unsaved: 0, pc_colors: false, win_locked: true };
    const fake = fakeBackend({ ...sampleStateV2, keyboard: { ...sampleStateV2.keyboard, status } });
    fake.toggles = { caps: true, scroll: true };
    return fake;
  }
  return tauriBackend;
}
