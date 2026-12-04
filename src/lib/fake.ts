// Fake Rust side, for tests and for working on the screens in a browser.
import type { Backend, ToggleKeys } from "./backend";
import type { AppState } from "./bindings/AppState";
import type { Failure } from "./bindings/Failure";
import type { Files } from "./bindings/Files";
import type { Key } from "./bindings/Key";
import type { Keyboard } from "./bindings/Keyboard";
import type { Preview } from "./bindings/Preview";
import sample from "./sample.json";

export const sampleLayout = sample.layout as Key[];
export const sampleFactory = sample.factory as Record<string, number>[];
export const sampleState = sample.state as AppState;
/** Protocol 2. */
export const sampleStateV2 = sample.stateV2 as AppState;

export interface FakeBackend extends Backend {
  calls: string[];
  signalrgb: boolean;
  toggles: ToggleKeys;
  fail: Failure | null;
  emit(state: AppState): void;
  askClose(): void;
}

export function fakeBackend(initial: AppState = sampleState): FakeBackend {
  let callback: ((state: AppState) => void) | undefined;
  let state = initial;
  const calls: string[] = [];
  let files: Files = {
    profiles: [{ file: "profile-jogos.json", name: "Jogos" }],
    backups: [{ file: "backup-1.json", created: "2026-12-04T02-25-54Z" }],
  };
  const preview: Preview = {
    keys: 2,
    colors: 0,
    lights: true,
    macros: true,
    all_macros: [[{ do: "down", value: 0xe3 }, { do: "tap", value: 0x15 }, { do: "up", value: 0xe3 }, { do: "wait", value: 5 }], []],
  };
  const act = async (call: string) => {
    calls.push(call);
    if (fake.fail) throw fake.fail;
  };
  const change = (edit: (k: Keyboard) => Keyboard) => {
    if (state.status !== "connected") return;
    state = { status: "connected", keyboard: edit(state.keyboard) };
    callback?.(state);
  };
  const fake: FakeBackend = {
    calls,
    signalrgb: false,
    toggles: { caps: false, scroll: false },
    fail: null,
    askClose: () => {},
    emit(next) {
      state = next;
      callback?.(next);
    },
    layout: async () => sampleLayout,
    factory: async () => sampleFactory,
    state: async () => state,
    onState: async (cb) => {
      callback = cb;
      return () => (callback = undefined);
    },
    chooseDevice: async (id) => void calls.push(`choose ${id}`),
    reload: async () => void calls.push("reload"),
    watchLights: async (on) => void calls.push(`watch ${on}`),
    setLights: async (lights) => {
      calls.push(`lights ${JSON.stringify(lights)}`);
      if (fake.fail) throw fake.fail;
      change((k) => ({ ...k, lights, unsaved: true }));
    },
    setKey: async (layer, key, code) => {
      calls.push(`key ${layer} ${key} ${code}`);
      if (fake.fail) throw fake.fail;
      change((k) => ({ ...k, unsaved: true, layers: k.layers.map((l, i) => (i === layer ? { ...l, [key]: code } : l)) }));
    },
    swapKeys: async (layer, a, b) => {
      calls.push(`swap ${layer} ${a} ${b}`);
      change((k) => ({
        ...k,
        unsaved: true,
        layers: k.layers.map((l, i) => (i === layer ? { ...l, [a]: l[b], [b]: l[a] } : l)),
      }));
    },
    setColors: async (colors) => {
      calls.push(`colors ${JSON.stringify(colors)}`);
      if (fake.fail) throw fake.fail;
      change((k) => ({ ...k, unsaved: true, lights: { ...k.lights, effect: 4 }, colors: { ...k.colors, ...colors } }));
    },
    setMacros: async (macros) => {
      calls.push(`macros ${JSON.stringify(macros)}`);
      if (fake.fail) throw fake.fail;
      change((k) => ({ ...k, unsaved: true, macros: Array.from({ length: 16 }, (_, n) => macros[n] ?? []) }));
    },
    save: async (all) => {
      await act(`save ${all}`);
      change((k) => ({ ...k, unsaved: false }));
    },
    factoryReset: (mask) => act(`reset ${mask}`),
    giveNumber: async () => {
      await act("number");
      change((k) => ({ ...k, number: "0A1B2C3D" }));
    },
    restart: async () => {
      await act("restart");
      fake.emit({ status: "restarting" });
    },
    quit: () => act("quit"),
    onAskClose: async (cb) => {
      fake.askClose = cb;
      return () => {};
    },
    listFiles: async () => files,
    previewFile: async (choice) => {
      await act(`preview ${choice.kind} ${choice.file}`);
      return preview;
    },
    loadFile: async (choice) => {
      await act(`load ${choice.kind} ${choice.file}`);
      change((k) => ({ ...k, unsaved: true }));
    },
    addProfile: async (name) => {
      await act(`add ${name}`);
      files = { ...files, profiles: [...files.profiles, { file: `profile-${name}.json`, name }] };
    },
    replaceProfile: (file) => act(`replace ${file}`),
    removeProfile: async (file) => {
      await act(`remove ${file}`);
      files = { ...files, profiles: files.profiles.filter((p) => p.file !== file) };
    },
    addBackup: () => act("backup"),
    importProfile: async () => {
      await act("import");
      files = { ...files, profiles: [...files.profiles, { file: "profile-new.json", name: "Novo" }] };
      return "profile-new.json";
    },
    exportProfile: async (file) => {
      await act(`export ${file}`);
      return true;
    },
    discard: async () => {
      calls.push("discard");
      if (initial.status === "connected") change(() => initial.keyboard);
    },
    restore: async (wanted) => {
      calls.push(`restore ${wanted}`);
      change((k) => ({ ...k, restorable: false }));
    },
    signalrgbOpen: async () => fake.signalrgb,
    toggleKeys: async () => fake.toggles,
    window: async (action) => void calls.push(`window ${action}`),
  };
  return fake;
}
