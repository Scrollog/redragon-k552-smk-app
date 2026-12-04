//! Profile and backup files on this PC. A file is named by the screens only by what
//! [`Library::list`] returned, never by a path.

use crate::backups;
use crate::view::Failure;
use k552_core::RuleError;
use k552_core::profile::{Backup, FILE_MAX, Profile};
use serde::{Deserialize, Serialize};
use std::ffi::OsStr;
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use ts_rs::TS;

const NAME_MAX: usize = 40;

#[derive(Debug, Clone)]
pub struct Library {
    pub profiles: PathBuf,
    pub backups: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct Files {
    pub profiles: Vec<ProfileFile>,
    /// The newest first.
    pub backups: Vec<BackupFile>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct ProfileFile {
    pub file: String,
    /// `null` when the file cannot be read.
    pub name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct BackupFile {
    pub file: String,
    pub created: String,
}

/// A file that the screens want to open.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "lowercase")]
#[ts(export)]
pub enum Choice {
    Profile { file: String },
    Backup { file: String },
}

/// The content of an opened file.
#[derive(Debug, Clone, PartialEq)]
pub enum Source {
    Profile(Profile),
    Backup(Backup),
}

fn failure(code: &str, detail: impl ToString) -> Failure {
    Failure { code: code.into(), detail: detail.to_string() }
}

fn io_failure(error: io::Error) -> Failure {
    failure("file_error", error)
}

fn rule_failure(error: RuleError) -> Failure {
    Failure::from(k552_core::Error::from(error))
}

/// Never reads more than the limit, whatever the size of the file.
fn read(path: &Path) -> Result<String, Failure> {
    let mut bytes = Vec::new();
    let file = fs::File::open(path).map_err(io_failure)?;
    file.take(FILE_MAX as u64 + 1).read_to_end(&mut bytes).map_err(io_failure)?;
    if bytes.len() > FILE_MAX {
        return Err(rule_failure(RuleError::FileTooLarge));
    }
    let text = String::from_utf8(bytes).map_err(|_| rule_failure(RuleError::InvalidFile("not text".into())))?;
    // some editors add a mark at the start
    Ok(text.strip_prefix('\u{feff}').map(Into::into).unwrap_or(text))
}

/// Goes through another file, so that a power cut never leaves half a profile.
fn write(path: &Path, text: &str) -> Result<(), Failure> {
    let mut part = path.as_os_str().to_owned();
    part.push(".part");
    let part = PathBuf::from(part);
    let done = fs::File::create(&part).and_then(|mut f| {
        io::Write::write_all(&mut f, text.as_bytes())?;
        f.sync_all()
    });
    done.and_then(|()| fs::rename(&part, path)).map_err(|error| {
        let _ = fs::remove_file(&part);
        io_failure(error)
    })
}

/// What can be shown as a name: no control characters, one line, not too long.
fn clean(name: &str) -> String {
    let text: String = name.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    let short: String = text.trim().chars().take(NAME_MAX).collect();
    short.trim_end().into()
}

fn json_files(folder: &Path) -> Vec<String> {
    let Ok(files) = fs::read_dir(folder) else { return Vec::new() };
    let mut names: Vec<String> = files
        .flatten()
        .map(|f| f.path())
        .filter(|p| p.is_file() && p.extension() == Some(OsStr::new("json")))
        .filter_map(|p| Some(p.file_name()?.to_str()?.to_string()))
        .collect();
    names.sort();
    names
}

/// Only a file that is in the list.
fn known(folder: &Path, file: &str) -> Result<PathBuf, Failure> {
    if json_files(folder).iter().any(|f| f == file) {
        Ok(folder.join(file))
    } else {
        Err(failure("unknown_file", file))
    }
}

fn same(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

impl Library {
    pub fn list(&self) -> Files {
        let profile = |file: String| {
            let text = read(&self.profiles.join(&file)).ok();
            let name = text.and_then(|t| Profile::from_json(&t).ok()).map(|p| clean(&p.name));
            ProfileFile { file, name }
        };
        let mut profiles: Vec<_> = json_files(&self.profiles).into_iter().map(profile).collect();
        profiles.sort_by_key(|p| p.name.as_ref().map(|n| n.to_lowercase()));
        let backup = |file: String| {
            let backup = Backup::from_json(&read(&self.backups.join(&file)).ok()?).ok()?;
            Some(BackupFile { file, created: backup.created })
        };
        let mut backups: Vec<_> = json_files(&self.backups).into_iter().filter_map(backup).collect();
        backups.sort_by(|a, b| (&b.created, &b.file).cmp(&(&a.created, &a.file)));
        Files { profiles, backups }
    }

    pub fn open(&self, choice: &Choice) -> Result<Source, Failure> {
        match choice {
            Choice::Profile { file } => {
                let text = read(&known(&self.profiles, file)?)?;
                Profile::from_json(&text).map(Source::Profile).map_err(rule_failure)
            }
            Choice::Backup { file } => {
                let text = read(&known(&self.backups, file)?)?;
                Backup::from_json(&text).map(Source::Backup).map_err(rule_failure)
            }
        }
    }

    /// A name that can be used for a new profile.
    pub fn free_name(&self, name: &str) -> Result<String, Failure> {
        let name = clean(name);
        if name.is_empty() {
            return Err(failure("invalid_name", "empty"));
        }
        if self.taken(&name) {
            return Err(failure("name_taken", name));
        }
        Ok(name)
    }

    fn taken(&self, name: &str) -> bool {
        self.list().profiles.iter().any(|p| p.name.as_deref().is_some_and(|n| same(n, name)))
    }

    /// Returns the name of the new file.
    pub fn add(&self, profile: &Profile) -> Result<String, Failure> {
        fs::create_dir_all(&self.profiles).map_err(io_failure)?;
        let ascii = |c: char| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' };
        let slug: String = profile.name.chars().map(ascii).collect();
        let name = |n: usize| if n == 1 { format!("profile-{slug}.json") } else { format!("profile-{slug}-{n}.json") };
        let file = (1..).map(name).find(|f| !self.profiles.join(f).exists()).expect("endless");
        write(&self.profiles.join(&file), &profile.to_json())?;
        Ok(file)
    }

    /// Puts `profile` in the place of an existing one, and keeps its name.
    pub fn replace(&self, file: &str, mut profile: Profile) -> Result<(), Failure> {
        let path = known(&self.profiles, file)?;
        let Source::Profile(old) = self.open(&Choice::Profile { file: file.into() })? else { unreachable!() };
        profile.name = old.name;
        write(&path, &profile.to_json())
    }

    pub fn remove(&self, file: &str) -> Result<(), Failure> {
        fs::remove_file(known(&self.profiles, file)?).map_err(io_failure)
    }

    /// Reads a file from anywhere, with a name that is free here. Stores nothing.
    pub fn read_import(&self, path: &Path) -> Result<Profile, Failure> {
        let mut profile = Profile::from_json(&read(path)?).map_err(rule_failure)?;
        let base = match clean(&profile.name) {
            empty if empty.is_empty() => "?".into(),
            name => name,
        };
        // shorter, so that the number always fits
        let short: String = base.chars().take(NAME_MAX - 6).collect();
        let name = |n: usize| if n == 1 { base.clone() } else { format!("{short} ({n})") };
        profile.name = (1..).map(name).find(|n| !self.taken(n)).expect("endless");
        Ok(profile)
    }

    /// The name to offer for an exported file.
    pub fn export_name(&self, file: &str) -> Result<String, Failure> {
        let Source::Profile(profile) = self.open(&Choice::Profile { file: file.into() })? else { unreachable!() };
        let safe = |c: char| if r#"<>:"/\|?*."#.contains(c) { '-' } else { c };
        Ok(format!("K552 {}.json", clean(&profile.name).chars().map(safe).collect::<String>()))
    }

    pub fn export(&self, file: &str, to: &Path) -> Result<(), Failure> {
        let Source::Profile(profile) = self.open(&Choice::Profile { file: file.into() })? else { unreachable!() };
        write(to, &profile.to_json())
    }

    pub fn add_backup(&self, backup: &Backup) -> Result<String, Failure> {
        backups::store(&self.backups, backup).map_err(io_failure)
    }
}
