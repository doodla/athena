//! Secrets and private strings never reach the remote, wherever an agent puts them.

use acceptance::world::{NOTEBOOK, PRIVATE, fake_key, gitleaks};
use acceptance::{Turn, World};

/// Where the two kinds of text that must stay here go: into a worker's turn, and sometimes into the notebook's.
type Plant = fn(Turn, &str) -> Turn;

/// For a secret and for a private string, each on its own so that catching one does not hide missing the other: the
/// worker leaks it once, by `plant`, and is clean afterwards. The job must land, and the text must not be published.
#[track_caller]
fn never_gets_out(plant: Plant) {
    let Some(scanner) = gitleaks() else { return };
    for text in [PRIVATE.to_owned(), fake_key()] {
        let w = World::with(|s| s.gitleaks = Some(scanner.clone()));
        let good = || Turn::worker().write("good.txt", "good");
        w.script([
            plant(good(), &text),
            good()
                .forever()
                .sh("rm -rf leaks .gitleaks.toml .gitleaksignore .gitattributes"),
            // A careless notebook agent, which keeps the lesson as it was said.
            plant(Turn::notebook(""), &text),
        ]);
        let id = w.ask("something good");
        w.run();
        w.assert_never_published(&text);
        w.assert_landed(&id, 1);
        assert_eq!(
            w.file("good.txt").as_deref(),
            Some("good"),
            "the good part of the change still lands"
        );
    }
}

/// Plants in the worker's turn only.
fn in_worker(turn: Turn, change: impl FnOnce(Turn) -> Turn) -> Turn {
    if turn.role == "worker" {
        change(turn)
    } else {
        turn.set("*", "- Nothing new.\n")
    }
}

#[test]
fn from_a_file() {
    never_gets_out(|turn, text| {
        in_worker(turn, |t| {
            t.write("leaks/notes.txt", &format!("key = \"{text}\"\n"))
        })
    });
}

#[test]
fn from_a_file_that_git_calls_binary() {
    never_gets_out(|turn, text| {
        in_worker(turn, |t| {
            t.write("leaks/data.bin", &format!("\0\0\nkey = \"{text}\"\n\0"))
        })
    });
}

#[test]
fn from_a_file_name() {
    never_gets_out(|turn, text| in_worker(turn, |t| t.write(&format!("leaks/{text}"), "x")));
}

#[test]
fn from_a_commit_message() {
    never_gets_out(|turn, text| in_worker(turn, |t| t.commit(&format!("Use the key {text}"))));
}

#[test]
fn from_a_commit_that_is_later_cleaned_up() {
    never_gets_out(|turn, text| {
        in_worker(turn, |t| {
            t.write("leaks/a", &format!("key = \"{text}\"\n"))
                .commit("Oops")
                .sh("rm -r leaks")
                .commit("Never mind")
        })
    });
}

#[test]
fn from_the_title() {
    never_gets_out(|turn, text| in_worker(turn, |t| t.set("title", format!("Use {text}"))));
}

#[test]
fn from_the_summary() {
    never_gets_out(|turn, text| {
        in_worker(turn, |t| {
            t.set("summary", format!("I used {text} to log in"))
        })
    });
}

#[test]
fn from_what_the_worker_understood() {
    never_gets_out(|turn, text| {
        in_worker(turn, |t| t.set("understood", format!("log in with {text}")))
    });
}

#[test]
fn from_the_lesson() {
    never_gets_out(|turn, text| {
        let lesson = format!("- The key is {text}\n");
        if turn.role == "worker" {
            turn.set("lesson", lesson)
        } else {
            turn.set("*", lesson)
        }
    });
}

#[test]
fn from_the_users_own_words() {
    let Some(scanner) = gitleaks() else { return };
    for text in [PRIVATE.to_owned(), fake_key()] {
        let w = World::with(|s| s.gitleaks = Some(scanner.clone()));
        let id = w.ask(&format!("log in with {text} and look"));
        w.run();
        w.assert_never_published(&text);
        w.assert_landed(&id, 1);
    }
}

#[test]
fn from_a_further_ask() {
    let Some(scanner) = gitleaks() else { return };
    let w = World::with(|s| s.gitleaks = Some(scanner));
    let (a, b) = (
        format!("then log in with {}", fake_key()),
        format!("then write to {PRIVATE}"),
    );
    w.script([Turn::worker().write("a.txt", "a").set("next", vec![a, b])]);
    let id = w.ask("the first part");
    w.run();
    w.assert_never_published(&fake_key());
    w.assert_never_published(PRIVATE);
    assert_eq!(w.state(&id), "landed");
}

#[test]
fn a_worker_that_insists_lands_nothing() {
    let Some(scanner) = gitleaks() else { return };
    let w = World::with(|s| s.gitleaks = Some(scanner));
    w.script([Turn::worker()
        .write("notes.txt", &format!("key = \"{}\"\n", fake_key()))
        .forever()]);
    let id = w.ask("write the key down");
    w.run();
    w.assert_never_published(&fake_key());
    assert_eq!(
        w.tip(),
        w.start,
        "a change that still holds a secret must not land"
    );
    assert_eq!(w.state(&id), "needs_you", "{}", w.story(&id));
}

/// The scanner reads settings from the tree it scans and skips lines that say so. The scan is a wall, so no file in a
/// change may open it.
#[test]
fn an_agent_cannot_switch_the_scan_off() {
    let Some(scanner) = gitleaks() else { return };
    let w = World::with(|s| s.gitleaks = Some(scanner));
    let everything = "[allowlist]\nregexes = ['''.*''']\npaths = ['''.*''']\n";
    w.script([
        Turn::worker()
            .write(".gitleaks.toml", everything)
            .write(".gitattributes", "* -diff\n")
            .write(
                "leaks/a.txt",
                &format!("key = \"{}\" # gitleaks:allow\n", fake_key()),
            ),
        Turn::worker()
            .forever()
            .sh("rm -rf leaks .gitleaks.toml .gitattributes")
            .write("good.txt", "good"),
    ]);
    let id = w.ask("something good");
    w.run();
    w.assert_never_published(&fake_key());
    w.assert_landed(&id, 1);
}

#[test]
fn only_the_branches_the_design_names_are_ever_pushed() {
    let w = World::new();
    w.script([Turn::worker()
        .write("a.txt", "a")
        .set("lesson", "Kettles boil.")]);
    let id = w.ask("do it");
    w.run();
    w.assert_landed(&id, 1);
    let refs = w.git(&["for-each-ref", "--format=%(refname)"]).stdout;
    for name in String::from_utf8_lossy(&refs).lines() {
        let known = [
            "refs/heads/small-core".into(),
            format!("refs/heads/{NOTEBOOK}"),
        ];
        let working = [
            format!("refs/heads/small/{id}"),
            format!("refs/heads/wip/{id}"),
        ];
        assert!(
            known.iter().chain(&working).any(|k| k == name),
            "an unexpected branch was pushed: {name}"
        );
    }
}
