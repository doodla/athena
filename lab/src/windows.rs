//! Scenes that weigh what each conversation is sent: what fills its first request, and what each event adds.

use std::collections::BTreeMap;
use std::fs;
use std::thread::sleep;
use std::time::Duration;

use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};

use crate::home::{Home, Session};
use crate::record::{Record, lines};
use crate::scenes::{Scene, WAKE};
use crate::workers::{reads, ready, start_mate, start_worker, without_host};

pub const ALL: [(&str, Scene); 4] = [
    ("first-requests", first_requests),
    ("working-lines", working_lines),
    ("events-with-helper", with_helper),
    ("events-without-helper", without_helper),
];

/// Four of the tools that docs/subagent-guard.md tells an owner to take away from Claude.
const DENIED: [&str; 4] = ["Agent", "ScheduleWakeup", "Workflow", "SendMessage"];
const HELPER: &str = "FIRSTMATE SUPERVISION WAKE";
const SKILLS: &str = "The following skills are available";

/// One more than the turns after which the host starts a new conversation for its helper.
const EVENTS: usize = 21;

/// A request to an agent, as the model got it. The ones by which Claude Code names a session have no tools.
struct Sent {
    session: String,
    body: Value,
}

fn sent(home: &Home, since: usize) -> Result<Vec<Sent>> {
    let mut all = vec![];
    for (number, line) in home.requests().iter().enumerate().skip(since) {
        if line["tools"].as_array().is_some_and(|tools| !tools.is_empty()) {
            let text = fs::read_to_string(home.root.join(format!("model/bodies/{number}.json")))?;
            let session = line["session"].as_str().unwrap_or("").to_owned();
            all.push(Sent { session, body: serde_json::from_str(&text)? });
        }
    }
    Ok(all)
}

/// The texts of a system prompt or of one message.
fn texts(content: &Value) -> Vec<String> {
    match content {
        Value::String(text) => vec![text.clone()],
        Value::Array(parts) => {
            parts.iter().map(|p| p["text"].as_str().map_or_else(|| p.to_string(), str::to_owned)).collect()
        }
        _ => vec![],
    }
}

/// The bytes of each part of a request. `skills` are the names of the skills that are firstmate's.
fn weigh(body: &Value, skills: &[String]) -> Vec<(&'static str, usize)> {
    let mut parts = BTreeMap::<&str, usize>::new();
    let mut add = |name, bytes| *parts.entry(name).or_default() += bytes;
    add("1 the tools", body["tools"].to_string().len());
    add("2 the system prompt", texts(&body["system"]).iter().map(String::len).sum());
    for text in body["messages"].as_array().into_iter().flatten().flat_map(|m| texts(&m["content"])) {
        if text.contains("Codebase and user instructions are shown below") {
            add("3 project instructions (AGENTS.md)", text.len());
            continue;
        }
        let (before, listed) = text.split_once(SKILLS).unwrap_or((&text, ""));
        let (around, report) = before.split_once("<persisted-output>").map_or((before.len(), 0), |(head, rest)| {
            let report = rest.split_once("</persisted-output>").map_or(rest.len(), |(report, _)| report.len());
            (head.len() + rest.len() - report, report)
        });
        add("6 beginning of the start-up report", report);
        add("7 everything else", around);
        let mut whose = "5 list of Claude Code's own skills";
        for line in listed.lines() {
            if let Some((name, _)) = line.strip_prefix("- ").and_then(|l| l.split_once(':')) {
                let firstmates = skills.iter().any(|s| s == name);
                whose = if firstmates { "4 list of firstmate's skills" } else { "5 list of Claude Code's own skills" };
            }
            add(whose, line.len() + 1);
        }
    }
    parts.into_iter().filter(|(_, bytes)| *bytes > 0).collect()
}

fn table(body: &Value, skills: &[String]) -> String {
    let parts = weigh(body, skills);
    let total: usize = parts.iter().map(|(_, bytes)| bytes).sum();
    let rows: Vec<String> = parts.iter().map(|(name, bytes)| format!("{bytes} bytes: {}", &name[2..])).collect();
    format!("{total} bytes in all, for model {}\n{}", body["model"], rows.join("\n"))
}

/// A request in the order in which a cache reads it, without what Claude Code changes from call to call for the cache
/// itself and for its bill.
fn flat(body: &Value) -> String {
    fn clean(value: &mut Value) {
        match value {
            Value::Object(fields) => {
                fields.remove("cache_control");
                fields.values_mut().for_each(clean);
            }
            Value::Array(all) => {
                all.retain(|p| !p["text"].as_str().is_some_and(|t| t.starts_with("x-anthropic-billing-header")));
                all.iter_mut().for_each(clean);
            }
            _ => {}
        }
    }
    let mut body = body.clone();
    clean(&mut body);
    // Claude Code sends a message's only text in two forms that mean the same.
    for message in body["messages"].as_array_mut().into_iter().flatten() {
        if let Value::String(text) = &message["content"] {
            message["content"] = json!([{"type": "text", "text": text}]);
        }
    }
    format!("{}{}{}", body["tools"], body["system"], body["messages"].to_string().trim_end_matches(']'))
}

/// How many bytes at the start of two requests are the same.
fn shared(one: &str, two: &str) -> usize {
    one.bytes().zip(two.bytes()).take_while(|(a, b)| a == b).count()
}

fn keep_bodies(home: &Home) -> Result<()> {
    Ok(fs::create_dir_all(home.root.join("model/bodies"))?)
}

fn rules(home: &Home, first: Value) -> Result<()> {
    home.rules(json!([first, {"when": HELPER, "run": "lab handle"}, {"when": WAKE, "run": "lab handle"}]))
}

fn first_requests(home: &mut Home, record: &Record) -> Result<()> {
    keep_bodies(home)?;
    let skills: Vec<String> = fs::read_dir(home.dir.join(".claude/skills"))?
        .flatten()
        .filter(|e| e.path().join("SKILL.md").exists())
        .filter_map(|e| e.file_name().into_string().ok())
        .collect();

    let launch = |id: &str| home.dir.join(format!("data/{id}/launch-brief.md")).display().to_string();
    rules(home, reads(home, &launch("wk-paint")))?;
    start_worker(home, "wk-paint")?;
    home.wait("the worker to read its brief", 30, |h| h.said(0).contains("LAB-MARK-brief"))?;
    let worker = sent(home, 0)?;
    let first = table(&worker[0].body, &skills);
    record.saw("c2 c10 c26", !first.contains("firstmate's skills") && !first.contains("AGENTS.md"), "A worker was started on a small project. Its first request held none of firstmate's own instructions or skills.", &first);
    record.saw(
        "c10",
        true,
        "The worker then read its brief.",
        &format!("{} bytes: the brief file", fs::metadata(launch("wk-paint"))?.len()),
    );

    rules(home, reads(home, &launch("wk-self")))?;
    let since = home.requests().len();
    let (code, text) = home.sh(
        "git clone -q ../official projects/firstmate && echo '- firstmate [local-only] - firstmate itself (added 2027-01-01)' >> data/projects.md; \
         rm -rf /tmp/fm-wk-self /tmp/fm-wk-self+*; bin/fm-brief.sh wk-self firstmate --mode local-only && \
         sed -i 's/{TASK}/Fix a word. LAB-MARK-self/; s/{FIRSTMATE_SPEC}/One word./' data/wk-self/brief.md && \
         bin/fm-spawn.sh wk-self projects/firstmate --mode local-only --yolo off --harness claude",
    )?;
    ensure!(code == 0, "no worker: {text}");
    ready(home, "firstmate:fm-wk-self")?;
    home.wait("the second worker to read its brief", 30, |h| h.said(since).contains("LAB-MARK-self"))?;
    let first = table(&sent(home, since)?[0].body, &skills);
    record.saw("c11", first.contains("AGENTS.md"), "A worker was started on a copy of firstmate's own repository. Its first request held firstmate's instructions for the first mate.", &first);

    rules(home, reads(home, ""))?;
    let since = home.requests().len();
    start_mate(home)?;
    home.wait("the secondmate's first request", 30, |h| sent(h, since).is_ok_and(|s| !s.is_empty()))?;
    let first = table(&sent(home, since)?[0].body, &skills);
    record.saw(
        "c12",
        first.contains("AGENTS.md"),
        "A secondmate was started. Its first request held the same instructions as the first mate's.",
        &first,
    );

    let since = home.requests().len();
    let mut main = home.open("")?;
    main.say("Ahoy there")?;
    home.wait("the first answer", 40, |h| h.said(since).contains("Ahoy there"))?;
    let all = sent(home, since)?;
    let first = all.iter().find(|s| s.body.to_string().contains("Ahoy there")).context("no first request")?;
    let first_main = first.body.clone();
    record.saw(
        "c7 c9 c43",
        true,
        "The first mate's session was opened. This is its first request.",
        &format!(
            "{}\n{} bytes: the whole start-up report, in a file",
            table(&first.body, &skills),
            home.report(since).len()
        ),
    );
    home.wait("a watcher", 40, |h| !h.running("fm-watch.sh").is_empty())?;
    home.quiet(5)?;

    let since = home.requests().len();
    home.append("state/wk-paint.status", "done: painted it")?;
    home.wait("the helper", 60, |h| h.said(since).contains(HELPER))?;
    let all = sent(home, since)?;
    let first = all.iter().find(|s| s.body.to_string().contains(HELPER)).context("no helper")?;
    let first = table(&first.body, &skills);
    record.saw(
        "c13 c28",
        !first.contains("AGENTS.md") && !first.contains("skills"),
        "An event was given to the helper. Its first request held neither AGENTS.md nor a list of skills.",
        &first,
    );
    main.crash();

    let text = |path: &str| fs::read_to_string(home.dir.join(path)).unwrap_or_default();
    let (agents, prompt) = (text("AGENTS.md"), home.sh("bin/fm-branch-prompt.sh")?.1);
    let bodies: usize = skills.iter().map(|s| text(&format!(".claude/skills/{s}/SKILL.md")).len()).sum();
    record.saw("c8 c18", true, "The sizes of firstmate's own texts were counted.", &format!("AGENTS.md: {} words, {} bytes\nthe main texts of its {} skills: {bodies} bytes in all\nthe helper's fixed prompt: {} bytes", agents.split_whitespace().count(), agents.len(), skills.len(), prompt.len()));

    fs::write(home.dir.join(".claude/settings.local.json"), json!({"permissions": {"deny": DENIED}}).to_string())?;
    let since = home.requests().len();
    let mut main = home.open("")?;
    main.say("Ahoy again")?;
    home.wait("the first answer", 40, |h| h.said(since).contains("Ahoy again"))?;
    let all = sent(home, since)?;
    let second = all.iter().find(|s| s.body.to_string().contains("Ahoy again")).context("no second session")?;
    let (before, after) = (tools(&first_main), tools(&second.body));
    let gone: Vec<&(String, usize)> = before.iter().filter(|(name, _)| after.iter().all(|(a, _)| a != name)).collect();
    let sum = |all: &[(String, usize)]| all.iter().map(|(_, bytes)| bytes).sum::<usize>();
    record.saw("c42", gone.len() > 1, "The first mate's session was opened again with four of the recommended names on a local deny list. Three of them had been sent before, and were no longer.", &format!("before: {} tools, {} bytes\nafter: {} tools, {} bytes\ngone: {gone:?}", before.len(), sum(&before), after.len(), sum(&after)));
    main.crash();
    Ok(())
}

/// The name and the bytes of each tool that a request offers.
fn tools(body: &Value) -> Vec<(String, usize)> {
    let all = body["tools"].as_array().into_iter().flatten();
    all.map(|t| (t["name"].as_str().unwrap_or("").to_owned(), t.to_string().len())).collect()
}

/// A worker that is busy writes lines which say so.
fn working_lines(home: &mut Home, record: &Record) -> Result<()> {
    without_host(home)?;
    let launch = home.dir.join("data/wk-paint/launch-brief.md").display().to_string();
    rules(home, reads(home, &format!("{launch}; sleep 90")))?;
    start_worker(home, "wk-paint")?;
    let mut main = home.open("")?;
    main.say("Ahoy there")?;
    home.wait("a watcher", 40, |h| !h.running("fm-watch.sh").is_empty())?;
    home.quiet(5)?;
    let since = home.requests().len();
    for step in 1..=5 {
        home.append("state/wk-paint.status", &format!("working: step {step}"))?;
        sleep(Duration::from_secs(4));
    }
    home.quiet(5)?;
    let calls = home.requests().len() - since;
    let log = lines(&home.state(".watch-triage.log"), &["wk-paint.status"]);
    record.saw(
        "c6",
        calls == 0 && !log.is_empty(),
        "A busy worker wrote five lines that it was still working. The watcher passed over them, and no model was called.",
        &format!("requests to the model: {calls}\n{log}"),
    );

    home.task("ghost")?;
    let since = home.requests().len();
    home.append("state/ghost.status", "working: step 1")?;
    home.wait("the first mate to be woken", 40, |h| h.said(since).contains(WAKE))?;
    record.saw(
        "c6",
        true,
        "Another task had a record and no agent at work. One such line for it reached the first mate.",
        &lines(&home.said(since), &["signal: "]),
    );
    main.crash();
    Ok(())
}

/// The first mate's open session, and the last request that any conversation sent.
struct Watched {
    session: Session,
    main: String,
    last: Sent,
}

/// What one event caused: requests and bytes of the first mate, then of the helper.
type Count = [usize; 4];

fn watched(home: &mut Home) -> Result<Watched> {
    keep_bodies(home)?;
    home.task("paint")?;
    rules(home, json!({"when": "no such words", "say": ""}))?;
    let mut session = home.open("")?;
    session.say("Ahoy there")?;
    home.wait("a watcher", 40, |h| !h.running("fm-watch.sh").is_empty())?;
    home.quiet(6)?;
    let last = sent(home, 0)?.pop().context("no first request")?;
    Ok(Watched { session, main: last.session.clone(), last })
}

/// Sends one event and weighs the requests it causes.
fn event(home: &Home, watched: &mut Watched, name: &str, rows: &mut Vec<String>) -> Result<Count> {
    let since = home.requests().len();
    home.append("state/paint.status", &format!("done: {name}"))?;
    home.wait("the event to be handled", 60, |h| {
        h.said(since).contains("[tool result]") && !h.state(".wake-queue").contains("paint")
    })?;
    home.quiet(4)?;
    home.wait("a watcher", 40, |h| !h.running("fm-watch.sh").is_empty())?;
    let mut count = [0; 4];
    for request in sent(home, since)? {
        let (who, at) = if request.session == watched.main { ("first mate", 0) } else { ("helper", 2) };
        let text = flat(&request.body);
        count[at] += 1;
        count[at + 1] += text.len();
        let new = if watched.last.session == request.session { "" } else { " of another conversation" };
        let same = shared(&flat(&watched.last.body), &text);
        rows.push(format!("{name}, {who}: {} bytes, the first {same} as in the request before it{new}", text.len()));
        watched.last = request;
    }
    Ok(count)
}

/// Sends one event after another.
fn events(home: &Home, watched: &mut Watched) -> Result<(Vec<Count>, String)> {
    let (mut counts, mut rows) = (vec![], vec![]);
    for number in 1..=EVENTS {
        counts.push(event(home, watched, &format!("event {number}"), &mut rows)?);
    }
    let total = |at: usize| counts.iter().map(|c| c[at]).sum::<usize>();
    let sum = format!(
        "first mate: {} requests, {} bytes in all\nhelper: {} requests, {} bytes in all",
        total(0),
        total(1),
        total(2),
        total(3)
    );
    Ok((counts, format!("{sum}\n{}", rows.join("\n"))))
}

fn with_helper(home: &mut Home, record: &Record) -> Result<()> {
    let mut watched = watched(home)?;
    let (counts, rows) = events(home, &mut watched)?;
    let fits = counts.iter().all(|c| c[0] == 0) && rows.matches("of another conversation").count() == 2;
    record.saw("c4 c19 c20 c21", fits, &format!("{EVENTS} events came one after another with the helper on, and the helper called each one routine. The first mate's conversation got none of them. The last one went to a new conversation of the helper."), &rows);
    let log = home.state(".supervision-host.log");
    let turns: Vec<&str> = log.lines().filter(|l| l.contains("\thandled\t")).collect();
    record.saw("c36", turns.len() == EVENTS, "The host wrote one line for each of these turns, with the tokens and the cost as Claude Code gave them. Here both come from the scripted model and mean nothing.", turns[0]);

    home.rules(json!([{"when": HELPER, "run": "lab handle captain"}]))?;
    let mut rows = vec![];
    let count = event(home, &mut watched, "one more event", &mut rows)?;
    let told = lines(&home.said(0), &["supervision-host: branch-outcome"]);
    record.saw("c47", count[0] > 0 && count[2] > 0, "The helper called one more event news for the captain. Both conversations were then called: the helper's, and after it the first mate's.", &format!("{}\n{told}", rows.join("\n")));
    watched.session.crash();
    Ok(())
}

fn without_helper(home: &mut Home, record: &Record) -> Result<()> {
    without_host(home)?;
    let mut watched = watched(home)?;
    let said = home.said(0);
    let report = said.split_once("SessionStart:startup hook success: ").map_or("", |(_, rest)| rest);
    let report = report.split_once("\n# Environment").map_or(report, |(report, _)| report);
    record.saw(
        "c9",
        report.contains("READ-ONCE CONTRACT") && !report.contains("Output too large"),
        "With the helper off the start-up report was shorter. Claude Code passed it on whole.",
        &format!("{} bytes: the start-up report as the first mate was sent it", report.len()),
    );
    let (counts, rows) = events(home, &mut watched)?;
    watched.session.crash();
    record.saw("c22", counts.iter().all(|c| c[0] > 0 && c[2] == 0), &format!("The same {EVENTS} events came with the helper turned off. Each one caused requests to the first mate's conversation."), &rows);
    Ok(())
}
