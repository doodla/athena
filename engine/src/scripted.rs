//! A stand-in for Claude Code that plays a script: for the selftest, and for this crate's tests. It is this same
//! program, started through a link named `scripted-agent`. Next to the link lies `script.json`:
//!
//! `{"<role>": [{"write": {"path": "text"}, "sh": "command", "reply": {...}, "cost": 0.01}, ...]}`
//!
//! The first call of a role gets its first entry, and so on; the last entry is used for all later calls.

use serde_json::{Value, json};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::{env, fs};

pub const NAME: &str = "scripted-agent";

pub fn called_as_agent() -> Option<PathBuf> {
    env::args_os()
        .next()
        .map(PathBuf::from)
        .filter(|program| program.file_name().is_some_and(|name| name == NAME))
}

pub fn main(program: &Path) -> ExitCode {
    match play(program.parent().unwrap_or(Path::new("."))) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("scripted agent: {error:#}");
            ExitCode::FAILURE
        }
    }
}

fn play(dir: &Path) -> anyhow::Result<()> {
    let role = env::var("SMALL_ROLE")?;
    let mut prompt = String::new();
    std::io::stdin().read_to_string(&mut prompt)?;
    let args: Vec<String> = env::args().skip(1).collect();
    let seen = fs::read_dir(dir)?
        .flatten()
        .filter(|file| file.file_name().to_string_lossy().starts_with("call-"))
        .count();
    let before = (1..=seen)
        .filter(|number| dir.join(format!("call-{number}-{role}")).exists())
        .count();
    fs::write(
        dir.join(format!("call-{}-{role}", seen + 1)),
        format!("{}\n\n{prompt}", args.join(" ")),
    )?;

    let script: Value = serde_json::from_str(&fs::read_to_string(dir.join("script.json"))?)?;
    let entries = script[&role]
        .as_array()
        .filter(|entries| !entries.is_empty());
    let entries =
        entries.ok_or_else(|| anyhow::anyhow!("the script has nothing for the {role}"))?;
    let entry = &entries[before.min(entries.len() - 1)];

    let resumed = args
        .iter()
        .position(|arg| arg == "--resume")
        .and_then(|at| args.get(at + 1))
        .cloned();
    let session = resumed.unwrap_or_else(|| format!("session-{}", seen + 1));
    println!(
        "{}",
        json!({"type": "system", "subtype": "init", "session_id": session})
    );
    println!("{}", json!({"type": "assistant", "session_id": session}));
    for (path, text) in entry["write"].as_object().into_iter().flatten() {
        fs::write(path, text.as_str().unwrap_or_default())?;
    }
    if let Some(command) = entry["sh"].as_str() {
        anyhow::ensure!(
            Command::new("sh").args(["-c", command]).status()?.success(),
            "{command} failed"
        );
    }
    println!(
        "{}",
        json!({"type": "result", "subtype": "success", "session_id": session, "structured_output": entry["reply"],
            "total_cost_usd": entry["cost"].as_f64().unwrap_or(0.01)})
    );
    Ok(())
}
