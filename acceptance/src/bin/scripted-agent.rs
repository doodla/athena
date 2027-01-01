//! Stands in for the `claude` program. It finds its script beside its own file, because the engine starts agents with
//! almost nothing in their environment, and streams what Claude Code streams: an init event, ordinary messages, a result.

use acceptance::script::{CALLS, Call, End, SCRIPT, Step, Turn};
use acceptance::world::is_running;
use serde_json::{Map, Value, json};
use std::error::Error;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::time::Duration;

type Result<T> = std::result::Result<T, Box<dyn Error>>;

fn main() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(error) => {
            eprintln!("scripted agent: {error}");
            ExitCode::from(2)
        }
    }
}

fn run() -> Result<ExitCode> {
    let beside = std::env::current_exe()?
        .parent()
        .ok_or("no directory")?
        .to_path_buf();
    let mut prompt = String::new();
    std::io::stdin().read_to_string(&mut prompt)?;
    let (turn, mut call, file) = take_turn(&beside, prompt)?;

    let resumed = call.resumed().is_some();
    let known = !resumed
        || earlier(&beside)?
            .iter()
            .any(|c| c.number < call.number && c.session == call.session);
    if !known || (resumed && turn.end == End::LostSession) {
        let message = format!("No conversation found with session ID: {}", call.session);
        eprintln!("{message}");
        emit(
            &json!({"type": "result", "subtype": "error_during_execution", "is_error": true, "num_turns": 0,
            "session_id": call.session, "total_cost_usd": 0, "errors": [message]}),
        )?;
        return Ok(ExitCode::FAILURE);
    }

    emit(
        &json!({"type": "system", "subtype": "init", "cwd": call.cwd, "session_id": call.session,
        "model": call.flag("--model"), "tools": ["Bash", "Edit", "Read", "Write"], "mcp_servers": []}),
    )?;
    say(
        &call,
        json!({"type": "text", "text": "I will look at this first."}),
    )?;
    for (at, step) in turn.steps.iter().enumerate() {
        let id = format!("toolu_{}_{at}", call.number);
        say(
            &call,
            json!({"type": "tool_use", "id": id, "name": "Bash", "input": step}),
        )?;
        perform(step)?;
        emit(
            &json!({"type": "user", "session_id": call.session, "parent_tool_use_id": null, "message":
            {"role": "user", "content": [{"type": "tool_result", "tool_use_id": id, "content": "ok"}]}}),
        )?;
    }
    call.steps_done = true;
    record(&file, &call)?;

    match turn.end {
        End::Hang => loop {
            std::thread::sleep(Duration::from_secs(1));
        },
        End::Vanish => return Ok(ExitCode::FAILURE),
        End::Reply | End::LostSession => {}
    }
    // Like the real program, a resumed session reports what the whole session has cost so far.
    let total: f64 = earlier(&beside)?
        .iter()
        .filter(|c| c.session == call.session)
        .map(|c| c.cost)
        .sum();
    emit(
        &json!({"type": "result", "subtype": "success", "is_error": false, "duration_ms": 1200, "num_turns": 2,
        "result": turn.reply.to_string(), "session_id": call.session, "total_cost_usd": total,
        "usage": {"input_tokens": 10, "output_tokens": 10}, "structured_output": fill(&turn.reply, &call)}),
    )?;
    Ok(ExitCode::SUCCESS)
}

/// Picks the turn for this call and records the call, under a lock so that two agents never take the same turn.
fn take_turn(beside: &Path, prompt: String) -> Result<(Turn, Call, PathBuf)> {
    let lock = File::create(beside.join("lock"))?;
    lock.lock()?;
    let earlier = earlier(beside)?;
    let role = std::env::var("SMALL_ROLE").map_err(|_| "SMALL_ROLE is not set")?;
    let script: Vec<Turn> = serde_json::from_slice(&fs::read(beside.join(SCRIPT))?)?;

    let number = earlier.len() + 1;
    let mut call = Call {
        number,
        role: role.clone(),
        pid: std::process::id(),
        turn: None,
        session: String::new(),
        cost: 0.0,
        args: std::env::args().skip(1).collect(),
        env: std::env::vars().collect(),
        cwd: std::env::current_dir()?.display().to_string(),
        prompt,
        system_prompt: String::new(),
        settings: Value::Null,
        files: files(Path::new("."))?,
        history: git(&["log", "--all", "--format=%H %D%n%B"]),
        still_running: earlier
            .iter()
            .filter(|c| is_running(c.pid))
            .map(|c| c.number)
            .collect(),
        steps_done: false,
    };
    call.session = match call.resumed() {
        Some(session) => session.into(),
        None => fs::read_to_string("/proc/sys/kernel/random/uuid")?
            .trim()
            .into(),
    };
    if let Some(path) = call.flag("--append-system-prompt-file") {
        call.system_prompt = fs::read_to_string(path)?;
    }
    if let Some(settings) = call.flag("--settings") {
        let inline = settings.trim_start().starts_with('{');
        call.settings = serde_json::from_str(&if inline {
            settings.to_owned()
        } else {
            fs::read_to_string(settings)?
        })?;
    }

    let mut session: Vec<&str> = earlier
        .iter()
        .filter(|c| c.session == call.session)
        .map(|c| c.prompt.as_str())
        .collect();
    session.push(&call.prompt);
    let unused = |turn: &Turn| turn.forever || !earlier.iter().any(|c| c.turn == Some(turn.id));
    let fits = |turn: &Turn| {
        turn.when
            .as_ref()
            .is_none_or(|text| session.iter().any(|p| p.contains(text)))
    };
    let (standing, once): (Vec<Turn>, Vec<Turn>) =
        script.into_iter().partition(|turn| turn.forever);
    let turn = match once
        .into_iter()
        .chain(standing)
        .find(|t| t.role == role && unused(t) && fits(t))
    {
        Some(turn) => {
            call.turn = Some(turn.id);
            turn
        }
        None => default_turn(&role, number)?,
    };
    call.cost = turn.cost;
    let file = beside.join(CALLS).join(format!("{number:04}.json"));
    record(&file, &call)?;
    Ok((turn, call, file))
}

/// What a role does when the test has nothing to say about it: the thing that lets the job go on.
fn default_turn(role: &str, number: usize) -> Result<Turn> {
    Ok(match role {
        "worker" => Turn::worker().write(&format!("change-{number}.txt"), "a change\n"),
        "intent" => Turn::intent(),
        "reviewer" => Turn::reviewer(),
        "investigator" => Turn::investigator("wait"),
        "notebook" => Turn::notebook("- A lesson.\n"),
        other => return Err(format!("unknown SMALL_ROLE {other}").into()),
    })
}

fn perform(step: &Step) -> Result<()> {
    let sh = |command: &str, arg: &str| -> Result<()> {
        let out = Command::new("sh")
            .args(["-c", command, "sh", arg])
            .output()?;
        if out.status.success() {
            return Ok(());
        }
        Err(format!(
            "step failed: {command}\n{}",
            String::from_utf8_lossy(&out.stderr)
        )
        .into())
    };
    match step {
        Step::Write { path, text } => {
            if let Some(directory) = Path::new(path).parent() {
                fs::create_dir_all(directory)?;
            }
            Ok(fs::write(path, text)?)
        }
        // As a real agent can, it copes with what an interrupted turn left: git's lock files, or the work already
        // committed.
        Step::Commit(message) => sh(
            "find .git -name '*.lock' -delete && git add -A && { git diff --cached --quiet || \
             git -c user.name=worker -c user.email=worker@agent.invalid commit -qm \"$1\"; }",
            message,
        ),
        Step::Sh(command) => sh(command, ""),
    }
}

/// A `*` in the reply stands for every string field the schema asks for.
fn fill(reply: &Value, call: &Call) -> Value {
    let Some(text) = reply.get("*") else {
        return reply.clone();
    };
    let schema: Value = call
        .flag("--json-schema")
        .and_then(|s| serde_json::from_str(s).ok())
        .unwrap_or_default();
    let fields: Map<String, Value> = schema["properties"]
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(_, field)| field["type"] == "string")
        .map(|(name, _)| (name.clone(), text.clone()))
        .collect();
    Value::Object(fields)
}

fn say(call: &Call, content: Value) -> Result<()> {
    emit(
        &json!({"type": "assistant", "session_id": call.session, "parent_tool_use_id": null, "message":
        {"id": format!("msg_{}", call.number), "type": "message", "role": "assistant",
            "model": call.flag("--model"), "content": [content]}}),
    )
}

fn emit(event: &Value) -> Result<()> {
    let mut out = std::io::stdout().lock();
    writeln!(out, "{event}")?;
    Ok(out.flush()?)
}

fn earlier(beside: &Path) -> Result<Vec<Call>> {
    acceptance::world::read_calls(&beside.join(CALLS))
}

fn record(file: &Path, call: &Call) -> Result<()> {
    let draft = file.with_extension("draft");
    fs::write(&draft, serde_json::to_vec_pretty(call)?)?;
    Ok(fs::rename(draft, file)?)
}

fn git(args: &[&str]) -> String {
    let out = Command::new("git").args(args).output();
    out.map(|out| String::from_utf8_lossy(&out.stdout).into_owned())
        .unwrap_or_default()
}

fn files(directory: &Path) -> Result<Vec<String>> {
    let mut found = vec![];
    for entry in fs::read_dir(directory)? {
        let path = entry?.path();
        if path.ends_with(".git") || path.ends_with("target") {
            continue;
        }
        if path.is_dir() && !path.is_symlink() {
            found.extend(files(&path)?);
        } else {
            found.push(
                path.strip_prefix(".")
                    .unwrap_or(&path)
                    .display()
                    .to_string(),
            );
        }
    }
    found.sort();
    Ok(found)
}
