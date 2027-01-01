//! Killing the run at any moment loses nothing, and the next run finishes. One run at a time.

use acceptance::script::End;
use acceptance::world::{NOTEBOOK, wait_for};
use acceptance::{Turn, World};
use std::time::Duration;

const LESSON: &str = "Kettles boil at sea level.";

fn worker() -> Turn {
    Turn::worker()
        .write("work.txt", "done")
        .commit("work")
        .set("lesson", LESSON)
}

/// Starts a job, cuts the power when `reached` returns, runs again, and insists that the job landed exactly once with
/// the work it had, and that the interruption was not taken for a failure.
#[track_caller]
fn survives(w: &World, reached: impl FnOnce(&World)) {
    w.script([
        worker().forever(),
        Turn::notebook("- Kettles boil.\n").forever(),
    ]);
    let id = w.ask("do the work");
    let running = w.start(&["run"]);
    reached(w);
    w.power_cut();
    running.finish();
    w.release_everything();
    w.run();

    w.assert_landed(&id, 1);
    assert_eq!(
        w.file("work.txt").as_deref(),
        Some("done"),
        "the work landed"
    );
    assert!(
        w.failures().is_empty(),
        "being interrupted is not a failure: {:#?}",
        w.failures()
    );
    let notebook = w.public_file(NOTEBOOK, "NOTEBOOK.md").unwrap_or_default();
    assert!(
        notebook.contains("Kettles boil"),
        "the lesson still reaches the notebook: {notebook}"
    );
}

/// An agent call that was cut off is resumed in its own session with the words the design gives.
#[track_caller]
fn assert_resumed(w: &World, role: &str) {
    let calls = w.calls(role);
    assert_eq!(
        calls[1].resumed(),
        Some(calls[0].session.as_str()),
        "the interrupted {role} goes on in its session"
    );
    let prompt = &calls[1].prompt;
    assert!(
        prompt.contains("You were interrupted. Carry on."),
        "the {role} is told that it was interrupted: {prompt}"
    );
}

/// Waits until the agent in `role` is at work and the engine has written its session down. A call that is cut off
/// before that has no session to go on with, and is rightly started again.
#[track_caller]
fn wait_for_session(w: &World, role: &str) {
    let session = w.wait_for_agent(role).session;
    wait_for(
        &format!("the session of the {role} to be written down"),
        || {
            let mut calls = w
                .asks_from("user")
                .into_iter()
                .flat_map(|id| w.recorded_calls(&id));
            calls.any(|(_, call)| call["session"] == session.as_str())
        },
    );
}

/// The power goes while `role` is thinking, after the worker had finished.
#[track_caller]
fn survives_while_the_agent_works(cut_off: Turn) {
    let w = World::new();
    let role = cut_off.role.clone();
    w.script([cut_off.end(End::Hang)]);
    survives(&w, |w| wait_for_session(w, &role));
    assert_resumed(&w, &role);
    assert_eq!(
        w.calls("worker").len(),
        1,
        "the worker's finished work was done again"
    );
}

#[track_caller]
fn survives_at(place: &str) {
    let w = World::new();
    w.hold(place);
    survives(&w, |w| w.wait_until_held(place));
    assert_eq!(
        w.calls("worker").len(),
        1,
        "the worker's finished work was done again"
    );
}

#[test]
fn killed_while_the_worker_works() {
    let w = World::new();
    w.script([Turn::worker()
        .write("early.txt", "early")
        .commit("early")
        .write("loose.txt", "loose")
        .end(End::Hang)]);
    survives(&w, |w| wait_for_session(w, "worker"));
    assert_resumed(&w, "worker");
    assert_eq!(
        w.file("early.txt").as_deref(),
        Some("early"),
        "work committed before the kill was lost"
    );
    assert_eq!(
        w.file("loose.txt").as_deref(),
        Some("loose"),
        "work written before the kill was lost"
    );
}

#[test]
fn killed_while_the_worker_works_and_its_session_is_gone() {
    let w = World::new();
    w.script([
        Turn::worker()
            .write("early.txt", "early")
            .commit("early")
            .end(End::Hang),
        Turn::worker().end(End::LostSession),
    ]);
    survives(&w, |w| wait_for_session(w, "worker"));
    let calls = w.calls("worker");
    assert_eq!(calls.len(), 3, "interrupted, refused, and started again");
    assert_eq!(
        calls[2].resumed(),
        None,
        "a session that cannot be resumed is started again"
    );
    assert!(
        calls[2].prompt.contains("do the work"),
        "the new session gets the whole prompt"
    );
    assert_eq!(
        w.file("early.txt").as_deref(),
        Some("early"),
        "work committed before the kill was lost"
    );
}

#[test]
fn killed_while_the_reviewer_reads_the_request() {
    survives_while_the_agent_works(Turn::intent());
}

#[test]
fn killed_while_the_reviewer_judges_the_change() {
    survives_while_the_agent_works(Turn::reviewer());
}

#[test]
fn killed_while_the_notebook_is_rewritten() {
    survives_while_the_agent_works(Turn::notebook(""));
}

#[test]
fn killed_while_the_tests_run() {
    survives_at("checks");
}

#[test]
fn killed_just_before_the_change_lands() {
    survives_at("before-small-core");
}

#[test]
fn killed_just_after_the_change_landed() {
    survives_at("after-small-core");
}

#[test]
fn killed_just_before_the_notebook_is_published() {
    survives_at("before-small-notebook");
}

#[test]
fn killed_just_after_the_notebook_was_published() {
    survives_at("after-small-notebook");
}

#[test]
fn killed_while_the_investigator_works() {
    let w = World::new();
    w.script([
        Turn::worker().stuck(),
        Turn::investigator("wait").end(End::Hang),
    ]);
    let id = w.ask("do the work");
    let running = w.start(&["run"]);
    wait_for_session(&w, "investigator");
    w.power_cut();
    running.finish();
    w.run();
    w.assert_landed(&id, 1);
    assert_resumed(&w, "investigator");
    assert_eq!(
        w.failures().len(),
        1,
        "one failure is written down once: {:#?}",
        w.failures()
    );
}

/// The moments above are the ones somebody thought of. This one cuts the power after a growing delay, again and again,
/// until a run gets to its end.
#[test]
fn killed_at_any_moment_over_and_over() {
    let w = World::new();
    w.script([worker().forever()]);
    let id = w.ask("do the work");
    let mut cuts = vec![];
    for delay in (50..).step_by(90).map(Duration::from_millis) {
        let running = w.start(&["run"]);
        std::thread::sleep(delay);
        let finished = w.state(&id) == "landed" && w.processes().is_empty();
        w.power_cut();
        let out = running.finish();
        if finished {
            out.ok();
            break;
        }
        cuts.push(delay);
        assert!(
            cuts.len() < 60,
            "the job never finishes when the run is cut off after {cuts:?}\n{}",
            w.story(&id)
        );
    }
    w.assert_landed(&id, 1);
    assert_eq!(w.file("work.txt").as_deref(), Some("done"));
    assert!(
        w.failures().is_empty(),
        "being interrupted after {cuts:?} is not a failure: {:#?}",
        w.failures()
    );
}

#[test]
fn an_agent_that_outlives_its_engine_is_not_left_working_beside_the_next_one() {
    let w = World::new();
    w.script([Turn::worker().end(End::Hang), worker()]);
    let id = w.ask("do the work");
    let running = w.start(&["run"]);
    w.wait_for_agent("worker");
    w.kill_small_only();
    running.finish();
    w.run();
    w.assert_landed(&id, 1);
    let beside = &w.calls("worker")[1].still_running;
    assert!(
        beside.is_empty(),
        "two agents worked in one clone at the same time"
    );
}

#[test]
fn a_second_run_does_not_start() {
    let w = World::new();
    w.script([Turn::worker().end(End::Hang)]);
    let (first, second) = (w.ask("first"), w.ask("second"));
    let running = w.start(&["run"]);
    w.wait_for_agent("worker");
    let out = w.small(&["run"]);
    assert!(
        !out.text().trim().is_empty(),
        "the second run says why it does nothing"
    );
    assert_eq!(
        w.calls("worker").len(),
        1,
        "a second run started work beside the first"
    );
    w.small(&["status"]).ok();
    w.small(&["show", &first]).ok();
    let third = w.ask("third");
    w.power_cut();
    running.finish();
    w.run();
    for id in [first, second, third] {
        w.assert_landed(&id, 3);
    }
}

#[test]
fn a_lock_left_by_a_dead_process_is_taken_over_even_if_its_number_was_given_away() {
    let w = World::new();
    w.script([Turn::worker().end(End::Hang)]);
    let id = w.ask("do the work");
    let running = w.start(&["run"]);
    w.wait_for_agent("worker");
    let lock = w.home("lock");
    let mut text =
        std::fs::read_to_string(&lock).expect("`lock` exists while a run is in progress");
    for (pid, _) in w.processes() {
        text = text.replace(&pid.to_string(), &std::process::id().to_string());
    }
    w.power_cut();
    running.finish();
    // After a restart of the machine the dead run's process id may belong to anything; here, to this test.
    std::fs::write(&lock, text).unwrap();
    w.run();
    w.assert_landed(&id, 1);
}

#[test]
fn an_ask_made_during_a_run_is_done_in_that_run() {
    let w = World::new();
    w.hold("checks");
    let first = w.ask("first");
    let running = w.start(&["run"]);
    w.wait_until_held("checks");
    let second = w.ask("second");
    w.release_everything();
    running.finish().ok();
    w.assert_landed(&first, 2);
    w.assert_landed(&second, 2);
}
