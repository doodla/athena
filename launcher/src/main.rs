//! `small`: starts the current version of the engine, and when that one is broken, the last good one.
//!
//! It depends on nothing and knows as little as possible about the engine, because it is what is left when an
//! engine does not work. It knows the exit codes and these files:
//!
//! - `versions/current` and `versions/good`, links to directories that hold a `small-engine`;
//! - `versions/broken.jsonl`, where it writes down each version it had to replace.
//!
//! Before any version is installed it installs the `small-engine` that lies next to it, as version `first`. To
//! start over from a newly built one by hand, remove `versions/current`.

use std::collections::VecDeque;
use std::ffi::OsString;
use std::io::{self, BufRead, BufReader, Write};
use std::os::unix::fs::symlink;
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};
use std::{env, fs};

const BROKE: i32 = 70;
const NEW_ENGINE: i32 = 75;
/// What a Rust program ends with when a panic gets past everything.
const PANIC: i32 = 101;
/// Signals a program brings on itself: illegal instruction, trap, abort, bus error, arithmetic, bad memory access.
const OWN_SIGNALS: [i32; 6] = [4, 5, 6, 7, 8, 11];

fn main() -> ExitCode {
    let args: Vec<OsString> = env::args_os().skip(1).collect();
    match launch(&args) {
        Ok(code) => ExitCode::from(code),
        Err(error) => {
            eprintln!("small: the engine could not be started: {error}");
            ExitCode::from(BROKE as u8)
        }
    }
}

fn launch(args: &[OsString]) -> io::Result<u8> {
    let versions = home()?.join("versions");
    let current = versions.join("current");
    if fs::symlink_metadata(&current).is_err() {
        install_first(&versions)?;
    }
    loop {
        let end = start(&current, args);
        let Some(why) = broken(&end) else {
            let end = end?;
            // The command itself is done. Only a run that had more to do goes on, with the new engine.
            let goes_on = args.first().is_some_and(|arg| arg == "run")
                && !args.iter().any(|arg| arg == "--once");
            match end.code {
                Some(NEW_ENGINE) if goes_on => continue,
                Some(NEW_ENGINE) => return Ok(0),
                Some(code) => return Ok(code as u8),
                None => return Ok(128 + end.signal as u8),
            }
        };
        let good = versions.join("good");
        let (bad_dir, good_dir) = (current.canonicalize(), good.canonicalize());
        let Ok(good_dir) = good_dir else {
            eprintln!(
                "small: the engine is broken ({why}), and there is no earlier version that is known to work"
            );
            return Ok(BROKE as u8);
        };
        if bad_dir.as_ref().is_ok_and(|bad| *bad == good_dir) {
            eprintln!(
                "small: the engine is broken ({why}), and it is the last version known to work"
            );
            return Ok(BROKE as u8);
        }
        let bad = bad_dir.or_else(|_| fs::read_link(&current))?;
        eprintln!("small: the engine is broken ({why}); going back to the last good version");
        let errors = end.map_or_else(|error| error.to_string(), |end| end.errors);
        write_down(&versions, &name(&bad), &name(&good_dir), &why, &errors)?;
        point(&versions, "current", &name(&good_dir))?;
    }
}

fn home() -> io::Result<PathBuf> {
    if let Some(home) = env::var_os("SMALL_HOME") {
        return Ok(PathBuf::from(home));
    }
    let user = env::var_os("HOME")
        .ok_or_else(|| io::Error::other("neither SMALL_HOME nor HOME is set"))?;
    Ok(PathBuf::from(user).join(".local/state/small"))
}

fn name(dir: &Path) -> String {
    dir.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

fn install_first(versions: &Path) -> io::Result<()> {
    let built = env::current_exe()?.with_file_name("small-engine");
    let first = versions.join("first");
    fs::create_dir_all(&first)?;
    let fresh = first.join(".small-engine");
    fs::copy(&built, &fresh).map_err(|error| {
        io::Error::new(
            error.kind(),
            format!("cannot install {}: {error}", built.display()),
        )
    })?;
    fs::rename(&fresh, first.join("small-engine"))?;
    point(versions, "current", "first")
}

fn point(versions: &Path, link: &str, version: &str) -> io::Result<()> {
    let fresh = versions.join(format!(".{link}"));
    let _ = fs::remove_file(&fresh);
    symlink(version, &fresh)?;
    fs::rename(&fresh, versions.join(link))
}

struct End {
    code: Option<i32>,
    signal: i32,
    /// The last lines the engine wrote to standard error.
    errors: String,
}

/// Runs the engine and passes its standard error on, keeping the end of it for the investigator.
fn start(version: &Path, args: &[OsString]) -> io::Result<End> {
    // By its real path, so that the engine can tell which version it is.
    let program = version.join("small-engine").canonicalize()?;
    let mut child = Command::new(program)
        .args(args)
        .env("SMALL_LAUNCHED", "1")
        .stderr(Stdio::piped())
        .spawn()?;
    let mut last = VecDeque::new();
    for line in BufReader::new(child.stderr.take().expect("piped")).split(b'\n') {
        let line = line?;
        let _ = io::stderr().write_all(&[&line[..], b"\n"].concat());
        last.push_back(String::from_utf8_lossy(&line).into_owned());
        if last.len() > 40 {
            last.pop_front();
        }
    }
    let status = child.wait()?;
    let errors = Vec::from(last).join("\n");
    Ok(End {
        code: status.code(),
        signal: status.signal().unwrap_or_default(),
        errors,
    })
}

/// Says what is wrong when the engine itself broke. A command or a job that failed is not that.
fn broken(end: &io::Result<End>) -> Option<String> {
    match end {
        Err(error) => Some(format!("it cannot be started: {error}")),
        Ok(End {
            code: Some(code @ (BROKE | PANIC)),
            ..
        }) => Some(format!("exit code {code}")),
        Ok(End {
            code: None, signal, ..
        }) if OWN_SIGNALS.contains(signal) => Some(format!("signal {signal}")),
        Ok(_) => None,
    }
}

fn write_down(
    versions: &Path,
    version: &str,
    good: &str,
    why: &str,
    errors: &str,
) -> io::Result<()> {
    let at = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |time| time.as_secs());
    let line = format!(
        "{{\"at_unix\":{at},\"version\":{},\"good\":{},\"why\":{},\"errors\":{}}}\n",
        quoted(version),
        quoted(good),
        quoted(why),
        quoted(errors)
    );
    fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(versions.join("broken.jsonl"))?
        .write_all(line.as_bytes())
}

/// The text as a JSON string.
fn quoted(text: &str) -> String {
    let mut json = String::from("\"");
    for letter in text.chars() {
        match letter {
            '"' => json.push_str("\\\""),
            '\\' => json.push_str("\\\\"),
            letter if (letter as u32) < 0x20 => json.push_str(&format!("\\u{:04x}", letter as u32)),
            letter => json.push(letter),
        }
    }
    json.push('"');
    json
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_engine_that_broke_by_itself_is_broken() {
        let end = |code, signal| {
            broken(&Ok(End {
                code,
                signal,
                errors: String::new(),
            }))
            .is_some()
        };
        assert!(end(Some(70), 0) && end(Some(101), 0) && end(None, 6) && end(None, 11));
        assert!(
            !end(Some(0), 0)
                && !end(Some(1), 0)
                && !end(Some(75), 0)
                && !end(None, 9)
                && !end(None, 15)
        );
        assert!(broken(&Err(io::Error::other("no such file"))).is_some());
    }

    #[test]
    fn text_is_quoted_for_json() {
        assert_eq!(quoted("a \"b\"\\\n"), r#""a \"b\"\\\u000a""#);
    }
}
