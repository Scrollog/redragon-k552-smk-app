// Takes the README screenshots: the screens with sample data, in English, with headless Edge
// over the DevTools protocol. Start `npm run dev` first, then run `npm run screenshots`.
import { spawn } from "node:child_process";
import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const out = process.argv[2] ?? "docs/screenshots";
const scale = Number(process.argv[3] ?? 2);
const EDGE = "C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe";
const PORT = 9333;
const URL = "http://localhost:1420/?v2"; // `?v2`: sample keyboard with firmware 2
mkdirSync(out, { recursive: true });

const profile = join(process.env.TEMP, "k552-shots-profile-" + Date.now());
const edge = spawn(EDGE, [
  "--headless=new",
  `--remote-debugging-port=${PORT}`,
  `--user-data-dir=${profile}`,
  "--lang=en-US",
  "--no-first-run",
  "--hide-scrollbars",
  "about:blank",
]);

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
let targets;
for (let i = 0; i < 50; i++) {
  try {
    targets = await (await fetch(`http://127.0.0.1:${PORT}/json/list`)).json();
    if (targets.some((t) => t.type === "page")) break;
  } catch {}
  await sleep(200);
}
const page = targets.find((t) => t.type === "page");
const ws = new WebSocket(page.webSocketDebuggerUrl);
await new Promise((r) => ws.addEventListener("open", r, { once: true }));
let id = 0;
const waiting = new Map();
ws.addEventListener("message", (e) => {
  const m = JSON.parse(e.data);
  if (m.id && waiting.has(m.id)) {
    waiting.get(m.id)(m);
    waiting.delete(m.id);
  }
});
const send = (method, params = {}) =>
  new Promise((resolve, reject) => {
    const n = ++id;
    waiting.set(n, (m) => (m.error ? reject(new Error(method + ": " + m.error.message)) : resolve(m.result)));
    ws.send(JSON.stringify({ id: n, method, params }));
  });
const run = async (expression) => {
  const r = await send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true });
  if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description ?? expression);
  return r.result.value;
};
const shot = async (name) => {
  await sleep(700);
  const { data } = await send("Page.captureScreenshot", { format: "png" });
  writeFileSync(join(out, name + ".png"), Buffer.from(data, "base64"));
  console.log("saved", name);
};
const nav = (label) => run(`[...document.querySelectorAll("nav button")].find((b) => b.textContent.trim() === ${JSON.stringify(label)}).click()`);
const button = (label) => run(`[...document.querySelectorAll("button")].find((b) => b.textContent.trim() === ${JSON.stringify(label)}).click()`);

try {
  await send("Page.enable");
  await send("Emulation.setDeviceMetricsOverride", { width: 1280, height: 760, deviceScaleFactor: scale, mobile: false });
  await send("Emulation.setEmulatedMedia", { features: [{ name: "prefers-color-scheme", value: "dark" }, { name: "prefers-reduced-motion", value: "reduce" }] });
  await send("Page.navigate", { url: URL });
  await sleep(3000);
  console.log("language", await run("document.documentElement.lang"));

  await run(`document.querySelector('[data-key="caps_lock"]').dispatchEvent(new MouseEvent("click", { bubbles: true }))`);
  await shot("keys");

  await nav("Lights");
  await button("Color of each key");
  await shot("colors");
  await button("Effects");
  await run(`[...document.querySelectorAll('[role="radio"]')].find((b) => b.textContent.trim() === "Wave").click()`);
  await sleep(300);
  await run(`(() => { const c = document.querySelector('input[type="color"]'); c.value = "#3e8ef7"; c.dispatchEvent(new Event("input", { bubbles: true })); })()`);
  await shot("lights");

  await nav("Macros");
  await shot("macros");
  await nav("Profiles");
  await shot("profiles");
  await nav("Device");
  await shot("device");
} finally {
  ws.close();
  edge.kill();
}
