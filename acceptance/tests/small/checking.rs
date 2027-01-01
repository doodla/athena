//! Two checks, tests and a blind review, and what happens when either says no.

use acceptance::script::End;
use acceptance::{Turn, World};
use serde_json::json;

#[test]
fn the_reviewer_says_what_it_expects_before_it_sees_any_sign_of_the_change() {
    let w = World::new();
    std::fs::write(w.path("user/talk.txt"), "We spoke about the blue kettle.").unwrap();
    w.script([marked_worker()]);
    let id = w.ask_with("do what we said", &["--context", "talk.txt"]);
    w.run();
    w.assert_landed(&id, 2); // the second commit is the further ask the worker split off

    let first = &w.calls("intent")[0];
    assert!(
        first.prompt.contains("do what we said"),
        "the first review call contains the request"
    );
    assert!(
        first.prompt.contains("the blue kettle"),
        "the first review call contains the context"
    );
    let told = first.everything_it_was_told();
    for (mark, place) in MARKS
        .iter()
        .chain(&[("zebra-file", "file name"), ("zebra-text", "content")])
    {
        assert!(
            !told.contains(mark),
            "the first review call must not show the worker's {place}:\n{told}"
        );
    }
    assert!(
        !first.files.iter().any(|file| file.starts_with("zebra")),
        "the change is already in the clone"
    );
}

#[test]
fn the_reviewer_gets_the_change_but_never_the_workers_words_about_it() {
    let w = World::new();
    w.script([marked_worker()]);
    let id = w.ask("do it");
    w.run();
    w.assert_landed(&id, 2); // the second commit is the further ask the worker split off

    let (first, second) = (&w.calls("intent")[0], &w.calls("reviewer")[0]);
    assert_eq!(
        second.resumed(),
        Some(first.session.as_str()),
        "both review calls are one session"
    );
    assert!(
        second.files.contains(&"zebra-file.txt".to_owned()),
        "the change is applied in the reviewer's clone"
    );
    assert!(
        second.prompt.contains(&w.start),
        "the reviewer is told the base commit to compare with"
    );
    let told = second.everything_it_was_told();
    for (mark, place) in MARKS {
        assert!(
            !told.contains(mark),
            "the reviewer must never see the worker's {place}:\n{told}"
        );
    }
    let worker = &w.calls("worker")[0];
    assert!(
        worker.cwd != second.cwd,
        "the reviewer works in a clone the worker never touched"
    );
    assert!(
        !told.contains(&worker.session),
        "the reviewer must not learn the worker's session"
    );
}

/// Every place where a worker explains itself, each with a mark that can be looked for.
const MARKS: [(&str, &str); 8] = [
    ("mark-understood", "understanding"),
    ("mark-tell", "way to tell"),
    ("mark-summary", "summary"),
    ("mark-title", "title"),
    ("mark-unsure", "doubts"),
    ("mark-next", "further asks"),
    ("mark-lesson", "lesson"),
    ("mark-commit", "commit messages"),
];

fn marked_worker() -> Turn {
    Turn::worker()
        .write("zebra-file.txt", "zebra-text")
        .commit("mark-commit because of my reasons")
        .set("understood", "mark-understood")
        .set("how_to_tell", "mark-tell")
        .set("summary", "mark-summary")
        .set("title", "mark-title")
        .set("unsure", "mark-unsure")
        .set("next", vec!["mark-next"])
        .set("lesson", "mark-lesson")
}

#[test]
fn nothing_the_reviewer_writes_is_kept() {
    let w = World::new();
    w.script([
        Turn::worker().write("good.txt", "good"),
        Turn::reviewer()
            .write("scratch.txt", "mine")
            .write("good.txt", "spoilt")
            .commit("The reviewer's own"),
    ]);
    let id = w.ask("something good");
    w.run();
    w.assert_landed(&id, 1);
    assert_eq!(
        w.file("good.txt").as_deref(),
        Some("good"),
        "the reviewer's edit landed"
    );
    assert!(
        w.file("scratch.txt").is_none(),
        "the reviewer's file landed"
    );
}

/// The review says no once; the worker must be told `told` and the fixed change must land, one round later.
#[track_caller]
fn a_review_sends_the_job_back(review: Turn, told: &str) {
    let w = World::new();
    w.script([
        Turn::worker().write("a.txt", "wrong").commit("a"),
        Turn::worker().write("a.txt", "right"),
        Turn::worker().when("nothing wrong").write("b.txt", "b"),
        review,
    ]);
    let sent_back = w.ask("write a");
    let straight = w.ask("nothing wrong with this one");
    w.run();
    w.assert_landed(&sent_back, 2);
    assert_eq!(
        w.file("a.txt").as_deref(),
        Some("right"),
        "what lands is the change after the fix"
    );
    assert!(w.failures().is_empty(), "a round is not a failure");

    let workers = w.calls("worker");
    assert_eq!(
        workers[1].resumed(),
        Some(workers[0].session.as_str()),
        "the worker's own session goes on"
    );
    assert!(
        workers[1].prompt.contains(told),
        "the worker is told the problem: {}",
        workers[1].prompt
    );
    let reviews = w.calls("reviewer");
    assert!(
        reviews[0].session != reviews[1].session,
        "a new review is a new session"
    );
    let second = [&w.calls("intent")[1].prompt, &reviews[1].prompt].map(|p| p.contains(told));
    assert!(
        second.contains(&true),
        "a new review is told what the earlier one found"
    );

    let rounds = |id| w.public_lines(id)[0]["rounds"].as_i64().unwrap();
    assert_eq!(
        rounds(&sent_back),
        rounds(&straight) + 1,
        "being sent back once is one more round"
    );
}

#[test]
fn a_failed_review_goes_back_to_the_worker_and_then_lands() {
    a_review_sends_the_job_back(
        Turn::reviewer_finds("the kettle is red"),
        "the kettle is red",
    );
}

#[test]
fn a_pass_that_lists_a_problem_is_a_fail() {
    a_review_sends_the_job_back(
        Turn::reviewer().set(
            "problems",
            json!([{"what": "the kettle is red", "evidence": "I looked"}]),
        ),
        "the kettle is red",
    );
}

#[test]
fn a_pass_for_something_they_did_not_mean_is_a_fail() {
    a_review_sends_the_job_back(
        Turn::reviewer()
            .set("is_what_they_meant", false)
            .set("evidence", "they meant the teapot"),
        "they meant the teapot",
    );
}

#[test]
fn failed_tests_go_back_to_the_worker_with_their_output() {
    let w = World::new();
    w.script([
        Turn::worker()
            .write("a.txt", "a")
            .write("BROKEN", "assertion kaput-9313\n"),
        Turn::worker().sh("rm BROKEN"),
    ]);
    let id = w.ask("write a");
    w.run();
    w.assert_landed(&id, 1);
    assert!(
        w.file("BROKEN").is_none(),
        "a change that fails its tests must not land"
    );
    let told = &w.calls("worker")[1].prompt;
    assert!(
        told.contains("kaput-9313"),
        "the worker gets the output of the failed tests: {told}"
    );
}

#[test]
fn too_many_rounds_are_a_failure_and_nothing_lands() {
    let w = World::with(|s| s.rounds = 2);
    w.script([
        Turn::reviewer_finds("still wrong").forever(),
        Turn::investigator("wait").end(End::Hang),
    ]);
    w.ask("hopeless");
    let running = w.start(&["run"]);
    let investigator = w.wait_for_agent("investigator");
    w.power_cut();
    running.finish();
    assert_eq!(
        w.calls("worker").len(),
        3,
        "`rounds` is how often the worker may fix things: one try and two fixes"
    );
    assert_eq!(w.tip(), w.start, "a change that never passed must not land");
    assert!(
        investigator.prompt.contains("still wrong"),
        "the investigator is told what the checks found"
    );
}
