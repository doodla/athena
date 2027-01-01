//! Scenes that follow one piece of work: from the backlog to a worker, to a landed change, to a closed item.
//!
//! No main session runs in most of them. The lab calls firstmate's scripts as the main agent would, so a scene shows
//! what the scripts allow and refuse. The worker's own work, a commit or a report, is the lab's too.

use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::Path;
use std::thread::sleep;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, ensure};

use crate::backlog::FAILS;
use crate::home::{Home, kill};
use crate::record::{Record, lines};
use crate::scenes::Scene;
use crate::tools::{RETURN_WAITS, in_use};
use crate::workers::{agent, field, ready};

pub const ALL: [(&str, Scene); 12] = [
    ("dispatch", dispatch),
    ("no-copy", no_copy),
    ("capacity", capacity),
    ("kept-places", kept_places),
    ("local-landing", local_landing),
    ("close-fails", close_fails),
    ("killed-cleanup", killed_cleanup),
    ("captain-call", captain_call),
    ("scout", scout),
    ("pull-request", pull_request),
    ("merge-gates", merge_gates),
    ("replaced", replaced),
];

const SHED: &str = "projects/shed";

/// Gives the home a backlog, the programs that go with it, and one project called shed. With `mode` other than
/// `local-only` the project has a remote, which is a bare repository beside the home.
fn begin(home: &Home, mode: &str) -> Result<()> {
    for name in ["tasks-axi", "lsof"] {
        symlink(std::env::current_exe()?, home.root.join("bin").join(name))?;
    }
    fs::write(home.dir.join("data/backlog.md"), "## In flight\n\n## Queued\n\n## Done\n")?;
    fs::write(home.dir.join("data/projects.md"), format!("- shed [{mode}] - the lab's project (added 2027-01-01)\n"))?;
    fs::write(home.dir.join("config/supervision-host-off"), "")?;
    let make =
        "git init -q -b main ../shed && cd ../shed && echo shed > README.md && git add . && git commit -q -m start";
    let place = if mode == "local-only" {
        format!("mv ../shed {SHED}")
    } else {
        format!("git clone -q --bare ../shed ../forge.git && git clone -q ../forge.git {SHED}")
    };
    done(home, &format!("({make}) && {place}"))?;
    Ok(())
}

/// Runs a command that must work for the scene to make sense.
fn done(home: &Home, script: &str) -> Result<String> {
    let (code, text) = home.sh(script)?;
    ensure!(code == 0, "{script}: exit {code}\n{text}");
    Ok(text)
}

fn add(home: &Home, id: &str, more: &str) -> Result<()> {
    done(home, &format!("bin/fm-tasks-axi.sh add {id} 'Paint the shed' --kind ship --repo shed {more}"))?;
    Ok(())
}

/// Writes the worker's instructions and has firstmate's script start it. Gives what the script said.
fn spawn(home: &Home, id: &str, how: &str) -> Result<(i32, String)> {
    brief(home, id, how)?;
    start(home, id, how)
}

fn brief(home: &Home, id: &str, how: &str) -> Result<()> {
    let how = how.split(" --yolo").next().unwrap_or(how);
    done(
        home,
        &format!(
            "rm -rf /tmp/fm-{id} /tmp/fm-{id}+*; bin/fm-brief.sh {id} shed {how} && \
         sed -i 's/{{TASK}}/Paint the shed in README.md./; s/{{FIRSTMATE_SPEC}}/One coat./' data/{id}/brief.md"
        ),
    )?;
    Ok(())
}

fn start(home: &Home, id: &str, how: &str) -> Result<(i32, String)> {
    home.sh(&format!("bin/fm-spawn.sh {id} {SHED} {how} --harness claude"))
}

const LOCAL: &str = "--mode local-only --yolo off";
const DIRECT: &str = "--mode direct-PR --yolo off";

/// Adds an item and starts a worker for it. Gives the worker's copy of the project.
fn working(home: &Home, id: &str, how: &str) -> Result<String> {
    add(home, id, "")?;
    let (code, text) = spawn(home, id, how)?;
    ensure!(code == 0, "no worker {id}: {text}");
    Ok(field(home, id, "worktree"))
}

/// Does the worker's work in its copy: one commit on the task's branch.
fn commit(home: &Home, id: &str, copy: &str) -> Result<()> {
    done(
        home,
        &format!(
            "cd {copy} && git switch -q -c fm/{id} && echo {id} > {id} && git add {id} && git commit -q -m 'paint {id}'"
        ),
    )?;
    Ok(())
}

/// The state of an item in the backlog, as firstmate reads it.
fn item(home: &Home, id: &str) -> String {
    let text = home.sh(&format!("bin/fm-tasks-axi.sh show {id} --full")).map(|r| r.1).unwrap_or_default();
    lines(&text, &["  state:", "  held:", "  blocked:", "  hold_kind:", "  body:"])
        .lines()
        .map(str::trim)
        .collect::<Vec<_>>()
        .join(", ")
}

/// What exists of a task besides its backlog item.
fn traces(home: &Home, id: &str) -> Vec<String> {
    let mut found = vec![];
    for name in [format!("state/{id}.meta"), format!("data/{id}/launch-brief.md")] {
        if home.dir.join(&name).exists() {
            found.push(name);
        }
    }
    let windows = home.sh("tmux list-windows -a -F '#{window_name}'").map(|r| r.1).unwrap_or_default();
    if windows.lines().any(|w| w == format!("fm-{id}")) {
        found.push("a window".into());
    }
    found
}

/// How many working copies of projects are given out.
fn copies(home: &Home) -> usize {
    home.sh("ls ../user/pool/*/*/in-use 2>/dev/null").map_or(0, |r| r.1.lines().count())
}

fn has(copy: &str) -> bool {
    in_use(Path::new(copy)).exists()
}

fn teardown(home: &Home, id: &str, more: &str) -> Result<(i32, String)> {
    home.sh(&format!("bin/fm-teardown.sh {id} {more}"))
}

fn said(text: &str) -> String {
    lines(text, &["error", "REFUSED", "deferred", "teardown ", "merged ", "Backlog:", "state: ", "fm-captain-hold"])
}

fn dispatch(home: &mut Home, record: &Record) -> Result<()> {
    begin(home, "local-only")?;
    let (code, text) = spawn(home, "unlisted", LOCAL)?;
    record.saw("c1 c2", code == 1 && traces(home, "unlisted").iter().all(|t| t.contains("launch-brief")) && copies(home) == 0, "A worker was asked for with no item in the backlog. The spawn script refused, and made no window, no copy and no task record. Only a file with the instructions for the agent was left.", &format!("exit {code}\n{}\nleft behind: {:?}", said(&text), traces(home, "unlisted")));

    add(home, "first", "")?;
    for (id, more) in [("held", ""), ("waiting", "--blocked-by first"), ("finished", "")] {
        add(home, id, more)?;
    }
    done(home, "bin/fm-captain-hold.sh hold held --reason 'which colour?'; bin/fm-tasks-axi.sh done finished")?;
    let (mut seen, mut refused) = (vec![], true);
    for id in ["held", "waiting", "finished"] {
        let before = item(home, id);
        let (code, text) = spawn(home, id, LOCAL)?;
        refused &= code == 1 && before == item(home, id) && !home.dir.join(format!("state/{id}.meta")).exists();
        refused &= !traces(home, id).contains(&"a window".to_owned()) && copies(home) == 0;
        seen.push(format!("{id}: exit {code}\n{}", said(&text)));
    }
    record.saw("c2", refused, "Three items were tried: one held for the captain, one blocked by another, one done. Each was refused, with no window, no copy and no task record, and the item stayed as it was.", &seen.join("\n"));

    let before = item(home, "first");
    let (code, text) = spawn(home, "first", LOCAL)?;
    let copy = field(home, "first", "worktree");
    let project = home.dir.join(SHED).display().to_string();
    let main = done(home, &format!("git -C {SHED} status --porcelain --branch"))?;
    let fits = code == 0 && before.contains("state: queued") && item(home, "first").contains("state: in_flight");
    record.saw(
        "c1",
        fits,
        "A queued item was dispatched. When the spawn script ended, the item was in flight.",
        &format!("before: {before}\nafter: {}\n{text}", item(home, "first")),
    );
    record.saw(
        "c22",
        !copy.is_empty() && copy != project && copies(home) == 1 && main.trim() == "## main",
        "The worker got a copy of the project of its own, and the main copy was unchanged.",
        &format!("project: {project}\nworker's copy: {copy}\n{main}"),
    );

    for id in ["second", "third", "fourth"] {
        working(home, id, LOCAL)?;
    }
    record.saw("c5 c6", copies(home) == 4, "Three more workers were started on the same project, which declares no capacity. All four had instructions to change the same file. No script objected.", &format!("working copies: {}", copies(home)));
    Ok(())
}

fn no_copy(home: &mut Home, record: &Record) -> Result<()> {
    begin(home, "local-only")?;
    let program = home.root.join("bin/treehouse");
    fs::remove_file(&program)?;
    fs::write(&program, "#!/bin/sh\necho the lab broke this\n")?;
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755))?;
    add(home, "first", "")?;
    let (code, text) = spawn(home, "first", LOCAL)?;
    record.saw("c22", code == 1 && item(home, "first").contains("state: queued") && agent(home, "firstmate:fm-first").is_none(), "The program that makes working copies was broken, so the new window stayed in the main copy. The spawn script gave up after a minute, started no agent, and left the item queued.", &format!("exit {code}\n{}\n{}\nleft behind: {:?}", said(&text), item(home, "first"), traces(home, "first")));
    Ok(())
}

/// Holds the lock that spawns and cleanups of one project share, as another script would, while `script` runs.
fn locked(home: &Home, script: &str) -> Result<(i32, String, u64)> {
    done(
        home,
        &format!(
            "rm -f ../locked ../unlock; (. bin/fm-wake-lib.sh; lock=$(fm_treehouse_project_lock_path {SHED}); \
         fm_lock_try_acquire \"$lock\" && touch ../locked; while [ ! -e ../unlock ]; do sleep 0.2; done; \
         fm_lock_release \"$lock\"; rm ../locked) > /dev/null 2>&1 & \
         for i in $(seq 50); do [ -e ../locked ] && exit 0; sleep 0.2; done; exit 1"
        ),
    )?;
    let begun = Instant::now();
    let (code, text) = home.sh(script)?;
    let seconds = begun.elapsed().as_secs();
    done(home, "touch ../unlock; while [ -e ../locked ]; do sleep 0.1; done")?;
    Ok((code, text, seconds))
}

fn capacity(home: &mut Home, record: &Record) -> Result<()> {
    begin(home, "direct-PR")?;
    forge(home, "", "")?;
    for id in ["a", "b", "c"] {
        add(home, &format!("cap-{id}"), "")?;
    }
    // A second home on this machine with its own clone of the same project.
    fs::write(home.dir.join("config/secondmate-harness"), "claude\n")?;
    let mate = home.root.join("mate").display().to_string();
    done(
        home,
        &format!(
            "FM_SECONDMATE_CHARTER='Keep the lab tidy.' FM_SECONDMATE_SCOPE='lab' bin/fm-home-seed.sh tidy {mate} shed"
        ),
    )?;

    let limit = home.dir.join("config/project-capacity");
    fs::write(&limit, "shed two\n")?;
    let (code, text) = spawn(home, "cap-a", DIRECT)?;
    record.saw(
        "c4",
        code == 1 && traces(home, "cap-a").is_empty() && item(home, "cap-a").contains("state: queued"),
        "The project's capacity was written as a word and not a number. The spawn script refused with exit 1.",
        &format!("exit {code}\n{}", said(&text)),
    );
    fs::write(&limit, "shed 1\n")?;

    let spawn_a = format!("bin/fm-spawn.sh cap-a {SHED} {DIRECT} --harness claude");
    let (code, text, seconds) = locked(home, &spawn_a)?;
    record.saw(
        "c7",
        code == 1 && seconds < 20 && traces(home, "cap-a").is_empty(),
        "Another process held the project's lock. The spawn script refused with exit 1 and did not wait for it.",
        &format!("exit {code} after {seconds} s\n{}", said(&text)),
    );
    done(
        home,
        &format!(
            "cd {mate} && FM_HOME={mate} bin/fm-brief.sh mate-a shed --mode direct-PR && sed -i 's/{{TASK}}/Paint./; s/{{FIRSTMATE_SPEC}}/One coat./' data/mate-a/brief.md"
        ),
    )?;
    let from_mate = format!("(cd {mate} && FM_HOME={mate} bin/fm-spawn.sh mate-a {SHED} {DIRECT} --harness claude)");
    let (code, text, _) = locked(home, &from_mate)?;
    record.saw("c8", code == 1 && text.contains("in progress"), "The same lock, taken in the main home, also stopped a spawn from a secondmate's home, which has its own clone of the project.", &format!("exit {code}\n{}", said(&text)));

    let (code, text) = start(home, "cap-a", DIRECT)?;
    ensure!(code == 0, "no first worker: {text}");
    let copy = field(home, "cap-a", "worktree");
    let (_, text, _) = locked(home, "bin/fm-teardown.sh cap-a")?;
    record.saw(
        "c8",
        text.contains("slot") && home.dir.join("state/cap-a.meta").exists(),
        "A cleanup was tried while another process held the lock. It was refused too.",
        &said(&text),
    );

    brief(home, "cap-b", DIRECT)?;
    let before = item(home, "cap-b");
    let (code, text) = start(home, "cap-b", DIRECT)?;
    record.saw("c3 c31", code == 75 && traces(home, "cap-b").is_empty() && copies(home) == 1 && before == item(home, "cap-b"), "The project admits one worker and had one. The next spawn printed a line that begins with `deferred` and ended with 75. It made no launch brief, window, copy or task record, and the item stayed queued.", &format!("exit {code}\n{}\n{}", said(&text), item(home, "cap-b")));
    let codes: Vec<i32> = (0..5).map(|_| start(home, "cap-b", DIRECT).map_or(-1, |r| r.0)).collect();
    record.saw("c9", codes.iter().all(|c| *c == 75), "The same item was tried five more times. Each time it was deferred in the same way, and its item held no count of the attempts.", &format!("exits {codes:?}\n{}", item(home, "cap-b")));
    let (code, text) = home.sh(&from_mate)?;
    record.saw(
        "c31",
        code == 75 && text.contains("cap-a in "),
        "A spawn from the secondmate's home was deferred as well. The message named the worker in the main home.",
        &format!("exit {code}\n{}", said(&text)),
    );

    let (code, text) = home.sh("bin/fm-spawn.sh tidy --secondmate")?;
    record.saw(
        "c35",
        code == 0,
        "With the place taken, a secondmate was started all the same.",
        &format!("exit {code}\n{}", lines(&text, &["spawned", "error"])),
    );
    ready(home, "firstmate:fm-cap-a")?;
    let (code, text) = home.sh("bin/fm-control.sh cap-a relaunch --note 'go on'")?;
    record.saw(
        "c36",
        code == 0,
        "With the place taken, the worker that held it was relaunched.",
        &format!("exit {code}\n{text}"),
    );

    commit(home, "cap-a", &copy)?;
    home.append("state/cap-a.status", "done: PR https://github.com/lab/shed/pull/1")?;
    let (code, _) = start(home, "cap-b", DIRECT)?;
    let (refused, text) = home.sh("bin/fm-pr-check.sh cap-a https://github.com/lab/shed/pull/1")?;
    record.saw(
        "c32",
        code == 75,
        "The worker reported that it was done. The next spawn was still deferred.",
        &format!("exit {code}"),
    );
    record.saw(
        "c10",
        refused != 0 && field(home, "cap-a", "pr").is_empty(),
        "The worker's commit was only in its own copy. The script that records a pull request refused it.",
        &format!("exit {refused}\n{}", said(&text)),
    );
    done(home, &format!("cd {copy} && git push -q origin fm/cap-a"))?;
    done(home, "bin/fm-pr-check.sh cap-a https://github.com/lab/shed/pull/1")?;
    let (code, text) = start(home, "cap-b", DIRECT)?;
    record.saw("c3 c9 c10 c32", code == 0 && agent(home, "firstmate:fm-cap-a").is_some(), "The commit was pushed and the pull request recorded. The next worker then started, while the first one still ran.", &format!("exit {code}\nrecorded: {}\n{}", field(home, "cap-a", "pr"), said(&text)));

    let (sent, _) = home.sh("bin/fm-send.sh cap-a 'one more coat, please'")?;
    let (code, text) = spawn(home, "cap-c", DIRECT)?;
    record.saw("c34", sent == 0 && code == 75 && text.contains("1 already hold a place (cap-b)"), "The first worker was sent more work. It was not counted again: the next deferral named only the second worker.", &said(&text));
    let (code, text) = teardown(home, "cap-b", "")?;
    ensure!(code == 0, "no cleanup: {text}");
    let (code, _) = start(home, "cap-c", DIRECT)?;
    record.saw(
        "c3 c9 c32",
        code == 0,
        "The second worker was cleaned up. The next one then started.",
        &format!("{}\nexit {code}", said(&text)),
    );
    Ok(())
}

/// The two kinds of task that never record a pull request.
fn kept_places(home: &mut Home, record: &Record) -> Result<()> {
    begin(home, "direct-PR")?;
    fs::write(home.dir.join("config/project-capacity"), "shed 1\n")?;
    add(home, "cap-c", "")?;
    add(home, "cap-d", "")?;
    brief(home, "cap-d", DIRECT)?;
    done(home, "bin/fm-tasks-axi.sh add cap-look 'Look at the shed' --kind scout --repo shed")?;
    for (id, how) in [("cap-look", "--scout"), ("cap-c", LOCAL)] {
        let (code, text) = spawn(home, id, how)?;
        ensure!(code == 0, "no worker {id}: {text}");
        home.append(&format!("state/{id}.status"), "done: ready")?;
        let (held, text) = start(home, "cap-d", DIRECT)?;
        let (code, cleaned) = teardown(home, id, "--force")?;
        ensure!(code == 0, "no cleanup: {cleaned}");
        let (free, _) = start(home, "cap-d", DIRECT)?;
        let kind = if id == "cap-look" { "A scout" } else { "A worker on a task without a pull request" };
        record.saw("c33", held == 75 && free == 0, &format!("{kind} reported that it was done and still held its place. The next spawn was deferred until it was cleaned up, here with --force."), &format!("exit {held}\n{}\nafter the cleanup: exit {free}", said(&text)));
        if free == 0 {
            let (code, text) = teardown(home, "cap-d", "--force")?;
            ensure!(code == 0, "no cleanup: {text}");
            done(home, "bin/fm-tasks-axi.sh reopen cap-d")?;
        }
    }
    Ok(())
}

fn local_landing(home: &mut Home, record: &Record) -> Result<()> {
    begin(home, "local-only")?;
    let copy = working(home, "coat", LOCAL)?;
    // A commit on no branch is in the worker's copy alone.
    done(
        home,
        &format!("cd {copy} && git switch -q --detach && echo red > coat && git add coat && git commit -q -m 'paint'"),
    )?;
    home.append("state/coat.status", "done: ready in branch fm/coat")?;
    let alone = done(home, "bin/fm-crew-state.sh coat")?;
    done(home, &format!("cd {copy} && git switch -q -c fm/coat"))?;
    let branch = done(home, "bin/fm-crew-state.sh coat")?;
    record.saw("c10", alone.contains("state: blocked") && branch.contains("state: done"), "A worker said it was done while its commit was on no branch. The script that reads a worker's state called it blocked. With the commit on a branch, it called it done.", &format!("{alone}{branch}"));

    let head = |h: &Home| h.sh(&format!("git -C {SHED} rev-parse main")).map(|r| r.1).unwrap_or_default();
    let (code, text) = teardown(home, "coat", "")?;
    record.saw(
        "c12",
        code == 1 && has(&copy) && item(home, "coat").contains("in_flight"),
        "A cleanup was tried before the branch had landed. It was refused, and the copy and the item stayed.",
        &format!("exit {code}\n{}", said(&text)),
    );

    done(home, &format!("cd {SHED} && echo roof > roof && git add roof && git commit -q -m 'mend the roof'"))?;
    let (code, text) = home.sh("bin/fm-merge-local.sh coat")?;
    record.saw("c29 c37", code == 1 && text.contains("diverged"), "The main branch had moved on since. The landing script refused, because the branch no longer followed on from it.", &format!("exit {code}\n{}", said(&text)));
    done(home, &format!("cd {copy} && git rebase -q main"))?;

    done(home, "bin/fm-captain-hold.sh hold coat --reason 'land it?'")?;
    let before = head(home);
    let (code, text) = home.sh("bin/fm-merge-local.sh coat")?;
    record.saw(
        "c29",
        code == 1 && before == head(home),
        "The item was held for the captain. The landing script refused.",
        &format!("exit {code}\n{}", said(&text)),
    );
    done(
        home,
        "echo 'Yes, land it.' > ../answer; bin/fm-captain-hold.sh answer coat --decision-file ../answer --release",
    )?;

    let other = working(home, "trim", LOCAL)?;
    commit(home, "trim", &other)?;
    let (code, text) = home.sh("bin/fm-merge-local.sh trim")?;
    let evidence = format!("exit {code}\nyolo={}\n{}", field(home, "trim", "yolo"), said(&text));
    record.saw("c29", code != 0, "Another task had yolo off. It was never held, and no approval was recorded anywhere. The landing script put its branch on main.", &evidence);
    record.saw("c11 c27 c37", code == 0, "So for a task that is not held, the rule that the captain approves each local landing is left to the agent. The landing was a fast-forward of the main branch in the main copy.", &evidence);
    ensure!(code == 0, "the landing was refused after all: {text}");

    fs::write(format!("{other}/spill"), "wet\n")?;
    let (code, text) = teardown(home, "trim", "")?;
    record.saw(
        "c12",
        code == 1 && has(&other),
        "The branch had landed, but the copy held a file that was not committed. The cleanup was refused.",
        &format!("exit {code}\n{}", lines(&text, &["REFUSED", "spill"])),
    );
    fs::remove_file(format!("{other}/spill"))?;
    let (code, text) = teardown(home, "trim", "")?;
    let fits = code == 0 && !has(&other) && traces(home, "trim").iter().all(|t| t.contains("data/"));
    record.saw("c12 c13 c38", fits && item(home, "trim").contains("state: done"), "With that file gone, the cleanup went through. The project has no remote, and the branch counted as landed because it was on the local main branch. When the script ended, the copy was given back, the window and the task record were gone, and the item was done.", &format!("exit {code}\n{}\n{}", said(&text), item(home, "trim")));

    done(home, "sed -i 's/^mode=.*/mode=direct-PR/' state/coat.meta")?;
    let (code, text) = home.sh("bin/fm-merge-local.sh coat")?;
    record.saw(
        "c29",
        code == 1,
        "The lab changed the mode in a task's record to one that ends in a pull request. The script for local landings then refused it.",
        &format!("exit {code}\n{}", said(&text)),
    );
    Ok(())
}

/// A task whose work is on main, ready for its cleanup.
fn landed(home: &Home, id: &str) -> Result<String> {
    let copy = working(home, id, LOCAL)?;
    done(home, &format!("cd {copy} && git merge -q --ff-only main"))?;
    commit(home, id, &copy)?;
    done(home, &format!("bin/fm-merge-local.sh {id}"))?;
    Ok(copy)
}

/// Opens a session, which runs firstmate's start-up, and gives the lines about the backlog in its report.
fn session(home: &mut Home) -> Result<String> {
    let mut session = home.open("")?;
    // Claude Code sends the first message only when the start-up is done.
    session.say("Ahoy there")?;
    home.wait("the first message", 60, |h| h.said(session.since).contains("Ahoy there"))?;
    let report = home.report(session.since);
    session.crash();
    Ok(lines(&report, &["backlog item for", "captain call for", "interrupted cleanup", "BACKLOG_RECONCILE"]))
}

fn marker(home: &Home, id: &str) -> String {
    home.state(&format!("{id}.backlog-close"))
}

/// From now on this command of the backlog program fails. With no name, all of them work again.
fn backlog_fails(home: &Home, verb: &str) -> Result<()> {
    Ok(fs::write(home.root.join("user").join(FAILS), verb)?)
}

fn close_fails(home: &mut Home, record: &Record) -> Result<()> {
    begin(home, "local-only")?;
    landed(home, "coat")?;
    backlog_fails(home, "done")?;
    let (code, text) = teardown(home, "coat", "")?;
    let (kept, gone) = (marker(home, "coat"), !home.dir.join("state/coat.meta").exists());
    record.saw("c13 c14", code == 1 && !kept.is_empty() && gone && item(home, "coat").contains("in_flight"), "The backlog was made to refuse the close. The cleanup removed the task's record, kept a pending-close record, and ended with an error and not with success.", &format!("exit {code}\n{}\n{}\nstate/coat.backlog-close:\n{kept}", said(&text), item(home, "coat")));
    sleep(Duration::from_secs(20));
    let still = item(home, "coat");
    let (code, text) = start(home, "coat", LOCAL)?;
    record.saw(
        "c14",
        still.contains("in_flight") && code == 1,
        "No session was open. For 20 seconds nothing tried the close again, and a new worker for the same item was refused.",
        &format!("{still}\nexit {code}\n{}", said(&text)),
    );

    let report = session(home)?;
    record.saw("c14 c15", marker(home, "coat") == kept && item(home, "coat").contains("in_flight"), "A session was started while the backlog still refused the close. The start-up said that the close could not be replayed. The record and the item stayed as they were.", &format!("{report}\n{}", item(home, "coat")));
    backlog_fails(home, "")?;

    // A record of the same kind that names another home's data.
    let foreign = kept.replace("id=coat", "id=other").replace("/home/data", "/elsewhere");
    fs::create_dir_all(home.root.join("elsewhere"))?;
    fs::write(home.dir.join("state/other.backlog-close"), &foreign)?;
    fs::write(
        home.root.join("elsewhere/backlog.md"),
        "## In flight\n- [ ] other - Not ours\n\n## Queued\n\n## Done\n",
    )?;
    let report = session(home)?;
    record.saw(
        "c14 c15 c16",
        marker(home, "coat").is_empty() && item(home, "coat").contains("state: done"),
        "The backlog worked again. The next session start closed the item and removed the record.",
        &format!("{report}\n{}", item(home, "coat")),
    );
    let untouched =
        fs::read_to_string(home.root.join("elsewhere/backlog.md"))?.starts_with("## In flight\n- [ ] other");
    record.saw("c15", untouched && marker(home, "other") == foreign, "A pending-close record that named another home's data was lying beside it. The session start refused that one and left the other home's backlog alone.", &lines(&report, &["other"]));
    Ok(())
}

/// Starts a cleanup and kills it after it has written down what it is about to do and before it has done it.
fn kill_cleanup(home: &Home, id: &str) -> Result<()> {
    done(
        home,
        &format!(
            "{RETURN_WAITS}=$PWD/../returning setsid bin/fm-teardown.sh {id} > ../cleanup 2>&1 & pid=$!; \
             for i in $(seq 100); do [ -e ../returning ] && break; sleep 0.2; done; \
             rm ../returning && [ -e state/{id}.backlog-close ] && kill -KILL -- -$pid"
        ),
    )?;
    sleep(Duration::from_secs(1));
    Ok(())
}

fn killed_cleanup(home: &mut Home, record: &Record) -> Result<()> {
    begin(home, "local-only")?;
    let copy = landed(home, "coat")?;
    kill_cleanup(home, "coat")?;
    let fits = !marker(home, "coat").is_empty() && home.dir.join("state/coat.meta").exists();
    let before = format!("{}\nleft behind: {:?}\n{}", item(home, "coat"), traces(home, "coat"), marker(home, "coat"));
    let report = session(home)?;
    record.saw("c15 c16", fits && report.contains("may remain") && has(&copy) && traces(home, "coat").contains(&"a window".to_owned()) && marker(home, "coat").is_empty() && item(home, "coat").contains("state: done"), "A cleanup was killed after it had written its pending-close record and before it had removed anything. The next session start closed the item and removed the record and the task's own record. It said that the window or the copy may remain, and both did.", &format!("{before}\n{report}\n{}", item(home, "coat")));
    Ok(())
}

fn captain_call(home: &mut Home, record: &Record) -> Result<()> {
    begin(home, "local-only")?;
    let open = |h: &Home, id: &str| h.sh(&format!("bin/fm-captain-hold.sh open {id}")).map_or(-1, |r| r.0);
    add(home, "plain", "")?;
    landed(home, "coat")?;
    done(home, "bin/fm-captain-hold.sh hold coat --reason 'a second coat?'")?;
    record.saw("c49", open(home, "coat") == 0 && open(home, "plain") == 1, "A question for the captain was put on an ordinary item. Firstmate's own check then called that item an open captain call, and not its neighbour.", &format!("coat: {}\nplain: {}", item(home, "coat"), item(home, "plain")));

    backlog_fails(home, "show")?;
    let (code, text) = teardown(home, "coat", "")?;
    backlog_fails(home, "")?;
    record.saw("c24", code == 1 && marker(home, "coat").is_empty() && traces(home, "coat").contains(&"a window".to_owned()), "The backlog was made unreadable. The cleanup could not tell whether the item was a captain call, and refused before it touched anything.", &format!("exit {code}\n{}\nstill there: {:?}", said(&text), traces(home, "coat")));
    let (code, text) = teardown(home, "coat", "")?;
    let after = item(home, "coat");
    record.saw("c23 c45", code == 0 && after.contains("state: queued, held: yes") && after.contains("Deliverable of the finished work"), "The task was cleaned up while the question was open. Its item went back to the queue, still held, with a line about the finished work.", &format!("exit {code}\n{}\n{after}", said(&text)));
    done(home, "echo 'No, one is enough.' > ../answer; bin/fm-captain-hold.sh answer coat --decision-file ../answer")?;
    record.saw(
        "c25 c49",
        item(home, "coat").contains("state: done") && open(home, "coat") == 1,
        "The captain's answer was recorded, and that closed the item.",
        &item(home, "coat"),
    );

    let copy = working(home, "trim", LOCAL)?;
    commit(home, "trim", &copy)?;
    done(home, "bin/fm-captain-hold.sh hold trim --reason 'keep it?'")?;
    let (code, text) = teardown(home, "trim", "--force")?;
    record.saw("c12 c25", code == 0 && !has(&copy) && item(home, "trim").contains("state: queued, held: yes"), "A task with an open question and a commit that had not landed was cleaned up with --force. The commit was thrown away. The item went back to the queue, still held.", &format!("exit {code}\n{}\n{}", said(&text), item(home, "trim")));

    landed(home, "door")?;
    done(home, "bin/fm-captain-hold.sh hold door --reason 'which handle?'")?;
    kill_cleanup(home, "door")?;
    let mark = marker(home, "door");
    let report = session(home)?;
    record.saw("c24 c16", mark.contains("mode=retain") && item(home, "door").contains("state: queued, held: yes"), "The cleanup of a task with an open question was killed half-way. Its pending record said `mode=retain`, and the next session start put the item back in the queue and did not close it.", &format!("{mark}\n{report}\n{}", item(home, "door")));
    Ok(())
}

fn scout(home: &mut Home, record: &Record) -> Result<()> {
    begin(home, "local-only")?;
    done(home, "bin/fm-tasks-axi.sh add look 'Look at the shed' --kind scout --repo shed")?;
    let (code, text) = spawn(home, "look", "--scout")?;
    ensure!(code == 0, "no scout: {text}");
    let copy = field(home, "look", "worktree");
    done(
        home,
        &format!("cd {copy} && echo note > note && git add note && git commit -q -m 'scratch' && echo more > more"),
    )?;
    let (code, text) = teardown(home, "look", "")?;
    record.saw(
        "c39",
        code == 1 && has(&copy),
        "A scout had written no report. Its cleanup was refused.",
        &format!("exit {code}\n{}", said(&text)),
    );
    fs::write(home.dir.join("data/look/report.md"), "The shed is red.\n")?;
    let (code, text) = teardown(home, "look", "")?;
    record.saw(
        "c39",
        code == 1 && has(&copy),
        "The report was there, but nobody had checked it for questions to the captain. The cleanup was refused again.",
        &format!("exit {code}\n{}", said(&text)),
    );
    done(home, "bin/fm-captain-hold.sh complete look --none")?;
    let (code, text) = teardown(home, "look", "")?;
    record.saw("c39", code == 0 && !has(&copy) && item(home, "look").contains("state: done"), "After that check the cleanup went through and the item was done. A commit that had landed nowhere and a loose file in the scout's copy did not stop it.", &format!("exit {code}\n{}\n{}", said(&text), item(home, "look")));
    Ok(())
}

/// Stand-ins for the two programs firstmate asks about GitHub. They know at most one pull request.
fn forge(home: &Home, branch: &str, head: &str) -> Result<()> {
    let list = format!(
        "#!/bin/sh\ncase \"$*\" in 'pr list'*'--head {branch} '*) echo '  7,paint,merged' ;; *) exit 1 ;; esac\n"
    );
    let view = format!(
        "#!/bin/sh\n[ -n '{head}' ] && [ \"$1 $2 $3\" = 'pr view 7' ] || exit 1\nprintf 'MERGED\\t{head}\\thttps://github.com/lab/shed/pull/7\\n'\n"
    );
    for (name, text) in [("gh-axi", list), ("gh", view)] {
        let path = home.root.join("bin").join(name);
        fs::write(&path, text)?;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755))?;
    }
    Ok(())
}

fn pull_request(home: &mut Home, record: &Record) -> Result<()> {
    begin(home, "direct-PR")?;
    forge(home, "", "")?;
    let copy = working(home, "coat", DIRECT)?;
    commit(home, "coat", &copy)?;
    let (code, text) = teardown(home, "coat", "")?;
    record.saw(
        "c12 c30",
        code == 1 && has(&copy),
        "A worker's commit was on no remote, and the lookup of a pull request failed. The cleanup was refused.",
        &format!("exit {code}\n{}", said(&text)),
    );

    // GitHub keeps the head of a pull request under a name of its own, also after the branch is deleted.
    let head = done(home, &format!("cd {copy} && git push -q origin HEAD:refs/pull/7/head && git rev-parse HEAD"))?;
    forge(home, "fm/coat", head.trim())?;
    let recorded = field(home, "coat", "pr");
    let (code, text) = teardown(home, "coat", "")?;
    record.saw("c30", code == 0 && recorded.is_empty() && item(home, "coat").contains("state: done"), "A merged pull request from the worker's branch now existed, and the task's record still named none. The cleanup found it by the branch's name and went through.", &format!("pr in the record: {recorded:?}\nexit {code}\n{}\n{}", said(&text), done(home, "grep coat data/backlog.md")?));
    Ok(())
}

/// Firstmate's own merge tests, without their list of tests, and cases of the lab's own. They bring a stand-in for
/// GitHub that gives the answers a case asks for.
const CASES: &str = r#"set +e
pr_case() { # <name> <yolo> <rollup entry>...
  local name=$1 yolo=$2 dir rc
  shift 2
  dir=$(make_case "$name")
  rm "$dir/home/data/backlog.md"
  add_gh_mocks "$dir" acacacacacacacacacacacacacacacacacacacac
  write_github_rollup_json "$dir" acacacacacacacacacacacacacacacacacacacac "$@"
  printf 'yolo=%s\n' "$yolo" >> "$dir/state/task-x1.meta"
  [ "$name" != draft ] || { jq -c '.isDraft = true' "$dir/github-view.json" > "$dir/v" && mv "$dir/v" "$dir/github-view.json"; }
  [ "$name" != unreported ] || write_github_required "$dir" classic:Build
  FM_TEST_HOME="$dir/home" run_pr_merge "$dir" task-x1 https://github.com/example/repo/pull/83 $([ "$name" != named ] || echo --allow-red Lint) > "$dir/out" 2> "$dir/err"
  rc=$?
  printf '%s: yolo %s, exit %s, merges asked of GitHub: %s. %s\n' "$name" "$yolo" "$rc" "$(grep -c '^pr merge' "$dir/gh.log")" \
    "$(grep -m1 -A3 '^error' "$dir/err" | tr '\n' ' ' | cut -c1-500)"
}
[ -n "$TMP_ROOT" ] || exit 1
pr_case passed off "$(check_run Lint COMPLETED SUCCESS)"
pr_case neutral on "$(check_run Lint COMPLETED NEUTRAL)"
pr_case skipped on "$(check_run Lint COMPLETED SKIPPED)"
pr_case failed-then-passed on "$(check_run Lint COMPLETED FAILURE 2027-01-01T10:00:00Z)" "$(check_run Lint COMPLETED SUCCESS 2027-01-01T11:00:00Z)"
pr_case passed-then-failed on "$(check_run Lint COMPLETED SUCCESS 2027-01-01T10:00:00Z)" "$(check_run Lint COMPLETED FAILURE 2027-01-01T11:00:00Z)"
pr_case pending on "$(check_run Lint IN_PROGRESS -)"
pr_case failed on "$(check_run Lint COMPLETED FAILURE)"
pr_case failed-too off "$(check_run Lint COMPLETED FAILURE)"
pr_case unreported on "$(check_run Lint COMPLETED SUCCESS)"
pr_case named on "$(check_run Lint COMPLETED FAILURE)"
pr_case draft on "$(check_run Lint COMPLETED SUCCESS)"
"#;

fn merge_gates(home: &mut Home, record: &Record) -> Result<()> {
    fs::write(home.root.join("cases"), CASES)?;
    done(home, "sed -E '/^test_[a-z0-9_]+( .*)?$/d' tests/fm-pr-merge.test.sh | cat - ../cases > tests/lab-cases.sh")?;
    let text = done(home, "unset FM_HOME FM_POLL FM_SIGNAL_GRACE; bash tests/lab-cases.sh 2>&1")?;
    let of = |name: &str| text.lines().find(|l| l.starts_with(&format!("{name}:"))).unwrap_or("").to_owned();
    let merged = |name: &str| of(name).contains("exit 0, merges asked of GitHub: 1");
    let refused = |name: &str| of(name).contains("merges asked of GitHub: 0") && !of(name).contains("exit 0");
    let list = |names: &[&str]| names.iter().map(|n| of(n)).collect::<Vec<_>>().join("\n");
    let good = ["neutral", "skipped", "failed-then-passed"];
    record.saw("c51", good.iter().all(|n| merged(n)), "Three pull requests were merged: one with a neutral check, one with a skipped check, and one whose check had failed and passed in a later run.", &list(&good));
    let bad = ["pending", "passed-then-failed"];
    record.saw(
        "c51",
        bad.iter().all(|n| refused(n)),
        "Two were refused: one with a check still running, and one whose check had passed and failed in a later run.",
        &list(&bad),
    );
    record.saw(
        "c28 c29",
        refused("failed") && refused("failed-too"),
        "A pull request with a failed check was refused, with yolo on and with yolo off.",
        &list(&["failed", "failed-too"]),
    );
    record.saw(
        "c28 c29",
        refused("unreported"),
        "A pull request was refused because a check that its branch requires had not reported.",
        &of("unreported"),
    );
    record.saw(
        "c28 c29",
        merged("named"),
        "With the failed check named in the command, the pull request was merged.",
        &of("named"),
    );
    record.saw("c29", refused("draft"), "A draft was refused, although its check had passed.", &of("draft"));
    record.saw(
        "c11 c27",
        merged("passed"),
        "The rule that the captain approves each merge is left to the agent here too: with yolo off and no approval recorded anywhere, a pull request with a passed check was merged. The case had no backlog, so no item was held either.",
        &of("passed"),
    );
    ensure!(merged("passed"), "that merge was refused after all: {text}");
    Ok(())
}

fn replaced(home: &mut Home, record: &Record) -> Result<()> {
    begin(home, "local-only")?;
    let copy = working(home, "coat", LOCAL)?;
    ready(home, "firstmate:fm-coat")?;
    // The home's setting now names a tool that is not installed, so a worker that followed it could not start.
    fs::write(home.dir.join("config/crew-harness"), "codex\n")?;
    let (code, text) = home.sh("bin/fm-control.sh coat relaunch --note 'go on'")?;
    record.saw("c18 c40", code == 0 && field(home, "coat", "harness") == "claude" && field(home, "coat", "worktree") == copy, "The home's setting for new workers was changed to another AI tool. A relaunched worker kept the tool in its record, and its copy.", &format!("config/crew-harness: codex\nexit {code}\n{text}\nharness={}", field(home, "coat", "harness")));
    ready(home, "firstmate:fm-coat")?;
    let old = agent(home, "firstmate:fm-coat").context("no worker")?;
    let now = home.state("coat.meta");
    let broken = home.root.join("bin/claude");
    done(
        home,
        &format!(
            "printf '#!/bin/sh\\nexit 1\\n' > {0}; chmod +x {0}; cp {1}/bin/fm-spawn.sh ../spawn; printf '#!/bin/sh\\nexit 1\\n' > bin/fm-spawn.sh",
            broken.display(),
            home.dir.display()
        ),
    )?;
    let (code, text) = home.sh("bin/fm-control.sh coat relaunch --note 'once more'")?;
    done(home, &format!("cp ../spawn bin/fm-spawn.sh; rm {}", broken.display()))?;
    let (kept, after) = (home.state("coat.control-relaunch.meta-prior"), home.state("coat.meta"));
    let lost: Vec<&str> = now.lines().filter(|l| !after.lines().any(|m| m == *l)).collect();
    let stopped = code != 0 && agent(home, "firstmate:fm-coat") != Some(old);
    let one = lost.len() == 1 && lost[0].starts_with("busy_gen=");
    record.saw("c50", stopped && kept == now && one, "The script that starts an agent was broken. The next relaunch stopped the old agent and then failed. It had made a copy of the task's metadata file before that: the copy still held a line that the stop takes out.", &format!("exit {code}\nthe copy equals the record before the relaunch: {}\nin the copy and no longer in the record: {lost:?}", kept == now));
    record.saw("c19", !one, "The command said that no agent was running. The task's record had lost the line that names the old agent's busy state, and the script did not put it back. The rest was as before.", &format!("{text}\ngone from the record: {lost:?}"));
    ensure!(stopped && one, "the record changed in another way: {lost:?}");

    // A secondmate with a worker of its own.
    add(home, "plain", "")?;
    let backlog = fs::read_to_string(home.dir.join("data/backlog.md"))?;
    fs::write(home.dir.join("config/secondmate-harness"), "claude\n")?;
    fs::write(home.dir.join("config/crew-harness"), "claude\n")?;
    let mate = home.root.join("mate").display().to_string();
    done(
        home,
        &format!(
            "FM_SECONDMATE_CHARTER='Keep the lab tidy.' FM_SECONDMATE_SCOPE='lab' bin/fm-home-seed.sh tidy {mate} --no-projects && bin/fm-spawn.sh tidy --secondmate"
        ),
    )?;
    ready(home, "firstmate:fm-tidy")?;
    record.saw("c43", backlog == fs::read_to_string(home.dir.join("data/backlog.md"))? && done(home, "cat data/secondmates.md")?.contains("tidy"), "A secondmate was made and started. It was written into the list of secondmates, and the backlog did not change.", &done(home, "grep '^- ' data/secondmates.md data/backlog.md")?);
    done(
        home,
        &format!(
            "git clone -q {SHED} {mate}/projects/shed && cp data/projects.md {mate}/data/ && cd {mate} && export FM_HOME={mate} && \
         bin/fm-brief.sh nail shed --mode local-only && sed -i 's/{{TASK}}/Nail it./; s/{{FIRSTMATE_SPEC}}/One nail./' data/nail/brief.md && \
         bin/fm-spawn.sh nail projects/shed {LOCAL} --harness claude"
        ),
    )?;
    let place = done(home, "tmux list-windows -a -F '#{session_name}:#{window_name}'")?;
    let nail = place.lines().find(|w| w.ends_with(":fm-nail")).context("no window for the child")?.to_owned();
    ready(home, &nail)?;
    let (child, first) = (agent(home, &nail), agent(home, "firstmate:fm-tidy"));
    let charter = fs::read_to_string(format!("{mate}/data/charter.md"))?;
    fs::write(home.dir.join("config/secondmate-harness"), "claude sonnet\n")?;
    let (code, text) = home.sh("bin/fm-control.sh tidy relaunch")?;
    let second = agent(home, "firstmate:fm-tidy");
    let same = charter == fs::read_to_string(format!("{mate}/data/charter.md"))?;
    let fits =
        code == 0 && second.is_some() && second != first && same && child.is_some() && child == agent(home, &nail);
    record.saw("c41", fits && field(home, "tidy", "model") == "sonnet", "The setting for secondmates was changed to name a model. A relaunch without a note replaced the secondmate's agent and took the new setting. Its charter was unchanged, and the worker it had started went on running.", &format!("exit {code}\n{text}\nagent before {first:?}, after {second:?}\nits worker before {child:?}, after {:?}\nmodel={}", agent(home, &nail), field(home, "tidy", "model")));

    done(home, "tmux kill-window -t firstmate:fm-tidy")?;
    let (code, text) = home.sh("bin/fm-control.sh tidy relaunch")?;
    let (again, _) = home.sh("bin/fm-spawn.sh tidy --secondmate")?;
    record.saw("c42", code != 0 && again == 0 && agent(home, "firstmate:fm-tidy").is_some(), "The secondmate's window was closed. The control script refused to relaunch it, as it does on tmux for any worker whose window is gone. The lab then ran the spawn script, and that started it again.", &format!("exit {code}\n{}\nspawn: exit {again}", said(&text)));

    let (code, text) = teardown(home, "tidy", "")?;
    record.saw(
        "c44",
        code == 1 && Path::new(&mate).exists() && agent(home, &nail) == child,
        "The secondmate was to be retired while its worker had a task. That was refused.",
        &format!("exit {code}\n{}", said(&text)),
    );
    let before = fs::read_to_string(home.dir.join("data/backlog.md"))?;
    let (code, text) = teardown(home, "tidy", "--force")?;
    let listed = done(home, "cat data/secondmates.md")?.contains("tidy");
    record.saw("c43 c44", code == 0 && !Path::new(&mate).exists() && !listed && agent(home, &nail).is_none() && before == fs::read_to_string(home.dir.join("data/backlog.md"))?, "With --force it was retired. Its worker was stopped and its home and its entry in the list were removed. The backlog did not change.", &format!("exit {code}\n{}", said(&text)));
    if let Some(child) = child {
        kill("KILL", child);
    }
    Ok(())
}
