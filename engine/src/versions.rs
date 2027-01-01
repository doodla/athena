//! Versions of the engine itself. `versions/current` is the one the launcher starts, `versions/good` the last one that
//! landed a real job.

use crate::engine::Engine;
use crate::home::{Home, read_lines, tail};
use crate::job::{Job, Stage};
use anyhow::{Context, Result, bail};
use serde_json::json;
use std::fs;
use std::os::unix::fs::symlink;
use std::process::Command;
use std::sync::atomic::Ordering;

/// Parts of the repository that the engine is built from.
const SOURCES: [&str; 4] = ["engine/", "launcher/", "prompts/", "Cargo."];

/// When a person stops the launcher, the engine it started stops too, and the next run goes on from there.
pub fn die_with_the_launcher() {
    if std::env::var_os("SMALL_LAUNCHED").is_some() {
        // SAFETY: a plain system call about this process.
        unsafe { libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM) };
    }
}

/// The name of the version this process was started from; none for one started from a build directory.
fn running(home: &Home) -> Option<String> {
    let program = std::env::current_exe().ok()?;
    let dir = program.parent()?;
    (dir.parent()? == home.versions())
        .then(|| dir.file_name()?.to_str().map(str::to_owned))
        .flatten()
}

fn point(home: &Home, name: &str, version: &str) -> Result<()> {
    let link = home.versions().join(name);
    let fresh = home.versions().join(format!(".{name}"));
    drop(fs::remove_file(&fresh));
    symlink(version, &fresh)
        .and_then(|()| fs::rename(&fresh, &link))
        .with_context(|| format!("cannot set {}", link.display()))
}

/// The running version has landed a real job, so it is one to go back to.
pub fn mark_good(home: &Home) -> Result<()> {
    running(home).map_or(Ok(()), |version| point(home, "good", &version))
}

/// Builds and installs the engine again when a job that is over changed it.
pub fn upgrade(engine: &Engine, job: &mut Job) -> Result<()> {
    if let Some(commit) = job.undo_commit.as_ref().or(job.commit.as_ref())
        && touches_engine(engine, commit)?
    {
        engine.event(job, "installing_engine", json!({"version": commit}))?;
        match install(engine, job, commit) {
            Ok(()) => {
                engine.event(job, "engine_installed", json!({"version": commit}))?;
                engine.new_engine.store(true, Ordering::Relaxed);
            }
            Err(error) => {
                let what = format!("{error:#}");
                engine.event(
                    job,
                    "engine_not_installed",
                    json!({"version": commit, "what": what}),
                )?;
                engine.report_engine_failure(&format!("engine-{commit}"), commit, &what)?;
            }
        }
    }
    job.stage = Stage::Done;
    job.save(&engine.home)
}

fn touches_engine(engine: &Engine, commit: &str) -> Result<bool> {
    let changed = engine.git.changed_paths(&format!("{commit}^"), commit)?;
    let touched = changed
        .iter()
        .any(|path| SOURCES.iter().any(|source| path.starts_with(source)));
    // In any other repository these names mean nothing.
    Ok(touched && engine.git.file(commit, "engine/Cargo.toml")?.is_some())
}

fn install(engine: &Engine, job: &Job, commit: &str) -> Result<()> {
    let versions = engine.home.versions();
    let program = versions.join(commit).join("small-engine");
    if !program.exists() {
        let build = engine.home.job(&job.id).join("build");
        engine.git.clone_for_agent(&build, "build", commit, &[])?;
        let mut cargo = Command::new("cargo");
        cargo.args([
            "build",
            "--release",
            "--locked",
            "--package",
            "small-engine",
        ]);
        succeed(
            cargo
                .current_dir(&build)
                .env("CARGO_TARGET_DIR", build.join("target")),
            "building the new engine",
        )?;
        let fresh = versions.join(format!(".{commit}"));
        crate::home::remove_dir(&fresh)?;
        fs::create_dir_all(&fresh)?;
        fs::copy(
            build.join("target/release/small-engine"),
            fresh.join("small-engine"),
        )?;
        succeed(
            Command::new(fresh.join("small-engine")).arg("selftest"),
            "the selftest of the new engine",
        )?;
        crate::home::remove_dir(&versions.join(commit))?;
        fs::rename(&fresh, versions.join(commit))?;
        crate::home::remove_dir(&build)?;
    }
    point(&engine.home, "current", commit)
}

fn succeed(command: &mut Command, what: &str) -> Result<()> {
    crate::agent::dies_with_the_engine(command);
    let output = command
        .output()
        .with_context(|| format!("{what} could not be started"))?;
    if !output.status.success() {
        let text = [output.stdout, output.stderr].concat();
        bail!(
            "{what} failed ({}):\n{}",
            output.status,
            tail(&String::from_utf8_lossy(&text), 8000)
        );
    }
    Ok(())
}

/// The launcher writes down each version it had to replace. Each such line becomes a failure to investigate.
pub fn report_broken(engine: &Engine) -> Result<()> {
    let lines = read_lines(&engine.home.versions().join("broken.jsonl"))?;
    if !lines.is_empty() {
        // The source of a version may have landed after the mirror was last brought up to date.
        engine.place().fetch_target()?;
    }
    for (number, line) in lines.iter().enumerate() {
        let version = line["version"].as_str().unwrap_or("unknown");
        let what = format!(
            "The launcher replaced version {version} with the last good one. What it saw: {line}"
        );
        engine.report_engine_failure(&format!("broken-{}", number + 1), version, &what)?;
    }
    Ok(())
}
