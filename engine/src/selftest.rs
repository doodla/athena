//! One whole loop (ask, land, undo) in a temporary directory, with this very program as engine and as scripted agent.
//! A new engine has to get through it before it is installed.

use crate::scripted::NAME;
use anyhow::{Context, Result, bail, ensure};
use serde_json::json;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;
use std::process::Command;

pub fn run() -> Result<()> {
    let dir = std::env::temp_dir().join(format!("small-selftest-{}", std::process::id()));
    crate::home::remove_dir(&dir)?;
    fs::create_dir_all(&dir)?;
    let result = whole_loop(&dir);
    crate::home::remove_dir(&dir)?;
    result.context("the selftest failed")?;
    println!("The selftest passed: a request landed and was undone.");
    Ok(())
}

fn whole_loop(dir: &Path) -> Result<()> {
    let program = std::env::current_exe()?;
    let script = json!({
        "worker": [{"write": {"hello.txt": "hello\n"}, "reply": {"status": "done", "title": "Say hello",
            "understood": "a greeting", "how_to_tell": "hello.txt is there", "summary": "Adds a greeting."}}],
        "intent": [{"reply": {"meant": "a greeting", "expects": ["hello.txt"]}}],
        "reviewer": [{"reply": {"verdict": "pass", "is_what_they_meant": true, "evidence": "read it", "problems": []}}],
    });
    let remote = prepare(dir, &program, &script.to_string(), "test -f small.toml")?;
    let small = |args: &[&str]| -> Result<String> {
        let output = Command::new(&program)
            .args(args)
            .env("SMALL_HOME", dir.join("home"))
            .output()?;
        if !output.status.success() {
            bail!(
                "small {} ended with {}:\n{}",
                args.join(" "),
                output.status,
                String::from_utf8_lossy(&output.stderr)
            );
        }
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
    };
    let on_target = || -> Result<bool> {
        let output = crate::git::command()
            .arg("--git-dir")
            .arg(&remote)
            .args(["ls-tree", "target", "hello.txt"])
            .output()?;
        Ok(!output.stdout.is_empty())
    };
    let id = small(&["ask", "say hello"])?;
    small(&["run"])?;
    ensure!(
        on_target()?,
        "the change did not land:\n{}",
        small(&["show", &id])?
    );
    small(&["undo", &id])?;
    ensure!(
        !on_target()?,
        "the change was not undone:\n{}",
        small(&["show", &id])?
    );
    Ok(())
}

/// A bare repository with a branch to land on, a home for the engine, and a scripted agent. Returns the repository.
pub fn prepare(
    dir: &Path,
    program: &Path,
    script: &str,
    check: &str,
) -> Result<std::path::PathBuf> {
    let (remote, seed, home, agent) = (
        dir.join("remote.git"),
        dir.join("seed"),
        dir.join("home"),
        dir.join("agent"),
    );
    fs::create_dir_all(&home)?;
    fs::create_dir_all(&agent)?;
    fs::create_dir_all(&seed)?;
    symlink(program, agent.join(NAME))?;
    fs::write(agent.join("script.json"), script)?;
    let role =
        |name: &str, model: &str| format!("[{name}]\nmodel = \"{model}\"\neffort = \"low\"\n");
    let settings = [
        role("worker", "a"),
        role("reviewer", "b"),
        role("investigator", "a"),
        role("notebook", "c"),
    ]
    .concat();
    fs::write(seed.join("small.toml"), format!("rounds = 2\n{settings}"))?;
    fs::write(seed.join("lines.txt"), "one\ntwo\nthree\n")?;
    let remote_text = remote.display().to_string();
    for args in [
        &["init", "-q", "--bare", &remote_text][..],
        &["init", "-q", "-b", "target"],
        &["add", "--all"],
        &["commit", "-q", "-m", "Start"],
        &["push", "-q", &remote_text, "target"],
    ] {
        let output = crate::git::command()
            .current_dir(&seed)
            .args(args)
            .output()?;
        ensure!(
            output.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    let owner = json!({
        "repo": remote_text, "branch": "target", "notebook_branch": "notebook", "host": "local",
        "local_check": [check], "daily_usd": 10.0, "day_starts_in": "UTC",
        "never_publish": ["ann@home.example"], "agent_program": agent.join(NAME),
    });
    fs::write(home.join("owner.toml"), toml::to_string(&owner)?)?;
    Ok(remote)
}
