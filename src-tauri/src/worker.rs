//! The only place that talks to the keyboard. It runs in its own thread.

use crate::backups;
use crate::finder::{Connection, Finder};
use crate::library::Source;
use crate::view::{AppState, BackupState, Device, Failure, Keyboard, Preview};
use k552_core::colors;
use k552_core::lights::Lights;
use k552_core::macros::Macro;
use k552_core::profile::{Backup, Profile};
use k552_core::protocol::Number;
use k552_core::{Error, Regions, RuleError, Session, TransportError};
use std::collections::BTreeMap;
use std::hash::{BuildHasher, RandomState};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

const SEARCH_EVERY: Duration = Duration::from_secs(2);
const CHECK_EVERY: Duration = Duration::from_secs(1);
const READ_LIGHTS_EVERY: Duration = Duration::from_secs(2);
const RESTART_PAUSE: Duration = Duration::from_secs(2);
const RESTART_LIMIT: Duration = Duration::from_secs(10);

pub type Reply = Sender<Result<(), Failure>>;

pub enum Command {
    /// Which keyboard to use, when there is more than one.
    Choose(String),
    /// Read everything again, or try again after an error.
    Reload,
    /// Reads the lights and the status from time to time, to follow the keyboard.
    WatchLights(bool),
    /// Temporary, like every change here: nothing is saved.
    SetLights(Lights, Reply),
    SetKey {
        layer: usize,
        key: String,
        code: u16,
        reply: Reply,
    },
    SwapKeys {
        layer: usize,
        a: String,
        b: String,
        reply: Reply,
    },
    /// Key name to `#RRGGBB`.
    SetColors(BTreeMap<String, String>, Reply),
    /// All of them, in order.
    SetMacros(Vec<Macro>, Reply),
    /// What opening a file would change. Changes nothing.
    Preview(Box<Source>, Sender<Result<Preview, Failure>>),
    Load(Box<Source>, Reply),
    /// The current draft, as a profile with this name.
    CurrentProfile(String, Sender<Result<Profile, Failure>>),
    /// What is in the keyboard now, as a backup.
    CurrentBackup(Sender<Result<Backup, Failure>>),
    /// Permanent. `true` stores everything, also what was changed before this session.
    Save(bool, Reply),
    /// Makes a backup first, and gives up without it. The mask chooses the regions.
    FactoryReset(u8, Reply),
    /// Permanent. Gives a number to a keyboard that has none.
    GiveNumber(Reply),
    Restart(Reply),
    /// Answers whether there are unsaved changes. Without them, the thread ends.
    Close(Sender<bool>),
    /// Ends the thread, when nothing is being written.
    Stop(Sender<()>),
    Discard(Reply),
    /// Sends again the changes from before the cable was pulled, or forgets them.
    Restore(bool, Reply),
}

fn set_colors(session: &mut Session<Connection>, list: &BTreeMap<String, String>) -> Result<(), Error> {
    let read = |(key, text): (&String, &String)| Some((key.clone(), colors::from_hex(text)?));
    let list: Option<Vec<_>> = list.iter().map(read).collect();
    let list = list.ok_or(RuleError::OutOfRange("color"))?;
    session.set_colors(list.iter().map(|(key, color)| (key.as_str(), *color)))
}

/// Any number but zero, which means "none".
fn new_number() -> Number {
    let bits = RandomState::new().hash_one(0) as u32;
    bits.max(1).to_be_bytes()
}

pub struct Worker<F: Finder> {
    finder: F,
    backups: PathBuf,
    notify: Box<dyn Fn(&AppState) + Send>,
    state: AppState,
    session: Option<Session<Connection>>,
    /// Devices seen at the last failure or question: nothing happens until they change.
    waiting: Option<Vec<Device>>,
    backup: BackupState,
    /// Edits kept from a keyboard that was unplugged, and its number.
    lost: Option<(Regions, Option<Number>)>,
    /// When the lights were last read; `None` when nobody is looking.
    watching: Option<Instant>,
    /// When the keyboard was asked to restart.
    restarted: Option<Instant>,
    pub read_lights_every: Duration,
    pub restart_pause: Duration,
    pub restart_limit: Duration,
}

impl<F: Finder> Worker<F> {
    pub fn new(finder: F, backups: PathBuf, notify: Box<dyn Fn(&AppState) + Send>) -> Self {
        Worker {
            finder,
            backups,
            notify,
            state: AppState::Searching,
            session: None,
            waiting: None,
            backup: BackupState::Exists,
            lost: None,
            watching: None,
            restarted: None,
            read_lights_every: READ_LIGHTS_EVERY,
            restart_pause: RESTART_PAUSE,
            restart_limit: RESTART_LIMIT,
        }
    }

    pub fn state(&self) -> &AppState {
        &self.state
    }

    pub fn run(mut self, commands: Receiver<Command>) {
        loop {
            self.tick();
            let pause = if self.session.is_some() { CHECK_EVERY } else { SEARCH_EVERY };
            match commands.recv_timeout(pause) {
                Ok(command) => {
                    if !self.handle(command) {
                        return;
                    }
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    }

    /// Returns `false` when the thread must end.
    pub fn handle(&mut self, command: Command) -> bool {
        match command {
            Command::Choose(id) => {
                // only an id from the question that is on screen
                let AppState::Choose { devices } = &self.state else { return true };
                if let Some(device) = devices.iter().find(|d| d.id == id).cloned() {
                    let devices = devices.clone();
                    self.connect(&device, devices);
                }
            }
            Command::Reload => {
                self.close();
                self.tick();
            }
            Command::WatchLights(on) => self.watching = on.then(Instant::now),
            Command::SetLights(lights, reply) => self.edit(reply, |s| s.set_lights(lights)),
            Command::SetKey { layer, key, code, reply } => self.edit(reply, |s| s.set_key(layer, &key, code)),
            Command::SwapKeys { layer, a, b, reply } => self.edit(reply, |s| s.swap_keys(layer, &a, &b)),
            Command::SetColors(list, reply) => self.edit(reply, |s| set_colors(s, &list)),
            Command::SetMacros(list, reply) => self.edit(reply, |s| s.set_macros(&list)),
            Command::Preview(source, reply) => {
                let _ = reply.send(self.ask(|s| {
                    let new = match &*source {
                        Source::Profile(profile) => s.try_profile(profile)?,
                        Source::Backup(backup) => s.try_backup(backup)?,
                    };
                    Preview::new(s, &new)
                }));
            }
            Command::Load(source, reply) => self.edit(reply, |s| match &*source {
                Source::Profile(profile) => s.load_profile(profile),
                Source::Backup(backup) => s.load_backup(backup),
            }),
            Command::CurrentProfile(name, reply) => {
                let _ = reply.send(self.ask(|s| s.profile(&name)));
            }
            Command::CurrentBackup(reply) => {
                let _ = reply.send(self.ask(|s| Ok(s.backup(&backups::now()))));
            }
            Command::Save(all, reply) => {
                self.edit(reply, |s| {
                    if all { s.save_all() } else { s.save() }?;
                    let _ = s.refresh_status(); // what was asked already worked
                    Ok(())
                });
            }
            Command::FactoryReset(mask, reply) => self.factory_reset(mask, reply),
            Command::GiveNumber(reply) => self.edit(reply, |s| match s.info().number {
                Some(_) => Ok(()),
                None => s.set_number(new_number()),
            }),
            Command::Restart(reply) => self.restart(reply),
            Command::Close(reply) => {
                let unsaved = self.session.as_ref().is_some_and(|s| s.unsaved() != 0);
                let _ = reply.send(unsaved);
                return unsaved;
            }
            Command::Stop(reply) => {
                let _ = reply.send(());
                return false;
            }
            Command::Discard(reply) => self.edit(reply, |s| s.discard()),
            Command::Restore(wanted, reply) => {
                let lost = self.lost.take().filter(|_| wanted);
                self.edit(reply, |s| match lost {
                    Some((draft, number)) if number == s.info().number => s.adopt_draft(&draft),
                    _ => Ok(()),
                });
            }
        }
        true
    }

    fn factory_reset(&mut self, mask: u8, reply: Reply) {
        let made = self.ask(|s| Ok(s.backup(&backups::now()))).and_then(|backup| {
            let stored = backups::store(&self.backups, &backup);
            stored.map_err(|e| Failure { code: "file_error".into(), detail: e.to_string() })
        });
        match made {
            Ok(_) => self.edit(reply, |s| {
                s.factory_reset(mask)?;
                let _ = s.refresh_status(); // what was asked already worked
                Ok(())
            }),
            Err(failure) => {
                let _ = reply.send(Err(failure));
            }
        }
    }

    /// What was not saved is gone: it is not offered again.
    fn restart(&mut self, reply: Reply) {
        let Some(session) = self.session.take() else {
            let _ = reply.send(Err(Error::Transport(TransportError::Disconnected).into()));
            return;
        };
        let result = session.restart();
        if result.is_ok() {
            self.lost = None;
            self.waiting = None;
            self.restarted = Some(Instant::now());
            self.set(AppState::Restarting);
        } else {
            self.lose();
        }
        let _ = reply.send(result.map_err(Failure::from));
    }

    /// Whether the keyboard is still expected back from a restart.
    fn coming_back(&mut self) -> bool {
        self.restarted = self.restarted.filter(|at| at.elapsed() < self.restart_limit);
        self.restarted.is_some()
    }

    /// Asks something that sends nothing to the keyboard.
    fn ask<T>(&self, question: impl FnOnce(&Session<Connection>) -> Result<T, Error>) -> Result<T, Failure> {
        match &self.session {
            None => Err(Error::Transport(TransportError::Disconnected).into()),
            Some(session) => question(session).map_err(Failure::from),
        }
    }

    /// Changes the draft, sends it and answers the screen.
    fn edit(&mut self, reply: Reply, change: impl FnOnce(&mut Session<Connection>) -> Result<(), Error>) {
        let result = match &mut self.session {
            None => Err(Error::Transport(TransportError::Disconnected)),
            Some(session) => change(session).and_then(|()| session.apply()),
        };
        match &result {
            Err(Error::Transport(_)) => self.lose(),
            Err(_) => {
                // show what is really in the keyboard
                if let Some(session) = &mut self.session {
                    session.drop_pending();
                }
                self.show();
            }
            Ok(()) => self.show(),
        }
        let _ = reply.send(result.map_err(Failure::from));
    }

    /// Forgets the connection, but not the edits.
    fn close(&mut self) {
        if let Some(session) = self.session.take().filter(|s| s.unsaved() != 0) {
            self.lost = Some((session.draft().clone(), session.info().number));
        }
        self.waiting = None;
    }

    fn lose(&mut self) {
        self.close();
        self.set(AppState::Searching);
    }

    fn show(&mut self) {
        if let Some(session) = &self.session {
            let info = session.info();
            let restorable =
                self.lost.as_ref().is_some_and(|(d, n)| d.fits(info) && d != session.draft() && *n == info.number);
            let keyboard = Box::new(Keyboard::new(session, self.backup.clone(), restorable));
            self.set(AppState::Connected { keyboard });
        }
    }

    fn read_lights(&mut self) {
        let Some(last) = self.watching else { return };
        if last.elapsed() < self.read_lights_every {
            return;
        }
        self.watching = Some(Instant::now());
        match self.session.as_mut().map(|s| Ok(s.refresh_lights()? | s.refresh_status()?)) {
            Some(Err(Error::Transport(_))) => self.lose(),
            Some(Ok(true)) => self.show(),
            _ => {} // a lost reply is not worth a message: it is read again soon
        }
    }

    /// Called from time to time.
    pub fn tick(&mut self) {
        if let Some(session) = &mut self.session {
            if session.alive().is_ok() {
                self.read_lights();
            } else {
                self.lose(); // and give Windows a moment before searching
            }
            return;
        }
        // right after a restart, Windows still lists the keyboard that is going away
        if self.restarted.is_some_and(|at| at.elapsed() < self.restart_pause) {
            return;
        }
        match self.finder.list() {
            Err(error) => self.set(AppState::failed(&Error::Transport(error))),
            Ok(devices) if self.waiting.as_ref() == Some(&devices) => {}
            Ok(devices) => match devices.as_slice() {
                [] if self.coming_back() => {}
                [] => {
                    self.waiting = None;
                    self.set(AppState::Searching);
                }
                [only] => {
                    let only = only.clone();
                    self.connect(&only, devices);
                }
                _ => {
                    self.waiting = Some(devices.clone());
                    self.set(AppState::Choose { devices });
                }
            },
        }
    }

    fn connect(&mut self, device: &Device, seen: Vec<Device>) {
        self.set(AppState::Reading);
        let coming_back = self.coming_back();
        let opened = self.finder.open(&device.id).map_err(Error::Transport);
        match opened.and_then(Session::connect) {
            Ok(session) => {
                self.backup = self.first_backup(&session);
                self.session = Some(session);
                self.waiting = None;
                self.restarted = None;
                self.show();
            }
            Err(_) if coming_back => self.set(AppState::Restarting), // not ready yet
            Err(error) => {
                self.waiting = Some(seen);
                self.set(AppState::failed(&error));
            }
        }
    }

    fn first_backup(&self, session: &Session<Connection>) -> BackupState {
        if backups::exists(&self.backups, session.info().number) {
            return BackupState::Exists;
        }
        match backups::store(&self.backups, &session.backup(&backups::now())) {
            Ok(file) => BackupState::Created { file },
            Err(error) => BackupState::Failed { detail: error.to_string() },
        }
    }

    fn set(&mut self, state: AppState) {
        if self.state != state {
            self.state = state;
            (self.notify)(&self.state);
        }
    }
}
