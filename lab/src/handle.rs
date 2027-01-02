//! The commands a well-behaved agent runs for a wake: read the queue, report if it is the helper, acknowledge.

use std::fs;
use std::process::Command;

use anyhow::{Context, Result};

/// `verdict` is what the helper says of each task: `routine`, or `captain` for news that the first mate must hear.
pub fn wake(verdict: &str) -> Result<()> {
    let out = Command::new("bin/fm-wake-drain.sh").output()?;
    let text = String::from_utf8_lossy(&out.stdout) + String::from_utf8_lossy(&out.stderr);
    println!("{text}");
    if std::env::var("FM_SUPERVISION_ACTOR").is_ok_and(|a| a == "branch") {
        for task in tasks()? {
            bash(&format!("bin/fm-branch-report.sh --task {task} --verdict {verdict} --summary 'the lab saw {task}'"))?;
        }
    }
    let acknowledge =
        text.lines().find_map(|l| l.split_once("WAKE_ACK_REQUIRED: after handling completes run ")?.1.into());
    bash(acknowledge.context("the queue asked for no acknowledgement")?)
}

/// The tasks on record that the queue mentions.
fn tasks() -> Result<Vec<String>> {
    let queue = fs::read_to_string("state/.wake-queue").unwrap_or_default();
    let names = fs::read_dir("state")?.flatten().filter_map(|e| e.file_name().into_string().ok());
    Ok(names
        .filter_map(|n| n.strip_suffix(".meta").map(str::to_owned))
        .filter(|t| queue.contains(t.as_str()))
        .collect())
}

fn bash(line: &str) -> Result<()> {
    let out = Command::new("bash").args(["-c", line]).output()?;
    println!("$ {line}\n{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    Ok(())
}
