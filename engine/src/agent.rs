//! Calls to Claude Code: always inside its sandbox, with an empty environment, and with the cost written down.

use crate::config::{Owner, RoleSettings, Settings};
use crate::home::{Home, read_json, tail, write_atomic, write_json};
use crate::outage::{self, Outage};
use crate::{Stop, job};
use anyhow::{Context, Result, bail};
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::ffi::OsString;
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::time::{Duration, Instant};

const SILENCE: Duration = Duration::from_secs(60 * 60);
/// How often the caller of a long call gets to do something, such as saving the work so far.
const TICK: Duration = Duration::from_secs(5 * 60);
const INTERRUPTED: &str = "You were interrupted. Carry on.";

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Worker,
    /// The reviewer's first call, before it sees the change.
    Intent,
    Reviewer,
    Investigator,
    Notebook,
}

impl Role {
    pub fn name(self) -> &'static str {
        match self {
            Role::Worker => "worker",
            Role::Intent => "intent",
            Role::Reviewer => "reviewer",
            Role::Investigator => "investigator",
            Role::Notebook => "notebook",
        }
    }
    fn instructions(self) -> Option<&'static str> {
        match self {
            Role::Worker => Some(include_str!("../../prompts/worker.md")),
            Role::Intent | Role::Reviewer => Some(include_str!("../../prompts/reviewer.md")),
            Role::Investigator => Some(include_str!("../../prompts/investigator.md")),
            Role::Notebook => None,
        }
    }
    fn tools(self) -> &'static str {
        match self {
            Role::Worker => "Bash,Read,Edit,Write,Grep,Glob,Agent",
            Role::Notebook => "",
            _ => "Bash,Read,Edit,Write,Grep,Glob",
        }
    }
    fn settings(self, settings: &Settings) -> &RoleSettings {
        match self {
            Role::Worker => &settings.worker,
            Role::Intent | Role::Reviewer => &settings.reviewer,
            Role::Investigator => &settings.investigator,
            Role::Notebook => &settings.notebook,
        }
    }
}

/// `calls/NN-<role>.json`: one run of the agent program.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Record {
    pub role: Role,
    pub model: String,
    pub effort: String,
    pub session: Option<String>,
    pub started: Timestamp,
    pub ended: Option<Timestamp>,
    /// Nothing when the call was cut off before it could say.
    pub cost_usd: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// Which step of the job the call was for. A step that is begun again finds its call here.
    pub step: String,
    /// The call ended without the agent having finished, so its session can go on.
    #[serde(default)]
    pub unfinished: bool,
    /// What the session had cost in all when the call ended.
    #[serde(default)]
    pub session_cost_usd: f64,
}

pub struct Call<'a> {
    pub job: &'a str,
    pub role: Role,
    pub step: String,
    pub dir: &'a Path,
    /// The whole prompt, for a session that starts from nothing.
    pub prompt: String,
    /// An earlier session to go on with, and what to say in it.
    pub resume: Option<(String, String)>,
    pub schema: Value,
    /// Directories the agent may read besides its own.
    pub readable: Vec<PathBuf>,
}

pub struct Reply {
    pub value: Value,
    pub session: String,
}

enum End {
    Replied(Reply),
    /// The session to go on with is gone.
    NoSuchSession,
    Silent(Option<String>),
    OutOfBudget,
    Outage(String),
    Failed(String),
}

/// All calls of a job with the number of each, in order.
pub fn records(home: &Home, job: &str) -> Result<Vec<(u32, Record)>> {
    let dir = home.job(job).join("calls");
    let mut records = Vec::new();
    if dir.exists() {
        for entry in fs::read_dir(&dir)? {
            let path = entry?.path();
            let number =
                path.file_name().and_then(|name| name.to_str()).and_then(|name| name.split('-').next()?.parse().ok());
            if let (Some(number), Some("json")) = (number, path.extension().and_then(|end| end.to_str())) {
                records.push((number, read_json(&path)?));
            }
        }
    }
    records.sort_by_key(|(number, _)| *number);
    Ok(records)
}

/// The last call made for a step, if the step got that far before.
pub fn last_for(home: &Home, job: &str, role: Role, step: &str) -> Result<Option<Record>> {
    let records = records(home, job)?;
    Ok(records.into_iter().map(|(_, record)| record).rfind(|record| record.role == role && record.step == step))
}

/// What was spent since the user's day began, and how many calls ended without saying what they cost.
pub fn spent_today(home: &Home, owner: &Owner) -> Result<(f64, usize)> {
    let zone = owner.time_zone()?;
    let today = Timestamp::now().to_zoned(zone.clone()).date();
    let (mut sum, mut unknown) = (0.0, 0);
    for (_, job) in job::all(home)? {
        for (_, record) in records(home, &job.id)? {
            if record.started.to_zoned(zone.clone()).date() == today {
                sum += record.cost_usd.unwrap_or(0.0);
                unknown += usize::from(record.cost_usd.is_none());
            }
        }
    }
    Ok((sum, unknown))
}

/// Gets the agent's reply for one step of a job. A reply that was already given is not asked for again, and a call
/// that was cut off is taken up where it stopped.
pub fn call(home: &Home, owner: &Owner, settings: &Settings, mut call: Call, tick: &mut dyn FnMut()) -> Result<Reply> {
    if let Some(record) = last_for(home, call.job, call.role, &call.step)? {
        match (record.result, record.error, record.session) {
            (Some(value), _, Some(session)) => return Ok(Reply { value, session }),
            (_, Some(error), _) if !record.unfinished => bail!("{error}"),
            (_, _, Some(session)) => call.resume = Some((session, INTERRUPTED.into())),
            _ => (),
        }
    }
    let mut silences = 0;
    loop {
        match run(home, owner, settings, &call, tick)? {
            End::Replied(reply) => return Ok(reply),
            End::NoSuchSession => call.resume = None,
            End::Silent(Some(session)) if silences == 0 => {
                silences += 1;
                call.resume = Some((session, INTERRUPTED.into()));
            }
            End::Silent(_) => bail!("the {} gave no sign of life for 60 minutes and was stopped", call.role.name()),
            End::OutOfBudget => return Err(nothing_left(owner)),
            End::Outage(error) => {
                return Err(Outage(format!("the {} call was cut off: {error}", call.role.name())).into());
            }
            End::Failed(error) => bail!("the {} call failed: {error}", call.role.name()),
        }
    }
}

fn nothing_left(owner: &Owner) -> anyhow::Error {
    Stop(format!(
        "the daily limit of ${:.2} (daily_usd in owner.toml) is used up; the work is kept, and `small run` goes on with \
         it when the day is over or the limit is raised",
        owner.daily_usd
    ))
    .into()
}

fn run(home: &Home, owner: &Owner, settings: &Settings, call: &Call, tick: &mut dyn FnMut()) -> Result<End> {
    let left = owner.daily_usd - spent_today(home, owner)?.0;
    if left < 0.01 {
        return Err(nothing_left(owner));
    }
    let earlier = records(home, call.job)?;
    let number = earlier.last().map_or(1, |(number, _)| number + 1);
    let name = format!("{number:02}-{}", call.role.name());
    let calls = home.job(call.job).join("calls");
    let path = calls.join(format!("{name}.json"));
    let role = call.role.settings(settings);
    let mut record = Record {
        role: call.role,
        model: role.model.clone(),
        effort: role.effort.clone(),
        session: call.resume.as_ref().map(|(session, _)| session.clone()),
        started: Timestamp::now(),
        ended: None,
        cost_usd: None,
        result: None,
        error: None,
        step: call.step.clone(),
        unfinished: true,
        session_cost_usd: 0.0,
    };
    write_json(&path, &record)?;

    let mut command = Command::new(&owner.agent_program);
    command.args(["-p", "--output-format", "stream-json", "--verbose"]);
    if let Some(text) = call.role.instructions() {
        let file = home.0.join("instructions").join(format!("{}.md", call.role.name()));
        write_atomic(&file, text.as_bytes())?;
        command.arg("--append-system-prompt-file").arg(file);
    }
    command.args(["--json-schema", &call.schema.to_string(), "--model", &role.model, "--effort", &role.effort]);
    command.args(["--settings", &sandbox(home, settings, call)?.to_string(), "--setting-sources", ""]);
    command.args(["--strict-mcp-config", "--disable-slash-commands", "--permission-mode", "acceptEdits"]);
    command.args(["--permission-prompts", "none", "--tools", call.role.tools()]);
    command.args(["--max-budget-usd", &format!("{left:.2}")]);
    if let Some((session, _)) = &call.resume {
        command.args(["--resume", session]);
    }
    only_harmless_environment(&mut command);
    command.env("SMALL_ROLE", call.role.name());
    command.current_dir(call.dir).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    // In a group of its own, so that it can be stopped with everything it started.
    command.process_group(0);
    dies_with_the_engine(&mut command);
    let mut child =
        command.spawn().with_context(|| format!("cannot start the agent program {:?}", owner.agent_program))?;

    let prompt = call.resume.as_ref().map_or(&call.prompt, |(_, prompt)| prompt);
    let transcript = calls.join(format!("{name}.jsonl"));
    let heard = listen(&mut child, prompt, &transcript, SILENCE, tick, |session| {
        record.session = Some(session.to_owned());
        write_json(&path, &record)
    })?;

    let result = heard.result.unwrap_or(Value::Null);
    record.ended = Some(Timestamp::now());
    if let Some(total) = result["total_cost_usd"].as_f64() {
        let same_session = |record: &&Record| record.session.is_some() && record.session == heard.session;
        let before = earlier.iter().map(|(_, record)| record).filter(same_session).map(|r| r.session_cost_usd);
        // A resumed session reports what it cost from its beginning.
        let before = before.fold(0.0, f64::max);
        record.cost_usd = Some(if total > before { total - before } else { total });
        record.session_cost_usd = total.max(before);
    }
    let subtype = result["subtype"].as_str().unwrap_or_default();
    let reply = result.get("structured_output").filter(|value| !value.is_null());
    let end = match (reply, heard.session) {
        (Some(value), Some(session)) if result["is_error"] != json!(true) => {
            End::Replied(Reply { value: value.clone(), session })
        }
        // Before the missing session: in an outage the agent may not get to speak.
        _ if outage::ended_call(&result) => End::Outage(result["result"].as_str().unwrap_or("no answer").to_owned()),
        (_, session) if heard.silent => End::Silent(session),
        _ if subtype == "error_max_budget_usd" => End::OutOfBudget,
        _ if call.resume.is_some() && !heard.agent_spoke => End::NoSuchSession,
        _ => End::Failed(explain(&result, heard.status, &heard.errors)),
    };
    match &end {
        End::Replied(reply) => record.result = Some(reply.value.clone()),
        End::NoSuchSession => {
            record.error = Some("the session could not be resumed".into());
            record.session = None;
        }
        End::Silent(_) => record.error = Some("stopped after 60 minutes without a sign of life".into()),
        End::OutOfBudget => record.error = Some("stopped at the daily limit".into()),
        End::Outage(error) => record.error = Some(format!("cut off: {error}")),
        End::Failed(error) => record.error = Some(format!("the {} call failed: {error}", call.role.name())),
    }
    record.unfinished = !matches!(end, End::Replied(_) | End::Failed(_));
    write_json(&path, &record)?;
    Ok(end)
}

fn explain(result: &Value, status: ExitStatus, errors: &str) -> String {
    let mut parts = vec![status.to_string()];
    parts.extend(result["subtype"].as_str().map(str::to_owned));
    parts.extend(result["errors"].as_array().into_iter().flatten().map(|error| error.to_string()));
    parts.extend(result["result"].as_str().map(|text| tail(text, 1000).to_owned()));
    if result.is_null() {
        parts.push("it ended without a result".into());
    } else if result["structured_output"].is_null() {
        parts.push("it gave no reply in the agreed form".into());
    }
    parts.push(tail(errors.trim(), 2000).to_owned());
    parts.retain(|part| !part.is_empty());
    parts.join("; ")
}

struct Heard {
    result: Option<Value>,
    session: Option<String>,
    agent_spoke: bool,
    silent: bool,
    errors: String,
    status: ExitStatus,
}

/// Writes the stream to the transcript as it comes, and stops an agent that has gone silent.
fn listen(
    child: &mut Child,
    prompt: &str,
    transcript: &Path,
    silence: Duration,
    tick: &mut dyn FnMut(),
    mut session_known: impl FnMut(&str) -> Result<()>,
) -> Result<Heard> {
    let mut stdin = child.stdin.take().expect("piped");
    let stdout = child.stdout.take().expect("piped");
    let mut stderr = child.stderr.take().expect("piped");
    let prompt = prompt.to_owned();
    // An agent that does not read its prompt says why on its own; the broken pipe adds nothing.
    std::thread::spawn(move || drop(stdin.write_all(prompt.as_bytes())));
    let errors = std::thread::spawn(move || {
        let mut text = Vec::new();
        drop(stderr.read_to_end(&mut text));
        String::from_utf8_lossy(&text).into_owned()
    });
    let (sender, receiver) = channel();
    std::thread::spawn(move || {
        for line in BufReader::new(stdout).split(b'\n') {
            if line.is_err() || sender.send(line.unwrap_or_default()).is_err() {
                break;
            }
        }
    });

    let mut file = fs::File::create(transcript).with_context(|| format!("cannot write {}", transcript.display()))?;
    let (mut result, mut session, mut agent_spoke, mut silent) = (None, None, false, false);
    let (mut last_line, mut last_tick) = (Instant::now(), Instant::now());
    loop {
        match receiver.recv_timeout(silence.min(Duration::from_secs(5))) {
            Ok(line) => {
                last_line = Instant::now();
                file.write_all(&line)?;
                file.write_all(b"\n")?;
                let Ok(event) = serde_json::from_slice::<Value>(&line) else {
                    continue;
                };
                if let Some(id) = event["session_id"].as_str()
                    && session.as_deref() != Some(id)
                {
                    session_known(id)?;
                    session = Some(id.to_owned());
                }
                match event["type"].as_str() {
                    Some("assistant") => agent_spoke = true,
                    Some("result") => result = Some(event),
                    _ => (),
                }
            }
            Err(RecvTimeoutError::Timeout) if last_line.elapsed() > silence => {
                silent = true;
                stop_all(child);
                break;
            }
            // Something the agent left running may still hold the stream open.
            Err(RecvTimeoutError::Timeout) if child.try_wait()?.is_some() => break,
            Err(RecvTimeoutError::Timeout) => (),
            Err(RecvTimeoutError::Disconnected) => break,
        }
        if last_tick.elapsed() > TICK {
            tick();
            last_tick = Instant::now();
        }
    }
    let status = child.wait()?;
    stop_all(child);
    Ok(Heard { result, session, agent_spoke, silent, errors: errors.join().unwrap_or_default(), status })
}

/// Stops the agent program and whatever it started.
fn stop_all(child: &Child) {
    // SAFETY: a plain system call on the process group this child leads; a group that is gone is no problem.
    unsafe { libc::kill(-(child.id() as i32), libc::SIGKILL) };
}

/// What the engine starts must not go on changing files when nobody is listening any more, so it is killed when
/// the engine dies, however that happens.
pub fn dies_with_the_engine(command: &mut Command) {
    // SAFETY: prctl is async-signal-safe and touches nothing of the parent.
    unsafe {
        command.pre_exec(|| match libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL) {
            0 => Ok(()),
            _ => Err(std::io::Error::last_os_error()),
        });
    }
}

const PASSED_ON: [&str; 11] = [
    "HOME",
    "PATH",
    "HTTPS_PROXY",
    "HTTP_PROXY",
    "NO_PROXY",
    "https_proxy",
    "http_proxy",
    "no_proxy",
    "NODE_EXTRA_CA_CERTS",
    "SSL_CERT_FILE",
    "IS_SANDBOX",
];

/// Starts from nothing, so that no token can be passed on by accident.
pub fn only_harmless_environment(command: &mut Command) {
    let kept: Vec<(&str, OsString)> =
        PASSED_ON.iter().filter_map(|name| Some((*name, std::env::var_os(name)?))).collect();
    command.env_clear().envs(kept);
}

/// Where an agent's downloaded crates and temporary files go. Each clone has places of its own: shared ones would let
/// one agent change what another, or the engine's own build, compiles, and leave it notes.
fn cargo_home(dir: &Path) -> PathBuf {
    dir.with_extension("cargo")
}
fn temporary(dir: &Path) -> PathBuf {
    dir.with_extension("tmp")
}

/// Settings that hold the agent in its clone. Reading the user's home directory, other users' files and this system's
/// own state is denied as a whole, and the few things needed are allowed again one by one.
fn sandbox(home: &Home, settings: &Settings, call: &Call) -> Result<Value> {
    let user = PathBuf::from(std::env::var_os("HOME").context("HOME is not set")?);
    let (cargo, temporary) = (cargo_home(call.dir), temporary(call.dir));
    fs::create_dir_all(&cargo)?;
    fs::create_dir_all(&temporary)?;
    let mut allow_read =
        vec![call.dir.to_owned(), cargo.clone(), temporary.clone(), user.join(".cargo/bin"), user.join(".rustup")];
    allow_read.extend(["SSL_CERT_FILE", "NODE_EXTRA_CA_CERTS"].iter().filter_map(std::env::var_os).map(PathBuf::from));
    let mut allow_tools = vec!["Bash".to_owned()];
    for dir in &call.readable {
        allow_read.push(dir.clone());
        // A second slash marks a path from the root of the file system.
        allow_tools.push(format!("Read(/{}/**)", dir.display()));
    }
    Ok(json!({
        "sandbox": {
            "enabled": true,
            "failIfUnavailable": true,
            "autoAllowBashIfSandboxed": true,
            "allowUnsandboxedCommands": false,
            "network": {"allowedDomains": settings.sandbox.allow_domains},
            "filesystem": {
                "denyRead": [user, "/home", "/mnt", "/tmp", home.0],
                "allowRead": allow_read,
                "allowWrite": [cargo, temporary],
            },
        },
        "permissions": {"allow": allow_tools},
        // Without `CLAUDE_TMPDIR` the sandbox lets commands read and write /tmp/claude-<user>, where every other
        // session of Claude Code on this machine keeps its files.
        "env": {"CLAUDE_TMPDIR": temporary, "CLAUDE_CODE_TMPDIR": temporary, "TMPDIR": temporary, "CARGO_HOME": cargo},
        // The engine writes the commits that are published.
        "attribution": {"commit": "", "pr": ""},
    }))
}

/// A JSON schema for an object in which every field must be given.
pub fn object(fields: Value) -> Value {
    let names: Vec<&String> = fields.as_object().expect("an object of fields").keys().collect();
    json!({"type": "object", "required": names, "additionalProperties": false, "properties": fields})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_agent_without_a_sign_of_life_is_stopped_and_its_session_kept() {
        let dir = crate::testing::temp("silent");
        let mut command = Command::new("sh");
        command.args(["-c", "echo '{\"session_id\": \"abc\"}'; sleep 600 & sleep 600"]).process_group(0);
        let mut child =
            command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().expect("sh runs");
        let begun = Instant::now();
        let silence = Duration::from_millis(300);
        let heard = listen(&mut child, "prompt", &dir.join("x.jsonl"), silence, &mut || (), |_| Ok(())).unwrap();
        assert!(heard.silent && heard.result.is_none() && heard.session.as_deref() == Some("abc"));
        assert!(begun.elapsed() < Duration::from_secs(60));
        assert_eq!(fs::read_to_string(dir.join("x.jsonl")).unwrap(), "{\"session_id\": \"abc\"}\n");
    }

    #[test]
    fn an_agent_gets_no_variable_that_could_hold_a_token() {
        let mut command = Command::new("env");
        only_harmless_environment(&mut command);
        let output = String::from_utf8(command.output().unwrap().stdout).unwrap();
        let names = output.lines().filter_map(|line| line.split_once('=')).map(|(name, _)| name);
        assert!(names.clone().any(|name| name == "PATH"));
        assert!(names.clone().all(|name| PASSED_ON.contains(&name)), "{:?}", names.collect::<Vec<_>>());
    }
}
