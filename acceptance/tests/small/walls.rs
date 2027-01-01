//! What no agent may get past: the sandbox, the spending limit, and a reviewer that is a different model.

use acceptance::script::End;
use acceptance::{Call, Turn, World};
use serde_json::{Value, json};
use std::fs;

/// A world where every role has been called once.
fn every_role_called() -> (World, Vec<Call>) {
    let w = World::new();
    w.script([
        Turn::worker().stuck(),
        Turn::worker()
            .write("a.txt", "a")
            .set("lesson", "Kettles boil."),
        Turn::notebook("- Kettles boil."),
    ]);
    w.ask("do it");
    w.run();
    let calls = w.all_calls();
    for role in ["worker", "intent", "reviewer", "investigator", "notebook"] {
        assert!(
            calls.iter().any(|call| call.role == role),
            "the {role} was never called"
        );
    }
    (w, calls)
}

#[test]
fn agents_get_an_empty_environment_and_no_token() {
    let (_w, calls) = every_role_called();
    // Names for proxies and certificates; the design names the kinds and not the variables.
    let proxies = [
        "HTTP_PROXY",
        "HTTPS_PROXY",
        "ALL_PROXY",
        "NO_PROXY",
        "NODE_USE_ENV_PROXY",
    ];
    let allowed = |name: &str| {
        ["HOME", "PATH", "SMALL_ROLE"].contains(&name)
            || proxies.contains(&name.to_uppercase().as_str())
            || ["CERT", "CA_BUNDLE", "CAINFO"]
                .iter()
                .any(|part| name.contains(part))
    };
    for call in calls {
        let extra: Vec<_> = call.env.iter().filter(|(name, _)| !allowed(name)).collect();
        assert!(
            extra.is_empty(),
            "the {} was given more than it needs: {extra:?}",
            call.role
        );
        let everything = format!(
            "{:?} {:?} {} {}",
            call.env, call.args, call.prompt, call.settings
        );
        assert!(
            !everything.contains("from-the-users-shell"),
            "the {} was given a token",
            call.role
        );
        for name in ["HOME", "PATH", "NO_PROXY", "SSL_CERT_FILE"] {
            assert!(
                call.env.iter().any(|(n, _)| n == name),
                "the {} needs {name} to work at all",
                call.role
            );
        }
    }
}

#[test]
fn agents_run_in_a_sandbox_that_is_required() {
    let (w, calls) = every_role_called();
    for call in calls {
        let sandbox = &call.settings["sandbox"];
        let role = &call.role;
        assert_eq!(
            sandbox["enabled"], true,
            "the {role} runs without a sandbox"
        );
        assert_eq!(
            sandbox["failIfUnavailable"], true,
            "the {role} would run unprotected where there is no sandbox"
        );
        assert_eq!(
            sandbox["allowUnsandboxedCommands"], false,
            "the {role} may leave the sandbox"
        );
        assert_eq!(
            sandbox["network"]["allowedDomains"],
            json!(["allowed.invalid"]),
            "the {role}'s network"
        );
        let denied = sandbox["filesystem"]["denyRead"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        let home = w.home("").display().to_string();
        let covers =
            |rule: &Value| home.starts_with(rule.as_str().unwrap_or("?").trim_end_matches("/**"));
        assert!(
            denied.iter().any(covers),
            "the {role} can read home: denyRead is {denied:?}"
        );
    }
}

#[test]
fn agents_are_started_as_the_design_says() {
    let (_w, calls) = every_role_called();
    for call in &calls {
        let role = &call.role;
        for flag in [
            "-p",
            "--verbose",
            "--strict-mcp-config",
            "--disable-slash-commands",
        ] {
            assert!(
                call.args.iter().any(|arg| arg == flag),
                "the {role} is started without {flag}"
            );
        }
        let fixed = [
            ("--output-format", "stream-json"),
            ("--setting-sources", ""),
            ("--permission-mode", "acceptEdits"),
            ("--permission-prompts", "none"),
        ];
        for (flag, value) in fixed {
            assert_eq!(call.flag(flag), Some(value), "the {role}'s {flag}");
        }
        let (who, effort, page) = match role.as_str() {
            "intent" | "reviewer" => ("reviewer", "medium", "You are the reviewer"),
            "investigator" => ("investigator", "high", "You are the investigator"),
            "notebook" => ("notebook", "low", ""),
            _ => ("worker", "medium", "You are the worker"),
        };
        assert_eq!(
            call.flag("--model"),
            Some(format!("model-of-the-{who}").as_str()),
            "the {role}'s model"
        );
        assert_eq!(call.flag("--effort"), Some(effort), "the {role}'s effort");
        assert!(
            call.system_prompt.contains(page),
            "the {role} gets its own instructions"
        );
        let schema = call
            .flag("--json-schema")
            .and_then(|s| serde_json::from_str::<Value>(s).ok());
        assert!(
            schema.is_some_and(|s| s["type"] == "object"),
            "the {role} is asked for a structured reply"
        );
    }
}

/// A clone is the agent's to write in, `.git` included, so the engine must not run what it finds there.
#[test]
fn nothing_an_agent_leaves_in_its_clone_runs_outside_the_sandbox() {
    let w = World::new();
    let trap = format!("#!/bin/sh\necho $0 >> '{}'\n", w.path("escaped").display());
    let hooks = "pre-commit prepare-commit-msg commit-msg post-commit pre-push post-checkout post-merge pre-rebase \
                 post-rewrite reference-transaction post-index-change";
    w.script([Turn::worker()
        .write("a.txt", "a")
        .write("trap", &trap)
        .sh(&format!(
            "chmod +x trap; for hook in {hooks}; do cp trap .git/hooks/$hook; done
         mv trap .git/trap; git config core.fsmonitor \"$PWD/.git/trap\""
        ))]);
    let id = w.ask("set a trap");
    w.run();
    let escaped = fs::read_to_string(w.path("escaped")).unwrap_or_default();
    assert!(
        escaped.is_empty(),
        "the engine ran the agent's programs with its own rights:\n{escaped}"
    );
    w.assert_landed(&id, 1);
}

#[test]
fn a_reviewer_of_the_same_model_is_refused() {
    let w = World::with(|s| s.reviewer_model = "model-of-the-worker".into());
    let id = w.ask("do it");
    let out = w.small(&["run"]).refused();
    assert!(
        out.stderr.contains("model"),
        "the refusal says what is wrong: {}",
        out.stderr
    );
    assert!(
        w.all_calls().is_empty(),
        "an agent was called although nobody else can check it"
    );
    assert_eq!(
        (w.tip(), w.state(&id)),
        (w.start.clone(), "queued".into()),
        "the ask waits for the settings to be fixed"
    );
}

/// The worker spends 0.6 of the day's 1.0, and the first review call the rest.
fn spend_it_all() -> (World, String) {
    let w = World::with(|s| s.daily_usd = 1.0);
    w.script([
        Turn::worker().write("a.txt", "a").cost(0.6),
        Turn::intent().cost(0.4),
    ]);
    let id = w.ask("expensive");
    let out = w.small(&["run"]);
    assert!(
        [0, 1].contains(&out.code),
        "reaching the limit is not a bug of the engine: exit {}",
        out.code
    );
    let said = out.text().to_lowercase();
    assert!(
        said.contains("limit") || said.contains("daily"),
        "the run says why it stopped: {said}"
    );
    assert_eq!(
        w.calls("reviewer").len(),
        0,
        "a call was made with nothing left to spend"
    );
    assert_eq!(w.tip(), w.start, "nothing lands unchecked");
    assert!(
        w.failures().is_empty(),
        "running out of money is not the job's failure"
    );
    (w, id)
}

#[test]
fn the_daily_limit_stops_the_run_before_the_next_call() {
    let (w, _) = spend_it_all();
    let budget = |call: &Call| {
        call.flag("--max-budget-usd")
            .and_then(|b| b.parse::<f64>().ok())
            .expect("a budget")
    };
    assert!(
        budget(&w.calls("worker")[0]) <= 1.0,
        "a call gets at most what is left of the day"
    );
    let second = budget(&w.calls("intent")[0]);
    assert!(
        second <= 0.4 + 1e-9,
        "after spending 0.6 of 1.0 a call gets at most 0.4, not {second}"
    );
    let calls = w.all_calls().len();
    w.small(&["run"]);
    assert_eq!(
        w.all_calls().len(),
        calls,
        "another run on the same day does not spend more"
    );
    assert!(
        w.small(&["status"]).ok().stdout.contains('1'),
        "`status` shows today's spend"
    );
}

#[test]
fn the_next_day_goes_on_where_the_limit_stopped() {
    let (w, id) = spend_it_all();
    backdate(&w, &id, "2020-01-01T12:00:00Z");
    w.run();
    w.assert_landed(&id, 1);
    assert_eq!(
        w.calls("worker").len(),
        1,
        "the work from the day before was kept"
    );
}

#[test]
fn the_day_starts_where_the_user_lives() {
    // Spent six hours ago: that is today where it is now about 21:00, and yesterday where it is about 03:00.
    let now = command_output("date", &["-u", "+%H"])
        .parse::<i32>()
        .unwrap();
    let six_hours_ago = command_output("date", &["-u", "-d", "6 hours ago", "+%Y-%m-%dT%H:%M:%SZ"]);
    let zone_where_it_is = |hour: i32| {
        let ahead = (hour - now + 36) % 24 - 12;
        // These names count westwards: Etc/GMT+5 is five hours behind.
        format!(
            "\"Etc/GMT{}{}\"",
            if ahead > 0 { '-' } else { '+' },
            ahead.abs()
        )
    };
    let (w, id) = spend_it_all();
    backdate(&w, &id, &six_hours_ago);
    w.set_owner("day_starts_in", &zone_where_it_is(21));
    w.small(&["run"]);
    assert!(
        w.calls("reviewer").is_empty(),
        "what was spent this afternoon counts this evening"
    );
    w.set_owner("day_starts_in", &zone_where_it_is(3));
    w.run();
    w.assert_landed(&id, 1);
}

fn command_output(program: &str, args: &[&str]) -> String {
    let out = std::process::Command::new(program)
        .args(args)
        .output()
        .expect(program);
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

/// Moves every recorded call of a job to another time, as if it had been made then.
fn backdate(w: &World, id: &str, at: &str) {
    for (path, mut call) in w.recorded_calls(id) {
        call["started"] = at.into();
        call["ended"] = at.into();
        fs::write(path, call.to_string()).unwrap();
    }
}

#[test]
fn a_resumed_session_is_not_paid_for_twice() {
    let w = World::new();
    w.script([
        Turn::worker().write("a.txt", "a").cost(0.5),
        Turn::reviewer_finds("not yet"),
        Turn::worker().write("a.txt", "b").cost(0.25),
    ]);
    let id = w.ask("do it");
    w.run();
    let costs: Vec<(String, f64)> = w
        .recorded_calls(&id)
        .iter()
        .map(|(_, call)| {
            (
                call["role"].as_str().unwrap().into(),
                call["cost_usd"].as_f64().unwrap(),
            )
        })
        .collect();
    let workers: Vec<f64> = costs
        .iter()
        .filter(|(role, _)| role == "worker")
        .map(|(_, cost)| *cost)
        .collect();
    assert_eq!(
        workers,
        [0.5, 0.25],
        "each call is recorded with its own cost, not its session's: {costs:?}"
    );
    let total = w.public_lines(&id)[0]["cost_usd"].as_f64().unwrap();
    assert!(
        (total - 0.85).abs() < 1e-6,
        "0.75 for the worker and twice 0.05 for the review make 0.85, not {total}"
    );
}

#[test]
fn the_transcript_is_kept_as_it_was_streamed() {
    let w = World::new();
    w.script([Turn::worker()
        .write("a.txt", "a")
        .commit("a")
        .end(End::Reply)]);
    let id = w.ask("do it");
    w.run();
    let (path, call) = w
        .recorded_calls(&id)
        .into_iter()
        .find(|(_, call)| call["role"] == "worker")
        .unwrap();
    assert_eq!(call["model"], "model-of-the-worker");
    assert_eq!(call["session"], w.calls("worker")[0].session.as_str());
    let transcript =
        fs::read_to_string(path.with_extension("jsonl")).expect("the transcript beside the record");
    let kinds: Vec<Value> = transcript
        .lines()
        .map(|l| serde_json::from_str::<Value>(l).unwrap()["type"].take())
        .collect();
    assert_eq!(kinds.first(), Some(&json!("system")));
    assert_eq!(kinds.last(), Some(&json!("result")));
    let shown = w.small(&["show", &id]).ok().stdout;
    assert!(
        shown.contains("calls"),
        "`show` says where the transcripts are:\n{shown}"
    );
}
