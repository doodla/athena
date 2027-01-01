//! One throwaway installation of the small core, and the questions a test may ask about it. Everything lives in one
//! temporary directory, so tests run side by side; dropping the [`World`] stops every process that belongs to it.

use crate::script::{CALLS, Call, SCRIPT, Turn};
use serde_json::Value;
use std::error::Error;
use std::fs::{self, File};
use std::os::unix::fs::{PermissionsExt, symlink};
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use tempfile::TempDir;

pub const TARGET: &str = "small-core";
pub const NOTEBOOK: &str = "small-notebook";
pub const PRIVATE: &str = "alex.privat@home.invalid";
/// The version every world starts with, as both `current` and `good`.
pub const FIRST_VERSION: &str = "1111111111111111111111111111111111111111";
const PATIENCE: Duration = Duration::from_secs(60);

/// What a test may change before the world is made.
pub struct Setup {
    pub daily_usd: f64,
    pub day_starts_in: String,
    /// Run after the standard check, which fails with the contents of `BROKEN` if that file exists.
    pub more_checks: Vec<String>,
    pub gitleaks: Option<PathBuf>,
    pub commit_trailers: Vec<String>,
    pub rounds: u32,
    pub reviewer_model: String,
    /// Appended to `small.toml`.
    pub more_settings: String,
    /// Further files in the repository.
    pub files: Vec<(String, String)>,
}

pub struct World {
    root: TempDir,
    /// The target branch's commit before anything happened.
    pub start: String,
    script: Mutex<Vec<Turn>>,
}

/// How a command ended.
#[derive(Debug)]
pub struct Out {
    pub code: i32,
    pub stdout: String,
    pub stderr: String,
}

impl Out {
    pub fn text(&self) -> String {
        format!("{}{}", self.stdout, self.stderr)
    }

    /// Insists that the command succeeded.
    #[track_caller]
    pub fn ok(self) -> Self {
        assert_eq!(
            self.code,
            0,
            "the command should have succeeded:\n{}",
            self.text()
        );
        self
    }

    /// Insists on exit code 1 with a reason: what the design promises when a command cannot do what was asked.
    #[track_caller]
    pub fn refused(self) -> Self {
        assert_eq!(
            self.code,
            1,
            "a command that cannot do what was asked exits 1:\n{}",
            self.text()
        );
        assert!(
            !self.stderr.trim().is_empty(),
            "a command that refuses says why on stderr"
        );
        self
    }
}

/// A `small` command still going.
pub struct Running {
    child: Child,
    output: PathBuf,
}

impl Running {
    #[track_caller]
    pub fn finish(mut self) -> Out {
        let started = Instant::now();
        while self.child.try_wait().expect("wait").is_none() {
            if started.elapsed() > PATIENCE {
                let _ = self.child.kill();
                panic!(
                    "`small` was still going after {PATIENCE:?}; so far it said:\n{}",
                    self.collect(-1).text()
                );
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        let status = self.child.wait().expect("wait");
        self.collect(
            status
                .code()
                .unwrap_or_else(|| 128 + status.signal().unwrap_or(0)),
        )
    }

    fn collect(&self, code: i32) -> Out {
        let read = |kind| {
            fs::read(self.output.join(kind)).map(|b| String::from_utf8_lossy(&b).into_owned())
        };
        Out {
            code,
            stdout: read("stdout").unwrap_or_default(),
            stderr: read("stderr").unwrap_or_default(),
        }
    }
}

impl World {
    pub fn new() -> Self {
        Self::with(|_| {})
    }

    pub fn with(change: impl FnOnce(&mut Setup)) -> Self {
        let mut setup = Setup {
            daily_usd: 100.0,
            day_starts_in: "America/Los_Angeles".into(),
            more_checks: vec![],
            gitleaks: None,
            commit_trailers: vec![],
            rounds: 3,
            reviewer_model: "model-of-the-reviewer".into(),
            more_settings: String::new(),
            files: vec![],
        };
        change(&mut setup);
        let root = tempfile::Builder::new()
            .prefix("small-world-")
            .tempdir()
            .expect("temporary directory");
        let mut world = Self {
            root,
            start: String::new(),
            script: Mutex::default(),
        };
        for directory in ["home", "user", "bin", "hold", "output", "agent/calls"] {
            fs::create_dir_all(world.path(directory)).expect("create directory");
        }
        place(&programs().join("small"), &world.path("bin/small"));
        place(
            &own_programs().join("scripted-agent"),
            &world.path("agent/claude"),
        );
        world.install(FIRST_VERSION, &programs().join("small-engine"));
        world.point("current", FIRST_VERSION);
        world.point("good", FIRST_VERSION);
        world.save_script();
        world.make_repository(&setup);
        world.write_owner(&setup);
        world.start = world.tip();
        world
    }

    fn make_repository(&self, setup: &Setup) {
        let seed = self.path("seed");
        fs::create_dir_all(&seed).expect("create directory");
        let settings = format!(
            "rounds = {}\n[worker]\nmodel = \"model-of-the-worker\"\neffort = \"medium\"\n\
             [reviewer]\nmodel = \"{}\"\neffort = \"medium\"\n\
             [investigator]\nmodel = \"model-of-the-investigator\"\neffort = \"high\"\n\
             [notebook]\nmodel = \"model-of-the-notebook\"\neffort = \"low\"\n\
             [sandbox]\nallow_domains = [\"allowed.invalid\"]\n{}",
            setup.rounds, setup.reviewer_model, setup.more_settings
        );
        let given = [
            ("README.md".to_owned(), "A project.\n".to_owned()),
            ("small.toml".to_owned(), settings),
        ];
        for (path, text) in given.iter().chain(&setup.files) {
            let path = seed.join(path);
            fs::create_dir_all(path.parent().expect("parent")).expect("create directory");
            fs::write(path, text).expect("write");
        }
        let bare = self.path("remote.git");
        self.sh(&format!(
            "git init -q --bare -b {TARGET} '{bare}' && cd '{seed}' && git init -q -b {TARGET} && git add -A && \
             git commit -qm 'The project so far' && git push -q '{bare}' {TARGET}",
            bare = bare.display(),
            seed = seed.display(),
        ));
        // The hooks let a test stop a push just before or just after it takes effect.
        for (hook, moment) in [("pre-receive", "before"), ("post-receive", "after")] {
            let body = format!(
                "#!/bin/sh\nwhile read old new ref; do\n  name={moment}-$(basename $ref)\n{}\ndone\n",
                self.pause_at("$name")
            );
            let path = bare.join("hooks").join(hook);
            fs::write(&path, body).expect("write hook");
            fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).expect("chmod");
        }
    }

    fn write_owner(&self, setup: &Setup) {
        let log = self.path("checks.log");
        let mut checks = vec![format!(
            "echo \"check: $(ls | tr '\\n' ' ')\" >> '{}'; {}; if [ -e BROKEN ]; then cat BROKEN; exit 1; fi",
            log.display(),
            self.pause_at("checks")
        )];
        checks.extend(setup.more_checks.clone());
        let mut owner = vec![
            ("repo", toml(self.path("remote.git").display())),
            ("branch", toml(TARGET)),
            ("notebook_branch", toml(NOTEBOOK)),
            ("host", toml("local")),
            ("local_check", list(&checks)),
            ("daily_usd", format!("{:?}", setup.daily_usd)),
            ("day_starts_in", toml(&setup.day_starts_in)),
            ("never_publish", list(&[PRIVATE.to_owned()])),
            ("agent_program", toml(self.path("agent/claude").display())),
            ("footer", toml("")),
            ("commit_trailers", list(&setup.commit_trailers)),
        ];
        if let Some(path) = &setup.gitleaks {
            owner.push(("gitleaks", toml(path.display())));
        }
        let text: String = owner
            .iter()
            .map(|(key, value)| format!("{key} = {value}\n"))
            .collect();
        fs::write(self.home("owner.toml"), text).expect("write owner.toml");
    }

    /// Changes one line of `owner.toml`, as a person would.
    pub fn set_owner(&self, key: &str, value: &str) {
        let path = self.home("owner.toml");
        let text = fs::read_to_string(&path).expect("owner.toml");
        let line = |line: &str| {
            if line.starts_with(key) {
                format!("{key} = {value}\n")
            } else {
                format!("{line}\n")
            }
        };
        fs::write(path, text.lines().map(line).collect::<String>()).expect("write owner.toml");
    }

    // ---- places ----

    pub fn path(&self, name: &str) -> PathBuf {
        self.root.path().join(name)
    }

    pub fn home(&self, name: &str) -> PathBuf {
        self.root.path().join("home").join(name)
    }

    // ---- versions of the engine ----

    pub fn install(&self, version: &str, program: &Path) {
        let directory = self.home("versions").join(version);
        fs::create_dir_all(&directory).expect("create directory");
        place(program, &directory.join("small-engine"));
    }

    /// Installs a shell script in place of an engine.
    pub fn install_script(&self, version: &str, script: &str) {
        let draft = self.path("script-engine");
        fs::write(&draft, format!("#!/bin/sh\n{script}\n")).expect("write");
        fs::set_permissions(&draft, fs::Permissions::from_mode(0o755)).expect("chmod");
        self.install(version, &draft);
        fs::remove_file(draft).expect("remove");
    }

    pub fn point(&self, link: &str, version: &str) {
        let link = self.home("versions").join(link);
        let _ = fs::remove_file(&link);
        symlink(version, link).expect("symlink");
    }

    /// The name of the version a link leads to, whether it is a link to the directory or to the program in it.
    pub fn version(&self, link: &str) -> String {
        let path =
            fs::canonicalize(self.home("versions").join(link)).expect("the link leads somewhere");
        let directory = if path.is_file() {
            path.parent().expect("parent")
        } else {
            &path
        };
        directory
            .file_name()
            .expect("name")
            .to_string_lossy()
            .into_owned()
    }

    // ---- running small ----

    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(self.path("bin/small"));
        let path = format!(
            "{}:{}",
            toolchain().display(),
            std::env::var("PATH").unwrap_or_default()
        );
        command
            .args(args)
            .current_dir(self.path("user"))
            .env_clear()
            .env("PATH", path);
        command
            .env("HOME", self.path("user"))
            .env("SMALL_HOME", self.path("home"));
        // What a person's shell might hold. No agent may see the first four.
        for name in [
            "GITHUB_TOKEN",
            "GH_TOKEN",
            "ANTHROPIC_API_KEY",
            "SOMETHING_PRIVATE",
        ] {
            command.env(name, "from-the-users-shell");
        }
        command
            .env("NO_PROXY", "proxy.invalid")
            .env("SSL_CERT_FILE", "/etc/ssl/certs/ca-certificates.crt");
        command
    }

    pub fn start(&self, args: &[&str]) -> Running {
        let output = tempfile::Builder::new()
            .tempdir_in(self.path("output"))
            .expect("directory")
            .keep();
        let file = |kind| Stdio::from(File::create(output.join(kind)).expect("create"));
        let mut command = self.command(args);
        command
            .stdin(Stdio::null())
            .stdout(file("stdout"))
            .stderr(file("stderr"));
        Running {
            child: command.spawn().expect("start small"),
            output,
        }
    }

    #[track_caller]
    pub fn small(&self, args: &[&str]) -> Out {
        self.start(args).finish()
    }

    /// Runs `small` with its standard output going to a pipe that nobody reads any more.
    #[track_caller]
    pub fn small_unread(&self, args: &[&str]) -> Out {
        let (reader, writer) = std::io::pipe().expect("pipe");
        drop(reader);
        self.small_into(args, writer.into())
    }

    /// Runs `small` with its standard output going somewhere else than to a file.
    #[track_caller]
    pub fn small_into(&self, args: &[&str], stdout: Stdio) -> Out {
        let out = self
            .command(args)
            .stdin(Stdio::null())
            .stdout(stdout)
            .output()
            .expect("start small");
        Out {
            code: out.status.code().unwrap_or(-1),
            stdout: String::new(),
            stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        }
    }

    /// Runs until the queue is empty.
    #[track_caller]
    pub fn run(&self) -> Out {
        self.small(&["run"]).ok()
    }

    #[track_caller]
    pub fn ask(&self, words: &str) -> String {
        self.ask_with(words, &[])
    }

    #[track_caller]
    pub fn ask_with(&self, words: &str, more: &[&str]) -> String {
        let out = self.small(&[&["ask", words], more].concat()).ok();
        let id = out.stdout.trim().to_owned();
        assert!(
            !id.is_empty()
                && !id.contains(char::is_whitespace)
                && self.home("jobs").join(&id).is_dir(),
            "`small ask` prints the job id alone on stdout, but it printed {:?}",
            out.stdout
        );
        id
    }

    // ---- the script, and what the agent saw ----

    /// Adds turns to the script; they are used in the order given.
    pub fn script(&self, turns: impl IntoIterator<Item = Turn>) {
        let mut script = self.script.lock().expect("script");
        for mut turn in turns {
            turn.id = script.len() + 1;
            script.push(turn);
        }
        drop(script);
        self.save_script();
    }

    fn save_script(&self) {
        let draft = self.path("agent/draft");
        fs::write(
            &draft,
            serde_json::to_vec_pretty(&*self.script.lock().expect("script")).expect("script"),
        )
        .expect("write");
        fs::rename(draft, self.path("agent").join(SCRIPT)).expect("rename");
    }

    pub fn all_calls(&self) -> Vec<Call> {
        read_calls(&self.path("agent").join(CALLS)).expect("the agent's records")
    }

    pub fn calls(&self, role: &str) -> Vec<Call> {
        self.all_calls()
            .into_iter()
            .filter(|call| call.role == role)
            .collect()
    }

    /// The worker's prompts, in order, each reduced to the one of `words` it contains.
    pub fn order_of_work<'a>(&self, words: &[&'a str]) -> Vec<&'a str> {
        let which = |call: &Call| {
            words
                .iter()
                .copied()
                .find(|w| call.prompt.contains(w))
                .unwrap_or("something else")
        };
        self.calls("worker").iter().map(which).collect()
    }

    // ---- what is in home ----

    pub fn job(&self, id: &str) -> Value {
        read_json(&self.home("jobs").join(id).join("job.json"))
    }

    pub fn ask_file(&self, id: &str) -> Value {
        read_json(&self.home("jobs").join(id).join("ask.json"))
    }

    pub fn state(&self, id: &str) -> String {
        self.job(id)["state"]
            .as_str()
            .unwrap_or("no state at all")
            .to_owned()
    }

    /// Ids of the asks that came from `from`, oldest first.
    pub fn asks_from(&self, from: &str) -> Vec<String> {
        let jobs = fs::read_dir(self.home("jobs")).expect("jobs");
        let mut ids: Vec<String> = jobs
            .map(|entry| {
                entry
                    .expect("entry")
                    .file_name()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        ids.retain(|id| self.ask_file(id)["from"] == from);
        ids.sort();
        ids
    }

    pub fn failures(&self) -> Vec<Value> {
        json_lines(&fs::read_to_string(self.home("failures.jsonl")).unwrap_or_default())
    }

    /// The recorded agent calls of a job: `jobs/<id>/calls/NN-<role>.json`.
    pub fn recorded_calls(&self, id: &str) -> Vec<(PathBuf, Value)> {
        let directory = self.home("jobs").join(id).join("calls");
        let mut paths: Vec<PathBuf> = fs::read_dir(directory)
            .expect("calls")
            .map(|entry| entry.expect("entry").path())
            .collect();
        paths.retain(|path| path.extension().is_some_and(|e| e == "json"));
        paths.sort();
        paths
            .into_iter()
            .map(|path| (path.clone(), read_json(&path)))
            .collect()
    }

    /// What is known about a job, for the message of a failing test.
    pub fn story(&self, id: &str) -> String {
        let file =
            |name| fs::read_to_string(self.home("jobs").join(id).join(name)).unwrap_or_default();
        format!(
            "job.json: {}\nevents:\n{}\nfailures: {:#?}",
            file("job.json"),
            file("events.jsonl"),
            self.failures()
        )
    }

    // ---- what is public ----

    pub fn git(&self, args: &[&str]) -> Output {
        quiet_git(Command::new("git").arg("-C").arg(self.path("remote.git")))
            .args(args)
            .output()
            .expect("git")
    }

    fn git_text(&self, args: &[&str]) -> String {
        String::from_utf8_lossy(&self.git(args).stdout)
            .trim_end()
            .to_owned()
    }

    pub fn tip(&self) -> String {
        self.git_text(&["rev-parse", &format!("refs/heads/{TARGET}")])
    }

    /// A file on the target branch.
    pub fn file(&self, path: &str) -> Option<String> {
        self.public_file(TARGET, path)
    }

    pub fn public_file(&self, branch: &str, path: &str) -> Option<String> {
        let out = self.git(&["show", &format!("refs/heads/{branch}:{path}")]);
        out.status
            .success()
            .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
    }

    /// Whole messages of the commits added to the target branch, oldest first.
    pub fn landed_messages(&self) -> Vec<String> {
        let range = format!("{}..refs/heads/{TARGET}", self.start);
        let text = self.git_text(&["log", "--reverse", "--format=%B%x00", &range]);
        text.split('\0')
            .map(|m| m.trim().to_owned())
            .filter(|m| !m.is_empty())
            .collect()
    }

    /// The public lines about a job.
    pub fn public_lines(&self, id: &str) -> Vec<Value> {
        let lines = json_lines(&self.public_file(NOTEBOOK, "jobs.jsonl").unwrap_or_default());
        lines.into_iter().filter(|line| line["id"] == id).collect()
    }

    /// Insists that the job landed, that the branch gained exactly `commits` commits in all, and that it was announced
    /// once.
    #[track_caller]
    pub fn assert_landed(&self, id: &str, commits: usize) {
        assert_eq!(
            self.state(id),
            "landed",
            "the job should have landed\n{}",
            self.story(id)
        );
        let messages = self.landed_messages();
        assert_eq!(
            messages.len(),
            commits,
            "one commit per landed change, no more, no less: {messages:#?}"
        );
        let lines = self.public_lines(id);
        let landed = lines
            .iter()
            .filter(|line| line["outcome"] == "landed")
            .count();
        assert_eq!(
            landed, 1,
            "a landed job has exactly one public line saying so: {lines:#?}"
        );
    }

    /// Insists that no object in the bare repository, reachable or not, and no branch name holds the text.
    #[track_caller]
    pub fn assert_never_published(&self, text: &str) {
        let refs = self.git(&["for-each-ref"]).stdout;
        let objects = self
            .git(&["cat-file", "--batch-all-objects", "--batch"])
            .stdout;
        for (place, bytes) in [("a branch name", refs), ("an object", objects)] {
            if let Some(at) = bytes
                .windows(text.len())
                .position(|window| window == text.as_bytes())
            {
                let around =
                    &bytes[at.saturating_sub(300)..(at + text.len() + 50).min(bytes.len())];
                panic!(
                    "{text} was published in {place}:\n…{}…",
                    String::from_utf8_lossy(around)
                );
            }
        }
    }

    /// A shell command by which somebody else changes the target branch: for a turn's `sh`, or for [`World::sh`].
    pub fn someone_pushes(&self, path: &str, text: &str) -> String {
        format!(
            "d=$(mktemp -d '{root}/other.XXXX') && git clone -q '{root}/remote.git' $d && cd $d && \
             printf '%s' '{text}' > '{path}' && git add -A && \
             git -c user.name=other -c user.email=other@agent.invalid commit -qm 'Somebody else: {path}' && \
             git push -q origin {TARGET}",
            root = self.root.path().display()
        )
    }

    #[track_caller]
    pub fn sh(&self, command: &str) {
        let out = quiet_git(
            Command::new("sh")
                .args(["-c", command])
                .current_dir(self.root.path()),
        )
        .output();
        let out = out.expect("sh");
        assert!(
            out.status.success(),
            "test setup failed: {command}\n{}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    /// What each run of the checks saw: one line with the top-level file names.
    pub fn checks(&self) -> Vec<String> {
        let log = fs::read_to_string(self.path("checks.log")).unwrap_or_default();
        log.lines().map(str::to_owned).collect()
    }

    // ---- stopping things at a chosen moment ----

    /// Shell lines that wait for as long as the test holds the named place.
    fn pause_at(&self, name: &str) -> String {
        let hold = self.path("hold");
        let hold = hold.display();
        format!(
            "if [ -e \"{hold}/{name}\" ]; then : > \"{hold}/{name}.reached\"; while [ -e \"{hold}/{name}\" ]; do sleep 0.02; done; fi"
        )
    }

    /// Makes things stop at a place until [`World::release_everything`]: `checks`, or `before-` or `after-` and a branch name for
    /// a push to that branch.
    pub fn hold(&self, place: &str) {
        File::create(self.path("hold").join(place)).expect("hold");
    }

    pub fn release_everything(&self) {
        for entry in fs::read_dir(self.path("hold")).expect("hold").flatten() {
            fs::remove_file(entry.path()).expect("release");
        }
    }

    #[track_caller]
    pub fn wait_until_held(&self, place: &str) {
        let reached = self.path("hold").join(format!("{place}.reached"));
        wait_for(&format!("the run to come to `{place}`"), || {
            reached.exists()
        });
    }

    /// Waits until the agent in `role` has finished the steps of its latest turn, and returns that call.
    #[track_caller]
    pub fn wait_for_agent(&self, role: &str) -> Call {
        let done = || {
            self.calls(role)
                .into_iter()
                .next_back()
                .filter(|call| call.steps_done)
        };
        wait_for(
            &format!("the {role} to be called and to do its steps"),
            || done().is_some(),
        );
        done().expect("call")
    }

    /// What a power cut does: every process of this world is gone at once. The remote stands for a server elsewhere, which
    /// has power and does not keep the lock of a push that broke off.
    #[track_caller]
    pub fn power_cut(&self) {
        self.kill_those(|_| true);
        let _ = Command::new("find")
            .arg(self.path("remote.git"))
            .args(["-name", "*.lock", "-delete"])
            .stderr(Stdio::null())
            .status();
    }

    /// Kills the launcher and the engine, and nothing they started.
    #[track_caller]
    pub fn kill_small_only(&self) {
        let root = self.root.path().display().to_string();
        let small = [
            format!("{root}/bin/small"),
            format!("{root}/home/versions/"),
        ];
        self.kill_those(|program| small.iter().any(|s| program.contains(s)));
    }

    /// Returns when they have ended. A process loses its name before it lets go of its files, and so of the lock.
    #[track_caller]
    fn kill_those(&self, chosen: impl Fn(&str) -> bool) {
        wait_for("the killed processes to be gone", || {
            let mut processes = self.processes();
            processes.retain(|(_, program)| chosen(program));
            for (pid, _) in &processes {
                kill(*pid, "KILL");
            }
            for (pid, _) in &processes {
                wait_for("a killed process to end", || !is_running(*pid));
            }
            processes.is_empty()
        });
    }

    /// Process ids, and the program and arguments, of everything that runs a program from this world or in it.
    pub fn processes(&self) -> Vec<(u32, String)> {
        let root = self.root.path();
        let mut found = vec![];
        for (pid, shown) in visible_processes() {
            let link = |name| fs::read_link(shown.join(name)).unwrap_or_default();
            let line = fs::read(shown.join("cmdline")).unwrap_or_default();
            let line = String::from_utf8_lossy(&line).replace('\0', " ");
            let ours = link("exe").starts_with(root)
                || link("cwd").starts_with(root)
                || line.contains(&root.display().to_string());
            if ours && pid != std::process::id() {
                found.push((pid, format!("{} {line}", link("exe").display())));
            }
        }
        found.sort();
        found
    }
}

impl Default for World {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for World {
    fn drop(&mut self) {
        self.power_cut();
        // Source trees are read-only, which would stop an ordinary user from deleting them.
        let _ = Command::new("chmod")
            .args(["-R", "u+w"])
            .arg(self.root.path())
            .output();
    }
}

/// The processes in `/proc`: the id by which this process can signal each, and its directory there. That directory has
/// another number where `/proc` belongs to an outer process namespace, as it does in the sandbox of Claude Code.
fn visible_processes() -> Vec<(u32, PathBuf)> {
    // One id for each namespace from that of `/proc` inwards.
    let ids = |shown: &Path| -> Vec<u32> {
        let status = fs::read_to_string(shown.join("status")).unwrap_or_default();
        let line = status.lines().find_map(|line| line.strip_prefix("NSpid:"));
        line.unwrap_or_default()
            .split_whitespace()
            .filter_map(|id| id.parse().ok())
            .collect()
    };
    let outer = ids(Path::new("/proc/self"))
        .len()
        .checked_sub(1)
        .expect("/proc shows this process");
    fs::read_dir("/proc")
        .expect("/proc")
        .flatten()
        .filter_map(|entry| Some((*ids(&entry.path()).get(outer)?, entry.path())))
        .collect()
}

/// Whether a process is still at work. One that has ended and was not yet waited for is not.
pub fn is_running(pid: u32) -> bool {
    visible_processes().into_iter().any(|(id, shown)| {
        let stat = fs::read_to_string(shown.join("stat"));
        id == pid && stat.is_ok_and(|stat| !stat.contains(") Z "))
    })
}

#[track_caller]
pub fn wait_for(what: &str, ready: impl Fn() -> bool) {
    let started = Instant::now();
    while !ready() {
        assert!(
            started.elapsed() < PATIENCE,
            "waited {PATIENCE:?} for {what}"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// The agent's records in the order of its calls. A record that is being replaced right now is never half read.
pub fn read_calls(directory: &Path) -> Result<Vec<Call>, Box<dyn Error>> {
    let mut paths: Vec<PathBuf> = fs::read_dir(directory)?
        .flatten()
        .map(|entry| entry.path())
        .collect();
    paths.retain(|path| path.extension().is_some_and(|e| e == "json"));
    paths.sort();
    paths
        .iter()
        .map(|path| Ok(serde_json::from_slice(&fs::read(path)?)?))
        .collect()
}

/// The secret scanner, or nothing if this machine has none: then the tests that need it say so and pass.
pub fn gitleaks() -> Option<PathBuf> {
    let default = "/root/.local/share/athena/tools/gitleaks/8.30.1/gitleaks";
    let path =
        PathBuf::from(std::env::var("SMALL_TEST_GITLEAKS").unwrap_or_else(|_| default.into()));
    if path.exists() {
        return Some(path);
    }
    eprintln!(
        "SKIPPED: no secret scanner at {}; set SMALL_TEST_GITLEAKS to its path",
        path.display()
    );
    None
}

/// A key that looks real to the scanner. It is put together here so that this file does not hold one itself.
pub fn fake_key() -> String {
    ["gh", "p_", "x9Kq2LmVt7Rb", "4NwZc8Hs1Yd6", "Pf3Gj5Ta0UeW"].concat()
}

/// Where the built `small` and `small-engine` are. Cargo does not build another package's programs for a test, so the
/// first test that needs them does. `SMALL_TEST_PROGRAMS` names a directory with other builds to test instead.
fn programs() -> &'static Path {
    static PROGRAMS: OnceLock<PathBuf> = OnceLock::new();
    PROGRAMS.get_or_init(|| {
        if let Some(given) = std::env::var_os("SMALL_TEST_PROGRAMS") {
            return given.into();
        }
        let built = own_programs();
        let mut cargo = Command::new(std::env::var("CARGO").unwrap_or_else(|_| "cargo".into()));
        cargo.args([
            "build",
            "-q",
            "-p",
            "small",
            "-p",
            "small-engine",
            "--bins",
            "--target-dir",
        ]);
        cargo
            .arg(built.parent().expect("target directory"))
            .current_dir(env!("CARGO_MANIFEST_DIR"));
        if built.ends_with("release") {
            cargo.arg("--release");
        }
        assert!(
            cargo.status().expect("run cargo").success(),
            "`small` and `small-engine` do not build"
        );
        built
    })
}

/// The directory of this package's own programs: beside the directory of the running test.
fn own_programs() -> PathBuf {
    let test = std::env::current_exe().expect("the running test");
    test.ancestors()
        .nth(2)
        .expect("target directory")
        .to_path_buf()
}

/// The real toolchain behind rustup's stand-ins, which would need the user's own home.
fn toolchain() -> &'static Path {
    static TOOLCHAIN: OnceLock<PathBuf> = OnceLock::new();
    TOOLCHAIN.get_or_init(|| {
        let out = Command::new("rustc")
            .args(["--print", "sysroot"])
            .current_dir(env!("CARGO_MANIFEST_DIR"))
            .output();
        PathBuf::from(String::from_utf8_lossy(&out.expect("rustc").stdout).trim()).join("bin")
    })
}

fn place(from: &Path, to: &Path) {
    if fs::hard_link(from, to).is_err() {
        fs::copy(from, to).unwrap_or_else(|error| panic!("copy {}: {error}", from.display()));
    }
}

fn kill(pid: u32, signal: &str) {
    let _ = Command::new("kill")
        .args([&format!("-{signal}"), &pid.to_string()])
        .stderr(Stdio::null())
        .status();
}

fn quiet_git(command: &mut Command) -> &mut Command {
    command
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1");
    for who in ["AUTHOR", "COMMITTER"] {
        command
            .env(format!("GIT_{who}_NAME"), "test")
            .env(format!("GIT_{who}_EMAIL"), "test@agent.invalid");
    }
    command
}

fn read_json(path: &Path) -> Value {
    let bytes =
        fs::read(path).unwrap_or_else(|error| panic!("{} should exist: {error}", path.display()));
    serde_json::from_slice(&bytes)
        .unwrap_or_else(|error| panic!("{} should be JSON: {error}", path.display()))
}

fn json_lines(text: &str) -> Vec<Value> {
    let parse = |line| {
        serde_json::from_str(line)
            .unwrap_or_else(|error| panic!("not a JSON line: {error}: {line}"))
    };
    text.lines()
        .filter(|line| !line.trim().is_empty())
        .map(parse)
        .collect()
}

/// JSON strings are also TOML strings.
fn toml(text: impl ToString) -> String {
    Value::from(text.to_string()).to_string()
}

fn list(items: &[String]) -> String {
    Value::from(items.to_vec()).to_string()
}
