import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import { readFileSync } from "node:fs";
import { expect, test, vi } from "vitest";
import App from "./App.svelte";
import { languages, locale, pick, t } from "./i18n";
import type { Keyboard } from "./lib/bindings/Keyboard";
import { fakeBackend, sampleLayout, sampleState, sampleStateV2, type FakeBackend } from "./lib/fake";
import { keyGroups } from "./lib/keyGroups";
import { actionGroups, codeCap, codeName, macroGroups, mediaGroups } from "./lib/keycodes";

// screens that show the keyboard also follow it
const done = (backend: FakeBackend) => backend.calls.filter((c) => !c.startsWith("watch"));
const key = (id: string) => document.querySelector(`[data-key="${id}"]`)!;

async function open(backend = fakeBackend()) {
  render(App, { backend });
  await screen.findByText(t(`status.${(await backend.state()).status}`));
  return backend;
}

test("draws every key and shows what each layer does", async () => {
  await open();
  await screen.findByText(t("keys.hint"));
  expect(document.querySelectorAll("[data-key]").length).toBe(89);
  await fireEvent.click(key("f9"));
  expect(screen.getByTestId("action").textContent).toBe("F9");
  await fireEvent.click(screen.getByText(t("keys.layer.1")));
  expect(screen.getByTestId("action").textContent).toBe("Mudo");
  await fireEvent.keyDown(key("backslash"), { key: "Enter" });
  expect(screen.getByText(t("keys.selected", { name: "\\ |" }))).toBeTruthy();
});

test("follows the connection", async () => {
  const backend = await open(fakeBackend({ status: "searching" }));
  expect(screen.getByText(t("searching.title"))).toBeTruthy();
  backend.emit({ status: "reading" });
  await screen.findByText(t("reading.title"));
  backend.emit(sampleState);
  await screen.findByText(t("keys.hint"));
  backend.emit({ status: "searching" });
  await screen.findByText(t("searching.title"));
});

test("explains a failure and tries again", async () => {
  const backend = await open(fakeBackend({ status: "failed", code: "timeout", detail: "x" }));
  expect(screen.getByText(t("error.timeout"))).toBeTruthy();
  await fireEvent.click(screen.getByText(t("retry")));
  expect(done(backend)).toEqual(["reload"]);
});

test("asks which keyboard to use", async () => {
  const devices = [
    { id: "1", name: "A" },
    { id: "2", name: "B" },
  ];
  const backend = await open(fakeBackend({ status: "choose", devices }));
  await fireEvent.click(screen.getAllByText(t("choose.use"))[1]);
  expect(done(backend)).toEqual(["choose 2"]);
});

test("shows the device", async () => {
  await open();
  await fireEvent.click(screen.getByText(t("nav.device")));
  expect(screen.getByText(t("effect.4"))).toBeTruthy();
  expect(screen.getByText(t("device.macros.value", { used: 1, total: 16 }))).toBeTruthy();
});

test("every factory key has a name", () => {
  if (sampleState.status !== "connected") throw new Error();
  for (const layer of sampleState.keyboard.layers) {
    for (const code of Object.values(layer)) {
      expect(codeName(code!)).not.toContain("0x");
      expect(codeCap(code!)).not.toContain("0x");
    }
  }
  expect(sampleLayout.length).toBe(89);
});

test("every Rust error has a text", () => {
  const source = readFileSync("crates/k552-core/src/error.rs", "utf8");
  const codes = [...source.matchAll(/=> "(\w+)"/g)].map((m) => m[1]);
  expect(codes.length).toBeGreaterThan(20);
  const files = readFileSync("src-tauri/src/library.rs", "utf8");
  const more = [...files.matchAll(/failure\("(\w+)"/g)].map((m) => m[1]);
  expect(more).toContain("name_taken");
  for (const texts of Object.values(languages)) for (const code of [...codes, ...more]) expect(texts).toHaveProperty([`error.${code}`]);
});

test("every language has every text", () => {
  const wanted = Object.keys(languages["pt-BR"]).sort();
  for (const texts of Object.values(languages)) expect(Object.keys(texts).sort()).toEqual(wanted);
});

test("every language has the same blanks to fill, such as {n}", () => {
  const blanks = (text: string) => [...text.matchAll(/\{\w+\}/g)].map((m) => m[0]).sort();
  const pt = languages["pt-BR"];
  for (const texts of Object.values(languages))
    for (const key of Object.keys(pt) as (keyof typeof pt)[]) expect([key, blanks(texts[key])]).toEqual([key, blanks(pt[key])]);
});

test("follows the language of Windows, or English", () => {
  expect(pick(["pt-BR"])).toBe("pt-BR");
  expect(pick(["pt-PT", "en-US"])).toBe("pt-BR");
  expect(pick(["en-GB"])).toBe("en");
  expect(pick(["de-DE", "en-US"])).toBe("en");
  expect(pick(["ja-JP"])).toBe("en");
  expect(pick([])).toBe("en");
});

test("the Device screen offers the languages", async () => {
  await open(fakeBackend(sampleStateV2));
  await fireEvent.click(screen.getByText(t("nav.device")));
  const choice = screen.getByLabelText(t("device.language")) as HTMLSelectElement;
  expect([...choice.options].map((o) => o.text)).toEqual([t("device.language.auto"), "Português", "English"]);
  expect(choice.value).toBe(locale);
});

async function openLights(backend = fakeBackend()) {
  await open(backend);
  await fireEvent.click(screen.getByText(t("nav.lights")));
  return backend;
}

const sent = (calls: string[]) => calls.filter((c) => c.startsWith("lights")).map((c) => JSON.parse(c.slice(7)));

test("changes the lights and can undo", async () => {
  const backend = await openLights();
  await fireEvent.click(screen.getByText(t("effect.3")));
  expect(sent(backend.calls).map((l) => l.effect)).toEqual([3]);
  await fireEvent.click(await screen.findByText(t("discard")));
  expect(backend.calls).toContain("discard");
  await vi.waitFor(() => expect(screen.queryByText(t("unsaved"))).toBeNull());
});

test("a moving slider sends only the latest value, one at a time", async () => {
  const backend = await openLights();
  const slider = screen.getByLabelText(t("lights.brightness"), {
    exact: false,
  });
  for (const value of [200, 150, 100]) await fireEvent.input(slider, { target: { value } });
  await vi.waitFor(() => expect(sent(backend.calls).length).toBe(2));
  await new Promise((done) => setTimeout(done, 250));
  expect(sent(backend.calls).map((l) => l.brightness)).toEqual([200, 100]);
});

test("a refused change is explained and the real value comes back", async () => {
  const backend = await openLights();
  backend.fail = { code: "out_of_range", detail: "x" };
  await fireEvent.click(screen.getByText(t("effect.0")));
  await screen.findByText(t("error.out_of_range"));
  await vi.waitFor(() => expect(screen.getByRole("radio", { name: t("effect.4") }).getAttribute("aria-checked")).toBe("true"));
});

test("watches the keyboard only while a screen that shows it is open, and warns about SignalRGB", async () => {
  const backend = fakeBackend();
  backend.signalrgb = true;
  await openLights(backend);
  await screen.findByText(t("lights.signalrgb"));
  expect(backend.calls.at(-1)).toBe("watch true");
  await fireEvent.click(screen.getByText(t("nav.profiles")));
  expect(backend.calls.at(-1)).toBe("watch false");
});

test("offers the changes from before the cable was pulled", async () => {
  if (sampleState.status !== "connected") throw new Error();
  const backend = await open(
    fakeBackend({
      status: "connected",
      keyboard: { ...sampleState.keyboard, restorable: true },
    }),
  );
  await fireEvent.click(screen.getByText(t("restore.yes")));
  expect(done(backend)).toEqual(["restore true"]);
  expect(screen.queryByText(t("restore.text"))).toBeNull();
});

async function openKey(id: string, backend = fakeBackend()) {
  await open(backend);
  await fireEvent.click(await vi.waitFor(() => key(id)));
  return backend;
}

const action = (name: string) => screen.getByRole("button", { name });

test("changes a key, marks it and puts it back", async () => {
  const backend = await openKey("caps_lock");
  expect(key("caps_lock").querySelector(".changed")).toBeNull();
  await fireEvent.click(action(t("group.control")));
  await fireEvent.click(action("Esc"));
  expect(done(backend)).toEqual(["key 0 caps_lock 41"]);
  await vi.waitFor(() => expect(screen.getByTestId("action").textContent).toBe("Esc"));
  expect(key("caps_lock").querySelector(".changed")).not.toBeNull();
  await fireEvent.click(action(t("keys.reset")));
  expect(done(backend)[1]).toBe("key 0 caps_lock 57");
});

test("swaps two keys, or gives up", async () => {
  const backend = await openKey("a");
  await fireEvent.click(action(t("keys.swap")));
  await fireEvent.keyDown(window, { key: "Escape" });
  await fireEvent.click(key("b"));
  expect(done(backend)).toEqual([]);
  await fireEvent.click(action(t("keys.swap")));
  await fireEvent.click(key("c"));
  expect(done(backend)).toEqual(["swap 0 b c"]);
});

test("finds an action without accents", async () => {
  await openKey("a");
  await fireEvent.input(screen.getByPlaceholderText(t("keys.search")), {
    target: { value: "PROXIMA" },
  });
  expect([...document.querySelectorAll(".action")].map((e) => e.textContent)).toEqual([t("code.next")]);
});

test("offers Fn only on the normal layer, and locks its place on the other", async () => {
  await openKey("fn");
  await fireEvent.click(action(t("group.special")));
  const names = () => [...document.querySelectorAll(".action")].map((e) => e.textContent);
  expect(names()).toContain(t("code.fn"));
  expect(names()).not.toContain(t("code.transparent"));
  await fireEvent.click(screen.getByText(t("keys.layer.1")));
  expect(screen.getByText(t("keys.locked"))).toBeTruthy();
  await fireEvent.click(key("a"));
  expect(names()).toContain(t("code.transparent"));
  expect(names()).not.toContain(t("code.fn"));
});

test("explains a refused key", async () => {
  const backend = fakeBackend();
  backend.fail = { code: "no_fn_key", detail: "x" };
  await openKey("fn", backend);
  await fireEvent.click(document.querySelector(".action")!);
  await screen.findByText(t("error.no_fn_key"));
});

test("every offered action has a name, and no name repeats", () => {
  const names = actionGroups.flatMap((g) => g.codes).map(codeName);
  expect(names.filter((n) => n.includes("0x"))).toEqual([]);
  expect(names.filter((n, i) => names.indexOf(n) !== i)).toEqual([]);
});

async function openColors(backend = fakeBackend()) {
  await openLights(backend);
  await fireEvent.click(screen.getByText(t("lights.tab.colors")));
  return backend;
}

const paints = (calls: string[]) => calls.filter((c) => c.startsWith("colors")).map((c) => JSON.parse(c.slice(7)));
const led = (id: string) => key(id).querySelector(".led")!.getAttribute("fill");

test("paints a key, and nothing when it already has the color", async () => {
  const backend = await openColors();
  await fireEvent.click(action("#00FF00"));
  await fireEvent.click(key("f9"));
  expect(led("f9")).toBe("#00FF00");
  await vi.waitFor(() => expect(paints(backend.calls)).toEqual([{ f9: "#00FF00" }]));
  await new Promise((done) => setTimeout(done, 150));
  await fireEvent.click(key("f9"));
  expect(paints(backend.calls).length).toBe(1);
});

test("a drag paints every key it crosses, in few requests", async () => {
  const backend = await openColors();
  await fireEvent.mouseLeave(key("f1"), { buttons: 1 });
  for (const id of ["f2", "f3", "f4"]) await fireEvent.mouseEnter(key(id), { buttons: 1 });
  await fireEvent.mouseEnter(key("f5"), { buttons: 0 });
  await vi.waitFor(() => expect(paints(backend.calls).length).toBe(2));
  expect(Object.keys(paints(backend.calls)[1])).toEqual(["f1", "f2", "f3", "f4"]);
});

test("copies the color of a key without painting it", async () => {
  const backend = await openColors();
  await fireEvent.click(action("#00FF00"));
  await fireEvent.click(action(t("colors.pick")));
  const wanted = led("f9");
  await fireEvent.mouseLeave(key("f1"), { buttons: 1 });
  await fireEvent.click(key("f9"));
  expect(screen.getByTestId("color").textContent).toBe(wanted);
  expect(paints(backend.calls)).toEqual([]);
});

test("paints groups of real keys", async () => {
  const backend = await openColors();
  await fireEvent.click(action(t("colors.all")));
  expect(Object.keys(paints(backend.calls)[0]).length).toBe(89);
  const ids = sampleLayout.map((k) => k.id);
  for (const g of keyGroups) for (const id of g.keys) expect(ids).toContain(id);
});

test("says when the colors cannot be seen", async () => {
  if (sampleState.status !== "connected") throw new Error();
  const { keyboard } = sampleState;
  const backend = await openColors(
    fakeBackend({
      status: "connected",
      keyboard: { ...keyboard, lights: { ...keyboard.lights, effect: 1 } },
    }),
  );
  await fireEvent.click(screen.getByText(t("colors.effect.fix")));
  expect(sent(backend.calls).map((l) => l.effect)).toEqual([4]);
  await vi.waitFor(() => expect(screen.queryByText(t("colors.effect"))).toBeNull());
});

test("a refused color is explained and the real one comes back", async () => {
  const backend = fakeBackend();
  backend.fail = { code: "out_of_range", detail: "x" };
  await openColors(backend);
  const before = led("f9");
  await fireEvent.click(action("#00FF00"));
  await fireEvent.click(key("f9"));
  await screen.findByText(t("error.out_of_range"));
  await vi.waitFor(() => expect(led("f9")).toBe(before));
});

async function openMacros(backend = fakeBackend()) {
  await open(backend);
  await fireEvent.click(screen.getByText(t("nav.macros")));
  return backend;
}

const recorded = (calls: string[]) => calls.filter((c) => c.startsWith("macros")).map((c) => JSON.parse(c.slice(7)));
const kinds = (name: string) => screen.getByRole("tab", { name });
const openMacro = async (n: number) => fireEvent.click(screen.getByText(t("code.macro", { n }), { selector: ".item span" }));

test("shows a macro and the key that plays it", async () => {
  await openMacros();
  expect([...document.querySelectorAll("kbd")].map((e) => e.textContent)).toEqual(["Ctrl", "C", "Ctrl"]);
  expect(screen.getByTestId("places").textContent).toContain("Pause");
  expect(screen.getByText(t("macro.space", { used: 3, total: 232 }))).toBeTruthy();
  await openMacro(2);
  expect(screen.getByText(t("macro.no_place"))).toBeTruthy();
});

test("builds a macro in few requests, and keeps the other ones", async () => {
  const backend = await openMacros();
  await openMacro(2);
  await fireEvent.click(action(t("macro.with.key", { key: "Ctrl" })));
  await fireEvent.click(action("V"));
  await fireEvent.click(kinds(t("macro.wait")));
  await fireEvent.input(screen.getByLabelText(t("macro.time")), {
    target: { value: "99999" },
  });
  await fireEvent.click(action(t("macro.add.wait")));
  await vi.waitFor(() => expect(recorded(backend.calls).length).toBe(2));
  const [copy, paste, ...rest] = recorded(backend.calls)[1];
  expect(copy.length).toBe(3);
  expect(paste).toEqual([
    { do: "down", value: 0xe0 },
    { do: "tap", value: 0x19 },
    { do: "up", value: 0xe0 },
    { do: "wait", value: 255 },
  ]);
  expect(rest.length).toBe(14);
});

test("holds, releases, moves and removes steps", async () => {
  const backend = await openMacros();
  await openMacro(3);
  await fireEvent.click(kinds(t("macro.down")));
  expect(screen.queryByText(t("macro.sending"))).toBeNull();
  await fireEvent.click(action("A"));
  expect(screen.getByText(t("macro.sending"))).toBeTruthy();
  expect(screen.getByText(t("macro.left_held"))).toBeTruthy();
  await fireEvent.click(kinds(t("macro.up")));
  await fireEvent.click(action("A"));
  expect(screen.queryByText(t("macro.left_held"))).toBeNull();
  await fireEvent.click(action(t("macro.down.move", { n: 1 })));
  await fireEvent.click(action(t("macro.remove", { n: 1 })));
  await vi.waitFor(() => expect(recorded(backend.calls).at(-1)[2]).toEqual([{ do: "down", value: 4 }]));
  await vi.waitFor(() => expect(screen.queryByText(t("macro.sending"))).toBeNull());
});

test("stops when there is no more room", async () => {
  if (sampleState.status !== "connected") throw new Error();
  const { keyboard } = sampleState;
  const macros = Array.from({ length: 16 }, (_, n) => (n === 0 ? Array(230).fill({ do: "wait", value: 1 }) : []));
  const backend = await openMacros(fakeBackend({ status: "connected", keyboard: { ...keyboard, macros } }));
  await fireEvent.click(action(t("macro.with.key", { key: "Ctrl" })));
  await fireEvent.click(action("A"));
  expect(recorded(backend.calls)).toEqual([]);
  await fireEvent.click(action(t("macro.with.key", { key: "Ctrl" })));
  await fireEvent.click(action("A"));
  await fireEvent.click(action("A"));
  expect(screen.getByText(t("macro.full"))).toBeTruthy();
});

test("explains a refused macro, and the real one comes back", async () => {
  const backend = fakeBackend();
  backend.fail = { code: "macro_too_many_held", detail: "x" };
  await openMacros(backend);
  await fireEvent.click(action(t("macro.clear")));
  await screen.findByText(t("error.macro_too_many_held"));
  await vi.waitFor(() => expect(document.querySelectorAll("kbd").length).toBe(3));
});

test("goes to the keys to choose who plays a macro", async () => {
  const backend = await openMacros();
  await fireEvent.click(action(t("macro.place")));
  await fireEvent.click(await vi.waitFor(() => key("f9")));
  await fireEvent.click(action(t("code.macro", { n: 2 })));
  expect(done(backend)).toEqual([`key 0 f9 ${0x7e51}`]);
});

test("can start again when the macros cannot be understood", async () => {
  if (sampleState.status !== "connected") throw new Error();
  const backend = await openMacros(
    fakeBackend({
      status: "connected",
      keyboard: { ...sampleState.keyboard, macros: null },
    }),
  );
  await fireEvent.click(screen.getByText(t("macro.start_again")));
  expect(recorded(backend.calls)).toEqual([[]]);
});

test("macros offer only regular keys", () => {
  expect(macroGroups.map((g) => g.id)).toEqual(["letters", "numbers", "function", "control", "navigation", "numpad"]);
});

async function openProfiles(backend = fakeBackend()) {
  await open(backend);
  await fireEvent.click(screen.getByText(t("nav.profiles")));
  await screen.findByText("Jogos");
  return backend;
}

const ready = (name: string) => vi.waitFor(() => expect((screen.getByText(name) as HTMLButtonElement).disabled).toBe(false));

const openFirst = () => fireEvent.click(screen.getAllByText(t("profiles.open"))[0]);

test("stores what is in the app as a new profile", async () => {
  const backend = await openProfiles();
  expect(screen.queryByPlaceholderText(t("profiles.name"))).toBeNull();
  await fireEvent.click(screen.getByText(t("profiles.new")));
  const input = screen.getByPlaceholderText(t("profiles.name"));
  expect(document.activeElement).toBe(input);
  expect((screen.getByText(t("profiles.add")) as HTMLButtonElement).disabled).toBe(true);
  await fireEvent.input(input, { target: { value: "Trabalho" } });
  await fireEvent.click(screen.getByText(t("profiles.add")));
  await screen.findByText("Trabalho");
  expect(screen.getByText(t("profiles.added"))).toBeTruthy();
  expect(screen.queryByRole("dialog")).toBeNull();
  expect(done(backend)).toEqual(["add Trabalho"]);
});

test("cancel closes the name dialog and stores nothing", async () => {
  const backend = await openProfiles();
  await fireEvent.click(screen.getByText(t("profiles.new")));
  await fireEvent.input(screen.getByPlaceholderText(t("profiles.name")), {
    target: { value: "Teste" },
  });
  await fireEvent.click(screen.getByText(t("cancel")));
  expect(screen.queryByRole("dialog")).toBeNull();
  expect(done(backend)).toEqual([]);
});

test("shows what changes and every macro before applying a profile", async () => {
  const backend = await openProfiles();
  await openFirst();
  const dialog = await screen.findByRole("dialog");
  expect(dialog.textContent).toContain(t("profiles.change.keys", { n: 2 }));
  expect(dialog.textContent).not.toContain(t("profiles.change.colors", { n: 0 }));
  expect([...dialog.querySelectorAll("kbd")].map((e) => e.textContent)).toEqual([
    t("step.down", { key: "Win" }),
    "R",
    t("step.up", { key: "Win" }),
    "50 ms",
  ]);
  expect(done(backend)).toEqual(["preview profile profile-jogos.json"]);
  await ready(t("profiles.apply"));
  await fireEvent.click(screen.getByText(t("profiles.apply")));
  await screen.findByText(t("profiles.applied", { name: "Jogos" }));
  expect(done(backend)[1]).toBe("load profile profile-jogos.json");
  expect(screen.queryByRole("dialog")).toBeNull();
});

test("gives up with Escape, without changing the keyboard", async () => {
  const backend = await openProfiles();
  await openFirst();
  await screen.findByRole("dialog");
  await ready(t("profiles.apply"));
  await fireEvent.keyDown(window, { key: "Escape" });
  expect(screen.queryByRole("dialog")).toBeNull();
  expect(done(backend).length).toBe(1);
});

test("deletes and replaces only after a second click", async () => {
  const backend = await openProfiles();
  await fireEvent.click(screen.getByText(t("profiles.replace")));
  await fireEvent.click(screen.getByText(t("profiles.remove")));
  expect(done(backend)).toEqual([]);
  await fireEvent.click(screen.getByText(t("profiles.remove.sure")));
  await screen.findByText(t("profiles.none"));
  expect(done(backend)).toEqual(["remove profile-jogos.json"]);
});

test("imports without applying, and exports", async () => {
  const backend = await openProfiles();
  await fireEvent.click(screen.getByText(t("profiles.import")));
  await screen.findByText(t("profiles.imported", { name: "Novo" }));
  await ready(t("profiles.import"));
  await fireEvent.click(screen.getAllByText(t("profiles.export"))[0]);
  await screen.findByText(t("profiles.exported"));
  expect(done(backend)).toEqual(["import", "export profile-jogos.json"]);
});

test("opens and makes backups", async () => {
  const backend = await openProfiles();
  await fireEvent.click(screen.getAllByText(t("profiles.open"))[1]);
  await screen.findByRole("dialog");
  await ready(t("profiles.apply"));
  await fireEvent.keyDown(window, { key: "Escape" });
  await fireEvent.click(screen.getByText(t("backups.add")));
  await screen.findByText(t("backups.added"));
  expect(done(backend)).toEqual(["preview backup backup-1.json", "backup"]);
});

test("explains a refused file", async () => {
  const backend = fakeBackend();
  backend.fail = { code: "other_keyboard", detail: "x" };
  await openProfiles(backend);
  await openFirst();
  await screen.findByText(t("error.other_keyboard"));
  expect(screen.queryByRole("dialog")).toBeNull();
});

const changed = () => {
  if (sampleState.status !== "connected") throw new Error();
  return fakeBackend({
    status: "connected",
    keyboard: { ...sampleState.keyboard, unsaved: true },
  });
};

test("saves, and says so", async () => {
  const backend = await open(changed());
  await fireEvent.click(action(t("save")));
  await screen.findByText(t("saved"));
  expect(done(backend)).toEqual(["save false"]);
  expect(screen.queryByText(t("unsaved"))).toBeNull();
});

test("a failed save is explained and stays unsaved", async () => {
  const backend = changed();
  backend.fail = { code: "timeout", detail: "x" };
  await open(backend);
  await fireEvent.click(action(t("save")));
  await screen.findByText(t("error.timeout"));
  expect(screen.queryByText(t("saved"))).toBeNull();
  expect(screen.getByText(t("unsaved"))).toBeTruthy();
});

async function openDevice(backend = fakeBackend()) {
  await open(backend);
  await fireEvent.click(screen.getByText(t("nav.device")));
  return backend;
}

test("saves everything from the device screen", async () => {
  const backend = await openDevice();
  await fireEvent.click(action(t("device.save_all.do")));
  await screen.findByText(t("saved"));
  expect(done(backend)).toEqual(["save true"]);
});

test("a restart asks first, and warns about what is lost", async () => {
  const backend = await openDevice(changed());
  await fireEvent.click(action(t("device.restart.do")));
  expect(screen.getByText(t("device.restart.lost"))).toBeTruthy();
  await fireEvent.click(action(t("cancel")));
  expect(done(backend)).toEqual([]);
  await fireEvent.click(action(t("device.restart.do")));
  await fireEvent.click(screen.getByRole("dialog").querySelector(".primary")!);
  await screen.findByText(t("restarting.title"));
  expect(done(backend)).toEqual(["restart"]);
});

test("a factory reset erases only the chosen parts", async () => {
  const backend = await openDevice();
  await fireEvent.click(action(t("device.reset.do")));
  for (const bit of [2, 4, 8, 1]) await fireEvent.click(screen.getByLabelText(t(`device.reset.part.${bit}` as "save")));
  expect((action(t("device.reset.confirm")) as HTMLButtonElement).disabled).toBe(true);
  await fireEvent.click(screen.getByLabelText(t("device.reset.part.4")));
  await fireEvent.click(action(t("device.reset.confirm")));
  await screen.findByText(t("device.reset.done"));
  expect(done(backend)).toEqual(["reset 4"]);
  expect(screen.queryByRole("dialog")).toBeNull();
});

test("closing asks what to do with the changes", async () => {
  for (const [button, calls] of [
    [t("closing.save"), ["save false", "quit"]],
    [t("closing.discard"), ["discard", "quit"]],
    [t("closing.leave"), ["quit"]],
    [t("cancel"), []],
  ] as const) {
    const backend = changed();
    const { unmount } = render(App, { backend });
    await screen.findByText(t("unsaved"));
    await vi.waitFor(() => (backend.askClose(), expect(screen.getByRole("dialog")).toBeTruthy()));
    const inside = [...screen.getByRole("dialog").querySelectorAll("button")].find((b) => b.textContent!.trim() === button)!;
    await fireEvent.click(inside);
    await vi.waitFor(() => expect(done(backend)).toEqual(calls));
    unmount();
  }
});

test("a failed save does not close the app", async () => {
  const backend = changed();
  backend.fail = { code: "timeout", detail: "x" };
  await open(backend);
  await vi.waitFor(() => (backend.askClose(), expect(screen.getByRole("dialog")).toBeTruthy()));
  await fireEvent.click(screen.getByRole("dialog").querySelector(".primary")!);
  await screen.findByText(t("error.timeout"));
  expect(screen.queryByRole("dialog")).toBeNull();
  expect(done(backend)).toEqual(["save false"]);
});

// -------------------------------------------------------------- protocol 2

function v2(part: Partial<Keyboard> = {}) {
  if (sampleStateV2.status !== "connected") throw new Error();
  return fakeBackend({
    status: "connected",
    keyboard: { ...sampleStateV2.keyboard, ...part },
  });
}

const quiet = { unsaved: 0, pc_colors: false, win_locked: false };

test("protocol 1 shows nothing of protocol 2", async () => {
  await open();
  for (const n of [2, 3] as const) expect(screen.queryByText(t(`keys.layer.${n}`))).toBeNull();
  await fireEvent.click(screen.getByText(t("nav.macros")));
  expect(screen.queryByText(t("macro.media"))).toBeNull();
  expect(screen.queryByText(t("macro.repeat.1"))).toBeNull();
  await fireEvent.click(screen.getByText(t("nav.lights")));
  expect(screen.queryByText(t("effect.5"))).toBeNull();
  await fireEvent.click(screen.getByText(t("nav.device")));
  expect(screen.queryByText(t("device.number"))).toBeNull();
});

test("uses the other layers, and says how to reach them", async () => {
  const backend = await openKey("menu", v2());
  await fireEvent.click(screen.getByText(t("keys.layer.2")));
  const how = t("keys.unreachable", { fn: t("code.fn.other", { n: 2 }) });
  expect(screen.getByText(how)).toBeTruthy();
  await fireEvent.click(screen.getByText(t("keys.layer.0")));
  await fireEvent.click(action(t("group.special")));
  await fireEvent.click(action(t("code.fn.other", { n: 2 })));
  expect(backend.calls).toContain(`key 0 menu ${0x5222}`);
  await fireEvent.click(screen.getByText(t("keys.layer.2")));
  expect(screen.queryByText(how)).toBeNull();
  expect(screen.getByText(t("keys.locked"))).toBeTruthy();
});

test("protocol 1 does not offer the Fn keys of other layers", async () => {
  await openKey("menu");
  await fireEvent.click(action(t("group.special")));
  expect(screen.queryByText(t("code.fn.other", { n: 2 }))).toBeNull();
});

test("new effects use the color and move", async () => {
  const backend = v2();
  await openLights(backend);
  await fireEvent.click(screen.getByText(t("effect.6")));
  expect(screen.getByText(t("lights.color"))).toBeTruthy();
  expect(screen.getByText(t("lights.speed"))).toBeTruthy();
  expect(screen.queryByText(t("lights.fn"))).toBeNull();
  await vi.waitFor(() => expect(backend.calls.some((c) => c.includes('"effect":6'))).toBe(true));
});

test("shows only the settings the effect uses", async () => {
  await openLights(v2());
  const shown = () => [t("lights.speed"), t("lights.color")].filter((name) => screen.queryByText(name));
  await fireEvent.click(screen.getByText(t("effect.0")));
  expect(shown()).toEqual([t("lights.speed")]);
  await fireEvent.click(screen.getByText(t("effect.3")));
  expect(shown()).toEqual([t("lights.color")]);
  await fireEvent.click(screen.getByText(t("effect.4")));
  expect(shown()).toEqual([]);
  await fireEvent.click(screen.getByText(t("effect.7")));
  expect(shown()).toEqual([t("lights.speed"), t("lights.color")]);
  expect(screen.getByText(t("lights.brightness"))).toBeTruthy();
});

test("the keyboard itself says when a program sends colors", async () => {
  const backend = v2();
  backend.signalrgb = true; // open, but not sending
  await openLights(backend);
  expect(screen.queryByText(t("lights.signalrgb"))).toBeNull();
  if (sampleStateV2.status !== "connected") throw new Error();
  backend.emit({
    status: "connected",
    keyboard: {
      ...sampleStateV2.keyboard,
      status: { ...quiet, pc_colors: true },
    },
  });
  await screen.findByText(t("lights.pc_colors"));
});

test("a macro repeats and presses media keys", async () => {
  const backend = await openMacros(v2());
  await openMacro(2);
  await fireEvent.click(screen.getByText(t("macro.repeat.1")));
  await fireEvent.click(kinds(t("macro.media")));
  await fireEvent.click(action(t("code.volume_up")));
  const wanted = [
    { do: "repeat", value: 1 },
    { do: "media", value: 0xa9 },
  ];
  await vi.waitFor(() => expect(recorded(backend.calls).at(-1)[1]).toEqual(wanted));
  expect(document.querySelectorAll("ol li").length).toBe(1);
  expect(screen.getByText(t("macro.space", { used: 5, total: 232 }))).toBeTruthy();
  await fireEvent.click(screen.getByText(t("macro.repeat.0")));
  await vi.waitFor(() => expect(recorded(backend.calls).at(-1)[1]).toEqual(wanted.slice(1)));
  await fireEvent.click(screen.getByText(t("macro.repeat.2")));
  await fireEvent.click(action(t("macro.clear")));
  await vi.waitFor(() => expect(recorded(backend.calls).at(-1)[1]).toEqual([]));
});

test("media keys of a macro are the media actions", () => {
  expect(mediaGroups.map((g) => g.id)).toEqual(["media", "programs"]);
});

test("the device screen shows what the keyboard says, and gives a number once", async () => {
  const backend = await openDevice(v2({ status: { unsaved: 6, pc_colors: false, win_locked: true } }));
  expect(screen.getByText(`${t("device.reset.part.2")}, ${t("device.reset.part.4")}`)).toBeTruthy();
  expect(screen.getByText(t("device.win.locked"))).toBeTruthy();
  await fireEvent.click(action(t("device.number.do")));
  expect(done(backend)).toEqual([]);
  await fireEvent.click(screen.getByRole("dialog").querySelector(".primary")!);
  await screen.findByText("0A1B2C3D");
  expect(done(backend)).toEqual(["number"]);
  expect(screen.queryByText(t("device.number.do"))).toBeNull();
});

test("going from one watching screen to another keeps watching", async () => {
  const backend = await openDevice(v2());
  await fireEvent.click(screen.getByText(t("nav.lights"), { selector: "nav *" }));
  expect(backend.calls.at(-1)).toBe("watch true");
  await fireEvent.click(screen.getByText(t("nav.device"), { selector: "nav *" }));
  expect(backend.calls.at(-1)).toBe("watch true");
});

// ------------------------------------------------------- effect on the drawing

const lightsNow = (part: Partial<Keyboard["lights"]>) => {
  if (sampleState.status !== "connected") throw new Error();
  const k = sampleState.keyboard;
  return fakeBackend({
    status: "connected",
    keyboard: { ...k, lights: { ...k.lights, ...part } },
  });
};
const ledOf = (id: string) => key(id).querySelector(".led")!.getAttribute("fill");

test("the drawing of the keys shows the effect that is running", async () => {
  await open(lightsNow({ effect: 4 }));
  expect(screen.getByTestId("effect").textContent).toContain(t("effect.4"));
  const red = ledOf("w");
  expect(red).not.toBe(ledOf("p"));

  cleanup();
  await open(lightsNow({ effect: 3, color: "#00FF00" }));
  expect([ledOf("w"), ledOf("p")]).toEqual(["#00FF00", "#00FF00"]);

  cleanup();
  await open(lightsNow({ effect: 1 }));
  expect(screen.getByTestId("effect").textContent).toContain(t("effect.1"));
  // a rainbow from left to right: each column has its own color
  expect(new Set(["q", "w", "e", "r", "t"].map(ledOf)).size).toBe(5);

  cleanup();
  await open(lightsNow({ on: false }));
  expect(screen.getByTestId("effect").textContent).toContain(t("keys.effect.off"));
  expect(ledOf("w")).toBe(ledOf("p"));
});

test("goes to the lights from the keys", async () => {
  await open();
  await fireEvent.click(screen.getByText(t("keys.effect.change")));
  expect(screen.getByRole("radiogroup", { name: t("lights.effect") })).toBeTruthy();
});

test("marks Caps Lock and Scroll Lock when they are on, and the Windows key when it is locked", async () => {
  const backend = v2({ status: { ...quiet, win_locked: true } });
  backend.toggles = { caps: true, scroll: false };
  await open(backend);
  await vi.waitFor(() => expect(key("caps_lock").querySelector("[data-on]")).toBeTruthy());
  expect(key("scroll_lock").querySelector("[data-on]")).toBeNull();
  backend.toggles = { caps: false, scroll: true };
  await vi.waitFor(() => expect(key("scroll_lock").querySelector("[data-on]")).toBeTruthy(), { timeout: 2000 });
  expect(key("caps_lock").querySelector("[data-on]")).toBeNull();
  expect(key("win_left").querySelector("[data-locked]")).toBeTruthy();
  expect(key("a").querySelector("[data-on], [data-locked]")).toBeNull();
  expect(key("win_left").getAttribute("aria-label")).toContain(t("keys.locked.win"));
  if (sampleStateV2.status !== "connected") throw new Error();
  backend.emit({
    status: "connected",
    keyboard: { ...sampleStateV2.keyboard, status: quiet },
  });
  await vi.waitFor(() => expect(key("win_left").querySelector("[data-locked]")).toBeNull());
});
