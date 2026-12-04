//! The K552 app. See `docs/design.md`.

pub mod backups;
pub mod finder;
pub mod library;
pub mod view;
pub mod worker;

use finder::{Finder, UsbFinder};
use k552_core::layout::{KEYS, Key};
use k552_core::lights::Lights;
use k552_core::macros::Macro;
#[cfg(debug_assertions)]
use k552_core::sim::SimKeyboard;
use library::{Choice, Files, Library, Source};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System};
use tauri::{AppHandle, Emitter, Manager, State, Window, WindowEvent};
use tauri_plugin_dialog::{DialogExt, FilePath};
use view::{AppState, Failure, Preview};
use worker::{Command, Worker};

const LAYERS_MAX: usize = 4;
/// A keyboard that does not answer cannot hold the app forever.
const CLOSE_LIMIT: Duration = Duration::from_secs(10);

struct Shared {
    state: Arc<Mutex<AppState>>,
    commands: Mutex<Sender<Command>>,
    library: Library,
}

impl Shared {
    fn send(&self, command: Command) {
        // fails only while the app is closing
        let _ = self.commands.lock().expect("commands lock").send(command);
    }
}

/// Sends a command and waits for the keyboard.
fn ask<T>(shared: &Shared, command: impl FnOnce(Sender<Result<T, Failure>>) -> Command) -> Result<T, Failure> {
    let (reply, answer) = mpsc::channel();
    shared.send(command(reply));
    answer.recv().unwrap_or_else(|_| Err(Failure { code: "disconnected".into(), detail: "closing".into() }))
}

#[tauri::command]
fn get_layout() -> Vec<Key> {
    KEYS.clone()
}

/// What each key does from the factory. A keyboard may have fewer layers.
#[tauri::command]
fn get_factory() -> view::Layers {
    view::layers(&k552_core::defaults::keymap_bytes(LAYERS_MAX))
}

#[tauri::command]
fn get_state(shared: State<Shared>) -> AppState {
    shared.state.lock().expect("state lock").clone()
}

#[tauri::command]
fn choose_device(id: String, shared: State<Shared>) {
    shared.send(Command::Choose(id));
}

#[tauri::command]
fn reload(shared: State<Shared>) {
    shared.send(Command::Reload);
}

#[tauri::command]
fn watch_lights(on: bool, shared: State<Shared>) {
    shared.send(Command::WatchLights(on));
}

#[tauri::command(async)]
fn set_lights(lights: Lights, shared: State<Shared>) -> Result<(), Failure> {
    ask(&shared, |reply| Command::SetLights(lights, reply))
}

#[tauri::command(async)]
fn set_key(layer: usize, key: String, code: u16, shared: State<Shared>) -> Result<(), Failure> {
    ask(&shared, |reply| Command::SetKey { layer, key, code, reply })
}

#[tauri::command(async)]
fn swap_keys(layer: usize, a: String, b: String, shared: State<Shared>) -> Result<(), Failure> {
    ask(&shared, |reply| Command::SwapKeys { layer, a, b, reply })
}

#[tauri::command(async)]
fn set_colors(colors: BTreeMap<String, String>, shared: State<Shared>) -> Result<(), Failure> {
    ask(&shared, |reply| Command::SetColors(colors, reply))
}

#[tauri::command(async)]
fn set_macros(macros: Vec<Macro>, shared: State<Shared>) -> Result<(), Failure> {
    ask(&shared, |reply| Command::SetMacros(macros, reply))
}

#[tauri::command(async)]
fn discard(shared: State<Shared>) -> Result<(), Failure> {
    ask(&shared, Command::Discard)
}

#[tauri::command(async)]
fn restore(wanted: bool, shared: State<Shared>) -> Result<(), Failure> {
    ask(&shared, |reply| Command::Restore(wanted, reply))
}

#[tauri::command(async)]
fn save(all: bool, shared: State<Shared>) -> Result<(), Failure> {
    ask(&shared, |reply| Command::Save(all, reply))
}

#[tauri::command(async)]
fn factory_reset(mask: u8, shared: State<Shared>) -> Result<(), Failure> {
    ask(&shared, |reply| Command::FactoryReset(mask, reply))
}

#[tauri::command(async)]
fn give_number(shared: State<Shared>) -> Result<(), Failure> {
    ask(&shared, Command::GiveNumber)
}

#[tauri::command(async)]
fn restart(shared: State<Shared>) -> Result<(), Failure> {
    ask(&shared, Command::Restart)
}

/// Closes the app, and leaves in the keyboard what is there.
#[tauri::command(async)]
fn quit(app: AppHandle, shared: State<Shared>) {
    let (reply, answer) = mpsc::channel();
    shared.send(Command::Stop(reply));
    let _ = answer.recv_timeout(CLOSE_LIMIT);
    app.exit(0);
}

/// Waits for what is being written, then closes the app or asks what to do with the
/// changes that were not saved.
fn close(app: AppHandle) {
    let (reply, answer) = mpsc::channel();
    app.state::<Shared>().send(Command::Close(reply));
    if answer.recv_timeout(CLOSE_LIMIT) != Ok(true) {
        return app.exit(0);
    }
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
    let _ = app.emit("ask_close", ());
}

#[tauri::command(async)]
fn list_files(shared: State<Shared>) -> Files {
    shared.library.list()
}

/// What opening a file would change.
#[tauri::command(async)]
fn preview_file(choice: Choice, shared: State<Shared>) -> Result<Preview, Failure> {
    let source = Box::new(shared.library.open(&choice)?);
    ask(&shared, |reply| Command::Preview(source, reply))
}

#[tauri::command(async)]
fn load_file(choice: Choice, shared: State<Shared>) -> Result<(), Failure> {
    let source = Box::new(shared.library.open(&choice)?);
    ask(&shared, |reply| Command::Load(source, reply))
}

#[tauri::command(async)]
fn add_profile(name: String, shared: State<Shared>) -> Result<(), Failure> {
    let name = shared.library.free_name(&name)?;
    let profile = ask(&shared, |reply| Command::CurrentProfile(name, reply))?;
    shared.library.add(&profile).map(|_| ())
}

#[tauri::command(async)]
fn replace_profile(file: String, shared: State<Shared>) -> Result<(), Failure> {
    let profile = ask(&shared, |reply| Command::CurrentProfile(String::new(), reply))?;
    shared.library.replace(&file, profile)
}

#[tauri::command(async)]
fn remove_profile(file: String, shared: State<Shared>) -> Result<(), Failure> {
    shared.library.remove(&file)
}

#[tauri::command(async)]
fn add_backup(shared: State<Shared>) -> Result<(), Failure> {
    let backup = ask(&shared, Command::CurrentBackup)?;
    shared.library.add_backup(&backup).map(|_| ())
}

fn chosen(file: Option<FilePath>) -> Option<PathBuf> {
    file.and_then(|f| f.into_path().ok())
}

/// Asks for a file and stores it as a profile. Returns its name in the list, or nothing if
/// the person gave up. Only what the connected keyboard accepts is stored.
#[tauri::command(async)]
fn import_profile(window: Window, shared: State<Shared>) -> Result<Option<String>, Failure> {
    let dialog = window.dialog().file().set_parent(&window).add_filter("K552", &["json"]);
    let Some(path) = chosen(dialog.blocking_pick_file()) else { return Ok(None) };
    let profile = shared.library.read_import(&path)?;
    ask(&shared, |reply| Command::Preview(Box::new(Source::Profile(profile.clone())), reply))?;
    shared.library.add(&profile).map(Some)
}

/// Returns whether the file was written.
#[tauri::command(async)]
fn export_profile(file: String, window: Window, shared: State<Shared>) -> Result<bool, Failure> {
    let name = shared.library.export_name(&file)?;
    let dialog = window.dialog().file().set_parent(&window).add_filter("K552", &["json"]).set_file_name(name);
    let Some(path) = chosen(dialog.blocking_save_file()) else { return Ok(false) };
    shared.library.export(&file, &path).map(|()| true)
}

/// Only a hint: its colors cover those of the keyboard.
#[tauri::command(async)]
fn signalrgb_open() -> bool {
    let Ok(mut system) = System::new() else { return false };
    system.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing());
    system.processes().values().any(|p| p.name().eq_ignore_ascii_case("SignalRgb.exe"))
}

/// Keys that are switched on or off. Windows keeps their state, not the keyboard.
#[derive(serde::Serialize)]
struct ToggleKeys {
    caps: bool,
    scroll: bool,
}

#[tauri::command]
fn toggle_keys() -> ToggleKeys {
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_CAPITAL, VK_SCROLL};
        // the lowest bit says whether it is on
        let on = |key: u16| unsafe { GetKeyState(key as i32) & 1 != 0 };
        ToggleKeys { caps: on(VK_CAPITAL), scroll: on(VK_SCROLL) }
    }
    #[cfg(not(windows))]
    ToggleKeys { caps: false, scroll: false }
}

fn start<F: Finder + 'static>(
    app: &AppHandle,
    finder: F,
    suffix: &str,
    state: Arc<Mutex<AppState>>,
    (sender, commands): (Sender<Command>, Receiver<Command>),
) {
    let folder = app.path().app_data_dir().expect("app data folder");
    let folder = |name: &str| folder.join(format!("{name}{suffix}"));
    let library = Library { profiles: folder("profiles"), backups: folder("backups") };
    let backups = library.backups.clone();
    app.manage(Shared { state: state.clone(), commands: Mutex::new(sender), library });
    let app = app.clone();
    let notify = Box::new(move |new: &AppState| {
        *state.lock().expect("state lock") = new.clone();
        let _ = app.emit("state", new);
    });
    std::thread::spawn(move || Worker::new(finder, backups, notify).run(commands));
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let state = Arc::new(Mutex::new(AppState::Searching));
            let commands = mpsc::channel();
            #[cfg(debug_assertions)]
            if let Some(version) = std::env::var_os("K552_SIM") {
                let keyboard = if version == "2" { SimKeyboard::v2() } else { SimKeyboard::new() };
                let finder = finder::SimFinder { keyboards: vec![keyboard] };
                start(app.handle(), finder, "-simulator", state, commands);
                return Ok(());
            }
            start(app.handle(), UsbFinder::default(), "", state, commands);
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let app = window.app_handle().clone();
                std::thread::spawn(move || close(app));
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_layout,
            get_factory,
            set_key,
            swap_keys,
            set_colors,
            set_macros,
            save,
            factory_reset,
            give_number,
            restart,
            quit,
            list_files,
            preview_file,
            load_file,
            add_profile,
            replace_profile,
            remove_profile,
            add_backup,
            import_profile,
            export_profile,
            get_state,
            choose_device,
            reload,
            watch_lights,
            set_lights,
            discard,
            restore,
            signalrgb_open,
            toggle_keys
        ])
        .run(tauri::generate_context!())
        .expect("the app could not start");
}
