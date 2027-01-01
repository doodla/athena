//! One throwaway firstmate home, the scripted model beside it, and real Claude Code sessions opened in it.

use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};

use crate::proc::processes;
use crate::tools::NO_TMUX;

/// Not a key. Claude Code wants one to be set, and nothing but the scripted model ever sees it.
const NOT_A_KEY: &str = "lab-not-a-real-key-at-all";

pub struct Home {
    /// Everything of this scene: the model, the official copy, the home, Claude's own files.
    pub root: PathBuf,
    /// The firstmate home: a clone of `root/official`.
    pub dir: PathBuf,
    model: Child,
    opened: usize,
    /// Seconds between two looks of the watcher, and seconds it waits for more events after one. Firstmate's defaults
    /// are 15 and 30; most scenes shorten them.
    pub pace: (u32, u32),
    /// Does firstmate find a tmux here?
    tmux: bool,
}

pub struct Session {
    child: Child,
    keys: ChildStdin,
    /// The process id of Claude Code itself.
    pub pid: i64,
    /// Requests the model had seen before this session opened.
    pub since: usize,
}

impl Home {
    pub fn new(root: &Path, tree: &Path, tmux: bool) -> Result<Self> {
        let program = std::env::current_exe()?;
        for dir in ["bin", "model", "claude", "user", "tmux"] {
            fs::create_dir_all(root.join(dir))?;
        }
        for name in ["ps", "lab", "tmux", "treehouse"] {
            symlink(&program, root.join("bin").join(name))?;
        }
        let errors = File::create(root.join("model/errors"))?;
        let model = Command::new(&program).arg("model").arg(root.join("model")).stderr(errors).spawn()?;
        let home = Self { root: root.into(), dir: root.join("home"), model, opened: 0, pace: (3, 2), tmux };
        let address = root.join("model/address");
        home.wait("the model to listen", 10, |_| address.exists())?;
        home.settings()?;
        // tmux opens login shells, and the machine's own profile sets another path.
        fs::write(root.join("user/.bash_profile"), format!("PATH={}:$PATH\n", root.join("bin").display()))?;
        home.rules(json!([{"when": "Stop hook blocking error", "run": "lab handle"}]))?;
        let official = root.join("official");
        run(Command::new("cp").arg("-r").arg(tree).arg(&official))?;
        home.git(&official, "init -q -b main")?;
        home.git(&official, "add -A")?;
        home.git(&official, "commit -q -m pinned")?;
        home.git(root, "clone -q official home")?;
        for dir in ["state", "data", "config", "projects"] {
            fs::create_dir_all(home.dir.join(dir))?;
        }
        Ok(home)
    }

    /// Answers the questions Claude Code asks a new user, so that a session opens without a person.
    fn settings(&self) -> Result<()> {
        let tail = &NOT_A_KEY[NOT_A_KEY.len() - 20..];
        let known = json!({
            "hasCompletedOnboarding": true, "theme": "dark", "bypassPermissionsModeAccepted": true,
            "customApiKeyResponses": {"approved": [tail], "rejected": []},
            "projects": {self.dir.to_string_lossy(): {"hasTrustDialogAccepted": true}},
        });
        fs::write(self.root.join("claude/.claude.json"), known.to_string())?;
        fs::write(self.root.join("claude/settings.json"), r#"{"skipDangerousModePermissionPrompt": true}"#)?;
        Ok(())
    }

    /// What the scripted model does with a message that has no `RUN:` in it.
    pub fn rules(&self, rules: Value) -> Result<()> {
        let path = self.root.join("model/rules.json");
        fs::write(path.with_extension("new"), rules.to_string())?;
        Ok(fs::rename(path.with_extension("new"), path)?)
    }

    /// A command that sees this scene and nothing of the machine's own settings or credentials.
    fn command(&self, program: &str) -> Command {
        let mut command = Command::new(program);
        let path = format!("{}:{}", self.root.join("bin").display(), std::env::var("PATH").unwrap_or_default());
        command.env_clear().current_dir(&self.dir).env("PATH", path).env("HOME", self.root.join("user"));
        for (name, value) in [
            ("TERM", "xterm-256color"),
            ("LANG", "C.UTF-8"),
            ("SHELL", "/bin/bash"),
            ("IS_SANDBOX", "1"),
            ("DISABLE_AUTOUPDATER", "1"),
            ("CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC", "1"),
            ("CLAUDE_CODE_ENABLE_PROMPT_SUGGESTION", "false"),
            ("ANTHROPIC_API_KEY", NOT_A_KEY),
            ("GIT_CONFIG_COUNT", "3"),
            ("GIT_CONFIG_KEY_0", "user.name"),
            ("GIT_CONFIG_VALUE_0", "lab"),
            ("GIT_CONFIG_KEY_1", "user.email"),
            ("GIT_CONFIG_VALUE_1", "lab@example.invalid"),
            ("GIT_CONFIG_KEY_2", "safe.directory"),
            ("GIT_CONFIG_VALUE_2", "*"),
        ] {
            command.env(name, value);
        }
        let address = fs::read_to_string(self.root.join("model/address")).unwrap_or_default();
        command.env("ANTHROPIC_BASE_URL", address).env("CLAUDE_CONFIG_DIR", self.root.join("claude"));
        command.env("FM_HOME", &self.dir).env("FM_POLL", self.pace.0.to_string());
        command.env("FM_SIGNAL_GRACE", self.pace.1.to_string());
        command.env("TMUX_TMPDIR", self.root.join("tmux"));
        if !self.tmux {
            command.env(NO_TMUX, "1");
        }
        command
    }

    /// Runs a shell command in the home. Gives its exit code and everything it printed.
    pub fn sh(&self, script: &str) -> Result<(i32, String)> {
        let mut command = self.command("bash");
        let out = command.args(["-c", script]).stdin(Stdio::null()).output()?;
        let text = String::from_utf8_lossy(&out.stdout) + String::from_utf8_lossy(&out.stderr);
        Ok((out.status.code().unwrap_or(-1), text.into_owned()))
    }

    pub fn git(&self, dir: &Path, words: &str) -> Result<()> {
        let mut command = self.command("git");
        run(command.current_dir(dir).args(words.split(' ')))
    }

    /// Adds a commit to the official copy that changes firstmate's instructions.
    pub fn publish(&self, line: &str) -> Result<()> {
        let official = self.root.join("official");
        let mut file = OpenOptions::new().append(true).open(official.join("AGENTS.md"))?;
        writeln!(file, "\n{line}")?;
        drop(file);
        self.git(&official, "commit -q -a -m newer")
    }

    /// Opens Claude Code in a terminal of its own, as a person would, and waits until it takes input.
    pub fn open(&mut self, arguments: &str) -> Result<Session> {
        self.opened += 1;
        let since = self.requests().len();
        let screen = self.root.join(format!("screen-{}", self.opened));
        let before: Vec<i64> = claudes(&processes());
        let line = format!(
            "stty rows 50 cols 180; exec claude --model sonnet --permission-mode bypassPermissions {arguments}"
        );
        let mut command = self.command("script");
        command.arg("-qfc").arg(line).arg(&screen).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null());
        let mut child = command.spawn().context("script, from util-linux, opens the terminal")?;
        let keys = child.stdin.take().context("no input")?;
        let shell = i64::from(child.id());
        let mut pid = 0;
        self.wait("Claude Code to start", 20, |_| {
            let now = processes();
            let mine = now.iter().find(|p| p.comm == "claude" && p.ppid == shell && !before.contains(&p.pid));
            pid = mine.map_or(0, |p| p.pid);
            pid != 0
        })?;
        // The prompt is drawn only when the start-up hooks are done.
        self.wait("the prompt", 40, |_| read(&screen).contains("bypass"))?;
        sleep(Duration::from_millis(1500));
        Ok(Session { child, keys, pid, since })
    }

    /// Every request the model has answered.
    pub fn requests(&self) -> Vec<Value> {
        let text = fs::read_to_string(self.root.join("model/requests.jsonl")).unwrap_or_default();
        text.lines().filter_map(|l| serde_json::from_str(l).ok()).collect()
    }

    /// The text sent to the model since request number `since`, for conversations that have tools.
    pub fn said(&self, since: usize) -> String {
        let all = self.requests();
        all.iter()
            .skip(since)
            .filter(|r| r["tools"].as_array().is_some_and(|tools| !tools.is_empty()))
            .filter_map(|r| r["said"].as_str())
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Has the agent run a command, and gives what the command printed.
    pub fn ask(&self, session: &mut Session, command: &str) -> Result<String> {
        let since = self.requests().len();
        let typed = format!("RUN: {command}");
        session.say(&typed)?;
        let mut answer = None;
        self.wait(&format!("the agent to run {command}"), 30, |home| {
            let all = home.requests();
            let asked = all.iter().skip(since).position(|r| r["run"] == *command);
            let after =
                asked.and_then(|at| all.iter().skip(since + at + 1).find(|r| said(r).contains("[tool result]")));
            answer = after.map(|r| said(r).split_once("[tool result] ").map_or("", |(_, text)| text).to_owned());
            answer.is_some()
        })?;
        Ok(answer.unwrap_or_default())
    }

    /// Waits until the model has had nothing to answer for a while.
    pub fn quiet(&self, seconds: u64) -> Result<()> {
        let (mut seen, mut since) = (self.requests().len(), Instant::now());
        self.wait("the agent to be idle", 40, |home| {
            let now = home.requests().len();
            if now != seen {
                (seen, since) = (now, Instant::now());
            }
            since.elapsed() >= Duration::from_secs(seconds)
        })
    }

    /// The start-up report a hook printed since request number `since`: whole, even if the agent got only its beginning.
    pub fn report(&self, since: usize) -> String {
        let said = self.said(since);
        let saved = said.rsplit_once("Full output saved to: ").and_then(|(_, rest)| rest.lines().next());
        saved.map_or(said.clone(), |path| read(Path::new(path.trim())))
    }

    /// How many hook outputs Claude Code has found too long and saved to files.
    pub fn saved_reports(&self) -> usize {
        self.sh("ls ../claude/projects/*/*/tool-results/hook-*-stdout.txt 2>/dev/null")
            .map_or(0, |r| r.1.lines().count())
    }

    pub fn state(&self, name: &str) -> String {
        fs::read_to_string(self.dir.join("state").join(name)).unwrap_or_default()
    }

    pub fn append(&self, path: &str, text: &str) -> Result<()> {
        let mut file = OpenOptions::new().create(true).append(true).open(self.dir.join(path))?;
        Ok(writeln!(file, "{text}")?)
    }

    /// Who the session lock names.
    pub fn lock(&self) -> i64 {
        self.state(".lock").lines().next().and_then(|l| l.trim().parse().ok()).unwrap_or(0)
    }

    /// The processes of this home whose command line holds `name`.
    pub fn running(&self, name: &str) -> Vec<i64> {
        let mine = self.dir.join("bin").join(name);
        processes().iter().filter(|p| p.args.contains(&*mine.to_string_lossy())).map(|p| p.pid).collect()
    }

    pub fn wait(&self, what: &str, seconds: u64, mut ready: impl FnMut(&Self) -> bool) -> Result<()> {
        let start = Instant::now();
        while !ready(self) {
            if start.elapsed() > Duration::from_secs(seconds) {
                bail!("waited {seconds} s for {what}");
            }
            sleep(Duration::from_millis(200));
        }
        Ok(())
    }

    /// Writes down a worker the way firstmate's spawn script does, without starting one.
    pub fn task(&self, id: &str) -> Result<()> {
        let (project, copy) = (self.root.join("project"), self.root.join("copy"));
        fs::create_dir_all(&project)?;
        fs::create_dir_all(&copy)?;
        let (project, copy) = (project.display(), copy.display());
        let record = format!(
            "window=firstmate:fm-{id}\nkind=ship\nbackend=tmux\nharness=claude\nproject={project}\nworktree={copy}\nmode=local-only"
        );
        self.append(&format!("state/{id}.meta"), &record)
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let root = self.root.to_string_lossy().into_owned();
        for p in processes().iter().filter(|p| p.args.contains(&root) && p.pid != i64::from(std::process::id())) {
            kill("KILL", p.pid);
        }
        let _ = self.sh("tmux kill-server");
        let _ = self.model.kill();
        let _ = self.model.wait();
    }
}

impl Session {
    /// Types a line and presses Enter.
    pub fn say(&mut self, line: &str) -> Result<()> {
        self.keys.write_all(line.as_bytes())?;
        self.keys.flush()?;
        sleep(Duration::from_millis(600));
        self.keys.write_all(b"\r")?;
        Ok(self.keys.flush()?)
    }

    /// Ends Claude Code with no warning, as a crash does.
    pub fn crash(mut self) {
        kill("KILL", self.pid);
        let _ = self.child.wait();
    }

    /// Ends Claude Code the ordinary way.
    pub fn leave(mut self) -> Result<()> {
        self.say("/exit")?;
        for _ in 0..50 {
            if self.child.try_wait()?.is_some() {
                return Ok(());
            }
            sleep(Duration::from_millis(200));
        }
        bail!("Claude Code did not end after /exit")
    }
}

fn said(request: &Value) -> &str {
    request["said"].as_str().unwrap_or("")
}

fn claudes(all: &[crate::proc::Process]) -> Vec<i64> {
    all.iter().filter(|p| p.comm == "claude").map(|p| p.pid).collect()
}

pub fn kill(signal: &str, pid: i64) {
    let _ = Command::new("kill").args([&format!("-{signal}"), "--", &pid.to_string()]).stderr(Stdio::null()).status();
}

pub fn alive(pid: i64) -> bool {
    processes().iter().any(|p| p.pid == pid && p.state != "Z")
}

fn run(command: &mut Command) -> Result<()> {
    let out = command.output()?;
    ensure!(out.status.success(), "{command:?}: {}", String::from_utf8_lossy(&out.stderr));
    Ok(())
}

/// A screen holds terminal codes and is not always valid text.
fn read(path: &Path) -> String {
    String::from_utf8_lossy(&fs::read(path).unwrap_or_default()).into_owned()
}
