//! Firstmate finds its workers through tmux, so the tmux the lab gives it must behave like the real one.

use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread::sleep;
use std::time::Duration;

struct Place(PathBuf);

impl Place {
    fn tmux(&self, args: &[&str]) -> (bool, String) {
        let out = Command::new(self.0.join("tmux"))
            .args(args)
            .env("TMUX_TMPDIR", &self.0)
            .env("SHELL", "/bin/sh")
            .env_remove("TMUX")
            .output()
            .unwrap();
        (
            out.status.success(),
            String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr),
        )
    }

    /// Asks about the window until the answer is the expected one.
    fn answers(&self, format: &str, expected: &str) {
        let mut last = String::new();
        for _ in 0..50 {
            last = self.tmux(&["display-message", "-p", "-t", "ship:", format]).1;
            if last.trim() == expected {
                return;
            }
            sleep(Duration::from_millis(100));
        }
        panic!("{format} gave {last:?} and not {expected:?}");
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        self.tmux(&["kill-server"]);
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_window_runs_its_program_and_says_which_one_and_where() {
    if !Path::new("/usr/bin/tmux").exists() {
        eprintln!("skipped: no tmux here");
        return;
    }
    let place = Place(std::env::temp_dir().join(format!("lab-tmux-{}", std::process::id())));
    std::fs::create_dir_all(&place.0).unwrap();
    symlink(env!("CARGO_BIN_EXE_lab"), place.0.join("tmux")).unwrap();

    let (found, text) = place.tmux(&["list-windows", "-t", "ship"]);
    assert!(!found && text.contains("No such file or directory"), "no server yet: {text}");
    let (made, text) = place.tmux(&["new-session", "-d", "-s", "ship", "-c", "/usr"]);
    assert!(made, "{text}");
    place.answers("#{pane_current_path}", "/usr");
    place.tmux(&["send-keys", "-t", "ship:", "echo \"<$LD_PRELOAD>\"; sleep 60", "Enter"]);
    place.answers("#{pane_current_command}", "sleep");
    let screen = place.tmux(&["capture-pane", "-p", "-t", "ship:"]).1;
    assert!(screen.lines().any(|l| l == "<>"), "the library reached the window's own programs: {screen}");
    place.tmux(&["kill-server"]);
    assert!(!place.tmux(&["list-windows", "-t", "ship"]).0);
}
