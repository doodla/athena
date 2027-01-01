//! A failed job is investigated at once, and each of the five answers does what the design says and nothing else.

use acceptance::script::End;
use acceptance::{Turn, World};

/// The world most of these tests start from: the worker gets stuck on the first try at "the ask", and the next try
/// works. Another ask is already waiting.
fn stuck_once() -> (World, String, String) {
    let w = World::new();
    w.script([Turn::worker()
        .when("the ask")
        .write("half.txt", "half")
        .commit("half")
        .stuck()]);
    let (id, other) = (w.ask("the ask"), w.ask("something unrelated"));
    (w, id, other)
}

const ALL: [&str; 3] = ["the ask", "something unrelated", "the repair"];

fn repair(answer: &str) -> Turn {
    Turn::investigator(answer)
        .set("request", "the repair")
        .set("case", "case-5150: kettle is cold")
        .set("expect", "the kettle is warm")
}

#[test]
fn a_failure_is_investigated_with_everything_known_about_it() {
    let (w, id, _) = stuck_once();
    w.script([
        Turn::worker().when("the ask").stuck(),
        Turn::investigator("wait")
            .set("what", "first-what")
            .set("cause", "first-cause"),
    ]);
    w.run();
    let calls = w.calls("investigator");
    assert_eq!(
        calls.len(),
        2,
        "every failure of a user's ask is investigated"
    );
    assert!(
        calls[0].files.contains(&"half.txt".to_owned()),
        "the investigator has a copy of the failed clone"
    );
    assert!(
        calls[0].cwd != w.calls("worker")[0].cwd,
        "it works in a copy, not in the failed clone itself"
    );
    assert!(
        calls[0].prompt.contains(&id),
        "it is told which job failed, and so where its directory is"
    );
    for text in ["first-what", "first-cause"] {
        assert!(
            calls[1].prompt.contains(text),
            "it is given the earlier failures; `{text}` is missing"
        );
    }
}

#[test]
fn wait_records_the_failure_and_tries_once_more() {
    let (w, id, other) = stuck_once();
    w.script([Turn::investigator("wait")
        .set("what", "it gave up")
        .set("cause", "unknown yet")
        .set("expect", "nothing")]);
    w.run();
    w.assert_landed(&id, 2);
    w.assert_landed(&other, 2);
    assert!(w.asks_from("repair").is_empty(), "`wait` changes nothing");
    let failures = w.failures();
    assert_eq!(failures.len(), 1, "one line per failure: {failures:#?}");
    for (key, value) in [
        ("job", id.as_str()),
        ("answer", "wait"),
        ("what", "it gave up"),
        ("cause", "unknown yet"),
        ("expect", "nothing"),
    ] {
        assert_eq!(failures[0][key], value, "failures.jsonl records `{key}`");
    }
}

#[test]
fn retry_runs_the_ask_again_with_the_guidance() {
    let (w, id, _) = stuck_once();
    w.script([Turn::investigator("retry").set("guidance", "use the blue kettle")]);
    w.run();
    w.assert_landed(&id, 2);
    assert!(w.asks_from("repair").is_empty(), "`retry` makes no repair");
    let again = w
        .calls("worker")
        .into_iter()
        .filter(|call| call.prompt.contains("the ask"))
        .nth(1)
        .unwrap();
    assert!(
        again.prompt.contains("use the blue kettle"),
        "the next attempt gets the guidance: {}",
        again.prompt
    );
}

/// `remove` and `fix` differ in what the investigator asks for, not in what the system does.
#[track_caller]
fn a_repair_goes_first(answer: &str) {
    let (w, id, other) = stuck_once();
    w.script([repair(answer)]);
    w.run();
    assert_eq!(
        w.order_of_work(&ALL),
        ["the ask", "the repair", "the ask", "something unrelated"],
        "the repair runs ahead of everything else, then the original ask runs again"
    );
    let repairs = w.asks_from("repair");
    assert_eq!(repairs.len(), 1, "one repair was asked for");
    for job in [&repairs[0], &id, &other] {
        w.assert_landed(job, 3);
    }
    let case = "case-5150: kettle is cold";
    let ask = w.ask_file(&repairs[0]);
    assert_eq!(
        (ask["words"].as_str(), ask["failing_case"].as_str()),
        (Some("the repair"), Some(case))
    );
    assert!(
        w.calls("worker")[1].prompt.contains(case),
        "the repair's worker is given the failing case"
    );
    assert!(
        w.calls("reviewer")[0].prompt.contains(case),
        "the repair's reviewer is given the failing case"
    );
    let failure = &w.failures()[0];
    assert_eq!(failure["answer"], answer);
    assert_eq!(
        failure["repair_job"],
        repairs[0].as_str(),
        "the failure names the repair made for it: {failure}"
    );
    assert_eq!(
        w.public_lines(&repairs[0])[0]["from"],
        "repair",
        "the public record tells repairs from user asks"
    );
}

#[test]
fn fix_runs_a_repair_first_and_then_the_ask_again() {
    a_repair_goes_first("fix");
}

#[test]
fn remove_runs_a_repair_first_and_then_the_ask_again() {
    a_repair_goes_first("remove");
}

#[test]
fn undo_takes_the_named_repair_out_and_runs_the_ask_again() {
    let (w, first, _) = stuck_once();
    w.script([
        repair("fix"),
        Turn::worker().when("the repair").write("repair.txt", "r"),
    ]);
    w.run();
    assert!(w.file("repair.txt").is_some(), "the repair landed");
    let repair = w.asks_from("repair").remove(0);

    let again = w.ask("a later ask");
    w.script([
        Turn::worker().when("a later ask").stuck(),
        Turn::investigator("undo").set("undo", repair.as_str()),
    ]);
    w.run();
    let told = &w.calls("investigator")[1].prompt;
    assert!(
        told.contains(&repair),
        "the investigator can only name a repair it was told about: {told}"
    );
    assert_eq!(
        w.state(&repair),
        "undone",
        "the repair the investigator named is undone\n{}",
        w.story(&again)
    );
    assert!(
        w.file("repair.txt").is_none(),
        "the repair's change is gone from the target branch"
    );
    assert_eq!(
        w.state(&first),
        "landed",
        "nothing but the repair was undone"
    );
    assert_eq!(
        w.state(&again),
        "landed",
        "the failed ask ran again after the undo\n{}",
        w.story(&again)
    );
    assert_eq!(
        w.landed_messages().len(),
        5,
        "three changes, one undo, one more change"
    );
}

#[test]
fn undo_can_only_name_a_repair() {
    let w = World::new();
    w.script([Turn::worker().write("users.txt", "wanted")]);
    let wanted = w.ask("what the user wanted");
    w.run();
    w.script([
        Turn::worker().stuck(),
        Turn::investigator("undo").set("undo", wanted.as_str()),
    ]);
    w.ask("a later ask");
    w.run();
    assert_eq!(
        w.file("users.txt").as_deref(),
        Some("wanted"),
        "an agent took out something the user had asked for"
    );
    assert_eq!(w.state(&wanted), "landed");
}

#[test]
fn three_failed_attempts_end_with_the_user() {
    let w = World::new();
    w.script([
        Turn::worker().when("the ask").forever().stuck(),
        Turn::investigator("retry")
            .forever()
            .set("what", "the kettle is missing"),
    ]);
    let (id, other) = (w.ask("the ask"), w.ask("something unrelated"));
    w.run();
    assert_eq!(w.state(&id), "needs_you", "{}", w.story(&id));
    let attempts = w
        .order_of_work(&ALL)
        .into_iter()
        .filter(|words| *words == "the ask")
        .count();
    assert_eq!(
        attempts, 3,
        "three attempts at the same ask, then it is the user's turn"
    );
    w.assert_landed(&other, 1);
    let told = w.small(&["show", &id]).ok().stdout;
    assert!(
        told.contains("the kettle is missing"),
        "`show` tells plainly what was tried:\n{told}"
    );

    w.script([Turn::worker().when("the ask").write("a.txt", "a")]);
    w.small(&["retry", &id]).ok();
    assert_eq!(
        w.state(&id),
        "queued",
        "`retry` puts the job back in the queue"
    );
    w.run();
    w.assert_landed(&id, 2);
}

/// No repair ever works, and `about_repairs` is what the investigator says about every one that failed.
#[track_caller]
fn a_failing_repair_ends(about_repairs: Turn, most_investigations: usize) {
    let (w, id, other) = stuck_once();
    w.script([
        Turn::worker().when("the repair").forever().stuck(),
        repair("fix"),
        about_repairs.forever(),
    ]);
    w.run();
    assert_eq!(
        w.state(&id),
        "landed",
        "the original ask runs again without its repair\n{}",
        w.story(&id)
    );
    assert_eq!(w.state(&other), "landed", "the rest of the queue goes on");
    let repairs = w.asks_from("repair");
    assert!(
        repairs.iter().any(|id| w.state(id) == "needs_you"),
        "the repair that failed is now the user's"
    );
    assert!(
        repairs.len() <= 2,
        "a failed repair started {} repairs",
        repairs.len()
    );
    let investigations = w.calls("investigator").len();
    assert!(
        investigations <= most_investigations,
        "a failed repair is investigated at most once, but there were {investigations} investigations in all"
    );
}

#[test]
fn a_failing_repair_does_not_start_repairs_without_end() {
    // One for the ask, one for its repair, and one more if that led to a repair of the repair.
    a_failing_repair_ends(repair("fix"), 3);
}

#[test]
fn a_failing_repair_is_not_investigated_again_and_again() {
    a_failing_repair_ends(Turn::investigator("retry"), 2);
}

#[test]
fn an_agent_that_exits_without_a_result_does_not_end_the_job() {
    let w = World::new();
    w.script([Turn::worker()
        .write("a.txt", "a")
        .commit("a")
        .end(End::Vanish)]);
    let id = w.ask("the ask");
    w.run();
    w.assert_landed(&id, 1);
}
