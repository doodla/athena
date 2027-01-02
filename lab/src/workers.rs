//! Scenes with real workers, secondmates and the daemon, each in a window of a real tmux.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::thread::sleep;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};

use crate::home::{Home, Session, alive, kill};
use crate::proc::processes;
use crate::record::{Record, lines};
use crate::scenes::{Scene, WAKE};

pub const ALL: [(&str, Scene); 10] = [
    ("worker", worker),
    ("secondmate", secondmate),
    ("dying-secondmate", dying_secondmate),
    ("secondmate-restart", secondmate_restart),
    ("daemon", daemon),
    ("stuck-daemon", stuck_daemon),
    ("stuck-daemon-alert", stuck_daemon_alert),
    ("daemon-crashes", daemon_crashes),
    ("daemon-fast-crashes", daemon_fast_crashes),
    ("heartbeat", heartbeat),
];

/// How firstmate's scripts hand over a message: a file, and a line that names it.
const DOORBELL: &str = "Firstmate operational input waiting";

/// The Claude Code in the foreground of a tmux window.
pub fn agent(home: &Home, window: &str) -> Option<i64> {
    let tty = home.sh(&format!("tmux list-panes -t '={window}' -F '#{{pane_tty}}'")).ok()?.1;
    let tty = tty.trim().strip_prefix("/dev/")?;
    processes().iter().find(|p| p.comm == "claude" && p.tty == tty && p.state != "Z").map(|p| p.pid)
}

/// Waits until a window holds an agent other than `old`. Gives its process id and the seconds it took.
fn another(home: &Home, window: &str, old: i64, seconds: u64) -> Result<(i64, u64)> {
    let (start, mut found) = (Instant::now(), 0);
    home.wait(&format!("another agent in {window}"), seconds, |h| {
        found = agent(h, window).filter(|p| *p != old).unwrap_or(0);
        found != 0
    })?;
    Ok((found, start.elapsed().as_secs()))
}

fn screen(home: &Home, window: &str) -> String {
    home.sh(&format!("tmux capture-pane -p -t {window}")).map(|r| r.1).unwrap_or_default()
}

pub fn ready(home: &Home, window: &str) -> Result<()> {
    home.wait(&format!("the prompt in {window}"), 60, |h| screen(h, window).contains("bypass permissions"))?;
    sleep(Duration::from_secs(3));
    Ok(())
}

/// The rule by which an agent reads the message a doorbell names, and with it `also`.
pub fn reads(home: &Home, also: &str) -> Value {
    let inbox = home.dir.join("state/operational-inbox");
    json!({"when": DOORBELL, "run": format!("cat \"$(ls -t {}/*.msg | head -n 1)\" {also}", inbox.display())})
}

/// The conversation that was sent this text, among the requests since number `since`.
fn conversation(home: &Home, since: usize, text: &str) -> Option<String> {
    let all = home.requests();
    let sent = all.iter().skip(since).find(|r| {
        r["tools"].as_array().is_some_and(|tools| !tools.is_empty())
            && r["said"].as_str().is_some_and(|s| s.contains(text))
    });
    sent.and_then(|r| r["session"].as_str().map(str::to_owned))
}

/// Without the supervision host, every wake goes to the main conversation.
pub fn without_host(home: &Home) -> Result<()> {
    Ok(fs::write(home.dir.join("config/supervision-host-off"), "")?)
}

/// The moments in square brackets at the start of a log's lines, in seconds.
fn moments(log: &str) -> Vec<i64> {
    let moment =
        |l: &str| jiff::Timestamp::strptime("%Y-%m-%dT%H:%M:%S%z", l.strip_prefix('[')?.split_once(']')?.0).ok();
    log.lines().filter_map(moment).map(|t| t.as_second()).collect()
}

fn gaps(moments: &[i64]) -> Vec<i64> {
    moments.windows(2).map(|m| m[1] - m[0]).collect()
}

/// Has firstmate's own script start a worker on a small project.
pub fn start_worker(home: &Home, id: &str) -> Result<()> {
    home.sh("git init -q -b main projects/shed && cd projects/shed && echo shed > README.md && git add . && git commit -q -m start")?;
    fs::write(home.dir.join("data/projects.md"), "- shed [local-only] - the lab's project (added 2027-01-01)\n")?;
    let (code, text) = home.sh(&format!(
        "rm -rf /tmp/fm-{id} /tmp/fm-{id}+*; bin/fm-brief.sh {id} shed --mode local-only && \
         sed -i 's/{{TASK}}/Paint the shed. LAB-MARK-brief/; s/{{FIRSTMATE_SPEC}}/One coat./' data/{id}/brief.md && \
         bin/fm-spawn.sh {id} projects/shed --mode local-only --yolo off --harness claude"
    ))?;
    ensure!(code == 0, "no worker: {text}");
    ready(home, &format!("firstmate:fm-{id}"))
}

pub fn field(home: &Home, id: &str, name: &str) -> String {
    let meta = home.state(&format!("{id}.meta"));
    meta.lines().find_map(|l| l.strip_prefix(name)?.strip_prefix('=')).unwrap_or("").to_owned()
}

fn worker(home: &mut Home, record: &Record) -> Result<()> {
    const WINDOW: &str = "firstmate:fm-wk-paint";
    let launch = home.dir.join("data/wk-paint/launch-brief.md").display().to_string();
    home.rules(json!([{"when": WAKE, "run": "lab handle"}, reads(home, &launch)]))?;
    without_host(home)?;
    start_worker(home, "wk-paint")?;
    let copy = field(home, "wk-paint", "worktree");
    let first = agent(home, WINDOW).context("no worker")?;
    home.wait("the worker to read its brief", 20, |h| h.said(0).contains("LAB-MARK-brief"))?;
    let old = conversation(home, 0, "LAB-MARK-brief");
    fs::write(format!("{copy}/wet"), "half a coat\n")?;
    let window = "tmux display-message -p -t firstmate:fm-wk-paint '#{window_id}'";
    let place = home.sh(window)?.1;

    let mut main = home.open("")?;
    main.say("Ahoy there")?;
    home.wait("a watcher", 40, |h| !h.running("fm-watch.sh").is_empty())?;
    home.quiet(5)?;
    let main_talk = conversation(home, 0, "Ahoy there");
    let since = home.requests().len();
    kill("KILL", first);
    sleep(Duration::from_secs(90));
    let all = home.requests();
    let to_main = all[since..].iter().filter(|r| r["session"].as_str() == main_talk.as_deref());
    let told = to_main.filter_map(|r| r["said"].as_str()).collect::<Vec<_>>().join("\n");
    let evidence = format!(
        "worker's process {first}: alive {}\nagent in the window: {:?}\nwhat the main agent was sent:\n{}",
        alive(first),
        agent(home, WINDOW),
        lines(&told, &["stale: "])
    );
    record.saw("c44", agent(home, WINDOW).is_none() && told.contains("stale: firstmate:fm-wk-paint"), "A worker's agent was killed. The main agent was woken about that window. In 90 seconds no code started the worker again.", &evidence);

    let (code, text) = home.sh("bin/fm-control.sh wk-paint resume")?;
    record.saw("c45", code != 0, "The control script was asked to resume the worker. It knows no such command.", &text);
    let before = home.state("wk-paint.meta");
    let (code, text) = home.sh("bin/fm-control.sh wk-paint relaunch")?;
    record.saw(
        "c46",
        code != 0 && agent(home, WINDOW).is_none() && before == home.state("wk-paint.meta"),
        "A relaunch without a progress note was refused, and nothing changed.",
        &text,
    );

    let since = home.requests().len();
    let (code, text) = home.sh("bin/fm-control.sh wk-paint relaunch --note 'LAB-MARK-note half a coat is on'")?;
    let second = agent(home, WINDOW).unwrap_or(0);
    home.wait("the new worker to read its brief", 30, |h| h.said(since).contains("LAB-MARK-note"))?;
    let new = conversation(home, since, "LAB-MARK-note");
    let said = home.said(since);
    let directory = home.sh("tmux display-message -p -t firstmate:fm-wk-paint '#{pane_current_path}'")?.1;
    let same_window = place == home.sh(window)?.1;
    let evidence = format!(
        "exit {code}\n{text}\nthe same window: {same_window}\nthe new agent's directory: {directory}the uncommitted file there: {}\nconversation before {old:?}, after {new:?}\n{}",
        fs::read_to_string(format!("{}/wet", directory.trim()))?.trim(),
        lines(&said, &["LAB-MARK-brief", "LAB-MARK-note", "Progress note"])
    );
    let fits = code == 0
        && second != 0
        && old.is_some()
        && new != old
        && said.contains("LAB-MARK-brief")
        && same_window
        && directory.trim() == copy;
    record.saw("c44 c45 c46", fits, "With a note, a new agent started in the same window and the same working copy, where an uncommitted file still was. It was a new conversation, and it was sent the brief with the note added.", &evidence);

    kill("KILL", second);
    sleep(Duration::from_secs(1));
    home.sh("tmux send-keys -t firstmate:fm-wk-paint 'cd /' Enter")?;
    sleep(Duration::from_secs(1));
    let before = home.state("wk-paint.meta");
    let (code, text) = home.sh("bin/fm-control.sh wk-paint relaunch --note 'second note'")?;
    let journal = home.state("wk-paint.control-relaunch");
    record.saw("c47", code != 0 && before == home.state("wk-paint.meta") && text.contains("no agent is running"), "The lab killed the agent and moved the window's shell to another directory. The next relaunch therefore failed before it launched a new agent. The task's record was unchanged, and the command said that no agent was running.", &format!("{text}\n{}", lines(&journal, &["phase=", "rollback="])));

    home.sh(&format!("tmux send-keys -t firstmate:fm-wk-paint 'cd {copy}' Enter"))?;
    sleep(Duration::from_secs(1));
    let (code, text) = home.sh("bin/fm-control.sh wk-paint relaunch --note 'third note'")?;
    ensure!(code == 0, "no third worker: {text}");
    ready(home, WINDOW)?;
    let third = agent(home, WINDOW).context("no third worker")?;
    let broken = home.root.join("bin/claude");
    fs::write(&broken, "#!/bin/sh\necho the lab broke this\nexit 1\n")?;
    fs::set_permissions(&broken, fs::Permissions::from_mode(0o755))?;
    let before = home.state("wk-paint.meta");
    let (code, text) = home.sh("FM_CONTROL_LAUNCH_WAIT=20 bin/fm-control.sh wk-paint relaunch --note 'fourth note'")?;
    fs::remove_file(&broken)?;
    let (after, journal) = (home.state("wk-paint.meta"), home.state("wk-paint.control-relaunch"));
    record.saw("c47", code != 0 && !alive(third) && before != after && text.contains("no running agent could be confirmed"), "A running worker was relaunched while the program `claude` was broken. The old agent was stopped, the new record stayed, and the command said that no running agent could be confirmed.", &format!("{text}\n{}\nrecord before: {}\nrecord after: {}", lines(&journal, &["phase=", "rollback="]), lines(&before, &["spawn_gen", "relaunch_tx"]), lines(&after, &["spawn_gen", "relaunch_tx"])));

    home.sh("tmux kill-window -t firstmate:fm-wk-paint")?;
    let (code, text) = home.sh("bin/fm-control.sh wk-paint relaunch --note 'fifth note'")?;
    record.saw("c48", code != 0, "The worker's tmux window was closed. A relaunch was refused.", &text);
    main.crash();
    Ok(())
}

const MATE: &str = "firstmate:fm-tidy";

/// Makes a secondmate's home and has firstmate's own script start its agent.
pub fn start_mate(home: &Home) -> Result<i64> {
    let mate = home.root.join("mate").display().to_string();
    fs::write(home.dir.join("config/secondmate-harness"), "claude\n")?;
    let (code, text) = home.sh(&format!(
        "FM_SECONDMATE_CHARTER='Keep the lab tidy.' FM_SECONDMATE_SCOPE='lab' bin/fm-home-seed.sh tidy {mate} --no-projects \
         && bin/fm-spawn.sh tidy --secondmate"
    ))?;
    ensure!(code == 0, "no secondmate: {text}");
    ready(home, MATE)?;
    agent(home, MATE).context("no secondmate's agent")
}

fn attempts(home: &Home) -> String {
    home.state(".secondmate-relaunch-tidy")
        .lines()
        .filter_map(|l| l.split_once('\t'))
        .map(|(_, word)| word)
        .collect::<Vec<_>>()
        .join(", ")
}

/// Opens the main session and says nothing. No turn has ended, so nothing has started a watcher, and only the start-up
/// can start the secondmate's agent again. Gives that agent.
fn started_by_the_start(home: &mut Home, old: i64) -> Result<(Session, i64, bool)> {
    let main = home.open("")?;
    let (agent, _) = another(home, MATE, old, 60)?;
    let alone = home.running("fm-watch.sh").is_empty() && !home.dir.join("state/.secondmate-liveness-tick").exists();
    Ok((main, agent, alone))
}

fn watched(home: &Home, main: &mut Session) -> Result<()> {
    main.say("Ahoy there")?;
    home.wait("a watcher", 40, |h| !h.running("fm-watch.sh").is_empty())
}

/// The different rows of the wake queue with this text that an agent has read.
fn rows(home: &Home, text: &str) -> Vec<String> {
    let said = home.said(0);
    let found = lines(&said, &[text]);
    let mut rows: Vec<String> = found
        .lines()
        .filter(|l| l.contains("\tcheck\t"))
        .map(|l| l.trim_start_matches("[tool result] ").to_owned())
        .collect();
    rows.sort();
    rows.dedup();
    rows
}

const AGAIN: &str = "secondmate tidy auto-relaunched after";

fn secondmate(home: &mut Home, record: &Record) -> Result<()> {
    without_host(home)?;
    let first = start_mate(home)?;
    kill("KILL", first);
    let (mut main, second, alone) = started_by_the_start(home, first)?;
    record.saw("c41", alone, "A secondmate's agent was killed while no main session was open. The next session start started another one, in a window of the same name, before any watcher ran.", &format!("before {first}, after {second}\n{}", attempts(home)));
    watched(home, &mut main)?;
    ready(home, MATE)?;

    kill("KILL", second);
    sleep(Duration::from_secs(1));
    home.sh("tmux send-keys -t firstmate:fm-tidy 'sleep 1000' Enter")?;
    sleep(Duration::from_secs(130));
    let log = home.state(".watch-triage.log");
    record.saw("c42", agent(home, MATE).is_none() && log.contains("ambiguous"), "The agent was killed and another program ran in its window. In 130 seconds the watcher started no agent there, because it could not tell whether that program was one.", &lines(&log, &["liveness"]));
    home.sh("tmux send-keys -t firstmate:fm-tidy C-c")?;
    let (_, seconds) = another(home, MATE, second, 90)?;
    home.wait("the wake about it", 40, |h| !rows(h, AGAIN).is_empty())?;
    record.saw(
        "c41 c42",
        rows(home, AGAIN).len() == 1,
        "The program that ran in the dead agent's window was stopped, so that only a shell was left. The watcher then started another agent.",
        &format!("{seconds} s later\n{}", rows(home, AGAIN).join("\n")),
    );
    main.crash();
    Ok(())
}

fn dying_secondmate(home: &mut Home, record: &Record) -> Result<()> {
    without_host(home)?;
    let mut last = start_mate(home)?;
    let mut main = home.open("")?;
    watched(home, &mut main)?;
    let mut waits = vec![];
    for count in 1..=3 {
        kill("KILL", last);
        let (pid, seconds) = another(home, MATE, last, 90)?;
        home.wait("the wake about it", 40, |h| rows(h, AGAIN).len() >= count)?;
        waits.push(seconds);
        last = pid;
        ready(home, MATE)?;
    }
    record.saw("c41", rows(home, AGAIN).len() == 3, "A secondmate's agent was killed three times while the main session was open. Each time the watcher started another one and woke the main agent.", &format!("seconds until the new agent ran: {waits:?}\n{}", rows(home, AGAIN).join("\n")));
    kill("KILL", last);
    home.wait("the watcher to give up", 90, |h| !rows(h, "auto-relaunch paused").is_empty())?;
    sleep(Duration::from_secs(130));
    let paused = rows(home, "auto-relaunch paused");
    record.saw("c43", agent(home, MATE).is_none() && paused.len() == 1, "It was killed a fourth time. The watcher sent one wake and left the dead secondmate alone for 130 seconds more.", &format!("{}\n{}", attempts(home), paused.join("\n")));
    main.crash();
    home.wait("the old watcher to end", 30, |h| {
        h.running("fm-watch.sh").iter().inspect(|p| kill("KILL", **p)).count() == 0
    })?;
    fs::remove_file(home.dir.join("state/.secondmate-liveness-tick"))?;
    let (mut main, _, alone) = started_by_the_start(home, last)?;
    record.saw(
        "c43",
        alone,
        "A new session start started the secondmate's agent all the same, before any watcher ran.",
        &attempts(home),
    );
    watched(home, &mut main)?;
    home.wait("the watcher to see it alive", 90, |h| attempts(h).contains("rearmed"))?;
    record.saw(
        "c43",
        true,
        "When the watcher next saw the agent alive, it wrote down that it may try again.",
        &attempts(home),
    );
    main.crash();
    Ok(())
}

fn secondmate_restart(home: &mut Home, record: &Record) -> Result<()> {
    let first = start_mate(home)?;
    let listed = |text: &str| lines(text, &["firstmate:", "secondmate", "-secondmates:"]);
    let text = home.sh("bin/fm-update.sh")?.1;
    record.saw(
        "c80",
        text.contains("already current") && text.contains("restart-secondmates: fm-tidy"),
        "The update found nothing new. It listed the running secondmate for a restart all the same.",
        &listed(&text),
    );
    home.sh("cp state/tidy.meta ../tidy.meta; sed -i 's/^harness=.*/harness=muse/' state/tidy.meta")?;
    let text = home.sh("bin/fm-update.sh; cp ../tidy.meta state/tidy.meta")?.1;
    record.saw("c80", text.contains("nudge-secondmates: fm-tidy"), "With an AI tool on record that firstmate cannot restart a secondmate on, the same secondmate was listed for a message instead.", &listed(&text));

    // The request comes as a file in an inbox, and a line that says so.
    let (bell, look) = ("Firstmate instruction waiting", "cat \"$FM_TASK_INBOX\"/*.msg");
    home.rules(json!([{"when": bell, "run": look}]))?;
    let since = home.requests().len();
    let (code, text) = home.sh("FM_SECONDMATE_PERSIST_WAIT=20 bin/fm-secondmate-restart.sh tidy")?;
    home.quiet(5)?;
    let said = lines(&home.said(since), &["restart your agent", "re-read"]);
    record.saw("c81", code == 3 && agent(home, MATE) == Some(first) && said.contains("restart your agent") && said.contains("re-read"), "The secondmate was asked to write down its open work. It did not answer, and the limit was set to 20 seconds. It was not restarted and was sent a message to read its instructions again.", &format!("exit {code}\n{text}\n{said}"));

    let pending = home.dir.join("state/pending-replies");
    let answer = format!(
        "{look}; sleep 20; bin/fm-secondmate-report.sh done $(ls -t {} | grep -xE '[0-9a-f]{{16}}' | head -n 1) 'nothing was open'",
        pending.display()
    );
    home.rules(json!([{"when": bell, "run": answer}]))?;
    let (code, text) = home.sh(&format!(
        "FM_SECONDMATE_PERSIST_WAIT=90 bin/fm-secondmate-restart.sh tidy > ../restart 2>&1 & sleep 15; kill -0 {first} && echo 'after 15 seconds the old agent runs'; wait $!; code=$?; cat state/tidy.status ../restart; exit $code"
    ))?;
    let second = agent(home, MATE);
    record.saw(
        "c81",
        code == 0 && text.contains("the old agent runs") && second.is_some_and(|p| p != first),
        "The next time it answered after 20 seconds. It was restarted then, and not before.",
        &format!("{text}\nbefore {first}, after {second:?}"),
    );
    Ok(())
}

const CAPTAIN: &str = "captain:0";
const DAEMON_LOG: &str = ".supervise-daemon.log";

/// Opens the main session in a tmux window of its own, in a home that uses the daemon, and turns away mode on.
/// `settings` are variables for the tmux server and so for the daemon. Gives the number of requests so far.
fn away(home: &Home, settings: &str) -> Result<usize> {
    without_host(home)?;
    home.sh(&format!("{settings} tmux new-session -d -s captain -x 180 -y 50 'exec claude --model sonnet --permission-mode bypassPermissions'"))?;
    ready(home, CAPTAIN)?;
    for command in ["bin/fm-afk-launch.sh enter --words 'feed the cat'", "bin/fm-afk-launch.sh start"] {
        type_text(home, &format!("RUN: {command}"))?;
        home.sh(&format!("sleep 0.6; tmux send-keys -t {CAPTAIN} Enter"))?;
        home.wait(command, 30, |h| h.requests().iter().any(|r| r["run"] == *command))?;
        home.quiet(3)?;
    }
    home.wait("the daemon", 30, |h| h.state(DAEMON_LOG).contains("daemon starting"))?;
    Ok(home.requests().len())
}

/// Types into the main session's window without pressing Enter.
fn type_text(home: &Home, text: &str) -> Result<()> {
    home.sh(&format!("tmux send-keys -t {CAPTAIN} -l '{}'", text.replace('\'', r"'\''")))?;
    Ok(())
}

fn digests(home: &Home, since: usize) -> usize {
    home.requests()
        .iter()
        .skip(since)
        .filter(|r| r["said"].as_str().is_some_and(|s| s.contains("v1 away-supervisor")))
        .count()
}

fn daemon(home: &mut Home, record: &Record) -> Result<()> {
    home.rules(json!([reads(home, "")]))?;
    start_worker(home, "dm-paint")?;
    let since = away(home, "")?;
    // What the session's own start left to report goes first.
    home.wait("the first digest", 150, |h| digests(h, since) == 1)?;
    home.quiet(5)?;

    let since = home.requests().len();
    home.append("state/dm-paint.status", "working: second coat")?;
    home.wait("the daemon to handle it", 40, |h| h.state(DAEMON_LOG).contains("second coat"))?;
    sleep(Duration::from_secs(5));
    let quiet = home.requests().len() == since;
    record.saw("c66", quiet, "A worker reported progress while the captain was away. The daemon handled it alone, and no agent was asked anything.", &lines(&home.state(DAEMON_LOG), &["second coat"]));

    let start = Instant::now();
    home.append("state/dm-paint.status", "needs-decision [key=colour]: which colour?")?;
    sleep(Duration::from_secs(20));
    home.append("state/dm-paint.status", "blocked [key=brush]: no brush")?;
    home.wait("the digest", 150, |h| digests(h, since) > 0)?;
    let waited = start.elapsed().as_secs();
    home.quiet(5)?;
    let said = home.said(since);
    record.saw(
        "c66",
        digests(home, since) == 1 && said.contains("which colour?") && said.contains("no brush"),
        "A question and, 20 seconds later, a blocker were sent to the main agent's terminal together, in one message.",
        &format!("{waited} s after the first\n{}", lines(&said, &[DOORBELL, "v1 away-supervisor"])),
    );

    let old = home.running("fm-watch.sh");
    old.iter().for_each(|p| kill("KILL", *p));
    home.wait("another watcher", 30, |h| h.running("fm-watch.sh").iter().any(|p| !old.contains(p)))?;
    record.saw(
        "c67",
        home.state(DAEMON_LOG).contains("restarting after 5s"),
        "The daemon's watcher was killed. The daemon started another one after 5 seconds.",
        &lines(&home.state(DAEMON_LOG), &["watcher exited"]),
    );

    let since = home.requests().len();
    fs::remove_file(home.dir.join("state/.afk"))?;
    home.append("state/dm-paint.status", "needs-decision [key=size]: which size?")?;
    sleep(Duration::from_secs(130));
    record.saw(
        "c66",
        digests(home, since) == 0 && home.state(".subsuper-escalations").contains("which size?"),
        "With the file state/.afk removed, the next question was kept in a file and not sent, for 130 seconds.",
        &format!("state/.subsuper-escalations: {}", home.state(".subsuper-escalations")),
    );
    Ok(())
}

/// Leaves a half-typed line in the main session's window, so that the daemon may not write there, and asks something.
fn block(home: &Home) -> Result<()> {
    type_text(home, "half a sentence")?;
    home.append("state/paint.status", "needs-decision [key=colour]: which colour?")
}

fn stuck_daemon(home: &mut Home, record: &Record) -> Result<()> {
    home.rules(json!([reads(home, "")]))?;
    home.task("paint")?;
    let since = away(home, "")?;
    block(home)?;
    let scan = home.state(".subsuper-last-scan");
    home.wait("the alarm", 450, |h| !h.state(".subsuper-inject-wedged").is_empty())?;
    sleep(Duration::from_secs(3));
    let log = home.state(DAEMON_LOG);
    record.saw("c68", digests(home, since) == 0, "A half-typed line stood in the main agent's terminal, so the daemon could not deliver a question. After 300 seconds it wrote a marker file. No alert was configured, and none was sent.", &format!("{}\n{}", home.state(".subsuper-inject-wedged"), lines(&log, &["undelivered", "wedge", "channel"])));
    home.wait("another scan", 60, |h| h.state(".subsuper-last-scan") != scan)?;
    let time = |text: &str| text.trim().parse::<i64>().unwrap_or(0);
    let gap = time(&home.state(".subsuper-last-scan")) - time(&scan);
    record.saw(
        "c69",
        (300..=320).contains(&gap),
        "The daemon wrote down the time of its scan of the status logs. Two scans were a little over 300 seconds apart.",
        &format!("seconds between two scans: {gap}"),
    );
    home.sh(&format!("tmux send-keys -t {CAPTAIN} C-u"))?;
    home.wait("the digest", 60, |h| digests(h, since) > 0)?;
    record.saw(
        "c68",
        home.said(since).contains("which colour?"),
        "The half-typed line was removed. The daemon then delivered the question.",
        &lines(&home.said(since), &["v1 away-supervisor"]),
    );
    Ok(())
}

fn stuck_daemon_alert(home: &mut Home, record: &Record) -> Result<()> {
    home.task("paint")?;
    let alert = home.root.join("alert");
    fs::write(home.dir.join("config/wedge-alarm"), format!("command:printf '%s' \"$1\" > {}\n", alert.display()))?;
    away(home, "FM_MAX_DEFER_SECS=60")?;
    block(home)?;
    home.wait("the alert", 150, |_| alert.exists())?;
    record.saw(
        "c68",
        true,
        "The same with a limit of 60 seconds and a command configured as the alert. The daemon ran the command.",
        &fs::read_to_string(&alert)?,
    );
    Ok(())
}

/// Breaks the watcher under a running daemon and gives what the daemon logged about it in so many seconds.
fn crashes(home: &Home, settings: &str, seconds: u64) -> Result<String> {
    home.task("paint")?;
    away(home, settings)?;
    fs::write(home.dir.join("bin/fm-watch.sh"), "#!/usr/bin/env bash\nexit 1\n")?;
    home.running("fm-watch.sh").iter().for_each(|p| kill("KILL", *p));
    sleep(Duration::from_secs(seconds));
    Ok(lines(&home.state(DAEMON_LOG), &["watcher exited", "watcher crashed"]))
}

const BRAKE: &str = "backing off 60s";

fn daemon_crashes(home: &mut Home, record: &Record) -> Result<()> {
    let log = crashes(home, "", 130)?;
    let gaps = gaps(&moments(&log));
    ensure!(
        gaps.len() > 15 && gaps.iter().all(|g| *g < 10) && !log.contains(BRAKE),
        "the daemon did slow down:\n{log}"
    );
    record.saw("c67", false, "The watcher was made to fail at every start, with the default settings. In 130 seconds the daemon started it again about every 6 seconds and never waited longer.", &format!("seconds between crashes: {gaps:?}\n{log}"));
    Ok(())
}

fn daemon_fast_crashes(home: &mut Home, record: &Record) -> Result<()> {
    let log = crashes(home, "FM_CRASH_NORMAL_SLEEP=2", 110)?;
    let exits = lines(&log, &["watcher exited"]);
    let gaps = gaps(&moments(&exits));
    let fits =
        log.contains(BRAKE) && gaps.len() > 10 && gaps[..10].iter().all(|g| *g < 10) && (60..70).contains(&gaps[10]);
    record.saw("c67", fits, "The same with a pause of 2 seconds before each restart instead of 5. After the eleventh crash the daemon waited 60 seconds.", &format!("seconds between crashes: {gaps:?}\n{log}"));
    Ok(())
}

fn heartbeat(home: &mut Home, record: &Record) -> Result<()> {
    home.sh("FM_POLL=1 FM_HEARTBEAT=5 FM_HEARTBEAT_MAX=20 FM_CHECK_INTERVAL=9999 timeout 80 bin/fm-watch.sh; true")?;
    let log = lines(&home.state(".watch-triage.log"), &["heartbeat"]);
    let gaps = gaps(&moments(&log));
    record.saw("c69", gaps.len() > 2 && gaps[0] >= 10 && gaps[1] >= 20 && gaps[1..].iter().all(|g| (20..24).contains(g)), "With a first gap of 5 seconds and a longest one of 20, the watcher doubled the gap while nothing changed and then kept it.", &format!("seconds between scans: {gaps:?}\n{log}"));
    Ok(())
}
