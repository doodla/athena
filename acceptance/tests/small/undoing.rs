//! `small undo` takes out one change and only that one.

use acceptance::{Turn, World};

/// Two landed changes: the first writes `a.txt` and a line of the readme, the second does `second`.
fn two_changes(second: Turn) -> (World, String, String) {
    let w = World::new();
    w.script([
        Turn::worker()
            .write("a.txt", "one")
            .write("README.md", "A project with a.\n"),
        second,
    ]);
    let (a, b) = (w.ask("first"), w.ask("second"));
    w.run();
    w.assert_landed(&b, 2);
    (w, a, b)
}

#[test]
fn undo_removes_that_change_and_keeps_later_ones() {
    let (w, a, b) = two_changes(Turn::worker().write("b.txt", "two"));
    let (before, calls) = (w.tip(), w.all_calls().len());
    w.small(&["undo", &a]).ok();
    assert!(w.file("a.txt").is_none(), "the undone change is gone");
    assert_eq!(
        w.file("README.md").as_deref(),
        Some("A project.\n"),
        "every part of the undone change is gone"
    );
    assert_eq!(
        w.file("b.txt").as_deref(),
        Some("two"),
        "the later change is still there"
    );
    assert_eq!(
        (w.state(&a), w.state(&b)),
        ("undone".into(), "landed".into())
    );
    assert!(
        w.git(&["merge-base", "--is-ancestor", &before, &w.tip()])
            .status
            .success(),
        "undo rewrote history"
    );
    assert_eq!(w.landed_messages().len(), 3, "the undo is one commit");
    assert_eq!(
        w.all_calls().len(),
        calls,
        "no agent is involved in a clean undo"
    );

    let after = w.tip();
    w.small(&["undo", &a]).refused();
    assert_eq!(w.tip(), after, "undoing twice changes nothing");
}

#[test]
fn an_undo_that_conflicts_corrupts_nothing() {
    let (w, a, b) = two_changes(Turn::worker().write("a.txt", "one, improved"));
    let out = w.small(&["undo", &a]);
    assert!(
        [0, 1].contains(&out.code),
        "a conflict is not a bug of the engine: {} {}",
        out.code,
        out.text()
    );
    assert!(
        !out.text().trim().is_empty(),
        "the user is told that the undo was not simple"
    );
    if out.code == 1 {
        assert_eq!(
            (w.tip(), w.state(&a)),
            (
                w.public_lines(&b)[0]["commit"].as_str().unwrap().into(),
                "landed".into()
            )
        );
    }
    // Whether it needs an agent now or the user gave up, the next run must work and leave a sound branch behind.
    let next = w.ask("something else");
    w.run();
    assert_eq!(
        w.state(&next),
        "landed",
        "the system still works after an undo that conflicted\n{}",
        w.story(&next)
    );
    assert!(
        w.git(&["fsck", "--strict"]).status.success(),
        "the public repository is damaged"
    );
    for path in ["a.txt", "README.md"] {
        let text = w.file(path).unwrap_or_default();
        assert!(
            !text.contains("<<<<") && !text.contains(">>>>"),
            "conflict marks were published in {path}: {text}"
        );
    }
}

#[test]
fn only_a_landed_job_can_be_undone() {
    let w = World::new();
    let id = w.ask("not done yet");
    w.small(&["undo", &id]).refused();
    assert_eq!((w.tip(), w.state(&id)), (w.start.clone(), "queued".into()));
}
