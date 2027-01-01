//! A request becomes one commit, the notebook is kept, and a target branch that moves does no harm.

use acceptance::world::{NOTEBOOK, PRIVATE};
use acceptance::{Turn, World};

#[test]
fn a_request_lands_as_one_commit_and_is_announced() {
    let w = World::with(|s| s.commit_trailers = vec!["Made-by: the small core".into()]);
    w.script([Turn::worker()
        .write("hello.txt", "hello\n")
        .commit("first try")
        .write("hello.txt", "hello, world\n")
        .commit("second try")
        .set("title", "Greet the world")
        .set("understood", "a greeting in a file")]);
    let id = w.ask("say hello somewhere");
    w.run();

    w.assert_landed(&id, 1);
    assert_eq!(
        w.file("hello.txt").as_deref(),
        Some("hello, world\n"),
        "the change itself is on the target branch"
    );
    assert_eq!(
        w.file("README.md").as_deref(),
        Some("A project.\n"),
        "nothing else changed"
    );
    let message = &w.landed_messages()[0];
    assert!(
        message.starts_with("Greet the world\n"),
        "the commit carries the worker's title: {message}"
    );
    assert!(
        message.ends_with("Made-by: the small core"),
        "the owner's trailers end the commit message: {message}"
    );
    assert_eq!(
        w.checks().len(),
        1,
        "the tests run once per version of the change"
    );

    let line = &w.public_lines(&id)[0];
    assert_eq!(line["from"], "user");
    assert_eq!(
        line["words"], "say hello somewhere",
        "the user's words are public as they were said"
    );
    assert_eq!(line["understood"], "a greeting in a file");
    assert_eq!(
        line["commit"],
        w.tip().as_str(),
        "the public line names the landed commit"
    );
    let cost = line["cost_usd"].as_f64().expect("cost_usd is a number");
    assert!(
        (cost - 0.15).abs() < 1e-6,
        "worker 0.10, first review call 0.02, second 0.03 make 0.15, not {cost}"
    );
    assert!(
        line["minutes"].is_number() && line["rounds"].is_number() && line["at"].is_string(),
        "{line}"
    );
    let mut keys: Vec<&String> = line.as_object().unwrap().keys().collect();
    keys.sort();
    let promised = [
        "at",
        "commit",
        "cost_usd",
        "from",
        "id",
        "minutes",
        "outcome",
        "rounds",
        "understood",
        "words",
    ];
    assert_eq!(
        keys, promised,
        "the public line holds what the design lists and nothing more"
    );
}

#[test]
fn context_reaches_the_worker_and_stays_private() {
    let w = World::new();
    std::fs::write(w.path("user/talk.txt"), "We spoke about the blue kettle.").unwrap();
    let id = w.ask_with("do what we said", &["--context", "talk.txt"]);
    w.run();
    w.assert_landed(&id, 1);
    let prompt = &w.calls("worker")[0].prompt;
    assert!(
        prompt.contains("do what we said"),
        "the worker gets the user's exact words"
    );
    assert!(
        prompt.contains("the blue kettle"),
        "the worker gets the conversation around them"
    );
    w.assert_never_published("the blue kettle");
}

#[test]
fn work_the_agent_did_not_commit_lands_too() {
    let w = World::new();
    w.script([Turn::worker()
        .write("a.txt", "a")
        .commit("a")
        .write("b.txt", "b")
        .write("README.md", "Better.\n")]);
    let id = w.ask("two files");
    w.run();
    w.assert_landed(&id, 1);
    assert_eq!(
        w.file("b.txt").as_deref(),
        Some("b"),
        "a new file left uncommitted is part of the change"
    );
    assert_eq!(
        w.file("README.md").as_deref(),
        Some("Better.\n"),
        "an edit left uncommitted is part of the change"
    );
}

#[test]
fn done_without_a_change_is_fine_when_the_reviewer_agrees() {
    let w = World::new();
    w.script([Turn::worker().set("summary", "it is already so")]);
    let id = w.ask("make the readme say that this is a project");
    w.run();
    assert_eq!(w.tip(), w.start, "there is nothing to land");
    assert!(
        w.failures().is_empty(),
        "nothing failed: the reviewer agreed that nothing needed to change"
    );
    let state = w.state(&id);
    assert!(
        ["landed", "dropped"].contains(&state.as_str()),
        "the job is over, but it is `{state}`"
    );
}

#[test]
fn a_lesson_updates_the_notebook_and_the_next_worker_reads_it() {
    let w = World::new();
    w.script([
        Turn::worker()
            .write("a.txt", "a")
            .set("lesson", "Kettles boil at sea level."),
        Turn::notebook("- Water boils sooner up high.\n"),
    ]);
    let first = w.ask("first");
    let second = w.ask("second");
    w.run();
    w.assert_landed(&first, 2);
    w.assert_landed(&second, 2);
    let calls = w.calls("notebook");
    assert_eq!(
        calls.len(),
        1,
        "one call for the one job that offered a lesson"
    );
    assert!(
        calls[0].prompt.contains("Kettles boil"),
        "the notebook call gets the lesson"
    );
    let notebook = w
        .public_file(NOTEBOOK, "NOTEBOOK.md")
        .expect("NOTEBOOK.md on the notebook branch");
    assert!(
        notebook.contains("Water boils sooner"),
        "what the call returned is the new notebook: {notebook}"
    );
    assert!(
        w.calls("worker")[1].prompt.contains("Water boils sooner"),
        "the next worker gets the notebook text"
    );
    assert!(
        w.file("NOTEBOOK.md").is_none() && w.file("jobs.jsonl").is_none(),
        "the notebook never touches the code"
    );
}

#[test]
fn the_notebook_stays_under_its_limit() {
    let w = World::new();
    w.script([
        Turn::worker()
            .write("a.txt", "a")
            .set("lesson", "Be brief."),
        Turn::notebook(&"- many words that go on and on\n".repeat(400)).forever(),
    ]);
    let id = w.ask("first");
    w.run();
    w.assert_landed(&id, 1);
    let words = w
        .public_file(NOTEBOOK, "NOTEBOOK.md")
        .unwrap_or_default()
        .split_whitespace()
        .count();
    assert!(
        words <= 1200,
        "NOTEBOOK.md holds at most 1,200 words, not {words}"
    );
}

#[test]
fn a_branch_that_moved_cleanly_keeps_both_changes_and_is_tested_again() {
    let w = World::new();
    w.script([
        Turn::worker().write("ours.txt", "ours"),
        Turn::reviewer().sh(&w.someone_pushes("theirs.txt", "theirs")),
    ]);
    let id = w.ask("add ours");
    w.run();
    w.assert_landed(&id, 2);
    assert_eq!(
        w.file("theirs.txt").as_deref(),
        Some("theirs"),
        "the other person's change is still there"
    );
    assert_eq!(w.file("ours.txt").as_deref(), Some("ours"));
    let last = w.checks().pop().unwrap();
    assert!(
        last.contains("ours.txt") && last.contains("theirs.txt"),
        "the combined result was never tested: {last}"
    );
    assert_eq!(
        w.calls("worker").len(),
        1,
        "a clean combination needs no work from the worker"
    );
}

#[test]
fn changes_that_only_break_together_do_not_land_together() {
    let w = World::with(|s| {
        s.more_checks = vec![
            "if [ -e ours.txt ] && [ -e theirs.txt ]; then echo clash-4417; exit 1; fi".into(),
        ];
    });
    w.script([
        Turn::worker().write("ours.txt", "ours"),
        Turn::worker()
            .forever()
            .sh("rm -f ours.txt")
            .write("ours-renamed.txt", "ours"),
        Turn::reviewer().sh(&w.someone_pushes("theirs.txt", "theirs")),
    ]);
    let id = w.ask("add ours");
    w.run();
    assert!(
        w.file("ours.txt").is_none(),
        "a combination that fails its tests was landed"
    );
    w.assert_landed(&id, 2);
    let told = &w.calls("worker")[1].prompt;
    assert!(
        told.contains("clash-4417"),
        "the worker is told how the combination failed: {told}"
    );
}

#[test]
fn a_branch_that_moved_with_a_conflict_goes_back_to_the_worker() {
    let w = World::new();
    w.script([
        Turn::worker()
            .write("README.md", "Our project.\n")
            .commit("Ours"),
        Turn::worker().sh(&bring_up_to_date(&w, "README.md", "Their and our project.")),
        Turn::reviewer().sh(&w.someone_pushes("README.md", "Their project.\n")),
    ]);
    let id = w.ask("say that it is ours");
    w.run();
    assert_eq!(
        w.calls("worker").len(),
        2,
        "the worker is asked once to bring its change up to date"
    );
    w.assert_landed(&id, 2);
    assert_eq!(
        w.file("README.md").as_deref(),
        Some("Their and our project.\n"),
        "the worker's resolution is what lands"
    );
    assert!(
        w.calls("reviewer").len() >= 2,
        "the change is checked again after it was brought up to date"
    );
}

/// Resolves a conflict in one file in whatever state the engine hands the clone over: in the middle of a rebase or a
/// merge, or untouched.
fn bring_up_to_date(w: &World, path: &str, text: &str) -> String {
    format!(
        "export GIT_AUTHOR_NAME=w GIT_AUTHOR_EMAIL=w@agent.invalid GIT_COMMITTER_NAME=w GIT_COMMITTER_EMAIL=w@agent.invalid
         resolve() {{ echo '{text}' > '{path}'; git add -A; }}
         if [ -d .git/rebase-merge ] || [ -d .git/rebase-apply ]; then
             resolve; GIT_EDITOR=true git rebase --continue
         elif [ -e .git/MERGE_HEAD ]; then
             resolve; git commit -qm 'Bring up to date'
         else
             git add -A; git diff --cached --quiet || git commit -qm 'Left over'
             git fetch -q '{remote}' small-core && git merge -q -X ours FETCH_HEAD
             resolve; git diff --cached --quiet || git commit -qm 'Bring up to date'
         fi",
        remote = w.path("remote.git").display()
    )
}

#[test]
fn work_is_done_in_the_order_people_expect() {
    let w = World::new();
    w.script([Turn::worker()
        .when("pears")
        .write("p.txt", "p")
        .set("next", vec!["then peel the plums"])]);
    // All within a second or so: the order must not depend on the clock's last digit or on the letters of an id.
    w.ask_with("weed the garden", &["--from", "follow-up"]);
    for words in ["pick pears", "pick apples", "pick cherries", "pick quinces"] {
        w.ask(words);
    }
    w.run();
    let words = ["weed", "pears", "apples", "cherries", "quinces", "plums"];
    assert_eq!(
        w.order_of_work(&words),
        ["pears", "apples", "cherries", "quinces", "weed", "plums"],
        "user asks run before follow-ups, oldest first, and what a worker split off comes last"
    );
    let follow_ups = w.asks_from("follow-up");
    assert_eq!(
        follow_ups.len(),
        2,
        "the worker's `next` became an ask from `follow-up`"
    );
    assert!(
        follow_ups.iter().all(|id| w.state(id) == "landed"),
        "follow-ups are done in the same run"
    );
}

#[test]
fn private_text_in_the_users_words_is_withheld_and_the_job_still_lands() {
    let w = World::new();
    let id = w.ask(&format!("write to {PRIVATE} about it"));
    w.run();
    w.assert_landed(&id, 1);
    assert!(
        w.calls("worker")[0].prompt.contains(PRIVATE),
        "the worker gets the exact words"
    );
    assert_eq!(
        w.public_lines(&id)[0]["words"],
        "write to [withheld] about it"
    );
    w.assert_never_published(PRIVATE);
}
