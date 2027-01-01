//! The launcher with small shell scripts as engines.

use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// A home whose versions are scripts, with `current` and `good` pointing at the given ones.
fn home(name: &str, versions: &[(&str, &str)], current: &str, good: Option<&str>) -> PathBuf {
    let home = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    drop(fs::remove_dir_all(&home));
    for (version, script) in versions {
        let dir = home.join("versions").join(version);
        fs::create_dir_all(&dir).unwrap();
        let program = dir.join("small-engine");
        fs::write(&program, format!("#!/bin/sh\n{script}\n")).unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    }
    symlink(current, home.join("versions/current")).unwrap();
    if let Some(good) = good {
        symlink(good, home.join("versions/good")).unwrap();
    }
    home
}

fn small(home: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_small"))
        .args(args)
        .env("SMALL_HOME", home)
        .output()
        .unwrap()
}

fn broken(home: &Path) -> String {
    fs::read_to_string(home.join("versions/broken.jsonl")).unwrap_or_default()
}

#[test]
fn a_broken_version_is_replaced_by_the_good_one() {
    for (name, script) in [
        ("exit", "echo \"it \\\"broke\\\"\" >&2; exit 70"),
        ("signal", "kill -ABRT $$"),
        ("panic", "exit 101"),
    ] {
        let home = home(
            name,
            &[("new", script), ("old", "echo old $1")],
            "new",
            Some("old"),
        );
        let output = small(&home, &["run"]);
        assert_eq!(
            (output.status.code(), output.stdout.as_slice()),
            (Some(0), &b"old run\n"[..]),
            "{name}"
        );
        assert_eq!(
            fs::read_link(home.join("versions/current")).unwrap(),
            Path::new("old")
        );
        assert_eq!(broken(&home).lines().count(), 1);
        assert!(
            broken(&home).contains("\"version\":\"new\",\"good\":\"old\""),
            "{}",
            broken(&home)
        );
    }
    let home = home("missing", &[("old", "echo old")], "gone", Some("old"));
    assert_eq!(
        small(&home, &["run"]).stdout,
        b"old\n",
        "a version that is not there is as broken as can be"
    );
}

#[test]
fn a_failed_command_is_not_a_broken_engine() {
    for (script, code) in [("exit 1", 1), ("kill -TERM $$", 143)] {
        let home = home(
            &format!("failed-{code}"),
            &[("new", script), ("old", "exit 0")],
            "new",
            Some("old"),
        );
        assert_eq!(small(&home, &["run"]).status.code(), Some(code));
        assert_eq!(broken(&home), "");
    }
}

#[test]
fn with_nothing_to_go_back_to_it_says_so() {
    for (name, good) in [("none", None), ("same", Some("new"))] {
        let home = home(name, &[("new", "exit 70")], "new", good);
        let output = small(&home, &["run"]);
        assert_eq!(output.status.code(), Some(70));
        assert!(
            String::from_utf8_lossy(&output.stderr).contains("the engine is broken (exit code 70)")
        );
    }
}

#[test]
fn a_new_engine_takes_over_a_run_but_not_a_command_that_is_done() {
    // The old version installs the new one and says so.
    let install = "ln -sfn new \"$SMALL_HOME/versions/current\"; exit 75";
    for (args, printed) in [
        (&["run"][..], "new\n"),
        (&["run", "--once"], ""),
        (&["undo", "x"], ""),
    ] {
        let home = home(
            "takes-over",
            &[("old", install), ("new", "echo new")],
            "old",
            None,
        );
        let output = small(&home, args);
        assert_eq!(
            (
                output.status.code(),
                String::from_utf8(output.stdout).unwrap().as_str()
            ),
            (Some(0), printed)
        );
    }
}
