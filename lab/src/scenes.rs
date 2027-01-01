//! The five events the study asks about, and what keeps watch around them. Each scene has a home of its own.

use std::fs;
use std::thread::sleep;
use std::time::Duration;

use anyhow::{Context, Result};
use serde_json::{Value, json};

use crate::home::{Home, Session, alive, kill};
use crate::model::BROKEN;
use crate::record::{Record, lines};

pub type Scene = fn(&mut Home, &Record) -> Result<()>;
pub const ALL: [(&str, Scene); 14] = [
    ("restart", restart),
    ("compaction", compaction),
    ("absence", absence),
    ("away-restart", away_restart),
    ("update", update),
    ("watcher", watcher),
    ("stuck-watcher", stuck_watcher),
    ("broken-watcher", broken_watcher),
    ("turn-end", turn_end),
    ("ignored-wake", ignored_wake),
    ("handling-a-wake", handling_a_wake),
    ("killed-idle", killed_idle),
    ("closed-idle", closed_idle),
    ("left-idle", left_idle),
];

/// The headings of the start-up report, in the order the study gives.
const STAGES: [&str; 9] = [
    "LOCK",
    "BOOTSTRAP",
    "WAKE QUEUE",
    "SUPERVISION OPERATING INSTRUCTIONS",
    "READ-ONCE CONTRACT",
    "FLEET STATE",
    "NETWORK CHECKS",
    "CONTEXT",
    "NEXT STEP",
];
const REPRINT: &str = "SESSION START (CONTEXT RE-EMIT)";
pub const WAKE: &str = "Stop hook blocking error";

fn pause(seconds: u64) {
    sleep(Duration::from_secs(seconds));
}

/// Opens a session and waits until its first turn is over and, if there is work, a watcher runs.
fn settled(home: &mut Home) -> Result<Session> {
    let mut session = home.open("")?;
    session.say("Ahoy there")?;
    home.wait("the first answer", 40, |h| !h.said(session.since).is_empty())?;
    if home.dir.join("state/paint.meta").exists() {
        home.wait("a watcher", 30, |h| !h.running("fm-watch.sh").is_empty())?;
    }
    home.quiet(5)?;
    Ok(session)
}

/// What the agent itself was sent of a report that Claude Code found too long.
fn preview(said: &str) -> &str {
    let rest = said.rsplit_once("<persisted-output>").map_or("", |(_, rest)| rest);
    rest.split_once("</persisted-output>").map_or("", |(text, _)| text)
}

fn parts(sent: &str) -> String {
    let found: Vec<&str> = STAGES.iter().filter(|s| sent.lines().any(|l| l.starts_with(**s))).copied().collect();
    format!(
        "{}\nparts in the text the agent was sent: {}",
        lines(sent, &["Output too large", "Preview"]),
        found.join(", ")
    )
}

/// Waits for the end of the start-up script, which a hook runs while the prompt is already on the screen.
fn finished(home: &Home, session: &Session) -> Result<()> {
    home.wait("the start-up script", 30, |h| h.state(".session-start-complete").trim() == session.pid.to_string())
}

fn watchers(home: &Home) -> String {
    format!("watchers {:?}, hosts {:?}", home.running("fm-watch.sh"), home.running("fm-supervision-host.sh"))
}

fn restart(home: &mut Home, record: &Record) -> Result<()> {
    home.task("paint")?;
    let mut first = home.open("")?;
    finished(home, &first)?;
    let evidence = format!("state/.lock: {}\nClaude Code's process id: {}", home.lock(), first.pid);
    record.saw(
        "c6 c24",
        home.lock() == first.pid,
        "Before a word was typed, the hook had run the start-up script and the lock named Claude Code's own process.",
        &evidence,
    );
    first.say("Ahoy there")?;
    home.wait("a watcher", 30, |h| !h.running("fm-watch.sh").is_empty())?;
    home.quiet(5)?;
    let report = home.report(first.since);
    let found: Vec<&str> = report.lines().filter_map(|l| STAGES.iter().find(|s| l.starts_with(**s)).copied()).collect();
    record.saw(
        "c11 c12",
        found == STAGES,
        "One script printed one report with nine parts in this order.",
        &found.join("\n"),
    );
    let said = home.said(first.since);
    let sent = preview(&said);
    let evidence = parts(sent);
    record.saw("c15", sent.contains("FLEET STATE"), "Claude Code gave the agent only the first 2 KB of the report and the name of a file with the rest. The live tasks were not in those 2 KB.", &evidence);
    record.saw(
        "c22",
        home.state(".session-start-complete").trim() == first.pid.to_string(),
        "After the last part, the script had written the lock owner's process id to a file.",
        &format!("state/.session-start-complete: {}", home.state(".session-start-complete")),
    );

    let mut second = home.open("")?;
    second.say("Ahoy again")?;
    home.quiet(3)?;
    let report = home.report(second.since);
    record.saw(
        "c7 c8",
        home.lock() == first.pid && report.contains("READ-ONLY SESSION") && report.contains("NEXT STEP"),
        "A second session in the same home was refused the lock. It still got the report, with a read-only banner.",
        &lines(
            &report,
            &["READ-ONLY SESSION", "another live", "Skipping every mutating", "Operate read-only", "NEXT STEP"],
        ),
    );

    home.rules(json!([{"when": WAKE, "run": "true"}]))?;
    let before = home.running("fm-watch.sh");
    home.append("state/paint.status", "needs-decision [key=colour]: which colour?")?;
    home.wait("the event to be queued", 40, |h| h.state(".wake-queue").contains("paint"))?;
    home.wait("the watcher to end", 10, |h| before.iter().all(|p| !h.running("fm-watch.sh").contains(p)))?;
    let evidence =
        format!("watcher before {before:?}, after {:?}\n{}", home.running("fm-watch.sh"), home.state(".wake-queue"));
    record.saw("c27 c30", true, "The watcher put the event in the queue file and ended.", &evidence);
    first.crash();
    pause(10);
    let queue = home.state(".wake-queue");
    record.saw("c29", queue.contains("paint") && home.dir.join("state/paint.meta").exists(), "Claude Code was killed before the agent had acknowledged the event. The event and the task record were still on disk.", &queue);
    let evidence =
        format!("state/.lock: {} (alive: {})\nthe second session: {}", home.lock(), alive(home.lock()), second.pid);
    record.saw(
        "",
        home.lock() != second.pid && !alive(home.lock()),
        "In those ten seconds nothing opened a new session, and the idle second session did not take over.",
        &evidence,
    );

    let since = home.requests().len();
    second.say("Still here")?;
    home.wait("the second session to take the lock", 20, |h| h.lock() == second.pid)?;
    let evidence = format!("state/.lock: {}\nthe second session: {}", home.lock(), second.pid);
    record.saw("c37", !home.said(since).contains("SESSION START"), "When the second session next ended a turn, its hook took the dead session's lock. No start-up report came with it.", &evidence);
    second.leave()?;

    let mut third = home.open("")?;
    finished(home, &third)?;
    let took = home.lock() == third.pid;
    home.rules(json!([{"when": WAKE, "run": "lab handle"}]))?;
    home.ask(&mut third, "true")?;
    let report = home.report(third.since);
    let evidence = lines(&report, &["lock acquired", "needs-decision", "--- paint", "endpoint:"]);
    record.saw(
        "c7 c29 c11",
        took && report.contains("which colour?") && report.contains("--- paint"),
        "A new session took the dead session's lock. Its report held the waiting event and the task.",
        &evidence,
    );
    record.saw("c19", report.contains("endpoint: dead"), "The report called the worker's terminal dead. The lab has no tmux at all, so this was a failed check and no proof.", &lines(&report, &["endpoint:"]));
    home.ask(&mut third, "lab handle")?;
    home.wait("the queue to lose the event", 15, |h| !h.state(".wake-queue").contains("paint"))?;
    record.saw(
        "c29",
        true,
        "The event left the queue when the agent acknowledged it, and not before.",
        &format!("state/.wake-queue: {:?}", home.state(".wake-queue")),
    );
    Ok(())
}

fn compaction(home: &mut Home, record: &Record) -> Result<()> {
    let mut session = settled(home)?;
    home.append("AGENTS.md", "LAB-MARK-edited")?;
    let since = home.requests().len();
    session.say("And now?")?;
    home.quiet(3)?;
    let said = home.said(since);
    record.saw("c79", !said.contains("LAB-MARK-edited"), "A line was added to AGENTS.md on disk. With the next message Claude Code told the running agent, unasked, that the file had changed and showed it the line.", &lines(&said, &["changed on disk", "LAB-MARK-edited"]));

    for (command, finished) in [("/compact", true), ("/clear", true), ("/compact", false)] {
        home.sh(". bin/fm-wake-lib.sh; fm_wake_append check lab 'check: put here by the lab'")?;
        if !finished {
            fs::remove_file(home.dir.join("state/.session-start-complete"))?;
        }
        let since = home.requests().len();
        let before = home.saved_reports();
        session.say(command)?;
        home.wait("the hook after a shortened conversation", 40, |h| h.saved_reports() > before)?;
        home.quiet(3)?;
        session.say("What now?")?;
        home.quiet(3)?;
        let (said, report) = (home.said(since), home.report(since));
        let evidence = lines(&report, &["SESSION START", "lock acquired", "put here by the lab", "NEXT STEP"]);
        if !finished {
            record.saw(
                "c21 c22",
                report.contains("SESSION START - "),
                "With the proof of a finished start removed, a compaction ran the full report again.",
                &evidence,
            );
            continue;
        }
        let what = format!(
            "After {command} the hook printed the lighter report. It checked the lock again and delivered the waiting event."
        );
        record.saw(
            "c21 c22 c23",
            report.contains(REPRINT) && report.contains("lock acquired") && report.contains("put here by the lab"),
            &what,
            &evidence,
        );
        let fresh =
            said.split("Contents of ").any(|part| part.contains("AGENTS.md") && part.contains("LAB-MARK-edited"));
        record.saw(
            "c87",
            fresh,
            &format!("After {command} Claude Code sent the agent AGENTS.md as it was on disk, with the new line."),
            &lines(&said, &["Contents of", "LAB-MARK-edited"]),
        );
        let sent = preview(&said);
        record.saw("c15", sent.contains("FLEET STATE"), &format!("After {command} the agent was again sent only the first 2 KB. The waiting event was in them and the part with live tasks was not."), &parts(sent));
    }

    let id = last_session(home).context("no conversation to resume")?;
    session.leave()?;
    let mut again = home.open(&format!("--resume {id}"))?;
    again.say("Back again")?;
    home.quiet(3)?;
    let said = home.said(again.since);
    let evidence = format!(
        "{}\nstate/.lock: {} (alive: {})\nthis session: {}",
        lines(&said, &["SessionStart:resume"]),
        home.lock(),
        alive(home.lock()),
        again.pid
    );
    record.saw("c21", said.contains("Run `bin/fm-session-start.sh` now") && !said.contains("LOCK\n"), "A resumed conversation got one instruction to run the script and no report. Until the agent did so, the lock named the dead session.", &evidence);
    Ok(())
}

fn last_session(home: &Home) -> Option<String> {
    home.requests().iter().rev().find_map(|r| r["session"].as_str().map(str::to_owned))
}

/// What the scripted model does for a wake in the main conversation, and for one the host gives its helper.
fn rules(helper: Value) -> Value {
    json!([{"when": "FIRSTMATE SUPERVISION WAKE", "run": helper["run"], "say": helper["say"]}, {"when": WAKE, "run": "lab handle"}])
}

fn absence(home: &mut Home, record: &Record) -> Result<()> {
    home.task("paint")?;
    let words = "If \"paint\" is done: merge nothing; feed $the cat.\n\n  Two  spaces, and a `tick`.";
    fs::write(home.root.join("words"), words)?;
    home.rules(rules(json!({"run": "lab handle"})))?;
    let mut session = settled(home)?;
    let main = last_session(home);
    let handled = |home: &Home| home.state(".supervision-host.log").matches("\thandled\t").count();

    let (since, before) = (home.requests().len(), handled(home));
    home.append("state/paint.status", "working: second coat")?;
    home.append("state/paint.status", "done: painted it")?;
    home.wait("the host to handle the event", 45, |h| handled(h) > before)?;
    record.saw("c58", !woken(home, since, &main), "The captain was present. The host gave a routine event to its helper, and the main conversation was not woken.", &helper(home, since, &main));

    let said = home.ask(&mut session, "bin/fm-afk-launch.sh enter --spend 1 --words-file ../words")?;
    record.saw(
        "c51",
        home.dir.join("state/.afk-contract").exists(),
        "The away command wrote the file at once and asked nothing.",
        &lines(&said, &["Away posture recorded"]),
    );
    let kept = home.sh("bin/fm-afk-contract.sh words")?.1;
    record.saw(
        "c52",
        kept.trim_end_matches('\n') == words,
        "Parting words with quotes, a dollar sign, a blank line and double spaces came back unchanged.",
        &kept,
    );
    let (code, text) = home.sh("mkdir -p projects/p && git -C projects/p init -q; bin/fm-spawn.sh extra projects/p --mode local-only --yolo on --harness claude")?;
    record.saw(
        "c56",
        code != 0 && text.contains("caps concurrent workers at 1"),
        "With the limit set to one worker and one on record, the script refused to start another.",
        &text,
    );

    home.quiet(4)?;
    let (since, before) = (home.requests().len(), handled(home));
    home.append("state/paint.status", "needs-decision [key=colour]: which colour?")?;
    home.wait("the host to handle the event", 45, |h| handled(h) > before)?;
    record.saw("c57 c61", !woken(home, since, &main), "A question for the captain came while they were away. The host gave it to a separate Claude conversation, and the main one was not woken.", &helper(home, since, &main));
    record.saw(
        "c62",
        !home.state(".wake-queue").contains("paint"),
        "That conversation filed a report and acknowledged the event, and the host logged it as handled.",
        &lines(&home.state(".supervision-host.log"), &["posture=away"]),
    );

    home.rules(rules(json!({"say": "I did nothing."})))?;
    let since = home.requests().len();
    home.append("state/paint.status", "blocked [key=brush]: no brush")?;
    home.wait("the main conversation to be woken", 45, |h| h.said(since).contains(WAKE))?;
    record.saw(
        "c62 c63",
        true,
        "Next time the helper only said that it was done. The host did not accept that and woke the main conversation.",
        &lines(&home.said(since), &["supervision-host:", "signal:"]),
    );
    Ok(())
}

fn woken(home: &Home, since: usize, main: &Option<String>) -> bool {
    home.requests()[since..].iter().any(|r| r["session"].as_str() == main.as_deref())
}

/// What is known about the requests of the other conversation.
fn helper(home: &Home, since: usize, main: &Option<String>) -> String {
    let all = home.requests();
    let other = all[since..].iter().find(|r| r["session"].as_str() != main.as_deref());
    other.map_or("no other conversation".into(), |r| {
        format!("another conversation: model {}, tools {}", r["model"], r["tools"])
    })
}

fn away_restart(home: &mut Home, record: &Record) -> Result<()> {
    home.task("paint")?;
    home.rules(rules(json!({"say": BROKEN})))?;
    home.append("state/paint.status", "blocked [key=brush]: no brush")?;
    home.sh("bin/fm-afk-launch.sh enter --words 'feed the cat'")?;
    let mut session = home.open("")?;
    home.ask(&mut session, "true")?;
    let report = home.report(session.since);
    record.saw(
        "c74",
        report.contains("away posture recorded at"),
        "A session opened while the captain was away. Its report said so.",
        &lines(&report, &["away posture recorded at"]),
    );
    for (count, line) in ["needs-decision [key=a]: one", "needs-decision [key=b]: two"].into_iter().enumerate() {
        if home.state(".supervision-host.log").contains("latch") {
            break;
        }
        home.append("state/paint.status", line)?;
        home.wait("an engine error", 45, |h| h.state(".supervision-host.log").matches("error=1").count() > count)?;
        home.quiet(5)?;
    }
    let log = home.state(".supervision-host.log");
    record.saw(
        "c64",
        log.contains("latch\terrors=2\tcooldown=300s"),
        "After two errors from the helper's model in a row, the host paused for 300 seconds.",
        &log,
    );

    let brief = home.ask(&mut session, "bin/fm-afk-return.sh")?;
    record.saw("c71", brief.contains("feed the cat") && brief.contains("no brush"), "The return script printed the captain's words and the open blocker, which were written before this session existed.", &lines(&brief, &["Return brief", "feed the cat", "still blocked", "handled by the away session"]));
    session.crash();
    let (code, text) = home.sh("bin/fm-afk-return.sh guard")?;
    record.saw(
        "c73",
        code == 4,
        "The session was killed before the blocker was settled. The catch-up was still pending.",
        &format!("exit {code}\n{text}"),
    );
    Ok(())
}

fn update(home: &mut Home, record: &Record) -> Result<()> {
    home.append("data/note", "private")?;
    let mate = home.root.join("mate").display().to_string();
    let seed = format!(
        "FM_SECONDMATE_CHARTER='Keep the lab tidy.' FM_SECONDMATE_SCOPE='lab' bin/fm-home-seed.sh tidy {mate} --no-projects"
    );
    let (code, text) = home.sh(&seed)?;
    anyhow::ensure!(code == 0, "no secondmate: {text}");
    let mut session = settled(home)?;
    home.publish("LAB-MARK-newer")?;
    let since = home.requests().len();
    let text = home.ask(&mut session, "bin/fm-update.sh")?;
    record.saw(
        "c77 c82",
        text.contains("firstmate: updated") && text.contains("reread-firstmate: yes"),
        "The update moved the main copy forward and told the agent to read its instructions again.",
        &lines(&text, &["firstmate:", "secondmate", "reread", "restart", "nudge"]),
    );
    record.saw(
        "c82",
        alive(session.pid) && home.lock() == session.pid,
        "The main session was not restarted: the same process still owned the home.",
        &format!("process {} before and after", session.pid),
    );
    record.saw(
        "c2",
        home.sh("cat data/note")?.1.trim() == "private",
        "A private file under data/ was untouched.",
        &home.sh("git check-ignore -v data/note state/.lock config")?.1,
    );
    session.say("Anything new?")?;
    home.quiet(3)?;
    let said = home.said(since);
    record.saw(
        "c79",
        !said.contains("LAB-MARK-newer"),
        "Before the agent had read anything again, Claude Code itself had sent it the changed lines of AGENTS.md.",
        &lines(&said, &["changed on disk", "LAB-MARK-newer"]),
    );
    session.leave()?;

    home.publish("LAB-MARK-third")?;
    for (what, before, after) in [
        ("uncommitted changes", "echo x >> README.md", "git checkout -q README.md"),
        ("another branch", "git checkout -q -b work", "git checkout -q main"),
        ("a commit of its own", "git commit -q --allow-empty -m mine", "git reset -q --hard HEAD~1"),
        ("an unreachable remote", "mv ../official ../gone", "mv ../gone ../official"),
        ("no remote", "git remote rename origin old", "git remote rename old origin"),
    ] {
        home.sh(before)?;
        let text = home.sh("git rev-parse HEAD; bin/fm-update.sh; git rev-parse HEAD")?.1;
        home.sh(after)?;
        let heads: Vec<&str> =
            text.lines().filter(|l| l.len() == 40 && l.bytes().all(|b| b.is_ascii_hexdigit())).collect();
        record.saw(
            "c77",
            heads.len() == 2 && heads[0] == heads[1] && text.contains("firstmate: skipped"),
            &format!("A main copy with {what} was skipped and reported."),
            &lines(&text, &["firstmate:"]),
        );
    }

    home.sh("git pull -q --ff-only")?;
    let versions =
        format!("echo \"secondmate $(git -C {mate} rev-parse HEAD)\"; echo \"main copy  $(git rev-parse HEAD)\"");
    let same = format!("[ $(git -C {mate} rev-parse HEAD) = $(git rev-parse HEAD) ]");
    let record_of_mate = format!(
        "window=firstmate:fm-tidy\nkind=secondmate\nbackend=tmux\nharness=claude\nhome={mate}\nworktree={mate}\nproject={mate}"
    );
    home.append("state/tidy.meta", &record_of_mate)?;
    let session = home.open("")?;
    home.wait("the background checks", 40, |h| h.state(".startup-network.report").contains("SECONDMATE_SYNC"))?;
    let report = home.state(".startup-network.report");
    record.saw("c42", report.contains("tidy: skipped: endpoint probe unreadable"), "A start could not tell whether the secondmate's agent was running, because the lab has no tmux. It left the secondmate alone.", &lines(&report, &["SECONDMATE_LIVENESS"]));
    record.saw("c83", home.sh(&same)?.0 == 0, "The secondmate's home was a separate clone, as firstmate's own script makes one at a given path. The start could not move it, because the new version was not in that clone, and said so.", &format!("{}\n{}", lines(&report, &["SECONDMATE_SYNC"]), home.sh(&versions)?.1));
    session.crash();
    home.sh(&format!("git -C {mate} fetch -q"))?;
    let before = home.sh(&versions)?.1;
    let session = home.open("")?;
    home.wait("the secondmate's copy to move", 40, |h| h.sh(&same).is_ok_and(|r| r.0 == 0))?;
    record.saw(
        "c83",
        true,
        "With the new version fetched into that clone by hand, the next start moved its copy to it.",
        &format!("before:\n{before}after:\n{}", home.sh(&versions)?.1),
    );
    session.crash();
    fs::remove_file(home.dir.join("state/tidy.meta"))?;

    home.publish("LAB-MARK-fourth")?;
    home.sh(&format!("cd {mate} && echo own > own.txt && git add own.txt && git commit -q -m own"))?;
    let text = home.sh("bin/fm-update.sh; ls state/.secondmate-update-reconcile")?.1;
    record.saw(
        "c78",
        text.contains("tidy.pending"),
        "A secondmate's copy with a commit of its own was skipped, and a record was left.",
        &lines(&text, &["secondmate", "tidy"]),
    );
    home.sh(&format!("cd {mate} && git show HEAD:own.txt > ../official/own.txt && cd ../official && git add own.txt && git commit -q -m 'the same change'"))?;
    let text = home.sh("bin/fm-update.sh")?.1;
    record.saw(
        "c78",
        text.contains("reconciled redundant divergence"),
        "Once the official version held the same change, the copy was moved.",
        &lines(&text, &["secondmate", "tidy"]),
    );
    Ok(())
}

fn watcher(home: &mut Home, record: &Record) -> Result<()> {
    home.task("paint")?;
    home.pace = (15, 30);
    let session = settled(home)?;
    let beats = home.sh("for i in $(seq 32); do stat -c %Y state/.last-watcher-beat; sleep 1; done | uniq")?.1;
    let times: Vec<i64> = beats.lines().filter_map(|l| l.parse().ok()).collect();
    let gaps: Vec<i64> = times.windows(2).map(|w| w[1] - w[0]).collect();
    record.saw(
        "c32",
        !gaps.is_empty() && gaps.iter().all(|g| (15..=18).contains(g)),
        "With the default setting, the watcher touched its file about every 15 seconds.",
        &format!("seconds between touches: {gaps:?}"),
    );
    let old = home.running("fm-watch.sh");
    old.iter().for_each(|p| kill("KILL", *p));
    home.wait("another watcher", 30, |h| h.running("fm-watch.sh").iter().any(|p| !old.contains(p)))?;
    record.saw(
        "c10 c31 c34",
        true,
        "The watcher was killed. Code started another one, with no command from the model.",
        &format!("before {old:?}, after {:?}\n{}", home.running("fm-watch.sh"), home.state(".supervision-host.log")),
    );
    session.crash();
    Ok(())
}

fn stuck_watcher(home: &mut Home, record: &Record) -> Result<()> {
    home.task("paint")?;
    for (what, freeze) in [
        ("could still answer a request to stop, and it was replaced", false),
        ("was frozen, and the second one stopped with an error", true),
    ] {
        let script = format!(
            "bin/fm-watch.sh > ../watch-1 2>&1 & one=$!; sleep 4; {} touch -d '20 minutes ago' state/.last-watcher-beat; timeout 20 bin/fm-watch.sh > ../watch-2 2>&1 & two=$!; sleep 12; kill -0 $one 2>/dev/null && echo 'the old one runs' || echo 'the old one ended'; [ \"$(head -n 1 state/.watch.lock/pid 2>/dev/null)\" = $one ] && echo 'the old one holds the lock' || echo 'the old one does not hold the lock'; cat ../watch-2; kill -KILL $one $two 2>/dev/null; true",
            if freeze { "kill -STOP $one;" } else { "" }
        );
        let text = home.sh(&script)?.1;
        let ended = text.contains("the old one ended");
        record.saw(
            "c33",
            ended != freeze,
            &format!(
                "The watcher's file was made 20 minutes old and a second watcher was started. The first one {what}."
            ),
            &text,
        );
    }

    let text = home.sh("FM_SESSION_START_TIMEOUT=1 bin/fm-session-start.sh; echo exit $?")?.1;
    record.saw("c14", text.contains("STARTUP TRUNCATED") && text.trim_end().ends_with("exit 0"), "With the limit set to one second, the report ended in a banner that named every missing part, and the command still gave 0.", &lines(&text, &["STARTUP TRUNCATED", "network-checks context", "exit 0"]));
    Ok(())
}

fn broken_watcher(home: &mut Home, record: &Record) -> Result<()> {
    home.task("paint")?;
    fs::write(home.dir.join("bin/fm-watch.sh"), "#!/usr/bin/env bash\necho broken by the lab >&2\nexit 1\n")?;
    home.rules(json!([]))?;
    let mut session = home.open("")?;
    session.say("Ahoy there")?;
    home.wait("the hook to give up", 40, |h| h.said(session.since).contains("auto-arm FAILED"))?;
    let said = home.said(session.since);
    record.saw(
        "c35",
        said.contains("after 2 bounded attempts"),
        "The watcher was made unable to start. The hook tried twice and then told the agent.",
        &lines(&said, &["auto-arm FAILED"]),
    );
    pause(30);
    let (said, count) = (home.said(session.since), home.state(".turnend-claude-blocks"));
    let warned = home.dir.join("state/.claude-autoarm-failure-alarmed").exists();
    let evidence = format!(
        "times the hook woke the agent: {}\nfailures counted, in state/.turnend-claude-blocks: {}\nthe file that records the loud warning exists: {warned}",
        said.matches(WAKE).count(),
        lines(&count, &["count="])
    );
    record.saw("c39", warned, "The start of the watcher went on failing for 30 seconds more. Each failure woke the agent again, well past three, and the turn that may end with a loud warning did not come.", &evidence);
    Ok(())
}

fn turn_end(home: &mut Home, record: &Record) -> Result<()> {
    home.task("paint")?;
    fs::write(
        home.root.join("stop.json"),
        r#"{"hook_event_name": "Stop", "session_id": "lab", "stop_hook_active": false}"#,
    )?;
    home.sh("mkdir ../nojq && for dir in $(echo $PATH | tr : ' '); do ln -s $dir/* ../nojq/ 2>/dev/null; done; rm ../nojq/jq")?;
    let mut session = home.open("")?;
    let guard = "bin/fm-turnend-guard.sh --claude < ../stop.json; echo exit $?";
    // One turn, so that no turn has ended yet and nothing has started a watcher.
    let text = home.ask(&mut session, &format!("{guard}; echo; echo without jq:; PATH=$PWD/../nojq {guard}"))?;
    let (with, without) = text.split_once("without jq:").unwrap_or((&text, ""));
    record.saw(
        "c38",
        with.contains("TURN WOULD END BLIND") && with.contains("exit 2"),
        "There was work and no watcher. The check for the end of a turn refused.",
        &lines(with, &["TURN WOULD END BLIND", "exit"]),
    );
    record.saw(
        "c40",
        without.trim() == "exit 0",
        "The same check, in the same turn and without jq, allowed the end and printed nothing.",
        without,
    );
    Ok(())
}

fn ignored_wake(home: &mut Home, record: &Record) -> Result<()> {
    home.task("paint")?;
    home.rules(json!([{"when": "FIRSTMATE SUPERVISION WAKE", "run": "lab handle"}]))?;
    home.append("state/paint.status", "needs-decision [key=colour]: which colour?")?;
    let mut session = home.open("")?;
    session.say("Ahoy there")?;
    home.wait("a wake", 40, |h| h.said(session.since).contains(WAKE))?;
    pause(20);
    let count = home.said(session.since).matches(WAKE).count();
    let evidence = format!("times the agent was woken in about 20 seconds: {count}\n{}", home.state(".wake-queue"));
    record.saw("c29 c34", count > 1, "The agent was made to ignore a wake. The row stayed in the queue, and the hook woke the agent again each time it ended its turn.", &evidence);
    Ok(())
}

fn handling_a_wake(home: &mut Home, record: &Record) -> Result<()> {
    home.task("paint")?;
    home.rules(json!([{"when": WAKE, "run": "sleep 60"}]))?;
    let mut session = home.open("")?;
    session.say("Ahoy there")?;
    home.wait("a watcher", 30, |h| !h.running("fm-watch.sh").is_empty())?;
    home.append("state/paint.status", "needs-decision [key=colour]: which colour?")?;
    home.wait("the agent to handle a wake", 40, |h| h.requests().iter().any(|r| r["run"] == "sleep 60"))?;
    home.wait("the watcher that covers this time", 10, |h| !h.running("fm-watch.sh").is_empty())?;
    let alone = home.running("fm-supervision-host.sh").is_empty();
    record.saw(
        "c36",
        alone,
        "While the agent handled a wake, a watcher ran without the hook and the host that usually wait on it.",
        &watchers(home),
    );
    Ok(())
}

/// A session with work to watch ends while the agent is idle and the host waits. Gives what ran before and after, and
/// whether all of it ended within half a minute.
fn ended(home: &mut Home, end: fn(Session) -> Result<()>) -> Result<(String, bool)> {
    home.task("paint")?;
    let session = settled(home)?;
    let waits = |h: &Home| !h.running("fm-supervision-host.sh").is_empty() && !h.running("fm-watch.sh").is_empty();
    // A wake left over from the start can still come; the host is gone while the agent handles it.
    let mut steady = 0;
    home.wait("the host to wait for events", 60, |h| {
        steady = if waits(h) { steady + 1 } else { 0 };
        steady > 25
    })?;
    let before = watchers(home);
    end(session)?;
    let gone = |h: &Home| h.running("fm-watch.sh").is_empty() && h.running("fm-supervision-host.sh").is_empty();
    let all_ended = home.wait("", 30, gone).is_ok();
    Ok((format!("before: {before}\nafter: {}", watchers(home)), all_ended))
}

fn killed_idle(home: &mut Home, record: &Record) -> Result<()> {
    let (evidence, all_ended) = ended(home, |session| {
        session.crash();
        Ok(())
    })?;
    record.saw("c36", all_ended, "Claude Code was killed outright while it was idle. Half a minute later the watcher and the host were still running, with no session to wake.", &evidence);
    home.append("state/paint.status", "needs-decision [key=colour]: which colour?")?;
    home.wait("the event to be queued", 40, |h| h.state(".wake-queue").contains("paint"))?;
    home.wait("the watcher to end", 30, |h| h.running("fm-watch.sh").is_empty())?;
    let evidence =
        format!("{}\n{}\n{}", home.state(".wake-queue"), watchers(home), home.state(".supervision-host.log"));
    record.saw("c29", true, "A worker's event came after that. The left-over watcher put it in the queue, then it and the host ended. Nobody was told.", &evidence);
    Ok(())
}

fn closed_idle(home: &mut Home, record: &Record) -> Result<()> {
    let (evidence, all_ended) = ended(home, |session| {
        kill("HUP", session.pid);
        Ok(())
    })?;
    record.saw(
        "c36",
        all_ended,
        "Claude Code was sent the signal of a closed terminal while it was idle. The watcher and the host ended too.",
        &evidence,
    );
    Ok(())
}

fn left_idle(home: &mut Home, record: &Record) -> Result<()> {
    let (evidence, all_ended) = ended(home, Session::leave)?;
    record.saw(
        "c36",
        all_ended,
        "The session was ended with /exit while it was idle. The watcher and the host ended too.",
        &evidence,
    );
    Ok(())
}
