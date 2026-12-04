// Builds the Windows installer. Usage: npm run installer
// Rust keeps source paths inside the program, and they hold the name of the Windows user.
// They are replaced here, and the result is checked.
import { execSync } from "node:child_process";
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { homedir } from "node:os";
import { basename, join, resolve } from "node:path";

const root = resolve(import.meta.dirname, "..");
const home = homedir();
const cargo = process.env.CARGO_HOME ?? join(home, ".cargo");
const rustup = process.env.RUSTUP_HOME ?? join(home, ".rustup");

// the last one that matches wins
const paths = { home: home, rustup, cargo, app: root };
const flags = Object.entries(paths).map(([name, path]) => `--remap-path-prefix=${path}=/${name}`);
flags.push("-Clink-arg=/PDBALTPATH:%_PDB%");

const version = JSON.parse(readFileSync(join(root, "src-tauri/tauri.conf.json"), "utf8")).version;
// a folder of its own: other flags would build everything again each time
const target = join(root, "target", "installer");
const env = { ...process.env, CARGO_ENCODED_RUSTFLAGS: flags.join("\x1f"), CARGO_TARGET_DIR: target };
execSync("npx tauri build --bundles nsis", { cwd: root, env, stdio: "inherit" });

const program = join(target, "release", "k552-app.exe");
const folder = join(target, "release", "bundle", "nsis");
const installer = readdirSync(folder).find((f) => f.includes(version) && f.endsWith("-setup.exe"));
if (!installer || !existsSync(program)) throw new Error("the installer was not made");

const user = basename(home);
for (const file of [program, join(folder, installer)]) {
  const bytes = readFileSync(file);
  const found = ["latin1", "utf16le"].some((text) => bytes.includes(Buffer.from(user, text)));
  if (found) throw new Error(`${file} holds the name of the Windows user`);
}
console.log(`\nInstaller, without personal paths: ${join(folder, installer)}`);
