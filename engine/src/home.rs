//! The directory that holds all private state, and the few ways files in it are read and written.

use crate::Bug;
use anyhow::{Context, Result};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use std::fs::{self, File, OpenOptions, TryLockError};
use std::io::{ErrorKind, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

#[derive(Clone)]
pub struct Home(pub PathBuf);

impl Home {
    pub fn find() -> Result<Home> {
        let path = match std::env::var_os("SMALL_HOME") {
            Some(path) => PathBuf::from(path),
            None => PathBuf::from(std::env::var_os("HOME").context("neither SMALL_HOME nor HOME is set")?)
                .join(".local/state/small"),
        };
        fs::create_dir_all(&path).with_context(|| format!("cannot create {}", path.display()))?;
        // Real paths, because the sandbox compares paths after following symbolic links.
        Ok(Home(path.canonicalize()?))
    }

    pub fn owner(&self) -> PathBuf {
        self.0.join("owner.toml")
    }
    pub fn jobs(&self) -> PathBuf {
        self.0.join("jobs")
    }
    pub fn job(&self, id: &str) -> PathBuf {
        self.jobs().join(id)
    }
    pub fn mirror(&self) -> PathBuf {
        self.0.join("mirror.git")
    }
    pub fn failures(&self) -> PathBuf {
        self.0.join("failures.jsonl")
    }
    pub fn sources(&self) -> PathBuf {
        self.0.join("sources")
    }
    pub fn versions(&self) -> PathBuf {
        self.0.join("versions")
    }
    pub fn notebook(&self) -> PathBuf {
        self.0.join("notebook")
    }

    /// Only one run may work at a time. The operating system drops the lock when its holder dies, so a lock left
    /// by a dead process never has to be recognised.
    pub fn lock(&self) -> Result<Option<File>> {
        let path = self.0.join("lock");
        let mut file = OpenOptions::new().read(true).write(true).create(true).truncate(false).open(&path)?;
        match file.try_lock() {
            Ok(()) => {
                file.set_len(0)?;
                write!(file, "{}", std::process::id())?;
                Ok(Some(file))
            }
            Err(TryLockError::WouldBlock) => Ok(None),
            Err(TryLockError::Error(error)) => Err(error).with_context(|| format!("cannot lock {}", path.display())),
        }
    }
}

/// Replaces a file so that a reader, or the next run after a crash, sees either the old content or the new.
pub fn write_atomic(path: &Path, content: &[u8]) -> Result<()> {
    let write = || -> std::io::Result<()> {
        fs::create_dir_all(path.parent().expect("files in home have a parent"))?;
        let mut name = path.file_name().expect("files in home have a name").to_owned();
        name.push(".tmp");
        let temporary = path.with_file_name(name);
        // What an interrupted run left, or a link somebody put there, is replaced and not written through.
        drop(fs::remove_file(&temporary));
        let mut file = File::create_new(&temporary)?;
        file.write_all(content)?;
        file.sync_all()?;
        fs::rename(&temporary, path)
    };
    write().with_context(|| format!("cannot write {}", path.display()))
}

pub fn write_json(path: &Path, value: &impl Serialize) -> Result<()> {
    write_atomic(path, format!("{}\n", serde_json::to_string_pretty(value)?).as_bytes())
}

/// State this engine cannot read is the engine's own fault, and a reason for the launcher to go back to the last
/// good version, so it is reported as a bug.
pub fn read_json<T: DeserializeOwned>(path: &Path) -> Result<T> {
    let text = fs::read_to_string(path).with_context(|| format!("cannot read {}", path.display()))?;
    serde_json::from_str(&text)
        .map_err(|error| Bug(format!("{} does not hold what this engine expects: {error}", path.display())).into())
}

/// Adds one line. A line cut short by a crash is closed first, so that it cannot spoil the new one.
pub fn append_line(path: &Path, value: &impl Serialize) -> Result<()> {
    let append = || -> Result<()> {
        fs::create_dir_all(path.parent().expect("files in home have a parent"))?;
        let mut file = OpenOptions::new().read(true).append(true).create(true).open(path)?;
        let mut line = String::new();
        if file.seek(SeekFrom::End(0))? > 0 {
            let mut last = [0];
            file.seek(SeekFrom::End(-1))?;
            file.read_exact(&mut last)?;
            if last != *b"\n" {
                line.push('\n');
            }
        }
        line.push_str(&serde_json::to_string(value)?);
        line.push('\n');
        file.write_all(line.as_bytes())?;
        Ok(file.sync_data()?)
    };
    append().with_context(|| format!("cannot add to {}", path.display()))
}

/// Every whole line of a `.jsonl` file; no file means no lines.
pub fn read_lines(path: &Path) -> Result<Vec<Value>> {
    let text = match fs::read(path) {
        Ok(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error).with_context(|| format!("cannot read {}", path.display())),
    };
    let mut values = Vec::new();
    for (number, line) in text.lines().enumerate().filter(|(_, line)| !line.trim().is_empty()) {
        match serde_json::from_str(line) {
            Ok(value) => values.push(value),
            Err(error) => eprintln!("skipping line {} of {}: {error}", number + 1, path.display()),
        }
    }
    Ok(values)
}

/// Removes a directory if it is there. What an interrupted run started may still be writing into it for a moment.
pub fn remove_dir(path: &Path) -> Result<()> {
    let mut tries = 0;
    loop {
        match fs::remove_dir_all(path) {
            Ok(()) => return Ok(()),
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
            Err(error) if error.kind() == ErrorKind::DirectoryNotEmpty && tries < 20 => {
                tries += 1;
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            Err(error) => {
                return Err(error).with_context(|| format!("cannot remove {}", path.display()));
            }
        }
    }
}

/// The last part of a long text, cut at a line.
pub fn tail(text: &str, max: usize) -> &str {
    if text.len() <= max {
        return text;
    }
    let mut start = text.len() - max;
    while !text.is_char_boundary(start) {
        start += 1;
    }
    let rest = &text[start..];
    rest.find('\n').map_or(rest, |newline| &rest[newline + 1..])
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread::sleep;
    use std::time::{Duration, Instant};

    #[test]
    fn a_line_cut_short_by_a_crash_does_not_spoil_the_next() {
        let dir = crate::testing::temp("lines");
        let path = dir.join("x.jsonl");
        append_line(&path, &serde_json::json!({"n": 1})).unwrap();
        fs::write(&path, [fs::read(&path).unwrap(), b"{\"n\": ".to_vec()].concat()).unwrap();
        append_line(&path, &serde_json::json!({"n": 3})).unwrap();
        let numbers: Vec<_> = read_lines(&path).unwrap().iter().map(|v| v["n"].as_i64().unwrap()).collect();
        assert_eq!(numbers, [1, 3]);
    }

    #[test]
    fn a_lock_keeps_others_out_and_goes_with_its_holder() {
        let home = Home(crate::testing::temp("lock"));
        fs::write(home.0.join("lock"), "999999").unwrap();
        let held = home.lock().unwrap();
        assert!(held.is_some(), "a lock file left by a dead process is no obstacle");
        assert!(home.lock().unwrap().is_none());
        drop(held);
        // A process that another test is starting holds a copy of every open file until it runs its program.
        let deadline = Instant::now() + Duration::from_secs(10);
        while home.lock().unwrap().is_none() {
            assert!(Instant::now() < deadline, "the lock goes with its holder");
            sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn unreadable_state_counts_as_a_bug() {
        let path = crate::testing::temp("bad").join("job.json");
        fs::write(&path, "{}x").unwrap();
        let error = read_json::<Value>(&path).unwrap_err();
        assert!(error.is::<Bug>());
    }

    #[test]
    fn tail_keeps_whole_lines() {
        assert_eq!(tail("one\ntwo\nthree\n", 8), "three\n");
        assert_eq!(tail("short", 8), "short");
    }
}
