//! Copies of the keyboard memory on this PC. They are never overwritten.

use k552_core::profile::Backup;
use k552_core::protocol::Number;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::Path;
use time::OffsetDateTime;
use time::macros::format_description;

pub fn now() -> String {
    let format = format_description!("[year]-[month]-[day]T[hour]-[minute]-[second]Z");
    OffsetDateTime::now_utc().format(&format).expect("fixed format")
}

/// Whether a complete backup of this keyboard is already stored.
pub fn exists(folder: &Path, number: Option<Number>) -> bool {
    let complete = |b: Backup| b.number == number && b.regions().is_ok();
    let Ok(files) = fs::read_dir(folder) else { return false };
    files.flatten().any(|f| fs::read_to_string(f.path()).is_ok_and(|text| Backup::from_json(&text).is_ok_and(complete)))
}

/// Returns the name of the new file.
pub fn store(folder: &Path, backup: &Backup) -> io::Result<String> {
    fs::create_dir_all(folder)?;
    for n in 1.. {
        let suffix = if n == 1 { String::new() } else { format!("-{n}") };
        let name = format!("backup-{}{suffix}.json", backup.created);
        match OpenOptions::new().write(true).create_new(true).open(folder.join(&name)) {
            Ok(mut file) => {
                file.write_all(backup.to_json().as_bytes())?;
                file.sync_all()?;
                return Ok(name);
            }
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
    }
    unreachable!()
}
