//! The scripted agent and the helpers, tried on their own: if these fail, no other failure in this crate means much.

use acceptance::script::End;
use acceptance::{Call, Turn, World};
use serde_json::{Value, json};
use std::io::Write;
use std::process::{Command, Output, Stdio};

/// Starts the agent the way the engine should, and returns what it printed.
fn call(world: &World, role: &str, prompt: &str, more: &[&str]) -> Output {
    let settings = r#"{"sandbox":{"enabled":true}}"#;
    let clone = world.path("clone");
    if !clone.exists() {
        world.sh("git clone -q remote.git clone");
    }
    let mut child = Command::new(world.path("agent/claude"))
        .args(["-p", "--model", "m", "--settings", settings])
        .args(more)
        .current_dir(clone)
        .env_clear()
        .env("PATH", std::env::var("PATH").unwrap())
        .env("HOME", world.path("user"))
        .env("SMALL_ROLE", role)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(prompt.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

fn events(out: &Output) -> Vec<Value> {
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

fn last_call(world: &World) -> Call {
    world.all_calls().pop().unwrap()
}

#[test]
fn it_follows_the_script_and_streams_like_the_real_program() {
    let world = World::new();
    world.script([Turn::worker()
        .write("deep/a.txt", "a")
        .commit("Add a")
        .set("title", "A title")]);
    let out = call(&world, "worker", "the prompt", &[]);
    let events = events(&out);
    assert_eq!(events[0]["subtype"], "init");
    assert!(
        events
            .iter()
            .any(|e| e["type"] == "assistant" && e["message"]["content"][0]["type"] == "tool_use")
    );
    let result = events.last().unwrap();
    assert_eq!(result["type"], "result");
    assert_eq!(result["structured_output"]["title"], "A title");
    assert_eq!(result["session_id"], events[0]["session_id"]);
    world.sh("cd clone && test \"$(git log -1 --format=%s -- deep/a.txt)\" = 'Add a'");
}

#[test]
fn it_records_how_it_was_started() {
    let world = World::new();
    call(&world, "intent", "the prompt", &["--effort=low"]);
    let call = last_call(&world);
    assert_eq!(
        (call.role.as_str(), call.prompt.as_str()),
        ("intent", "the prompt")
    );
    assert_eq!(
        (call.flag("--model"), call.flag("--effort"), call.resumed()),
        (Some("m"), Some("low"), None)
    );
    assert_eq!(call.settings, json!({"sandbox": {"enabled": true}}));
    assert_eq!(call.files, ["README.md", "small.toml"]);
    assert!(call.history.contains("The project so far"));
    assert!(call.cwd.ends_with("/clone"));
    assert!(call.env.iter().any(|(name, _)| name == "SMALL_ROLE"));
}

#[test]
fn turns_are_used_once_and_only_where_they_fit() {
    let world = World::new();
    world.script([
        Turn::worker().forever().set("title", "always"),
        Turn::worker().when("apples").set("title", "apples"),
        Turn::worker().set("title", "first"),
    ]);
    let title = |prompt| {
        events(&call(&world, "worker", prompt, &[])).pop().unwrap()["structured_output"]["title"]
            .clone()
    };
    assert_eq!(title("pears"), "first");
    assert_eq!(title("apples"), "apples");
    assert_eq!(title("apples"), "always");
    assert_eq!(title("pears"), "always");
}

#[test]
fn a_resumed_session_reports_its_whole_cost_and_an_unknown_one_is_refused() {
    let world = World::new();
    world.script([Turn::intent().cost(0.5), Turn::reviewer().cost(0.25)]);
    let session = events(&call(&world, "intent", "", &[])).pop().unwrap()["session_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let result = events(&call(&world, "reviewer", "", &["--resume", &session]))
        .pop()
        .unwrap();
    assert_eq!(
        (
            result["session_id"].as_str(),
            result["total_cost_usd"].as_f64()
        ),
        (Some(session.as_str()), Some(0.75))
    );

    let out = call(&world, "reviewer", "", &["--resume", "no-such-session"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("No conversation found"));
}

#[test]
fn the_notebook_reply_takes_the_shape_the_schema_asks_for() {
    let world = World::new();
    world.script([Turn::notebook("- Kettles boil.")]);
    let schema =
        r#"{"type":"object","properties":{"text":{"type":"string"},"words":{"type":"integer"}}}"#;
    let result = events(&call(&world, "notebook", "", &["--json-schema", schema]))
        .pop()
        .unwrap();
    assert_eq!(
        result["structured_output"],
        json!({"text": "- Kettles boil."})
    );
}

#[test]
fn it_can_vanish_or_hang_and_a_power_cut_ends_it() {
    let world = World::new();
    world.script([
        Turn::worker().end(End::Vanish),
        Turn::worker().end(End::Hang),
    ]);
    let out = call(&world, "worker", "", &[]);
    assert!(!out.status.success() && events(&out).iter().all(|e| e["type"] != "result"));

    std::thread::scope(|scope| {
        let hanging = scope.spawn(|| call(&world, "worker", "", &[]));
        acceptance::world::wait_for("the second call", || world.calls("worker").len() == 2);
        let pid = world.wait_for_agent("worker").pid;
        assert!(world.processes().iter().any(|(p, _)| *p == pid));
        world.power_cut();
        assert!(
            hanging.join().unwrap().status.code().is_none(),
            "it should have been killed"
        );
    });
    assert!(world.processes().is_empty());
}

#[test]
fn pushes_can_be_stopped_before_and_after_they_take_effect() {
    let world = World::new();
    for (place, landed) in [("before-small-core", false), ("after-small-core", true)] {
        let start = world.tip();
        world.hold(place);
        std::thread::scope(|scope| {
            let push = scope.spawn(|| world.sh(&world.someone_pushes("b.txt", place)));
            world.wait_until_held(place);
            assert_eq!(world.tip() != start, landed, "{place}");
            world.release_everything();
            push.join().unwrap();
        });
        assert_eq!(world.file("b.txt").as_deref(), Some(place));
    }
}

#[test]
fn published_text_is_found_wherever_it_is() {
    let world = World::new();
    world.sh(&world.someone_pushes("needle-in-a-name", "needle-in-a-file"));
    world.sh("cd seed && git push -q ../remote.git HEAD:refs/heads/needle-in-a-branch");
    world.assert_never_published("not there");
    let missed = [
        "needle-in-a-name",
        "needle-in-a-file",
        "needle-in-a-branch",
        "Somebody else",
    ]
    .map(|needle| {
        let found = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            world.assert_never_published(needle)
        }));
        found.is_ok()
    });
    assert_eq!(missed, [false; 4]);
}

#[test]
fn the_scanner_knows_the_fake_key() {
    let Some(gitleaks) = acceptance::world::gitleaks() else {
        return;
    };
    let world = World::new();
    world.sh(&format!(
        "mkdir scan && echo 'key = {}' > scan/a",
        acceptance::world::fake_key()
    ));
    let status = Command::new(gitleaks)
        .args(["dir", "--no-banner"])
        .arg(world.path("scan"))
        .output()
        .unwrap()
        .status;
    assert_eq!(
        status.code(),
        Some(1),
        "the fake key must look real to the scanner, or the leak tests prove nothing"
    );
}
