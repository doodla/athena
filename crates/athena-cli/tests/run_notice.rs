//! The foreground notice: every command that runs a whole job in its own process (`--foreground`, which each
//! call here passes, or `--json`) says first, on stderr, what it will do, for roughly how long, and how to
//! check on it. The detached start and its notice are tested in `detach.rs`. The built binary runs under the
//! nested marker, so the agents are the deterministic fakes.

mod common;

use athena_core::run::GoResult;
use athena_data::records::{
    AcceptedBy, AnyRecord, OutcomeState, OwnerBrief, Reference, Request, WorkItem, WorkItemKind,
};
use athena_data::roles::Ladder;
use athena_data::{JobId, RecordId};
use common::*;
use std::path::Path;
use std::process::{Command, Output, Stdio};

const ITEM: &str = "20261015-003903-khz6";
const CITED_JOB: &str = "20261010-153012-k7q2";

fn at() -> jiff::Timestamp {
    "2026-10-15T00:39:03Z".parse().unwrap()
}

fn commit(fx: &Fixture, records: &[AnyRecord], message: &str) {
    for record in records {
        write(fx.root(), &[(&record.canonical_path(), &record.to_json())]);
    }
    fx.git.run(["add", "-A"]).unwrap();
    fx.git.run(["commit", "-q", "-m", message]).unwrap();
}

fn seeded() -> Fixture {
    let fx = Fixture::new();
    let item = AnyRecord::WorkItem(Box::new(WorkItem {
        id: RecordId::parse(ITEM).unwrap(),
        at: at(),
        role: "steward".into(),
        kind: WorkItemKind::Proposal,
        key: format!("proposal:{ITEM}"),
        title: "Make readers see the cited records".into(),
        rung: Ladder::DesignDecisions,
        source: Reference::path("src/lib.rs"),
        evidence: vec![
            Reference::job(&JobId::parse(CITED_JOB).unwrap()),
            Reference::path("records/jobs"),
        ],
        brief: Some(OwnerBrief {
            question: "Should readers see the cited records?".into(),
            if_yes: "A request copies the cited content.".into(),
            if_no: "Readers stay blind to records.".into(),
            cost: "One more job.".into(),
            recommendation: "Yes: readers cannot see records otherwise.".into(),
        }),
    }));
    let cited = AnyRecord::Request(Request {
        job: JobId::parse(CITED_JOB).unwrap(),
        text: "Add the frobnicate option to the exporter.".into(),
        received_at: at(),
        channel: "cli".into(),
    });
    commit(&fx, &[item, cited], "Seed a steward proposal");
    fx
}

fn nested(root: &Path, scratch: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_athena"))
        .current_dir(root)
        .env("ATHENA_NESTED", CITED_JOB)
        .env("ATHENA_SCRATCH_DIR", scratch)
        .env_remove("CI")
        .arg("--foreground")
        .args(args)
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn job_id_of(stdout: &str) -> String {
    stdout
        .lines()
        .find_map(|l| l.strip_prefix("athena · job "))
        .and_then(|l| l.split(' ').next())
        .expect("a job id")
        .to_string()
}

/// The notice is present, once, and ahead of the run's own progress lines.
fn assert_notice(stderr: &str) {
    for needle in [
        "runs the whole job",
        "in this process, in the foreground",
        "Estimate",
        "5s typical",
        "1m at the slow end",
        "athena status",
        "kill -0 ",
    ] {
        assert!(
            stderr.contains(needle),
            "{needle:?} missing from:\n{stderr}"
        );
    }
    let pid = stderr
        .split("(pid ")
        .nth(1)
        .and_then(|r| r.split(')').next())
        .unwrap_or_else(|| panic!("no pid in:\n{stderr}"));
    assert!(
        !pid.is_empty() && pid.chars().all(|c| c.is_ascii_digit()),
        "{pid:?}"
    );
    assert_eq!(stderr.matches("runs the whole job").count(), 1, "{stderr}");
    let notice = stderr.find("runs the whole job").unwrap();
    for later in ["candidate ", "verdict", "landed"] {
        if let Some(i) = stderr.find(later) {
            assert!(notice < i, "notice after {later:?} in:\n{stderr}");
        }
    }
}

fn a_failed_job() -> (Fixture, String) {
    let fx = Fixture::new();
    // The nested fake reader of the retry keeps the one criterion it always writes ("<file> contains the
    // request"), so the original reading holds a criterion in the same words: a retry keeps what the original
    // request asked for.
    let idle = Scenario {
        reading: reading(
            &[("README.md", "modify")],
            &[("content", "The note contains the request")],
        ),
        edits: vec![],
        ..Scenario::default()
    };
    let athena = fx.athena(idle.script());
    let job = athena
        .ask("add a greeting", &Lines::default())
        .unwrap()
        .job
        .to_string();
    match athena
        .go(&job, AcceptedBy::User, &Lines::default())
        .unwrap()
    {
        GoResult::Finished(f) => assert_eq!(f.state, OutcomeState::Failed),
        other => panic!("expected a finished job, got {other:?}"),
    }
    drop(athena);
    fx.git.run(["add", "-A"]).unwrap();
    let _ = fx.git.run(["commit", "-q", "-m", "keep the records"]);
    (fx, job)
}

#[test]
fn approve_work_yes_prints_the_notice_before_the_run() {
    let fx = seeded();
    let scratch = tempfile::tempdir().unwrap();
    let out = nested(fx.root(), scratch.path(), &["approve-work", ITEM, "--yes"]);
    let stderr = text(&out.stderr);
    assert_notice(&stderr);
}

#[test]
fn retry_yes_prints_the_notice_before_the_run() {
    let (fx, failed) = a_failed_job();
    let scratch = tempfile::tempdir().unwrap();
    let out = nested(fx.root(), scratch.path(), &["retry", &failed, "--yes"]);
    assert_notice(&text(&out.stderr));
}

#[test]
fn go_prints_the_notice_before_the_run() {
    let fx = Fixture::new();
    let scratch = tempfile::tempdir().unwrap();
    let ask = nested(fx.root(), scratch.path(), &["ask", "write down a note"]);
    let job = job_id_of(&text(&ask.stdout));
    assert!(
        !text(&ask.stderr).contains("runs the whole job"),
        "ask without --yes runs nothing"
    );
    let out = nested(fx.root(), scratch.path(), &["go", &job]);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
    assert_notice(&text(&out.stderr));
}

#[test]
fn ask_yes_prints_the_notice_before_the_run() {
    let fx = Fixture::new();
    let scratch = tempfile::tempdir().unwrap();
    let out = nested(
        fx.root(),
        scratch.path(),
        &["ask", "write down a note", "--yes"],
    );
    assert_notice(&text(&out.stderr));
}

#[test]
fn json_stdout_stays_one_value_and_the_notice_goes_to_stderr() {
    let fx = Fixture::new();
    let scratch = tempfile::tempdir().unwrap();
    let ask = nested(fx.root(), scratch.path(), &["ask", "write down a note"]);
    let job = job_id_of(&text(&ask.stdout));
    let out = nested(fx.root(), scratch.path(), &["go", &job, "--json"]);
    let stdout = text(&out.stdout);
    let value: serde_json::Value = serde_json::from_str(&stdout)
        .unwrap_or_else(|e| panic!("stdout is not one JSON value ({e}):\n{stdout}"));
    assert!(value.get("job").is_some() && value.get("state").is_some());
    assert!(!stdout.contains("Estimate") && !stdout.contains("pid "));
    assert_notice(&text(&out.stderr));

    let fx = seeded();
    let scratch = tempfile::tempdir().unwrap();
    let out = nested(
        fx.root(),
        scratch.path(),
        &["approve-work", ITEM, "--yes", "--json"],
    );
    let stdout = text(&out.stdout);
    let value: serde_json::Value = serde_json::from_str(&stdout)
        .unwrap_or_else(|e| panic!("stdout is not one JSON value ({e}):\n{stdout}"));
    assert!(value.get("job").is_some() && value.get("state").is_some());
    assert!(!stdout.contains("Estimate"));
    assert_notice(&text(&out.stderr));
}

#[test]
fn an_unknown_or_closed_job_gets_no_notice_and_the_same_error() {
    let fx = Fixture::new();
    let scratch = tempfile::tempdir().unwrap();
    let out = nested(fx.root(), scratch.path(), &["go", "20200101-000000-zzzz"]);
    assert_ne!(out.status.code(), Some(0));
    assert!(!text(&out.stderr).contains("runs the whole job"));

    let ask = nested(fx.root(), scratch.path(), &["ask", "write down a note"]);
    let job = job_id_of(&text(&ask.stdout));
    let first = nested(fx.root(), scratch.path(), &["go", &job]);
    assert_eq!(first.status.code(), Some(0), "{}", text(&first.stderr));
    let again = nested(fx.root(), scratch.path(), &["go", &job]);
    let stderr = text(&again.stderr);
    assert_ne!(again.status.code(), Some(0));
    assert!(stderr.contains("already closed"), "{stderr}");
    assert!(!stderr.contains("runs the whole job"), "{stderr}");
}
