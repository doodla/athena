//! The lab: runs the pinned firstmate for real in a throwaway place and records what happens.
//!
//! `lab run <firstmate tree> <record> [<scene> ...]` is the one command. The same program also plays the scripted model
//! and, under their names, stands in for `ps`, `lsof`, `tmux`, `treehouse` and `tasks-axi`;
//! see [`model`], [`proc`], [`tools`] and [`backlog`]. Build the whole package first (`cargo build -p lab`): tmux may
//! need its library.

mod backlog;
mod handle;
mod home;
mod model;
mod proc;
mod record;
mod scenes;
mod tools;
mod windows;
mod work;
mod workers;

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
        ("tmux", _) => tools::tmux(&args[1..]),
        ("treehouse", words) => tools::treehouse(words),
        ("tasks-axi", words) => backlog::run(words),
        ("lsof", words) => proc::lsof(words),
        (_, ["model", dir]) => model::serve(Path::new(dir)),
        (_, ["handle"]) => handle::wake("routine"),
        (_, ["handle", verdict]) => handle::wake(verdict),
        (_, ["run", tree, out, only @ ..]) => run(Path::new(tree), Path::new(out), only),
        _ => bail!("usage: lab run <firstmate tree> <record file> [<scene> ...]"),
    }
}

/// What was not as in ordinary use, for the record of the scenes that `played` says yes to.
fn settings(played: impl Fn(&str) -> bool) -> Vec<&'static str> {
    let any = |scenes: &[(&str, scenes::Scene)]| scenes.iter().any(|(name, _)| played(name));
    let (without, workers, work) = (any(&scenes::ALL), any(&workers::ALL), any(&work::ALL));
    let windows = any(&windows::ALL);
    let mut all = vec![
        "The model is a program that answers by fixed rules. No request left the machine and nothing was spent.",
        "`ps` was replaced by a stand-in that translates process numbers, which a nested sandbox needs.",
        "Claude Code ran without permission prompts, with an empty home directory and its own settings.",
        "The programs no-mistakes, gh-axi, quota-axi, lavish-axi, chrome-devtools-axi and tasks-axi were absent, except where another line here names a stand-in.",
    ];
    if without || workers {
        all.push("FM_POLL was 3 and FM_SIGNAL_GRACE was 2, except in the scene `watcher`, which kept the defaults of 15 and 30, and in `heartbeat`, whose observation gives its settings.");
    }
    if without {
        all.push("In the scenes from `restart` to `left-idle` no tmux ran, so no worker and no secondmate ran. Task records were written by hand.");
    }
    if workers {
        all.push("In the scenes from `worker` to `heartbeat` tmux was the real one. In the scenes `worker`, `secondmate`, `dying-secondmate`, `secondmate-restart` and `daemon` firstmate's own script started the agents; in the others one task record was written by hand or there was none. In `worker`, `secondmate`, `dying-secondmate` and the scenes with a daemon the supervision host was turned off.");
    }
    if work {
        all.push("In the scenes from `dispatch` to `replaced` tmux was the real one and firstmate's own script started every agent, except in `merge-gates`, where none ran. The lab called firstmate's scripts itself, as the main agent would. A main session ran only where an observation names a session start, with the supervision host turned off.");
        all.push("In those scenes, but not in `merge-gates`, tasks-axi, which keeps the backlog, was a stand-in written from what firstmate's scripts and tests expect of it. `lsof` was a stand-in for the same reason as `ps`.");
        all.push("GitHub was a stand-in. In `capacity`, `kept-places` and `pull-request` it was a bare repository and two small programs in place of gh and gh-axi; in `merge-gates` it came from firstmate's own merge tests.");
        all.push("The commits, branches and reports of the workers were made by the lab.");
    }
    if windows {
        all.push("In the scenes from `first-requests` to `events-without-helper` the lab opened the first mate with `--model sonnet`. Firstmate's own script started the workers and the secondmate. In the two scenes with events one task record was written by hand, and FM_POLL was 3 and FM_SIGNAL_GRACE was 2.");
        all.push("Sizes are bytes of the requests that Claude Code sent, without its small requests that only name a session. Where requests are compared, marks for the cache and a line for the bill are left out. The scripted model makes one call to a tool for each event; a real one makes more.");
    }
    if workers || work || windows {
        all.push("treehouse, which gives a worker its copy of the project, was replaced by a stand-in that only hands out, empties and takes back git worktrees.");
    }
    if (workers || work || windows) && tools::needs_loopback() {
        all.push("The sandbox refuses Unix sockets, so tmux's client and server spoke through a local network port, by a small library loaded into tmux.");
    }
    all.push("Status lines that a worker would write were written by the lab.");
    all
}

/// Each scene keeps a Claude Code and many short scripts busy. With more at once the time limits stop meaning much.
const AT_ONCE: usize = 6;

/// Plays the scenes side by side, each in its own home under a new directory in /tmp, and writes what was seen.
fn run(tree: &Path, out: &Path, only: &[&str]) -> Result<()> {
    let start = Instant::now();
    let root = PathBuf::from(format!("/tmp/firstmate-lab-{}", std::process::id()));
    let without = scenes::ALL.into_iter().map(|(name, scene)| (name, scene, false));
    let with = workers::ALL.into_iter().chain(work::ALL).chain(windows::ALL).map(|(name, scene)| (name, scene, true));
    let wanted: Vec<_> = without.chain(with).filter(|(name, ..)| only.is_empty() || only.contains(name)).collect();
    let (next, played) = (AtomicUsize::new(0), Mutex::new(vec![]));
    thread::scope(|scope| {
        for _ in 0..AT_ONCE {
            scope.spawn(|| {
                while let Some(&(name, scene, tmux)) = wanted.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let result = play(name, scene, &root.join(name), tree, tmux);
                    played.lock().unwrap().push((name, result));
                }
            });
        }
    });
    let mut played = played.into_inner().unwrap();
    played.sort_by_key(|(name, _)| wanted.iter().position(|(other, ..)| other == name));
    let (mut seen, mut broken) = (Vec::<Value>::new(), vec![]);
    for (name, (observations, result)) in played {
        seen.extend(observations);
        if let Err(error) = result {
            broken.push(format!("{name}: {error:#}"));
        }
    }
    let settings = settings(|name| wanted.iter().any(|w| w.0 == name));
    let record =
        json!({"schema": "study.run/1", "claude_code": version()?, "settings": settings, "observations": seen});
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

fn play(name: &'static str, scene: scenes::Scene, root: &Path, tree: &Path, tmux: bool) -> (Vec<Value>, Result<()>) {
    let record = record::Record::new(name, root);
    let result = home::Home::new(root, tree, tmux).and_then(|mut home| scene(&mut home, &record));
    (record.done(), result)
}

fn version() -> Result<String> {
    let out = std::process::Command::new("claude").arg("--version").output()?;
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
}
