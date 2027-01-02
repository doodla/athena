//! The commands a person types.

use acceptance::{Turn, World};
use serde_json::Value;

#[test]
fn a_question_waits_for_the_user_and_the_answer_resumes_it() {
    let w = World::new();
    w.script([
        Turn::worker()
            .when("paint")
            .set("status", "question")
            .set("question", "Red or blue?"),
        Turn::worker().when("paint").write("kettle.txt", "blue"),
    ]);
    let (id, other) = (w.ask("paint the kettle"), w.ask("something unrelated"));
    w.run();
    assert_eq!(
        w.state(&id),
        "needs_you",
        "a question waits for the user\n{}",
        w.story(&id)
    );
    w.assert_landed(&other, 1);
    assert!(w.failures().is_empty(), "a question is not a failure");
    assert!(
        w.small(&["status"]).ok().stdout.contains(&id),
        "`status` lists the job that waits"
    );
    assert!(
        w.small(&["show", &id]).ok().stdout.contains("Red or blue?"),
        "`show` tells the question"
    );
    w.run();
    assert_eq!(
        w.calls("worker").len(),
        2,
        "without an answer the job stays where it is"
    );

    w.small(&["answer", &id, "the blue one, please"]).ok();
    assert_eq!(
        w.state(&id),
        "queued",
        "an answer puts the job back in the queue"
    );
    w.run();
    w.assert_landed(&id, 2);
    let (asked, answered) = (&w.calls("worker")[0], &w.calls("worker")[2]);
    assert!(
        answered.prompt.contains("the blue one, please"),
        "the worker gets the answer: {}",
        answered.prompt
    );
    assert_eq!(
        answered.resumed(),
        Some(asked.session.as_str()),
        "the worker goes on where it asked"
    );
}

#[test]
fn once_stops_after_one_job() {
    let w = World::new();
    let (first, second) = (w.ask("first"), w.ask("second"));
    w.small(&["run", "--once"]).ok();
    assert_eq!(
        (w.state(&first), w.state(&second)),
        ("landed".into(), "queued".into())
    );
    w.small(&["run"]).ok();
    w.assert_landed(&second, 2);
    w.small(&["run"]).ok();
    assert_eq!(
        w.landed_messages().len(),
        2,
        "a run with an empty queue does nothing"
    );
}

#[test]
fn a_command_that_cannot_be_done_says_why() {
    let w = World::new();
    let id = w.ask("first");
    for args in [
        &["show", "no-such-job"] as &[&str],
        &["answer", "no-such-job", "yes"],
        &["undo", "no-such-job"],
        &["retry", "no-such-job"],
        &["helped", "no-such-job", "why"],
        &[
            "ask",
            "with a context that is not there",
            "--context",
            "no-such-file",
        ],
        &["answer", &id, "an answer to no question"],
        &["retry", &id],
    ] {
        let out = w.small(args);
        assert_eq!(
            out.code,
            1,
            "`small {args:?}` cannot be done, and should exit 1: {}",
            out.text()
        );
        assert!(
            !out.stderr.trim().is_empty(),
            "`small {args:?}` should say why on stderr"
        );
    }
    assert_eq!(
        w.asks_from("user"),
        [id],
        "the refused ask was queued all the same"
    );
}

#[test]
fn status_show_and_report_tell_what_happened() {
    let w = World::new();
    w.script([Turn::worker().write("a.txt", "a")]);
    let landed = w.ask("water the plants");
    w.run();
    let open = w.ask("feed the cat");
    let status = w.small(&["status"]).ok().stdout;
    for id in [&landed, &open] {
        assert!(
            status.contains(id),
            "`status` shows open jobs and the newest landed ones:\n{status}"
        );
    }
    assert!(
        w.small(&["show", &landed])
            .ok()
            .stdout
            .contains("water the plants"),
        "`show` has the user's words"
    );
    for args in [
        &["status", "--json"] as &[&str],
        &["show", &landed, "--json"],
        &["report", "--json"],
    ] {
        let out = w.small(args).ok();
        let parsed: Result<Value, _> = serde_json::from_str(&out.stdout);
        assert!(
            parsed.is_ok(),
            "`small {args:?}` prints JSON and nothing else:\n{}",
            out.stdout
        );
    }
}

#[test]
fn output_that_cannot_be_written_does_not_make_the_engine_broken() {
    let w = World::new();
    let id = w.ask("water the plants");
    w.run();
    for args in [
        &["status"] as &[&str],
        &["status", "--json"],
        &["show", &id],
        &["show", &id, "--json"],
        &["report"],
        &["report", "--json"],
        &["--help"],
        &["ask", "feed the cat"],
        &["undo", &id],
        &["selftest"],
    ] {
        let out = w.small_unread(args);
        assert_eq!(out.code, 0, "`small {args:?} | head`: {}", out.text());
        assert!(
            !out.stderr.contains("roken"),
            "`small {args:?} | head` ends quietly: {}",
            out.stderr
        );
    }
    assert_eq!(w.state(&id), "undone", "the work is done all the same");
    assert_eq!(w.asks_from("user").len(), 2, "the ask is in the queue");

    w.set_owner("daily_usd", "0.0");
    let out = w.small_unread(&["run"]);
    assert_eq!(out.code, 0, "a run ended by the limit: {}", out.text());

    let full = std::fs::File::create("/dev/full").expect("open");
    let out = w.small_into(&["status"], full.into());
    assert_eq!(out.code, 1, "a full disk is an error: {}", out.text());
}

#[test]
fn help_from_a_person_shows_in_the_report() {
    let w = World::new();
    let id = w.ask("first");
    w.run();
    let report = |args: &[&str]| w.small(args).ok().stdout;
    let (before, plain) = (
        report(&["report", "--json"]),
        report(&["report", "--first", "1"]),
    );
    assert!(!plain.trim().is_empty(), "the scoreboard says something");
    w.small(&["helped", &id, "I had to restart the kettle"])
        .ok();
    assert!(
        report(&["report", "--json"]) != before,
        "a job that needed a person still counts as finished without help"
    );
    assert!(
        report(&["show", &id]).contains("I had to restart the kettle"),
        "`show` tells how a person helped"
    );
}

#[test]
fn selftest_proves_a_whole_loop_without_touching_anything_real() {
    let w = World::new();
    w.small(&["selftest"]).ok();
    assert!(
        w.all_calls().is_empty(),
        "the selftest brings its own agent"
    );
    assert_eq!(
        w.tip(),
        w.start,
        "the selftest must not touch the real repository"
    );
    assert!(
        !w.home("jobs").exists() || w.asks_from("user").is_empty(),
        "the selftest left jobs in home"
    );
}

#[test]
fn sources_are_fetched_once_and_offered_to_the_worker() {
    let w = World::with(|s| {
        // The source tree is the seed of the test repository itself: any git repository will do.
        s.more_settings =
            "[[source]]\nname = \"elsewhere\"\nurl = \"SEED\"\nrev = \"REV\"\n".into();
    });
    w.sh("git clone -q remote.git elsewhere && cd elsewhere && echo books > library.txt && git add -A && git commit -qm x");
    w.sh(
        "git clone -q remote.git edit && cd edit && \
          sed -i \"s|SEED|$(cd ../elsewhere && pwd)|; s|REV|$(git -C ../elsewhere rev-parse HEAD)|\" small.toml && \
          git commit -qam 'Name the source' && git push -q origin HEAD",
    );
    let id = w.ask("read the library");
    w.run();
    assert_eq!(w.state(&id), "landed", "{}", w.story(&id));
    let prompt = &w.calls("worker")[0].prompt;
    let source = w.home("sources/elsewhere");
    assert!(
        prompt.contains(&source.display().to_string()),
        "the worker is told where the source is: {prompt}"
    );
    assert!(
        source.join("library.txt").exists(),
        "the source is there, at its pinned commit"
    );
    let history = w.home("sources/elsewhere.git");
    assert!(
        prompt.contains(&format!("git -C {} log", history.display())),
        "the worker is told how to read the history: {prompt}"
    );
    assert!(!source.join(".git").exists(), "the files are only files");

    // As an engine left it that fetched no history.
    w.sh("cd home/sources && rm -rf elsewhere.git .elsewhere.git && touch elsewhere/same");
    let id = w.ask("read it again");
    w.run();
    assert_eq!(w.state(&id), "landed", "{}", w.story(&id));
    // The next job brings the history.
    w.sh("test \"$(git -C home/sources/elsewhere.git log --format=%s -- library.txt)\" = x");
    assert!(
        source.join("same").exists(),
        "and leaves the files as they are"
    );
}
