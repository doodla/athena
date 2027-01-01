//! The lab: runs the pinned firstmate for real in a throwaway place and records what happens.
//!
//! `lab run <firstmate tree> <record>` is the one command. The same program also plays the scripted model and, under
//! the names `ps` and `tmux`, two small translators; see [`model`] and [`proc`].

mod handle;
mod home;
mod model;
mod proc;
mod record;
mod scenes;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::Instant;

use anyhow::{Result, bail};
use serde_json::{Value, json};

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let name = Path::new(&args[0]).file_name().and_then(|n| n.to_str()).unwrap_or("lab").to_owned();
    let words: Vec<&str> = args[1..].iter().map(String::as_str).collect();
    match (name.as_str(), words.as_slice()) {
        ("ps", _) => proc::ps(&args[1..]),
        (_, ["model", dir]) => model::serve(Path::new(dir)),
        (_, ["handle"]) => handle::wake(),
        (_, ["run", tree, out, only @ ..]) => run(Path::new(tree), Path::new(out), only),
        _ => bail!("usage: lab run <firstmate tree> <record file> [<scene> ...]"),
    }
}

/// What was not as in ordinary use, for the record.
const SETTINGS: [&str; 7] = [
    "The model is a program that answers by fixed rules. No request left the machine and nothing was spent.",
    "No tmux ran, so no worker and no secondmate ran. Task records were written by hand.",
    "Status lines that a worker would write were written by the lab.",
    "`ps` was replaced by a stand-in that translates process numbers, which a nested sandbox needs.",
    "Claude Code ran without permission prompts, with an empty home directory and its own settings.",
    "FM_POLL was 3 and FM_SIGNAL_GRACE was 2, except in the scene `watcher`, which kept the defaults of 15 and 30.",
    "The programs treehouse, no-mistakes, tasks-axi, gh-axi, quota-axi, lavish-axi and chrome-devtools-axi were absent.",
];

/// Each scene keeps a Claude Code and many short scripts busy. With more at once the time limits stop meaning much.
const AT_ONCE: usize = 6;

/// Plays the scenes side by side, each in its own home under a new directory in /tmp, and writes what was seen.
fn run(tree: &Path, out: &Path, only: &[&str]) -> Result<()> {
    let start = Instant::now();
    let root = PathBuf::from(format!("/tmp/firstmate-lab-{}", std::process::id()));
    let wanted: Vec<_> = scenes::ALL.into_iter().filter(|(name, _)| only.is_empty() || only.contains(name)).collect();
    let (next, played) = (AtomicUsize::new(0), Mutex::new(vec![]));
    thread::scope(|scope| {
        for _ in 0..AT_ONCE {
            scope.spawn(|| {
                while let Some(&(name, scene)) = wanted.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let result = play(name, scene, &root.join(name), tree);
                    played.lock().unwrap().push((name, result));
                }
            });
        }
    });
    let mut played = played.into_inner().unwrap();
    played.sort_by_key(|(name, _)| wanted.iter().position(|(other, _)| other == name));
    let (mut seen, mut broken) = (Vec::<Value>::new(), vec![]);
    for (name, (observations, result)) in played {
        seen.extend(observations);
        if let Err(error) = result {
            broken.push(format!("{name}: {error:#}"));
        }
    }
    let record =
        json!({"schema": "study.run/1", "claude_code": version()?, "settings": SETTINGS, "observations": seen});
    fs::write(out, serde_json::to_string_pretty(&record)? + "\n")?;
    eprintln!(
        "{} observations in {} s",
        record["observations"].as_array().map_or(0, Vec::len),
        start.elapsed().as_secs()
    );
    if std::env::var_os("LAB_KEEP").is_none() {
        fs::remove_dir_all(&root)?;
    }
    if !broken.is_empty() {
        bail!("scenes that did not finish:\n{}", broken.join("\n"));
    }
    Ok(())
}

fn play(name: &'static str, scene: scenes::Scene, root: &Path, tree: &Path) -> (Vec<Value>, Result<()>) {
    let record = record::Record::new(name, root);
    let result = home::Home::new(root, tree).and_then(|mut home| scene(&mut home, &record));
    (record.done(), result)
}

fn version() -> Result<String> {
    let out = std::process::Command::new("claude").arg("--version").output()?;
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
}
