//! The launcher keeps a broken engine from being the end, and the engine replaces itself only by one that works.

use acceptance::script::End;
use acceptance::world::{FIRST_VERSION, wait_for};
use acceptance::{Turn, World};
use std::fs;

const BROKEN: &str = "2222222222222222222222222222222222222222";

fn with_current(script: &str) -> World {
    let w = World::new();
    w.install_script(BROKEN, script);
    w.point("current", BROKEN);
    w
}

fn broken_lines(w: &World) -> usize {
    fs::read_to_string(w.home("versions/broken.jsonl"))
        .unwrap_or_default()
        .lines()
        .count()
}

/// The newest engine ends by `script`; the good one must take over, do the work, and have the breakage looked into.
#[track_caller]
fn the_good_engine_takes_over(script: &str) {
    let w = with_current(script);
    // The good engine made the ask, before the new one came.
    w.point("current", FIRST_VERSION);
    let id = w.ask("the ask");
    w.point("current", BROKEN);
    w.script([Turn::investigator("fix")
        .set("request", "mend the engine")
        .set("case", "it exits at once")]);

    w.run();
    assert_eq!(
        w.version("current"),
        FIRST_VERSION,
        "`current` points back at the good version"
    );
    assert_eq!(
        broken_lines(&w),
        1,
        "the launcher wrote down which version broke"
    );
    // "On its next run": the good engine may have taken the line up already, or takes it up now.
    w.run();
    assert_eq!(
        w.state(&id),
        "landed",
        "the user's ask is done by the good engine\n{}",
        w.story(&id)
    );
    let calls = w.calls("investigator");
    assert_eq!(calls.len(), 1, "the breakage is investigated, once");
    assert!(
        calls[0].prompt.contains(BROKEN),
        "the investigator is told which version broke: {}",
        calls[0].prompt
    );
    assert_eq!(
        w.failures().len(),
        1,
        "the breakage is a failure like any other: {:#?}",
        w.failures()
    );
    let repairs = w.asks_from("repair");
    assert_eq!(repairs.len(), 1, "the investigator's `fix` became a repair");
    assert_eq!(
        w.state(&repairs[0]),
        "landed",
        "the repair was made by the engine that works"
    );
}

#[test]
fn an_engine_that_reports_its_own_bug_is_replaced() {
    the_good_engine_takes_over("exit 70");
}

#[test]
fn an_engine_that_crashes_is_replaced() {
    the_good_engine_takes_over("kill -ABRT $$");
}

/// The new engine does not crash. It fails three attempts in the ordinary way before it has landed anything.
#[test]
fn an_engine_under_which_every_job_fails_is_replaced() {
    let w = World::new();
    w.install(
        BROKEN,
        &w.home("versions").join(FIRST_VERSION).join("small-engine"),
    );
    w.point("current", BROKEN);
    w.script([
        Turn::worker().when("the ask").stuck(),
        Turn::worker().when("the ask").stuck(),
        Turn::worker().when("the ask").stuck(),
    ]);
    let (id, other) = (w.ask("the ask"), w.ask("something unrelated"));
    w.run();
    assert_eq!(
        w.version("current"),
        FIRST_VERSION,
        "the last good engine has taken over"
    );
    assert_eq!(broken_lines(&w), 1);
    w.assert_landed(&id, 2);
    w.assert_landed(&other, 2);
    let calls = w.calls("investigator");
    assert_eq!(calls.len(), 3, "two failed attempts, and the engine");
    assert!(
        calls
            .iter()
            .any(|call| call.prompt.contains(BROKEN) && call.prompt.contains("3 attempts failed")),
        "the good engine has the other one looked into, and says what was seen"
    );
}

#[test]
fn a_program_that_cannot_even_start_is_replaced() {
    let w = World::new();
    w.install_script(BROKEN, "");
    fs::write(
        w.home("versions").join(BROKEN).join("small-engine"),
        "not a program \0\u{1}",
    )
    .unwrap();
    w.point("current", BROKEN);
    w.run();
    assert_eq!(
        w.version("current"),
        FIRST_VERSION,
        "`current` points back at the good version"
    );
}

#[test]
fn an_engine_that_merely_fails_or_is_killed_from_outside_is_not_blamed() {
    let w = with_current("exit 1");
    assert_eq!(
        w.small(&["status"]).code,
        1,
        "the launcher passes the engine's exit code on"
    );
    assert_eq!(
        (w.version("current").as_str(), broken_lines(&w)),
        (BROKEN, 0),
        "exit 1 is an answer, not a bug"
    );

    let w = with_current(": > ../started; exec sleep 600");
    let running = w.start(&["run"]);
    wait_for("the engine to start", || w.path("started").exists());
    let (engine, _) = w
        .processes()
        .into_iter()
        .find(|(_, program)| program.contains("sleep 600"))
        .unwrap();
    w.sh(&format!("kill -KILL {engine}"));
    assert_ne!(
        running.finish().code,
        0,
        "a run that was killed did not succeed"
    );
    assert_eq!(
        (w.version("current").as_str(), broken_lines(&w)),
        (BROKEN, 0),
        "somebody else killed it"
    );
}

#[test]
fn a_broken_engine_without_a_better_one_is_not_started_for_ever() {
    let w = with_current("echo x >> ../starts; exit 70");
    w.point("good", BROKEN);
    assert_eq!(
        w.small(&["run"]).code,
        70,
        "there is nothing to fall back on, and the user is told"
    );
    let starts = fs::read_to_string(w.path("starts"))
        .unwrap()
        .lines()
        .count();
    assert!(
        starts <= 2,
        "the same broken engine was started {starts} times"
    );
}

#[test]
fn a_newly_installed_engine_is_started_at_once() {
    let w = with_current(
        "if [ -e ../again ]; then echo \"second start: $*\"; else : > ../again; exit 75; fi",
    );
    let out = w.small(&["run", "--once"]).ok();
    assert!(
        out.stdout.contains("second start: run --once"),
        "75 means: start again with the same arguments: {out:?}"
    );
}

#[test]
fn a_version_is_good_once_it_has_landed_a_job() {
    let w = World::new();
    w.install_script(BROKEN, "exit 70");
    w.point("good", BROKEN);
    w.small(&["status"]).ok();
    assert_eq!(
        w.version("good"),
        BROKEN,
        "answering `status` proves nothing about an engine"
    );
    w.ask("the ask");
    w.run();
    assert_eq!(
        w.version("good"),
        FIRST_VERSION,
        "the running version has landed a real job"
    );
}

/// A repository that holds a small workspace whose engine is a stand-in, so that it builds in a moment.
fn with_engine_source() -> World {
    let member =
        |name| format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n");
    let lock = ["small", "small-engine"]
        .map(|n| format!("\n[[package]]\nname = \"{n}\"\nversion = \"0.1.0\"\n"));
    World::with(|s| {
        s.files = vec![
            (
                "Cargo.toml".into(),
                "[workspace]\nresolver = \"3\"\nmembers = [\"launcher\", \"engine\"]\n".into(),
            ),
            (
                "Cargo.lock".into(),
                format!("version = 4\n{}", lock.concat()),
            ),
            (".gitignore".into(), "/target\n".into()),
            ("launcher/Cargo.toml".into(), member("small")),
            ("launcher/src/main.rs".into(), "fn main() {}\n".into()),
            ("engine/Cargo.toml".into(), member("small-engine")),
            ("engine/src/main.rs".into(), engine_source(0)),
        ];
    })
}

fn engine_source(selftest: i32) -> String {
    format!(
        "fn main() {{
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args[0] == \"selftest\" {{ std::process::exit({selftest}); }}
    println!(\"the new engine got: {{}}\", args.join(\" \"));
}}\n"
    )
}

#[test]
fn a_landed_change_to_the_engine_is_built_tested_and_started() {
    let w = with_engine_source();
    w.script([Turn::worker().write(
        "engine/src/main.rs",
        &format!("// Better.\n{}", engine_source(0)),
    )]);
    let id = w.ask("better engine");
    let out = w.run();
    w.assert_landed(&id, 1);
    let commit = w.tip();
    assert!(
        w.version("current").starts_with(&commit[..7]),
        "`current` is the landed commit: {}",
        w.version("current")
    );
    assert_eq!(
        w.version("good"),
        FIRST_VERSION,
        "the new engine has not landed anything yet"
    );
    assert!(
        out.stdout.contains("the new engine got: run"),
        "the launcher goes on with the new engine: {out:?}"
    );
}

#[test]
fn a_new_engine_that_fails_its_selftest_is_not_installed() {
    let w = with_engine_source();
    w.script([
        Turn::worker().write("engine/src/main.rs", &engine_source(1)),
        Turn::investigator("wait").end(End::Hang),
    ]);
    w.ask("worse engine");
    let running = w.start(&["run"]);
    let investigator = w.wait_for_agent("investigator");
    assert_eq!(
        w.version("current"),
        FIRST_VERSION,
        "an engine that fails its selftest must not be used"
    );
    assert!(
        investigator.prompt.contains("selftest"),
        "the investigator is told what failed: {}",
        investigator.prompt
    );
    w.power_cut();
    running.finish();
}
