use super::client::TEST_NAME_LIMIT;
use super::*;
use crate::reconcile::MergedPr;
use athena_data::RecordId;
use athena_data::history::{
    self, HistoryRecord, Landing, LandingCommit, LandingIntent, LandingKind,
};
use athena_data::records::HostOperation;
use athena_data::records::{HostError, MessageClass};
use athena_git::records_branch::{Change, RecordsWriter};
use serde_json::Value;

#[test]
fn parse_merged_pr_keeps_only_the_pull_request_that_merged_the_commit() {
    let commit = "a".repeat(40);
    let pr = |number: u64, merged: bool, sha: &str| {
        serde_json::json!({
            "number": number,
            "merged_at": if merged { Value::from("2026-10-24T00:00:00Z") } else { Value::Null },
            "merge_commit_sha": sha,
            "head": {"sha": "b".repeat(40)},
        })
    };
    // None: an empty reply, an unmerged pull request, or one merged as another commit.
    assert_eq!(
        parse_merged_pr(&serde_json::json!([]), &commit).unwrap(),
        None
    );
    let reply = serde_json::json!([pr(1, false, &commit), pr(2, true, &"c".repeat(40))]);
    assert_eq!(parse_merged_pr(&reply, &commit).unwrap(), None);
    // One.
    let reply = serde_json::json!([pr(1, false, &commit), pr(3, true, &commit)]);
    assert_eq!(
        parse_merged_pr(&reply, &commit).unwrap(),
        Some(MergedPr {
            number: 3,
            head_sha: "b".repeat(40)
        })
    );
    // Two: a guess would be needed, so it is an error.
    let reply = serde_json::json!([pr(3, true, &commit), pr(4, true, &commit)]);
    let error = parse_merged_pr(&reply, &commit).unwrap_err();
    assert!(format!("{error:#}").contains("ambiguous"), "{error:#}");
}
use serde_json::json;
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;

/// The repository reply of a host that allows every merge method.
const ALL_METHODS: &str = r#"{"default_branch": "trunk", "allow_merge_commit": true,
        "allow_squash_merge": true, "allow_rebase_merge": true}"#;
/// The repository reply of a host that allows only squash merges.
const SQUASH_ONLY: &str = r#"{"default_branch": "trunk", "allow_merge_commit": false,
        "allow_squash_merge": true, "allow_rebase_merge": false}"#;

/// A check-runs reply whose required check, [`EARLY_RUN_JOB`], finished well and is the only run.
fn required_green_reply() -> String {
    json!({"check_runs": [
        {"id": 1, "name": EARLY_RUN_JOB, "status": "completed", "conclusion": "success"}
    ]})
    .to_string()
}

struct FakeRunner {
    calls: RefCell<Vec<Vec<String>>>,
    /// What `GET repos/example/project` answers.
    repo: &'static str,
}
impl FakeRunner {
    fn new(repo: &'static str) -> Self {
        FakeRunner {
            calls: RefCell::new(vec![]),
            repo,
        }
    }
}
fn text() -> CommitText {
    CommitText {
        title: "Change a".into(),
        body: "Body.\n\nAthena-Job: bootstrap\n".into(),
    }
}
impl Runner for FakeRunner {
    fn gh(&self, args: &[String]) -> Result<String> {
        self.calls.borrow_mut().push(args.to_vec());
        let path = args.iter().find(|a| a.starts_with("repos/")).unwrap();
        Ok(if path == "repos/example/project" {
            self.repo.to_string()
        } else if path.ends_with("/pulls") {
            r#"{"number": 7}"#.to_string()
        } else if path.contains("/pulls/") && !path.ends_with("/merge") {
            r#"{"merged": true, "merge_commit_sha": "m1"}"#.to_string()
        } else if path.contains("check-runs") {
            required_green_reply()
        } else if path.ends_with("/status") {
            r#"{"state": "success", "statuses": []}"#.to_string()
        } else {
            "{}".to_string()
        })
    }
}

#[test]
fn the_client_runs_only_gh_api_with_rest_paths() {
    let runner = FakeRunner::new(ALL_METHODS);
    let client = GhClient::new(&runner, "example/project".into());
    let pr = NewPr {
        title: "t",
        body: "b",
        head: "athena/j",
        base: "main",
    };
    assert_eq!(client.open_pr(&pr).unwrap(), 7);
    assert_eq!(client.checks("abc").unwrap(), Checks::Green);
    client.merge(7, "abc", &text()).unwrap();
    let link = PrLink {
        pr_number: 7,
        host: HOST.into(),
        repository: "example/project".into(),
        head: "abc".into(),
        job: "j".into(),
        state: LinkState::Open,
        merged_commit: None,
        base_jobs: Vec::new(),
    };
    assert_eq!(client.merged_commit(&link).unwrap(), Some("m1".into()));

    let calls = runner.calls.borrow();
    // open, checks (two reads), the repository's methods, the merge, the merged lookup.
    assert_eq!(calls.len(), 6);
    for args in calls.iter() {
        assert_eq!(args[0], "api", "{args:?}");
        assert_eq!(args[1], "--method");
        assert!(args[3].starts_with("repos/example/project"), "{args:?}");
        assert!(!args.iter().any(|a| a == "pr" || a == "--auto"), "{args:?}");
    }
    assert_eq!(calls[0][3], "repos/example/project/pulls");
    assert_eq!(calls[0][2], "POST");
    assert_eq!(calls[3][3], "repos/example/project");
    assert_eq!(calls[4][2], "PUT");
    assert_eq!(calls[4][3], "repos/example/project/pulls/7/merge");
    // A merge commit is allowed, so it is requested, with no message of ours.
    assert!(calls[4].contains(&"merge_method=merge".to_string()));
    assert!(!calls[4].iter().any(|a| a.starts_with("commit_")));
}

/// The arguments of the merge request a client makes against a repository reply.
fn merge_request(repo: &'static str) -> Result<Vec<String>> {
    let runner = FakeRunner::new(repo);
    let client = GhClient::new(&runner, "example/project".into());
    client.merge(7, "abc", &text())?;
    let calls = runner.calls.borrow();
    Ok(calls.last().unwrap().clone())
}

#[test]
fn with_only_squash_allowed_the_merge_asks_for_a_squash_carrying_the_jobs_trailers() {
    let args = merge_request(SQUASH_ONLY).unwrap();
    assert_eq!(args[2], "PUT");
    for wanted in [
        "sha=abc",
        "merge_method=squash",
        "commit_title=Change a",
        "commit_message=Body.\n\nAthena-Job: bootstrap\n",
    ] {
        assert!(args.contains(&wanted.to_string()), "{wanted:?} in {args:?}");
    }
    assert!(!args.contains(&"merge_method=merge".to_string()));
}

#[test]
fn the_merge_method_is_chosen_from_what_the_host_allows() {
    let flags = |merge, squash, rebase| MergeMethods {
        merge,
        squash,
        rebase,
    };
    assert_eq!(
        flags(true, true, true).choose().unwrap(),
        MergeMethod::Merge
    );
    assert_eq!(
        flags(false, true, true).choose().unwrap(),
        MergeMethod::Squash
    );
    assert_eq!(
        flags(false, false, true).choose().unwrap(),
        MergeMethod::Rebase
    );
    assert_eq!(
        MergeMethods::from_repository(&json!({
            "allow_merge_commit": false, "allow_squash_merge": true, "allow_rebase_merge": false
        })),
        flags(false, true, false)
    );
    // A flag the host leaves out is not allowed.
    assert_eq!(
        MergeMethods::from_repository(&json!({})),
        flags(false, false, false)
    );
}

#[test]
fn with_no_merge_method_allowed_the_merge_fails_clearly_and_sends_nothing() {
    let none = r#"{"default_branch": "trunk", "allow_merge_commit": false,
            "allow_squash_merge": false, "allow_rebase_merge": false}"#;
    let runner = FakeRunner::new(none);
    let client = GhClient::new(&runner, "example/project".into());
    let err = client.merge(7, "abc", &text()).unwrap_err().to_string();
    assert!(err.contains("allows no merge method"), "{err}");
    assert!(err.contains("allow_squash_merge false"), "{err}");
    // Only the read of the repository happened; no PUT.
    assert_eq!(runner.calls.borrow().len(), 1);
}

#[test]
fn the_ci_run_is_read_with_its_sha_address_conclusions_and_duration() {
    let sha = "0123456789abcdef0123456789abcdef01234567";
    let runs = json!({"workflow_runs": [
            {"name": "pages", "head_sha": sha, "status": "completed", "conclusion": "failure",
             "event": "push", "head_branch": CI_BRANCH,
             "html_url": "https://example.test/pages", "created_at": "2026-01-01T00:00:00Z",
             "updated_at": "2026-01-01T00:09:00Z", "id": 1},
            {"name": "ci", "head_sha": sha, "status": "completed", "conclusion": "success",
             "event": "push", "head_branch": CI_BRANCH,
             "html_url": "https://example.test/ci/2", "created_at": "2026-01-01T00:00:00Z",
             "updated_at": "2026-01-01T00:02:30Z", "id": 2}]});
    let jobs = ci_jobs(&[
        ("fmt, clippy, tests", "completed", "success"),
        ("the full history", "completed", "failure"),
    ]);
    let run = parse_ci_run(&runs, Some(&jobs), CI_BRANCH).unwrap();
    assert_eq!(run.sha, sha);
    assert_eq!(run.address, "https://example.test/ci/2");
    assert!(run.finished);
    assert_eq!(run.duration_s, 150.0);
    assert_eq!(run.steps.len(), 3);
    assert!(run.steps.iter().all(|s| s.passed()));
    // Without the jobs reply, or for a run of another workflow only, there are no step results.
    assert!(
        parse_ci_run(&runs, None, CI_BRANCH)
            .unwrap()
            .steps
            .is_empty()
    );
    let only_pages = json!({"workflow_runs": [runs["workflow_runs"][0].clone()]});
    assert!(parse_ci_run(&only_pages, None, CI_BRANCH).is_none());
    // A run for another commit keeps its own SHA, so the SHA check can reject it.
    let other = json!({"workflow_runs": [{"name": "ci", "head_sha": "fedcba",
            "event": "push", "head_branch": CI_BRANCH,
            "status": "completed", "conclusion": "success", "html_url": "u"}]});
    assert_eq!(parse_ci_run(&other, None, CI_BRANCH).unwrap().sha, "fedcba");
}

/// The CI branch of a job, as the push run is named.
const CI_BRANCH: &str = "athena/ci/20261031-142738-g437";
const CI_SHA: &str = "0123456789abcdef0123456789abcdef01234567";

/// One run of the `ci` workflow for [`CI_SHA`], as the runs reply lists it.
fn ci_run(
    id: u64,
    event: &str,
    branch: &str,
    status: &str,
    conclusion: &str,
    created: &str,
) -> Value {
    json!({"name": "ci", "id": id, "event": event, "head_branch": branch, "head_sha": CI_SHA,
        "status": status, "conclusion": conclusion,
        "html_url": format!("https://example.test/ci/{id}"),
        "created_at": created, "updated_at": "2026-01-01T01:00:00Z"})
}

/// A jobs reply from `(name, status, conclusion)` triples.
fn ci_jobs(jobs: &[(&str, &str, &str)]) -> Value {
    let list: Vec<Value> = jobs
        .iter()
        .map(|(name, status, conclusion)| {
            json!({"name": name, "status": status,
                "conclusion": if conclusion.is_empty() { Value::Null } else { Value::from(*conclusion) }})
        })
        .collect();
    json!({"jobs": list})
}

/// The jobs of a green commit, named as `ci.yml` names them.
fn green_jobs() -> Value {
    ci_jobs(&[
        ("gate (reuse of an earlier pass)", "completed", "success"),
        ("fmt", "completed", "success"),
        ("clippy", "completed", "success"),
        ("test (shard 0)", "completed", "success"),
        ("fmt, clippy, tests", "completed", "success"),
        ("the full history", "completed", "success"),
    ])
}

/// A `Runner` that answers the runs query and the jobs query of the CI source from canned text and records
/// every call. The runs answer ignores the query on purpose, so the parser's own filter is what is tested.
struct CiRunner {
    calls: RefCell<Vec<Vec<String>>>,
    runs: Value,
    /// The jobs reply per run id.
    jobs: BTreeMap<u64, Value>,
    /// The log reply per job id; `None` answers with an error.
    logs: BTreeMap<u64, Option<String>>,
}
impl CiRunner {
    fn new(runs: Vec<Value>, jobs: Vec<(u64, Value)>) -> Self {
        CiRunner {
            calls: RefCell::new(vec![]),
            runs: json!({"workflow_runs": runs}),
            jobs: jobs.into_iter().collect(),
            logs: BTreeMap::new(),
        }
    }
    fn with_logs(mut self, logs: Vec<(u64, Option<&str>)>) -> Self {
        self.logs = logs
            .into_iter()
            .map(|(id, log)| (id, log.map(str::to_string)))
            .collect();
        self
    }
    fn paths(&self) -> Vec<String> {
        self.calls
            .borrow()
            .iter()
            .map(|a| a.iter().find(|p| p.starts_with("repos/")).unwrap().clone())
            .collect()
    }
}
impl Runner for CiRunner {
    fn gh(&self, args: &[String]) -> Result<String> {
        self.calls.borrow_mut().push(args.to_vec());
        let path = args.iter().find(|a| a.starts_with("repos/")).unwrap();
        if path.starts_with("repos/example/project/actions/runs?") {
            return Ok(self.runs.to_string());
        }
        if let Some(job) = path.strip_prefix("repos/example/project/actions/jobs/")
            && let Some(job) = job.strip_suffix("/logs")
        {
            return match job.parse::<u64>().ok().and_then(|id| self.logs.get(&id)) {
                Some(Some(log)) => Ok(log.clone()),
                _ => anyhow::bail!("no log for {path}"),
            };
        }
        let id = path
            .strip_prefix("repos/example/project/actions/runs/")
            .and_then(|rest| rest.split('/').next())
            .and_then(|id| id.parse::<u64>().ok());
        match id.and_then(|id| self.jobs.get(&id)) {
            Some(jobs) if path.contains("/jobs") => Ok(jobs.to_string()),
            _ => anyhow::bail!("unexpected call {path}"),
        }
    }
}

/// A local fallback that fails every check and counts its calls.
struct LocalChecks {
    calls: Cell<u32>,
}
impl crate::ci_result::LocalChecks for LocalChecks {
    fn run(&self, _: &str) -> Result<Vec<crate::ci_result::Step>> {
        self.calls.set(self.calls.get() + 1);
        Ok(crate::ci_result::STEPS
            .iter()
            .map(|name| crate::ci_result::Step {
                name: name.to_string(),
                conclusion: "failure".into(),
                duration_s: 0.0,
            })
            .collect())
    }
}

/// A log line as GitHub writes it: a timestamp, a space, the text.
fn stamped(lines: &[&str]) -> String {
    lines
        .iter()
        .enumerate()
        .map(|(i, l)| format!("2026-01-01T00:00:{:02}.1234567Z {l}\n", i % 60))
        .collect()
}

/// The log of a test shard whose library unit failed two tests, as `cargo test` prints it.
fn shard_log(shard: u32, tests: &[&str]) -> String {
    let mut lines = vec![
        format!("== shard {shard}/6: athena-core --lib"),
        "    Running unittests src/lib.rs (target/debug/deps/athena_core-0f3a9b)".to_string(),
        format!("running {} tests", tests.len() + 1),
        String::new(),
        "failures:".to_string(),
        String::new(),
        "failures:".to_string(),
    ];
    lines.extend(tests.iter().map(|t| format!("    {t}")));
    lines.push(String::new());
    lines.push(format!(
        "test result: FAILED. 1 passed; {} failed; 0 ignored",
        tests.len()
    ));
    lines.push("error: test failed, to rerun pass `-p athena-core --lib`".to_string());
    let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
    stamped(&lines)
}

/// A jobs reply for a red run: fmt and clippy green, the given test shards `(id, name, conclusion)`, and the
/// aggregate job failed.
fn red_jobs(shards: &[(u64, &str, &str)]) -> Value {
    let mut jobs = vec![
        json!({"id": 1, "name": "fmt", "status": "completed", "conclusion": "success"}),
        json!({"id": 2, "name": "clippy", "status": "completed", "conclusion": "success"}),
        json!({"id": 3, "name": "fmt, clippy, tests", "status": "completed", "conclusion": "failure"}),
    ];
    jobs.extend(shards.iter().map(|(id, name, conclusion)| {
        json!({"id": id, "name": name, "status": "completed", "conclusion": conclusion})
    }));
    json!({"jobs": jobs})
}

/// An executor that records what it is asked to run. Its redaction replaces [`SECRET`], so the test needs no
/// scanner on the machine; `broken` makes redaction fail.
struct StubExec {
    ran: RefCell<Vec<String>>,
    broken: bool,
}
const SECRET: &str = "SECRET-TOKEN-1234";
impl StubExec {
    fn new(broken: bool) -> Self {
        StubExec {
            ran: RefCell::new(vec![]),
            broken,
        }
    }
}
impl crate::routing::Exec for StubExec {
    fn exec(&self, spec: &crate::capability::CheckSpec) -> Result<athena_data::records::CheckRun> {
        self.ran.borrow_mut().push(spec.name.clone());
        anyhow::bail!("nothing may run locally")
    }
    fn redact(&self, text: &str) -> Result<String> {
        if self.broken {
            anyhow::bail!("the redactor is down");
        }
        Ok(text.replace(SECRET, "[redacted]"))
    }
}

/// Runs the routed checks against `runner` for [`CI_SHA`] and gives the check records, the record of the CI
/// run, and the paths the runner was asked for.
fn routed(
    runner: &CiRunner,
    exec: &StubExec,
) -> (
    Vec<athena_data::records::CheckRun>,
    Option<crate::ci_result::CiRecord>,
) {
    use athena_data::config::CheckKind;
    let specs: Vec<crate::capability::CheckSpec> = ["fmt", "clippy", "test"]
        .iter()
        .map(|n| crate::capability::CheckSpec {
            name: n.to_string(),
            run: vec!["true".into()],
            kind: CheckKind::Command,
            skip_when_only: None,
        })
        .collect();
    let changed = vec!["crates/athena-core/src/lib.rs".to_string()];
    let route = crate::routing::route(Some("code"), specs, &changed);
    let client = GhClient::new(runner, "example/project".into());
    crate::routing::run_routed_with_record(
        &route,
        CI_SHA,
        &changed,
        &client.ci_source(CI_BRANCH),
        exec,
        one_poll(),
    )
    .unwrap()
}

fn red_run() -> Vec<Value> {
    vec![ci_run(
        10,
        "push",
        CI_BRANCH,
        "completed",
        "failure",
        "2026-01-01T00:10:00Z",
    )]
}

#[test]
fn red_reused_run_records_failing_tests_and_log_tail() {
    let log = shard_log(1, &["tests::a", "tests::b"]);
    let runner = CiRunner::new(
        red_run(),
        vec![(10, red_jobs(&[(77, "test (shard 1)", "failure")]))],
    )
    .with_logs(vec![(77, Some(&log))]);
    let exec = StubExec::new(false);
    let (runs, record) = routed(&runner, &exec);
    assert!(record.is_some_and(|r| !r.all_passed()));
    let test = runs.iter().find(|r| r.name == "test").unwrap();
    assert!(!test.passed && test.reused);
    assert_eq!(
        test.failed_tests,
        vec!["athena_core tests::a", "athena_core tests::b"]
    );
    assert!(
        test.output_tail
            .starts_with("failing units: athena-core --lib\n"),
        "{}",
        test.output_tail
    );
    assert!(
        test.output_tail
            .ends_with("error: test failed, to rerun pass `-p athena-core --lib`\n"),
        "the last log line, without its timestamp: {}",
        test.output_tail
    );
    assert!(!test.output_tail.contains("2026-01-01T"));
    // fmt and clippy are plain; nothing ran locally.
    for other in runs.iter().filter(|r| r.name != "test") {
        assert!(other.passed || (other.failed_tests.is_empty() && other.output_tail.is_empty()));
    }
    assert!(exec.ran.borrow().is_empty());
    assert!(
        runner
            .paths()
            .iter()
            .any(|p| p.ends_with("actions/jobs/77/logs"))
    );
}

#[test]
fn red_reused_run_redacts_the_log_before_recording() {
    let secret = SECRET;
    let log = stamped(&[
        "    Running unittests src/lib.rs (target/debug/deps/athena_core-0f3a9b)",
        &format!("token {secret} leaked"),
        "failures:",
        "    tests::a",
        "",
        "test result: FAILED. 0 passed; 1 failed",
    ]);
    let runner = CiRunner::new(
        red_run(),
        vec![(10, red_jobs(&[(77, "test (shard 1)", "failure")]))],
    )
    .with_logs(vec![(77, Some(&log))]);
    let (runs, _) = routed(&runner, &StubExec::new(false));
    let test = runs.iter().find(|r| r.name == "test").unwrap();
    assert_eq!(test.failed_tests, vec!["athena_core tests::a"]);
    assert!(!test.output_tail.contains(secret), "{}", test.output_tail);
    assert!(test.output_tail.contains("leaked"));
}

fn plain_failed_test(runs: &[athena_data::records::CheckRun]) -> &athena_data::records::CheckRun {
    runs.iter().find(|r| r.name == "test").unwrap()
}

#[test]
fn reused_red_degrades_when_the_log_cannot_be_read() {
    let runner = CiRunner::new(
        red_run(),
        vec![(10, red_jobs(&[(77, "test (shard 1)", "failure")]))],
    )
    .with_logs(vec![(77, None)]);
    let (runs, record) = routed(&runner, &StubExec::new(false));
    assert!(record.is_some());
    let test = plain_failed_test(&runs);
    assert!(!test.passed && test.reused);
    assert!(test.failed_tests.is_empty() && test.output_tail.is_empty());
}

#[test]
fn reused_red_degrades_when_the_log_lists_no_failures() {
    let log = stamped(&["error: could not compile `athena-core`", "build broke"]);
    let runner = CiRunner::new(
        red_run(),
        vec![(10, red_jobs(&[(77, "test (shard 1)", "failure")]))],
    )
    .with_logs(vec![(77, Some(&log))]);
    let (runs, _) = routed(&runner, &StubExec::new(false));
    let test = plain_failed_test(&runs);
    assert!(!test.passed);
    assert!(test.failed_tests.is_empty());
    assert!(test.output_tail.ends_with("build broke\n"));
}

#[test]
fn reused_red_degrades_when_the_redactor_fails() {
    let log = shard_log(1, &["tests::a"]);
    let runner = CiRunner::new(
        red_run(),
        vec![(10, red_jobs(&[(77, "test (shard 1)", "failure")]))],
    )
    .with_logs(vec![(77, Some(&log))]);
    let (runs, _) = routed(&runner, &StubExec::new(true));
    let test = plain_failed_test(&runs);
    assert!(!test.passed);
    assert!(test.failed_tests.is_empty() && test.output_tail.is_empty());
}

#[test]
fn reused_red_flags_a_shard_whose_log_was_not_read_or_did_not_finish() {
    let log1 = shard_log(1, &["tests::a"]);
    let jobs = red_jobs(&[
        (77, "test (shard 1)", "failure"),
        (78, "test (shard 2)", "failure"),
        (79, "test (shard 3)", "timed_out"),
        (80, "test (shard 4)", "failure"),
    ]);
    let empty = stamped(&["all fine here"]);
    let runner = CiRunner::new(red_run(), vec![(10, jobs)]).with_logs(vec![
        (77, Some(&log1)),
        (78, None),
        (79, Some(&log1)),
        (80, Some(&empty)),
    ]);
    let (runs, _) = routed(&runner, &StubExec::new(false));
    assert_eq!(
        plain_failed_test(&runs).failed_tests,
        vec![
            "athena_core tests::a",
            "test (shard 2) (log not read)",
            "test (shard 3) (did not finish)",
            "test (shard 4) (no failing tests listed)",
        ]
    );
}

#[test]
fn reused_red_cuts_a_list_of_more_than_fifty_tests() {
    let names: Vec<String> = (0..60).map(|i| format!("tests::t{i:02}")).collect();
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    let log = shard_log(1, &refs);
    let runner = CiRunner::new(
        red_run(),
        vec![(10, red_jobs(&[(77, "test (shard 1)", "failure")]))],
    )
    .with_logs(vec![(77, Some(&log))]);
    let (runs, _) = routed(&runner, &StubExec::new(false));
    let listed = &plain_failed_test(&runs).failed_tests;
    assert_eq!(listed.len(), 51);
    assert_eq!(listed[50], "(list cut at 50)");
    assert_eq!(listed[0], "athena_core tests::t00");
}

#[test]
fn reused_green_run_fetches_no_log_and_records_no_names() {
    let runner = CiRunner::new(
        vec![ci_run(
            10,
            "push",
            CI_BRANCH,
            "completed",
            "success",
            "2026-01-01T00:10:00Z",
        )],
        vec![(10, green_jobs())],
    );
    let (runs, record) = routed(&runner, &StubExec::new(false));
    assert!(record.is_some_and(|r| r.all_passed()));
    assert!(
        runs.iter()
            .all(|r| r.passed && r.failed_tests.is_empty() && r.output_tail.is_empty())
    );
    assert!(runner.paths().iter().all(|p| !p.contains("/logs")));
}

#[test]
fn job_log_parser_strips_stamps_keeps_the_indent_and_names_the_units() {
    let log = shard_log(2, &["a::b::c", "d::e"]);
    let jobs = vec![(
        "test (shard 2)".to_string(),
        "failure".to_string(),
        Some(log),
    )];
    let detail = detail_from_job_logs(&jobs).unwrap();
    assert_eq!(
        detail.failed_tests,
        vec!["athena_core a::b::c", "athena_core d::e"]
    );
    assert!(
        detail
            .output_tail
            .starts_with("failing units: athena-core --lib\n== shard 2/6")
    );
    assert!(detail.output_tail.contains("\n    a::b::c\n"));
    // No job, or no readable log: nothing to record.
    assert_eq!(detail_from_job_logs(&[]), None);
    let unread = vec![("test (shard 2)".to_string(), "failure".to_string(), None)];
    assert_eq!(detail_from_job_logs(&unread), None);
    // A blank stamped line and colour escapes do not disturb the names.
    let colored = stamped(&[
        "    Running unittests src/lib.rs (target/debug/deps/athena_core-0f3a9b)",
        "\u{1b}[31mfailures:\u{1b}[0m",
        "    x::y",
        "",
        "test result: FAILED. 0 passed; 1 failed",
    ]);
    let jobs = vec![(
        "test (shard 2)".to_string(),
        "failure".to_string(),
        Some(colored),
    )];
    assert_eq!(
        detail_from_job_logs(&jobs).unwrap().failed_tests,
        vec!["athena_core x::y"]
    );
}

fn cleanup_lines(n: usize) -> Vec<String> {
    (0..n)
        .map(|i| match i % 3 {
            0 => "Post job cleanup.".to_string(),
            1 => "Post Run actions/checkout@v4".to_string(),
            _ => "Cleaning up orphan processes".to_string(),
        })
        .collect()
}

#[test]
fn cleanup_after_an_xtask_panic_does_not_displace_it() {
    let mut lines: Vec<String> = vec![
        "thread 'repin' panicked at xtask/src/pin.rs:10:5: pin mismatch".to_string(),
        "test result: FAILED. 0 passed; 1 failed; 0 ignored".to_string(),
        "##[error]Process completed with exit code 101.".to_string(),
    ];
    lines.extend(cleanup_lines(250));
    let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
    let jobs = vec![(
        "test (shard 1)".to_string(),
        "failure".to_string(),
        Some(stamped(&refs)),
    )];
    let detail = detail_from_job_logs(&jobs).unwrap();
    assert!(detail.failed_tests.is_empty());
    assert!(detail.output_tail.contains("pin mismatch"));
    assert!(!detail.output_tail.contains("Post job cleanup"));
}

#[test]
fn two_shards_each_keep_their_failing_section() {
    let shard = |msg: &str| {
        let mut lines: Vec<String> = (0..140).map(|i| format!("output {i}")).collect();
        lines.push(format!("thread 't' panicked at src/lib.rs:1:1: {msg}"));
        lines.push("test result: FAILED. 0 passed; 1 failed".to_string());
        lines.extend(cleanup_lines(250));
        let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
        stamped(&refs)
    };
    let jobs = vec![
        (
            "test (shard 1)".to_string(),
            "failure".to_string(),
            Some(shard("first shard broke")),
        ),
        (
            "test (shard 2)".to_string(),
            "failure".to_string(),
            Some(shard("second shard broke")),
        ),
    ];
    let detail = detail_from_job_logs(&jobs).unwrap();
    assert!(detail.output_tail.contains("first shard broke"));
    assert!(detail.output_tail.contains("second shard broke"));
    assert!(!detail.output_tail.contains("Post job cleanup"));
    assert!(detail.output_tail.lines().count() <= 200);
}

fn one_poll() -> crate::ci_result::Wait {
    crate::ci_result::Wait {
        polls: 1,
        pause: std::time::Duration::ZERO,
    }
}

#[test]
fn ci_push_run_wins_over_newer_pull_request_run() {
    let pull = ci_run(
        20,
        "pull_request",
        "athena/j",
        "completed",
        "failure",
        "2026-01-01T00:30:00Z",
    );
    let push = ci_run(
        10,
        "push",
        CI_BRANCH,
        "completed",
        "success",
        "2026-01-01T00:10:00Z",
    );
    let runner = CiRunner::new(
        vec![pull.clone(), push.clone()],
        vec![(10, green_jobs()), (20, green_jobs())],
    );
    // The parser alone.
    let runs = runner.runs.clone();
    let parsed = parse_ci_run(&runs, Some(&green_jobs()), CI_BRANCH).unwrap();
    assert_eq!(parsed.address, "https://example.test/ci/10");
    assert_eq!(parsed.conclusion, "success");
    assert_eq!(parsed.steps.len(), 3);
    assert!(parsed.steps.iter().all(|s| s.passed()));
    // The source, end to end: the jobs are read for the push run's id.
    let client = GhClient::new(&runner, "example/project".into());
    let run = crate::ci_result::CiSource::fetch(&client.ci_source(CI_BRANCH), CI_SHA)
        .unwrap()
        .unwrap();
    assert_eq!(run.address, "https://example.test/ci/10");
    assert_eq!(run.conclusion, "success");
    assert!(run.steps.iter().all(|s| s.passed()));
    let paths = runner.paths();
    assert!(paths[1].starts_with("repos/example/project/actions/runs/10/jobs"));

    // The reverse: a newer green pull request run does not hide a red push run.
    let red_jobs = ci_jobs(&[
        ("fmt", "completed", "success"),
        ("clippy", "completed", "failure"),
        ("test (shard 0)", "completed", "success"),
        ("fmt, clippy, tests", "completed", "failure"),
    ]);
    let green_pull = ci_run(
        20,
        "pull_request",
        "athena/j",
        "completed",
        "success",
        "2026-01-01T00:30:00Z",
    );
    let red_push = ci_run(
        10,
        "push",
        CI_BRANCH,
        "completed",
        "failure",
        "2026-01-01T00:10:00Z",
    );
    let runner = CiRunner::new(
        vec![green_pull, red_push],
        vec![(10, red_jobs), (20, green_jobs())],
    );
    let client = GhClient::new(&runner, "example/project".into());
    let run = crate::ci_result::CiSource::fetch(&client.ci_source(CI_BRANCH), CI_SHA)
        .unwrap()
        .unwrap();
    assert_eq!(run.address, "https://example.test/ci/10");
    assert_eq!(run.conclusion, "failure");
}

#[test]
fn ci_push_run_ignores_other_events_and_branches() {
    let cases = [
        // Only a pull request run.
        ci_run(
            20,
            "pull_request",
            CI_BRANCH,
            "completed",
            "success",
            "2026-01-01T00:30:00Z",
        ),
        // A push run on another branch.
        ci_run(
            21,
            "push",
            "athena/ci/another-job",
            "completed",
            "success",
            "2026-01-01T00:30:00Z",
        ),
        // A push run on the default branch.
        ci_run(
            22,
            "push",
            "main",
            "completed",
            "success",
            "2026-01-01T00:30:00Z",
        ),
    ];
    for case in cases {
        let id = case["id"].as_u64().unwrap();
        let runner = CiRunner::new(vec![case.clone()], vec![(id, green_jobs())]);
        let runs = runner.runs.clone();
        assert!(parse_ci_run(&runs, Some(&green_jobs()), CI_BRANCH).is_none());
        assert!(parse_ci_run(&runs, None, CI_BRANCH).is_none());
        let client = GhClient::new(&runner, "example/project".into());
        let source = client.ci_source(CI_BRANCH);
        assert!(
            crate::ci_result::CiSource::fetch(&source, CI_SHA)
                .unwrap()
                .is_none()
        );
        // No jobs were read for the run that was not chosen.
        assert_eq!(runner.paths().len(), 1);
        // So `resolve` finds no result and runs the checks locally; the green run is never used.
        let local = LocalChecks {
            calls: Cell::new(0),
        };
        let outcome = crate::ci_result::resolve(CI_SHA, &[], &source, &local, one_poll());
        match outcome {
            crate::ci_result::Outcome::Failed(record) => {
                assert_eq!(record.source, crate::ci_result::Source::Local);
            }
            other => panic!("expected a local failure, got {other:?}"),
        }
        assert_eq!(local.calls.get(), 1);
    }
}

#[test]
fn ci_push_run_query_names_event_and_branch() {
    let push = ci_run(
        10,
        "push",
        CI_BRANCH,
        "completed",
        "success",
        "2026-01-01T00:10:00Z",
    );
    let runner = CiRunner::new(vec![push], vec![(10, green_jobs())]);
    let client = GhClient::new(&runner, "example/project".into());
    crate::ci_result::CiSource::fetch(&client.ci_source(CI_BRANCH), CI_SHA).unwrap();
    let paths = runner.paths();
    assert_eq!(paths.len(), 2, "{paths:?}");
    assert!(
        paths[0].starts_with("repos/example/project/actions/runs?"),
        "{paths:?}"
    );
    for wanted in [
        format!("head_sha={CI_SHA}"),
        "event=push".to_string(),
        format!("branch={CI_BRANCH}"),
    ] {
        assert!(paths[0].contains(&wanted), "{wanted} in {}", paths[0]);
    }
    assert_eq!(
        paths[1],
        "repos/example/project/actions/runs/10/jobs?filter=latest&per_page=100"
    );
}

#[test]
fn ci_push_run_verdict_comes_from_the_aggregate_job() {
    let finished = ci_run(
        10,
        "push",
        CI_BRANCH,
        "completed",
        "failure",
        "2026-01-01T00:10:00Z",
    );
    let runs = json!({"workflow_runs": [finished.clone()]});
    let parse = |jobs: Value| parse_ci_run(&runs, Some(&jobs), CI_BRANCH).unwrap();
    let step = |run: &crate::ci_result::CiRun, name: &str| {
        run.steps
            .iter()
            .find(|s| s.name == name)
            .unwrap()
            .conclusion
            .clone()
    };

    // (a) A failed clippy job: red, and each step has its own job's result.
    let run = parse(ci_jobs(&[
        ("gate (reuse of an earlier pass)", "completed", "success"),
        ("fmt", "completed", "success"),
        ("clippy", "completed", "failure"),
        ("test (shard 0)", "completed", "success"),
        ("fmt, clippy, tests", "completed", "failure"),
    ]));
    assert!(run.finished);
    assert_eq!(run.conclusion, "failure");
    assert_eq!(step(&run, "clippy"), "failure");
    assert_eq!(step(&run, "fmt"), "success");
    assert_eq!(step(&run, "test"), "success");

    // (b) A failed fmt job.
    let run = parse(ci_jobs(&[
        ("fmt", "completed", "failure"),
        ("clippy", "completed", "success"),
        ("test (shard 0)", "completed", "success"),
        ("test (shard 1)", "completed", "success"),
        ("fmt, clippy, tests", "completed", "failure"),
    ]));
    assert_eq!(run.conclusion, "failure");
    assert_eq!(step(&run, "fmt"), "failure");
    assert_eq!(step(&run, "test"), "success");

    // A failed shard makes the test step red, and a cancelled check job does not hide it.
    let run = parse(ci_jobs(&[
        ("fmt", "completed", "cancelled"),
        ("clippy", "completed", "success"),
        ("test (shard 0)", "completed", "success"),
        ("test (shard 1)", "completed", "failure"),
        ("fmt, clippy, tests", "completed", "failure"),
    ]));
    assert_eq!(run.conclusion, "failure");
    assert_eq!(step(&run, "test"), "failure");
    assert_eq!(step(&run, "fmt"), "cancelled");

    // (c) A cancelled check job with a failed aggregate job says nothing about the tree.
    let cancelled_jobs = ci_jobs(&[
        ("fmt", "completed", "cancelled"),
        ("clippy", "completed", "success"),
        ("test (shard 0)", "completed", "success"),
        ("fmt, clippy, tests", "completed", "failure"),
    ]);
    let run = parse(cancelled_jobs.clone());
    assert_eq!(run.conclusion, "unusable");
    assert!(run.steps.is_empty());
    let runner = CiRunner::new(vec![finished.clone()], vec![(10, cancelled_jobs)]);
    let client = GhClient::new(&runner, "example/project".into());
    let source = client.ci_source(CI_BRANCH);
    let local = LocalChecks {
        calls: Cell::new(0),
    };
    let outcome = crate::ci_result::resolve(CI_SHA, &[], &source, &local, one_poll());
    match outcome {
        crate::ci_result::Outcome::Failed(record) => {
            assert_eq!(record.source, crate::ci_result::Source::Local);
        }
        other => panic!("expected the local fallback, got {other:?}"),
    }
    assert_eq!(local.calls.get(), 1);

    // (d) A failed gate: the check jobs were skipped.
    let run = parse(ci_jobs(&[
        ("gate (reuse of an earlier pass)", "completed", "failure"),
        ("fmt", "completed", "skipped"),
        ("clippy", "completed", "skipped"),
        ("test (shard 0)", "completed", "skipped"),
        ("fmt, clippy, tests", "completed", "failure"),
    ]));
    assert_eq!(run.conclusion, "unusable");
    assert!(run.steps.is_empty());

    // (e) A successful aggregate job: three green steps, also when the check jobs were skipped.
    let run = parse(green_jobs());
    assert_eq!(run.conclusion, "success");
    assert_eq!(
        run.steps
            .iter()
            .map(|s| s.name.as_str())
            .collect::<Vec<_>>(),
        ["fmt", "clippy", "test"]
    );
    assert!(run.steps.iter().all(|s| s.passed()));
    let run = parse(ci_jobs(&[
        ("gate (reuse of an earlier pass)", "completed", "success"),
        ("fmt", "completed", "skipped"),
        ("clippy", "completed", "skipped"),
        ("test (shard 0)", "completed", "skipped"),
        ("fmt, clippy, tests", "completed", "success"),
    ]));
    assert_eq!(run.conclusion, "success");
    assert!(run.steps.iter().all(|s| s.passed()));

    // (f) A run failed only by the history job, with a successful aggregate job, is green.
    let run = parse(ci_jobs(&[
        ("fmt, clippy, tests", "completed", "success"),
        ("the full history", "completed", "failure"),
    ]));
    assert_eq!(run.conclusion, "success");
    assert!(run.steps.iter().all(|s| s.passed()));

    // (g) The aggregate job still runs.
    let run = parse(ci_jobs(&[
        ("fmt", "completed", "failure"),
        ("fmt, clippy, tests", "in_progress", ""),
    ]));
    assert!(!run.finished);
    assert!(run.steps.is_empty());

    // (h) A cancelled aggregate job keeps its conclusion and has no steps.
    let run = parse(ci_jobs(&[("fmt, clippy, tests", "completed", "cancelled")]));
    assert!(run.finished);
    assert_eq!(run.conclusion, "cancelled");
    assert!(run.steps.is_empty());

    // (i) No aggregate job in a finished run.
    let run = parse(ci_jobs(&[("the full history", "completed", "success")]));
    assert_eq!(run.conclusion, "unusable");
    assert!(run.steps.is_empty());

    // (j) A job named `fmt` is not the aggregate job.
    let run = parse(ci_jobs(&[("fmt", "completed", "success")]));
    assert_eq!(run.conclusion, "unusable");
    assert!(run.steps.is_empty());
}

#[test]
fn checks_are_classified_from_the_two_replies() {
    let done = |c: &str| json!({"check_runs": [{"id": 1, "name": EARLY_RUN_JOB, "status": "completed", "conclusion": c}]});
    let none = json!({"state": "pending", "statuses": []});
    let verdict = |runs: &Value, status: &Value| classify_checks(runs, status).checks;
    assert_eq!(verdict(&done("success"), &none), Checks::Green);
    assert_eq!(verdict(&done("skipped"), &none), Checks::Green);
    assert_eq!(verdict(&done("failure"), &none), Checks::Red);
    let running = json!({"check_runs": [{"id": 1, "name": EARLY_RUN_JOB, "status": "in_progress", "conclusion": null}]});
    assert_eq!(verdict(&running, &none), Checks::Pending);
    // No report at all is not green.
    assert_eq!(verdict(&json!({"check_runs": []}), &none), Checks::Pending);
    // A pending combined status says nothing about the required check.
    let waiting = json!({"state": "pending", "statuses": [{"state": "pending"}]});
    assert_eq!(verdict(&done("success"), &waiting), Checks::Green);
}

/// The required check run, finished with `conclusion`, as the host lists it.
fn required_run(id: u64, conclusion: &str) -> Value {
    json!({"id": id, "name": EARLY_RUN_JOB, "status": "completed", "conclusion": conclusion})
}

/// The pull request head check, which fails on every candidate and is not required.
fn head_run(conclusion: &str) -> Value {
    json!({"id": 50, "name": "pull request head", "status": "completed", "conclusion": conclusion})
}

#[test]
fn only_the_required_check_decides_and_optional_failures_become_notes() {
    let none = json!({"state": "pending", "statuses": []});
    let report =
        |runs: Vec<Value>, status: &Value| classify_checks(&json!({"check_runs": runs}), status);

    // (i) Required green, optional red: green, with one note naming the optional check.
    let r = report(vec![required_run(1, "success"), head_run("failure")], &none);
    assert_eq!(r.checks, Checks::Green);
    assert_eq!(r.notes.len(), 1, "{:?}", r.notes);
    assert!(r.notes[0].contains("pull request head"), "{:?}", r.notes);
    assert!(r.notes[0].contains("failure"), "{:?}", r.notes);
    // (ii) Required red is red, whatever else is green.
    let ok = json!({"id": 51, "name": "other", "status": "completed", "conclusion": "success"});
    let r = report(vec![required_run(1, "failure"), ok], &none);
    assert_eq!(r.checks, Checks::Red);
    assert!(r.notes.is_empty(), "{:?}", r.notes);
    // (iii) Required not finished: pending.
    let going =
        json!({"id": 1, "name": EARLY_RUN_JOB, "status": "in_progress", "conclusion": null});
    assert_eq!(report(vec![going], &none).checks, Checks::Pending);
    // (iv) Only an optional green run, no required run: pending.
    assert_eq!(
        report(vec![head_run("success")], &none).checks,
        Checks::Pending
    );
    // (v) A failed legacy status is a note, not a verdict.
    let failed =
        json!({"state": "failure", "statuses": [{"context": "legacy-ci", "state": "failure"}]});
    let r = report(vec![required_run(1, "success")], &failed);
    assert_eq!(r.checks, Checks::Green);
    assert_eq!(r.notes.len(), 1, "{:?}", r.notes);
    assert!(r.notes[0].contains("legacy-ci"), "{:?}", r.notes);
    // (vi) A named run with no id still decides: the pick does not need an id.
    let no_id = json!({"name": EARLY_RUN_JOB, "status": "completed", "conclusion": "success"});
    assert_eq!(report(vec![no_id], &none).checks, Checks::Green);
    // (vii) Two runs of the required name: the newer (higher id) one decides.
    let r = report(
        vec![required_run(2, "success"), required_run(1, "failure")],
        &none,
    );
    assert_eq!(r.checks, Checks::Green);
    assert!(r.notes.is_empty(), "{:?}", r.notes);
    let r = report(
        vec![required_run(1, "success"), required_run(2, "failure")],
        &none,
    );
    assert_eq!(r.checks, Checks::Red);
    // (viii) A skipped required run is green, as before.
    assert_eq!(
        report(vec![required_run(1, "skipped")], &none).checks,
        Checks::Green
    );
    // A run with no name that failed is a note, called (unnamed), and a run with no name does not decide.
    let unnamed = json!({"status": "completed", "conclusion": "failure"});
    let r = report(vec![unnamed], &none);
    assert_eq!(r.checks, Checks::Pending);
    assert!(r.notes[0].contains("(unnamed)"), "{:?}", r.notes);
}

#[test]
fn remotes_are_split_into_host_and_repository() {
    let ok = ("github.com".to_string(), "example/project".to_string());
    for url in [
        "https://github.com/example/project.git\n",
        "https://github.com/example/project",
        "ssh://github.com/example/project.git",
        "github.com:example/project.git",
    ] {
        assert_eq!(parse_remote(url).unwrap(), ok, "{url}");
    }
    assert!(parse_remote("https://gitlab.example.com/example/project").is_err());
    assert!(parse_remote("https://github.com/example").is_err());
}

// ---- the flow, with a fake host ----

struct Anc(bool);
impl Ancestry for Anc {
    fn is_ancestor(&self, _: &str, _: &str) -> Result<bool> {
        Ok(self.0)
    }
}

#[derive(Default)]
struct FakeRemote {
    /// What the remote branch holds; a push moves it.
    head: RefCell<Option<String>>,
    pushes: RefCell<Vec<(String, String)>>,
    /// Each replace as (branch, new commit, expected old head).
    replaces: RefCell<Vec<(String, String, String)>>,
    /// The commits `commits_after` reports.
    extras: RefCell<Vec<(String, String)>>,
    /// A log shared with the host and the sleep, in which each replace is entered as `replace`.
    log: RefCell<Option<EventLog>>,
}
type EventLog = std::rc::Rc<RefCell<Vec<String>>>;
impl Remote for FakeRemote {
    fn remote_head(&self, _: &str) -> Result<Option<String>> {
        Ok(self.head.borrow().clone())
    }
    fn replace(&self, branch: &str, commit: &str, expected_old: &str) -> Result<()> {
        if self.head.borrow().as_deref() != Some(expected_old) {
            bail!("the remote branch moved");
        }
        if let Some(log) = self.log.borrow().as_ref() {
            log.borrow_mut().push("replace".to_string());
        }
        self.replaces.borrow_mut().push((
            branch.to_string(),
            commit.to_string(),
            expected_old.to_string(),
        ));
        *self.head.borrow_mut() = Some(commit.to_string());
        Ok(())
    }
    fn push(&self, branch: &str, commit: &str) -> Result<()> {
        self.pushes
            .borrow_mut()
            .push((branch.to_string(), commit.to_string()));
        *self.head.borrow_mut() = Some(commit.to_string());
        Ok(())
    }
    fn commits_after(&self, _: &str, _: &str) -> Result<Vec<(String, String)>> {
        Ok(self.extras.borrow().clone())
    }
}

struct FakeHost {
    checks: Checks,
    /// What the host reports as merged now.
    merged: RefCell<Option<String>>,
    /// The commit a merge request produces.
    merge_makes: &'static str,
    opened: Cell<u32>,
    merges: Cell<u32>,
    check_reads: Cell<u32>,
    asked: RefCell<Vec<u64>>,
    /// The bases pull requests were opened against.
    bases: RefCell<Vec<String>>,
    /// The commits whose checks were read.
    checked: RefCell<Vec<String>>,
    /// Reads taken from the front before `checks` is returned for every later read.
    script: RefCell<Vec<Checks>>,
    /// How many of the first run looks (before any re-run) show the run still in progress.
    in_progress_looks: Cell<u32>,
    /// How many run looks after the re-run still show the old try.
    stale_looks: Cell<u32>,
    /// Whether the host reports `run_attempt`.
    reports_attempt: Cell<bool>,
    run_looks: Cell<u32>,
    looks_after_rerun: Cell<u32>,
    reruns: Cell<u32>,
    /// How many run looks had happened at each re-run request.
    run_looks_at_rerun: RefCell<Vec<u32>>,
    /// The job log the failing test is read from.
    log: RefCell<String>,
    /// Checks that depend on the commit asked about; other commits use `script` and `checks`.
    per_commit: RefCell<BTreeMap<String, Checks>>,
    /// The head each merge request carried as its guard.
    merge_heads: RefCell<Vec<String>>,
    /// A merge request that the host refuses.
    merge_refused: Cell<bool>,
    /// Whether a merge makes the host report the merged commit (false: merged but not confirmed).
    merge_confirms: Cell<bool>,
    /// Run when a merge request arrives, before the host answers.
    on_merge: RefCell<Option<Box<dyn Fn()>>>,
    /// A check-runs reply: when set, the checks are read from it with the production `classify_checks`.
    runs: RefCell<Option<Value>>,
    /// The text of the refusal a merge request gets, in place of the fixed one of `merge_refused`.
    merge_error: RefCell<Option<String>>,
    /// How many merge requests get `merge_error`, counting from the first; later ones are accepted. Unset: every
    /// request is refused.
    merge_error_limit: Cell<Option<u32>>,
    /// What the host reports for an earlier pull request, by number. A number not in it is an error.
    statuses: RefCell<BTreeMap<u64, PrStatus>>,
    /// The numbers whose status was read.
    status_reads: RefCell<Vec<u64>>,
    /// The pull requests closed, each with the comment left on it.
    closed: RefCell<Vec<(u64, String)>>,
    /// A status read that fails.
    status_fails: Cell<bool>,
    /// A close that fails, before it closes anything.
    close_fails: Cell<bool>,
    /// A close that succeeds but whose comment fails.
    comment_fails: Cell<bool>,
}
impl FakeHost {
    fn new(checks: Checks) -> Self {
        FakeHost {
            statuses: RefCell::new(BTreeMap::new()),
            status_reads: RefCell::new(vec![]),
            closed: RefCell::new(vec![]),
            status_fails: Cell::new(false),
            close_fails: Cell::new(false),
            comment_fails: Cell::new(false),
            runs: RefCell::new(None),
            merge_error: RefCell::new(None),
            merge_error_limit: Cell::new(None),
            merge_refused: Cell::new(false),
            merge_confirms: Cell::new(true),
            on_merge: RefCell::new(None),
            per_commit: RefCell::new(BTreeMap::new()),
            merge_heads: RefCell::new(vec![]),
            script: RefCell::new(vec![]),
            in_progress_looks: Cell::new(0),
            stale_looks: Cell::new(0),
            reports_attempt: Cell::new(true),
            run_looks: Cell::new(0),
            looks_after_rerun: Cell::new(0),
            reruns: Cell::new(0),
            run_looks_at_rerun: RefCell::new(vec![]),
            log: RefCell::new(String::new()),
            checks,
            merged: RefCell::new(None),
            merge_makes: "merged1",
            opened: Cell::new(0),
            merges: Cell::new(0),
            check_reads: Cell::new(0),
            asked: RefCell::new(vec![]),
            bases: RefCell::new(vec![]),
            checked: RefCell::new(vec![]),
        }
    }
}
impl Host for FakeHost {
    fn merged_commit(&self, link: &PrLink) -> Result<Option<String>> {
        self.asked.borrow_mut().push(link.pr_number);
        Ok(self.merged.borrow().clone())
    }
}
impl PrHost for FakeHost {
    fn default_branch(&self) -> Result<String> {
        Ok("trunk".to_string())
    }
    fn open_pr(&self, pr: &NewPr) -> Result<u64> {
        self.opened.set(self.opened.get() + 1);
        self.bases.borrow_mut().push(pr.base.to_string());
        Ok(42)
    }
    fn checks(&self, commit: &str) -> Result<Checks> {
        self.check_reads.set(self.check_reads.get() + 1);
        self.checked.borrow_mut().push(commit.to_string());
        if let Some(known) = self.per_commit.borrow().get(commit) {
            return Ok(*known);
        }
        let mut script = self.script.borrow_mut();
        Ok(if script.is_empty() {
            self.checks
        } else {
            script.remove(0)
        })
    }
    fn check_report(&self, commit: &str) -> Result<CheckReport> {
        if let Some(runs) = self.runs.borrow().as_ref() {
            self.check_reads.set(self.check_reads.get() + 1);
            self.checked.borrow_mut().push(commit.to_string());
            return Ok(classify_checks(runs, &json!({"statuses": []})));
        }
        Ok(CheckReport {
            checks: self.checks(commit)?,
            notes: Vec::new(),
        })
    }
    fn check_run(&self, _: &str, _: &str) -> Result<Option<CiRunState>> {
        Ok(None)
    }
    fn ci_runs(&self, _: &str) -> Result<Vec<CiRunState>> {
        self.run_looks.set(self.run_looks.get() + 1);
        let attempt = if self.reruns.get() == 0 {
            1
        } else {
            self.looks_after_rerun.set(self.looks_after_rerun.get() + 1);
            if self.looks_after_rerun.get() <= self.stale_looks.get() {
                1
            } else {
                2
            }
        };
        let going = self.reruns.get() == 0 && self.run_looks.get() <= self.in_progress_looks.get();
        Ok(vec![CiRunState {
            id: 9,
            status: if going { "in_progress" } else { "completed" }.into(),
            conclusion: (!going).then(|| "failure".to_string()),
            attempt: self.reports_attempt.get().then_some(attempt),
        }])
    }
    fn rerun_failed(&self, run_id: u64) -> Result<()> {
        assert_eq!(run_id, 9);
        self.run_looks_at_rerun
            .borrow_mut()
            .push(self.run_looks.get());
        self.reruns.set(self.reruns.get() + 1);
        Ok(())
    }
    fn failing_test(&self, _: u64) -> Result<Option<String>> {
        Ok(failing_test_name(&self.log.borrow()))
    }
    fn merge(&self, _: u64, head: &str, _: &CommitText) -> Result<MergeMethod> {
        self.merges.set(self.merges.get() + 1);
        self.merge_heads.borrow_mut().push(head.to_string());
        if let Some(hook) = self.on_merge.borrow().as_ref() {
            hook();
        }
        if let Some(error) = self.merge_error.borrow().as_ref()
            && self
                .merge_error_limit
                .get()
                .is_none_or(|limit| self.merges.get() <= limit)
        {
            bail!("{error}");
        }
        if self.merge_refused.get() {
            bail!("the host refused the merge");
        }
        if self.merge_confirms.get() {
            *self.merged.borrow_mut() = Some(self.merge_makes.to_string());
        }
        Ok(MergeMethod::Merge)
    }
    fn pr_status(&self, number: u64) -> Result<PrStatus> {
        self.status_reads.borrow_mut().push(number);
        if self.status_fails.get() {
            bail!("the host could not be asked");
        }
        match self.statuses.borrow().get(&number) {
            Some(status) => Ok(status.clone()),
            None => bail!("no status was scripted for #{number}"),
        }
    }
    fn close_pr(&self, number: u64, comment: &str) -> Result<()> {
        if self.close_fails.get() {
            bail!("the host refused to close");
        }
        self.closed.borrow_mut().push((number, comment.to_string()));
        if self.comment_fails.get() {
            bail!("pull request #{number} was closed, but the comment could not be posted");
        }
        Ok(())
    }
}

struct FakeContent(BTreeMap<&'static str, &'static str>);
impl Content for FakeContent {
    fn fingerprint_of(&self, commit: &str) -> Result<String> {
        Ok(self.0[commit].to_string())
    }
}

struct Rig {
    dir: tempfile::TempDir,
    job: JobId,
    remote: FakeRemote,
    content: FakeContent,
    /// The poll's look budget.
    attempts: u32,
    /// Every sleep (as `sleep <seconds>`), early-run look and replace, in order.
    log: EventLog,
}

impl Rig {
    fn new() -> Self {
        let log = EventLog::default();
        Rig {
            attempts: 3,
            remote: FakeRemote {
                log: RefCell::new(Some(log.clone())),
                ..FakeRemote::default()
            },
            log,
            dir: tempfile::tempdir().unwrap(),
            job: JobId::parse("bootstrap").unwrap(),
            content: FakeContent(BTreeMap::from([
                ("merged1", "verified"),
                ("other", "different"),
            ])),
        }
    }

    fn run(&self, host: &FakeHost, merge_via_rest: bool, branch: &str) -> Result<PrReport> {
        self.run_with(host, merge_via_rest, branch, "cand1", &Anc(true))
    }

    fn run_with(
        &self,
        host: &dyn PrHost,
        merge_via_rest: bool,
        branch: &str,
        commit: &str,
        ancestry: &dyn Ancestry,
    ) -> Result<PrReport> {
        let state = StateDir::new(self.dir.path().to_path_buf());
        let nap = |d: Duration| self.log.borrow_mut().push(format!("sleep {}", d.as_secs()));
        land_pr(&LandPr {
            state: &state,
            job: &self.job,
            branch,
            commit,
            verified_fingerprint: "verified",
            pr: PrDraft {
                title: "t",
                body: "b",
                head: "athena/bootstrap",
            },
            squash: &text(),
            host_name: HOST,
            repository: "example/project",
            merge_via_rest,
            poll: Poll {
                attempts: self.attempts,
                delay: Duration::from_secs(1),
                sleep: &nap,
            },
            ancestry,
            remote: &self.remote,
            host,
            content: &self.content,
            records: None,
        })
    }

    fn stored(&self) -> PrLink {
        let state = StateDir::new(self.dir.path().to_path_buf());
        load_link(&state, &self.job).unwrap().unwrap()
    }
}

#[test]
fn with_the_setting_off_no_merge_is_requested_and_the_pull_request_stays_open_and_green() {
    let rig = Rig::new();
    let host = FakeHost::new(Checks::Green);
    let report = rig.run(&host, false, "athena/bootstrap").unwrap();
    assert_eq!(host.merges.get(), 0);
    assert!(!report.merge_requested);
    assert_eq!(report.checks, Some(Checks::Green));
    assert_eq!(report.link.state, LinkState::Open);
    assert_eq!(report.link.pr_number, 42);
    assert_eq!(report.link.head, "cand1");
    assert_eq!(rig.stored(), report.link);
    // Only the job's own branch was pushed, once.
    assert_eq!(
        *rig.remote.pushes.borrow(),
        vec![("athena/bootstrap".to_string(), "cand1".to_string())]
    );
    assert_eq!(host.opened.get(), 1);
}

/// An optional check run that is `status` and has not concluded.
fn optional_run(status: &str) -> Value {
    json!({"id": 60, "name": "history", "status": status, "conclusion": null})
}

#[test]
fn an_unfinished_optional_run_makes_the_checks_pending_and_even_a_red_required_run_stays_red() {
    let none = json!({"state": "pending", "statuses": []});
    let report = |runs: Vec<Value>| classify_checks(&json!({"check_runs": runs}), &none).checks;
    for status in ["queued", "in_progress", "waiting"] {
        assert_eq!(
            report(vec![required_run(1, "success"), optional_run(status)]),
            Checks::Pending,
            "{status}"
        );
    }
    // A finished optional run does not hold the verdict.
    assert_eq!(
        report(vec![required_run(1, "success"), head_run("success")]),
        Checks::Green
    );
    // A failed optional run, with the required run green, is a note and the verdict stays green.
    let r = classify_checks(
        &json!({"check_runs": [required_run(1, "success"), head_run("failure")]}),
        &none,
    );
    assert_eq!(r.checks, Checks::Green);
    assert_eq!(r.notes.len(), 1, "{:?}", r.notes);
    // A failed required run is red, also while an optional run is unfinished.
    assert_eq!(
        report(vec![required_run(1, "failure"), head_run("success")]),
        Checks::Red
    );
    assert_eq!(
        report(vec![
            required_run(1, "failure"),
            optional_run("in_progress")
        ]),
        Checks::Red
    );
}

#[test]
fn a_pull_request_with_the_required_check_green_and_another_in_progress_is_pending_and_not_merged()
{
    let rig = Rig::new();
    let host = FakeHost::new(Checks::Green);
    *host.runs.borrow_mut() = Some(json!({"check_runs": [
        required_run(1, "success"),
        optional_run("in_progress"),
    ]}));
    let report = rig.run(&host, true, "athena/bootstrap").unwrap();
    assert_eq!(report.checks, Some(Checks::Pending));
    assert_eq!(host.merges.get(), 0);
    assert!(!report.merge_requested);
    assert_eq!(report.link.state, LinkState::Open);
    // The wait looked at the checks for the whole budget.
    assert_eq!(host.check_reads.get(), rig.attempts);
}

#[test]
fn a_merge_refused_for_rule_violations_while_checks_are_pending_is_a_wait() {
    let rig = Rig::new();
    let host = FakeHost::new(Checks::Green);
    // Pending lasts to the end of the poll's look budget (3 reads), so the wait stands.
    *host.script.borrow_mut() = vec![
        Checks::Green,
        Checks::Pending,
        Checks::Pending,
        Checks::Pending,
    ];
    *host.merge_error.borrow_mut() = Some("Repository rule violations found".to_string());
    let report = rig.run(&host, true, "athena/bootstrap").unwrap();
    assert_eq!(host.merges.get(), 1);
    assert_eq!(report.checks, Some(Checks::Pending));
    assert_eq!(report.link.state, LinkState::Open);
    assert!(report.merge_requested);
    assert!(
        report
            .warnings
            .iter()
            .any(|w| w.contains("Repository rule violations") && w.contains("waiting to merge")),
        "{:?}",
        report.warnings
    );
    assert_eq!(rig.stored(), report.link);
}

fn sleeps(rig: &Rig) -> usize {
    log_of(rig)
        .iter()
        .filter(|e| e.starts_with("sleep"))
        .count()
}

#[test]
fn checks_that_turn_green_during_the_poll_after_a_refused_merge_land_in_the_same_run() {
    let mut rig = Rig::new();
    rig.attempts = 4;
    let host = FakeHost::new(Checks::Green);
    // The first read is green, the merge is refused while a check has not reported, then it turns green.
    *host.script.borrow_mut() = vec![Checks::Green, Checks::Pending, Checks::Green];
    *host.merge_error.borrow_mut() = Some("Repository rule violations found".to_string());
    host.merge_error_limit.set(Some(1));
    let report = rig.run(&host, true, "athena/bootstrap").unwrap();
    // One land_pr call asked twice, and the second request merged.
    assert_eq!(host.merges.get(), 2);
    assert_eq!(report.link.state, LinkState::Landed);
    assert_eq!(report.link.merged_commit.as_deref(), Some("merged1"));
    assert_eq!(report.checks, Some(Checks::Green));
    assert!(report.merge_requested);
    assert!(
        report
            .warnings
            .iter()
            .all(|w| !w.contains("waiting to merge")),
        "{:?}",
        report.warnings
    );
    assert_eq!(rig.stored(), report.link);
    // The poll's budget was not exceeded, and the retry waited one delay for its read.
    assert_eq!(host.check_reads.get(), 3);
    assert!(host.check_reads.get() <= rig.attempts);
    assert_eq!(sleeps(&rig), 1);
}

#[test]
fn checks_that_turn_green_during_the_poll_with_the_merge_accepted_land_in_the_same_run() {
    let rig = Rig::new();
    let host = FakeHost::new(Checks::Green);
    *host.script.borrow_mut() = vec![Checks::Pending, Checks::Pending, Checks::Green];
    let report = rig.run(&host, true, "athena/bootstrap").unwrap();
    assert_eq!(host.merges.get(), 1);
    assert_eq!(host.check_reads.get(), 3);
    assert_eq!(report.link.state, LinkState::Landed);
    assert_eq!(report.checks, Some(Checks::Green));
    assert_eq!(sleeps(&rig), 2);
}

#[test]
fn checks_still_pending_at_the_end_of_the_poll_after_a_refused_merge_stay_a_wait() {
    let mut rig = Rig::new();
    rig.attempts = 4;
    let host = FakeHost::new(Checks::Pending);
    *host.script.borrow_mut() = vec![Checks::Green];
    *host.merge_error.borrow_mut() = Some("Repository rule violations found".to_string());
    host.merge_error_limit.set(Some(1));
    let report = rig.run(&host, true, "athena/bootstrap").unwrap();
    // The refusal is not retried without a green read, and the poll is read to its end and no further.
    assert_eq!(host.merges.get(), 1);
    assert_eq!(host.check_reads.get(), rig.attempts);
    assert_eq!(report.checks, Some(Checks::Pending));
    assert_eq!(report.link.state, LinkState::Open);
    assert!(report.merge_requested);
    assert!(
        report
            .warnings
            .iter()
            .any(|w| w.contains("Repository rule violations") && w.contains("waiting to merge")),
        "{:?}",
        report.warnings
    );
    // One delay before each read after the refusal's own, and none after the last.
    assert_eq!(sleeps(&rig), (rig.attempts - 2) as usize);
    assert_eq!(rig.stored(), report.link);
}

#[test]
fn a_merge_refused_while_checks_are_pending_then_red_does_not_merge_again() {
    let mut rig = Rig::new();
    rig.attempts = 4;
    let host = FakeHost::new(Checks::Red);
    *host.script.borrow_mut() = vec![Checks::Green, Checks::Pending, Checks::Red];
    *host.merge_error.borrow_mut() = Some("Repository rule violations found".to_string());
    host.merge_error_limit.set(Some(1));
    let report = rig.run(&host, true, "athena/bootstrap").unwrap();
    assert_eq!(host.merges.get(), 1);
    assert_ne!(report.link.state, LinkState::Landed);
    assert_eq!(report.checks, Some(Checks::Pending));
    assert!(host.check_reads.get() <= rig.attempts);
}

#[test]
fn a_merge_refused_for_rule_violations_with_the_checks_settled_stays_an_error() {
    let rig = Rig::new();
    let host = FakeHost::new(Checks::Green);
    *host.merge_error.borrow_mut() = Some("Repository rule violations found".to_string());
    let problem = rig.run(&host, true, "athena/bootstrap").unwrap_err();
    assert!(format!("{problem:#}").contains("Repository rule violations"));
    assert_eq!(host.merges.get(), 1);
}

#[test]
fn another_merge_refusal_while_checks_are_pending_stays_an_error() {
    let rig = Rig::new();
    let host = FakeHost::new(Checks::Green);
    *host.script.borrow_mut() = vec![Checks::Green, Checks::Pending];
    *host.merge_error.borrow_mut() = Some("Pull request is not mergeable".to_string());
    assert!(rig.run(&host, true, "athena/bootstrap").is_err());
}

#[test]
fn with_the_setting_on_and_green_checks_the_rest_merge_is_requested_and_the_job_lands() {
    let rig = Rig::new();
    let host = FakeHost::new(Checks::Green);
    let report = rig.run(&host, true, "athena/bootstrap").unwrap();
    assert_eq!(host.merges.get(), 1);
    assert!(report.merge_requested);
    assert_eq!(report.link.state, LinkState::Landed);
    assert_eq!(report.link.merged_commit.as_deref(), Some("merged1"));
    assert_eq!(rig.stored().state, LinkState::Landed);
}

#[test]
fn red_or_pending_checks_never_trigger_a_merge_even_with_the_setting_on() {
    for checks in [Checks::Red, Checks::Pending] {
        let rig = Rig::new();
        let host = FakeHost::new(checks);
        let report = rig.run(&host, true, "athena/bootstrap").unwrap();
        assert_eq!(host.merges.get(), 0, "{checks:?}");
        assert!(!report.merge_requested);
        assert_eq!(report.checks, Some(checks));
        assert_eq!(report.link.state, LinkState::Open);
    }
    // Pending checks are asked about up to the poll limit, no more.
    let rig = Rig::new();
    let host = FakeHost::new(Checks::Pending);
    rig.run(&host, true, "athena/bootstrap").unwrap();
    assert_eq!(host.check_reads.get(), 3);
}

#[test]
fn no_rerun_is_asked_until_the_failed_run_completes_and_then_exactly_one() {
    let mut rig = Rig::new();
    rig.attempts = 4;
    let host = FakeHost::new(Checks::Red);
    // The first read is red while the run is still going; it is in progress for two looks.
    host.in_progress_looks.set(2);
    *host.script.borrow_mut() = vec![Checks::Red, Checks::Red, Checks::Red];
    let report = rig.run(&host, true, "athena/bootstrap").unwrap();
    assert_eq!(host.reruns.get(), 1);
    // The request came at the third look, the first that showed the run completed.
    assert_eq!(*host.run_looks_at_rerun.borrow(), vec![3]);
    assert!(host.check_reads.get() <= 2 * rig.attempts);
    assert_eq!(report.reruns, 1);
    assert_eq!(report.checks, Some(Checks::Red));
    assert_eq!(host.merges.get(), 0);
}

#[test]
fn a_stale_run_attempt_is_not_taken_as_the_result_of_the_rerun() {
    let rig = Rig::new();
    let host = FakeHost::new(Checks::Red);
    host.stale_looks.set(1);
    *host.script.borrow_mut() = vec![Checks::Red, Checks::Red, Checks::Pending, Checks::Red];
    let report = rig.run(&host, true, "athena/bootstrap").unwrap();
    // One read in the first wait and three in the second: the first of them is stale and ignored.
    assert_eq!(host.check_reads.get(), 4);
    assert_eq!(host.reruns.get(), 1);
    assert_eq!(report.reruns, 1);
    assert_eq!(report.checks, Some(Checks::Red));
    assert_eq!(host.merges.get(), 0);
}

#[test]
fn a_host_that_reports_no_run_attempt_is_trusted_from_the_second_look() {
    let rig = Rig::new();
    let host = FakeHost::new(Checks::Red);
    host.reports_attempt.set(false);
    *host.script.borrow_mut() = vec![Checks::Red, Checks::Red, Checks::Green];
    let report = rig.run(&host, false, "athena/bootstrap").unwrap();
    assert_eq!(host.check_reads.get(), 3);
    assert_eq!(report.checks, Some(Checks::Green));
}

#[test]
fn a_rerun_that_turns_green_is_reported_green_and_merged_when_the_setting_is_on() {
    for merge_via_rest in [true, false] {
        let rig = Rig::new();
        let host = FakeHost::new(Checks::Red);
        *host.script.borrow_mut() = vec![Checks::Red, Checks::Pending, Checks::Green];
        let report = rig.run(&host, merge_via_rest, "athena/bootstrap").unwrap();
        assert_eq!(report.checks, Some(Checks::Green), "{merge_via_rest}");
        assert_eq!(report.reruns, 1);
        assert_eq!(report.failing_test, None);
        assert_eq!(host.reruns.get(), 1);
        assert_eq!(host.merges.get(), u32::from(merge_via_rest));
        assert_eq!(report.merge_requested, merge_via_rest);
    }
}

#[test]
fn a_second_red_merges_nothing_reruns_nothing_more_and_names_the_failing_test() {
    let rig = Rig::new();
    let host = FakeHost::new(Checks::Red);
    *host.log.borrow_mut() = "2026-01-01T00:00:00.1Z test gh::tests::x ... FAILED\n".to_string();
    let report = rig.run(&host, true, "athena/bootstrap").unwrap();
    assert_eq!(host.merges.get(), 0);
    assert!(!report.merge_requested);
    assert_eq!(host.reruns.get(), 1);
    assert_eq!(report.reruns, 1);
    assert_eq!(report.checks, Some(Checks::Red));
    assert_eq!(report.failing_test.as_deref(), Some("gh::tests::x"));
    assert_eq!(report.link.state, LinkState::Open);
}

#[test]
fn checks_still_pending_after_the_bound_give_pending_with_no_rerun_and_no_merge() {
    let rig = Rig::new();
    let host = FakeHost::new(Checks::Pending);
    let report = rig.run(&host, true, "athena/bootstrap").unwrap();
    assert_eq!(report.checks, Some(Checks::Pending));
    assert_eq!(host.check_reads.get(), rig.attempts);
    assert_eq!(host.reruns.get(), 0);
    assert_eq!(host.run_looks.get(), 0);
    assert_eq!(report.reruns, 0);
    assert_eq!(host.merges.get(), 0);
}

#[test]
fn a_rerun_that_never_restarts_ends_pending_and_is_not_repeated() {
    let rig = Rig::new();
    let host = FakeHost::new(Checks::Red);
    host.stale_looks.set(100);
    let report = rig.run(&host, true, "athena/bootstrap").unwrap();
    assert_eq!(report.checks, Some(Checks::Pending));
    assert_eq!(host.reruns.get(), 1);
    assert_eq!(host.merges.get(), 0);
    assert!(host.check_reads.get() <= 2 * rig.attempts);
}

#[test]
fn the_failing_test_is_read_from_a_log() {
    let log = "2026-10-18T10:00:00.1234567Z running 2 tests\n\
                   2026-10-18T10:00:00.2Z test gh::tests::ok ... ok\n\
                   2026-10-18T10:00:00.3Z test odd name here ... FAILED\n\
                   2026-10-18T10:00:00.4Z test gh::tests::bad_one ... FAILED\n\
                   test result: FAILED. 1 passed; 1 failed\n";
    assert_eq!(
        failing_test_name(log).as_deref(),
        Some("gh::tests::bad_one")
    );
    let stdout_only = "---- core::thing stdout ----\nthread panicked\n";
    assert_eq!(
        failing_test_name(stdout_only).as_deref(),
        Some("core::thing")
    );
    assert_eq!(failing_test_name("test a b ... FAILED\n"), None);
    assert_eq!(failing_test_name("test result: FAILED. 0 passed\n"), None);
    let long = format!("test {} ... FAILED\n", "a".repeat(TEST_NAME_LIMIT + 1));
    assert_eq!(failing_test_name(&long), None);
}

#[test]
fn the_runs_reply_is_read_into_states() {
    let reply = json!({"workflow_runs": [
        {"id": 3, "status": "completed", "conclusion": "failure", "run_attempt": 2},
        {"id": 4, "status": "in_progress", "conclusion": null},
        {"status": "queued"}
    ]});
    let runs = parse_ci_runs(&reply);
    assert_eq!(runs.len(), 2);
    assert!(runs[0].failed());
    assert_eq!(runs[0].attempt, Some(2));
    assert!(!runs[1].failed());
    assert_eq!(runs[1].attempt, None);
}

#[test]
fn a_merge_seen_later_is_found_by_number_and_checked_by_content() {
    // Matching fingerprint: landed.
    let rig = Rig::new();
    let host = FakeHost::new(Checks::Green);
    rig.run(&host, false, "athena/bootstrap").unwrap();
    *host.merged.borrow_mut() = Some("merged1".into());
    let report = rig.run(&host, false, "athena/bootstrap").unwrap();
    assert_eq!(report.link.state, LinkState::Landed);
    assert_eq!(report.checks, None);
    assert_eq!(host.opened.get(), 1, "no second pull request");
    assert_eq!(rig.remote.pushes.borrow().len(), 1, "no second push");
    assert_eq!(host.asked.borrow().last(), Some(&42));
    assert_eq!(rig.stored().state, LinkState::Landed);
    assert_eq!(report.link.merged_commit.as_deref(), Some("merged1"));

    // Different content: merged-unverified, never landed.
    let rig = Rig::new();
    let host = FakeHost::new(Checks::Green);
    rig.run(&host, false, "athena/bootstrap").unwrap();
    *host.merged.borrow_mut() = Some("other".into());
    let report = rig.run(&host, false, "athena/bootstrap").unwrap();
    assert_eq!(report.link.state, LinkState::MergedUnverified);
    assert_eq!(report.link.merged_commit.as_deref(), Some("other"));
    assert_eq!(host.merges.get(), 0);
}

#[test]
fn the_client_reads_the_default_branch_from_the_repository() {
    let runner = FakeRunner::new(ALL_METHODS);
    let client = GhClient::new(&runner, "example/project".into());
    assert_eq!(client.default_branch().unwrap(), "trunk");
    let calls = runner.calls.borrow();
    assert_eq!(calls.len(), 1);
    assert_eq!(
        calls[0][..4],
        ["api", "--method", "GET", "repos/example/project"]
    );
}

#[test]
fn the_pull_request_targets_the_host_default_branch_and_the_work_commit() {
    let rig = Rig::new();
    let host = FakeHost::new(Checks::Green);
    let state = StateDir::new(rig.dir.path().to_path_buf());
    let nap = |_: Duration| {};
    let report = land_pr(&LandPr {
        state: &state,
        job: &rig.job,
        branch: "athena/bootstrap",
        commit: "work1",
        verified_fingerprint: "verified",
        pr: PrDraft {
            title: "t",
            body: "b",
            head: "athena/bootstrap",
        },
        squash: &text(),
        host_name: HOST,
        repository: "example/project",
        merge_via_rest: false,
        poll: Poll {
            attempts: 1,
            delay: Duration::ZERO,
            sleep: &nap,
        },
        ancestry: &Anc(true),
        remote: &rig.remote,
        host: &host,
        content: &rig.content,
        records: None,
    })
    .unwrap();
    // The base is what the host reports, whatever the local branch is called.
    assert_eq!(*host.bases.borrow(), vec!["trunk".to_string()]);
    // The pushed commit, the stored head and the checked commit are all the work commit.
    assert_eq!(
        *rig.remote.pushes.borrow(),
        vec![("athena/bootstrap".to_string(), "work1".to_string())]
    );
    assert_eq!(report.link.head, "work1");
    assert_eq!(*host.checked.borrow(), vec!["work1".to_string()]);
}

#[test]
fn the_landed_commit_is_found_by_the_job_and_verified_content_trailers() {
    let dir = tempfile::tempdir().unwrap();
    let git = Git::isolated(dir.path());
    let write = |text: &str, message: &str| {
        std::fs::write(dir.path().join("a.txt"), text).unwrap();
        git.run(["add", "-A"]).unwrap();
        git.run(["commit", "-q", "-m", message]).unwrap();
        git.head().unwrap().unwrap()
    };
    git.run(["init", "-q", "-b", "main"]).unwrap();
    write("a", "base");
    let job = JobId::parse("bootstrap").unwrap();
    // Not landed yet: an error, not a fallback.
    assert!(landed_commit(&git, "HEAD", &job, "fp1").is_err());
    write("b", "Read\n\nAthena-Job: bootstrap\n");
    write(
        "c",
        "Other job\n\nAthena-Job: other\nAthena-Verified-Content: fp1\n",
    );
    assert!(landed_commit(&git, "HEAD", &job, "fp1").is_err());
    let landed = write(
        "d",
        "Change\n\nAthena-Job: bootstrap\nAthena-Verified-Content: fp1\n",
    );
    write("e", "records\n\nAthena-Job: bootstrap\n");
    assert_eq!(landed_commit(&git, "HEAD", &job, "fp1").unwrap(), landed);
    assert!(landed_commit(&git, "HEAD", &job, "fp2").is_err());
}

/// A repository whose branch has no landed commit for the job.
fn unlanded_repo() -> (tempfile::TempDir, Git) {
    let dir = tempfile::tempdir().unwrap();
    let git = Git::isolated(dir.path());
    git.run(["init", "-q", "-b", "main"]).unwrap();
    std::fs::write(dir.path().join("a.txt"), "a").unwrap();
    git.run(["add", "-A"]).unwrap();
    git.run(["commit", "-q", "-m", "base"]).unwrap();
    (dir, git)
}

#[test]
fn a_merged_pull_request_confirms_the_landing_though_the_landed_commit_is_off_this_branch() {
    let rig = Rig::new();
    let host = FakeHost::new(Checks::Green);
    // The first run opens the pull request and stores an open link.
    rig.run(&host, false, "athena/bootstrap").unwrap();
    assert_eq!(rig.stored().state, LinkState::Open);
    // The landed commit is not reachable from this branch.
    let (_dir, git) = unlanded_repo();
    assert!(
        landed_commit(&git, "HEAD", &rig.job, "verified")
            .unwrap_err()
            .to_string()
            .contains("not landed on this branch")
    );
    // The host reports the merge.
    *host.merged.borrow_mut() = Some("merged1".into());
    let state = StateDir::new(rig.dir.path().to_path_buf());
    let report = confirm_existing_merge(&state, &rig.job, &host, &rig.content, "verified").unwrap();
    let report = report.expect("the merge confirms the landing");
    assert_eq!(report.link.state, LinkState::Landed);
    assert_eq!(report.link.merged_commit.as_deref(), Some("merged1"));
    assert_eq!(rig.stored().state, LinkState::Landed);
    assert_eq!(host.asked.borrow().last(), Some(&42));
    // Nothing was pushed or opened, and no merge was requested.
    assert_eq!(rig.remote.pushes.borrow().len(), 1);
    assert_eq!(host.opened.get(), 1);
    assert_eq!(host.merges.get(), 0);
}

#[test]
fn a_merge_of_other_content_is_reported_as_merged_unverified_without_the_landed_commit() {
    let rig = Rig::new();
    let host = FakeHost::new(Checks::Green);
    rig.run(&host, false, "athena/bootstrap").unwrap();
    *host.merged.borrow_mut() = Some("other".into());
    let state = StateDir::new(rig.dir.path().to_path_buf());
    let report = confirm_existing_merge(&state, &rig.job, &host, &rig.content, "verified")
        .unwrap()
        .unwrap();
    assert_eq!(report.link.state, LinkState::MergedUnverified);
    assert_eq!(rig.stored().state, LinkState::MergedUnverified);
}

#[test]
fn an_open_pull_request_or_no_link_keeps_the_not_landed_error() {
    let rig = Rig::new();
    let host = FakeHost::new(Checks::Green);
    let state = StateDir::new(rig.dir.path().to_path_buf());
    // No stored link: the host is not asked, and the caller's error stands.
    assert!(
        confirm_existing_merge(&state, &rig.job, &host, &rig.content, "verified")
            .unwrap()
            .is_none()
    );
    assert!(host.asked.borrow().is_empty());
    let (_dir, git) = unlanded_repo();
    let err = landed_commit(&git, "HEAD", &rig.job, "verified").unwrap_err();
    assert!(err.to_string().contains("not landed on this branch"));

    // A stored link whose pull request is not merged: still no landing.
    rig.run(&host, false, "athena/bootstrap").unwrap();
    assert!(
        confirm_existing_merge(&state, &rig.job, &host, &rig.content, "verified")
            .unwrap()
            .is_none()
    );
    assert_eq!(rig.stored().state, LinkState::Open);
}

#[test]
fn a_new_branch_is_published_at_the_landed_commit() {
    let rig = Rig::new();
    let host = FakeHost::new(Checks::Green);
    let report = rig
        .run_with(&host, false, "athena/bootstrap", "landed1", &Anc(true))
        .unwrap();
    assert_eq!(
        *rig.remote.pushes.borrow(),
        vec![("athena/bootstrap".to_string(), "landed1".to_string())]
    );
    assert_eq!(report.link.head, "landed1");
}

#[test]
fn a_rerun_at_the_same_commit_pushes_nothing() {
    let rig = Rig::new();
    let host = FakeHost::new(Checks::Green);
    rig.run(&host, false, "athena/bootstrap").unwrap();
    rig.run(&host, false, "athena/bootstrap").unwrap();
    assert_eq!(rig.remote.pushes.borrow().len(), 1);
}

/// A pull request opened at `cand1`; then a fix `fix1` is pushed to its branch (the job's commit stays
/// `cand1`, red, and `fix1` is green). Returns the rig and host.
fn pushed_fix() -> (Rig, FakeHost) {
    let rig = Rig::new();
    let host = FakeHost::new(Checks::Green);
    host.per_commit
        .borrow_mut()
        .insert("cand1".into(), Checks::Red);
    host.per_commit
        .borrow_mut()
        .insert("fix1".into(), Checks::Green);
    rig.run(&host, false, "athena/bootstrap").unwrap();
    *rig.remote.head.borrow_mut() = Some("fix1".into());
    *rig.remote.extras.borrow_mut() = vec![("fix1".repeat(10), "Fix the failing test".into())];
    host.checked.borrow_mut().clear();
    (rig, host)
}

#[test]
fn land_pr_judges_the_current_head_not_the_old_commit() {
    let (rig, host) = pushed_fix();
    let reruns_before = host.reruns.get();
    let err = rig
        .run(&host, true, "athena/bootstrap")
        .unwrap_err()
        .to_string();
    // Only the head's checks were read, and they are green; the old red is not reported or re-run.
    assert_eq!(*host.checked.borrow(), vec!["fix1".to_string()]);
    assert!(err.contains("checks of that head are green"), "{err}");
    assert!(!err.contains("are red"), "{err}");
    assert_eq!(host.reruns.get(), reruns_before);
    assert_eq!(host.merges.get(), 0);
    assert_eq!(rig.stored().head, "fix1");
}

#[test]
fn land_pr_merges_when_the_head_is_the_landing_commit() {
    let rig = Rig::new();
    let host = FakeHost::new(Checks::Green);
    let report = rig.run(&host, true, "athena/bootstrap").unwrap();
    assert!(report.merge_requested);
    assert_eq!(host.merges.get(), 1);
    assert_eq!(report.link.state, LinkState::Landed);
}

/// An ancestry that answers yes and records each question.
#[derive(Default)]
struct Spy(RefCell<Vec<(String, String)>>);
impl Ancestry for Spy {
    fn is_ancestor(&self, a: &str, d: &str) -> Result<bool> {
        self.0.borrow_mut().push((a.to_string(), d.to_string()));
        Ok(true)
    }
}

/// Runs the early step for the rig's job at `commit`.
fn early(rig: &Rig, host: &FakeHost, commit: &str) -> Result<()> {
    let state = StateDir::new(rig.dir.path().to_path_buf());
    open_early_pr(&EarlyPr {
        state: &state,
        job: &rig.job,
        commit,
        title: "t",
        repository: "owner/repo",
        ancestry: &Anc(false),
        remote: &rig.remote,
        host,
    })
}

#[test]
fn the_early_step_pushes_and_opens_once_and_never_merges() {
    let rig = Rig::new();
    let host = FakeHost::new(Checks::Green);
    early(&rig, &host, "early1").unwrap();
    assert_eq!(
        *rig.remote.pushes.borrow(),
        vec![("athena/bootstrap".to_string(), "early1".to_string())]
    );
    assert_eq!(host.opened.get(), 1);
    assert_eq!(host.merges.get(), 0);
    let state = StateDir::new(rig.dir.path().to_path_buf());
    let link = load_early_link(&state, &rig.job).unwrap().unwrap();
    assert_eq!((link.pr_number, link.head.as_str()), (42, "early1"));
    assert_eq!(link.repository, "owner/repo");
    assert_eq!(
        load_early(&state, &rig.job).unwrap().as_deref(),
        Some("early1")
    );
    // A second call at the same commit changes nothing and opens no second pull request.
    early(&rig, &host, "early1").unwrap();
    assert_eq!(rig.remote.pushes.borrow().len(), 1);
    assert_eq!(host.opened.get(), 1);
}

#[test]
fn land_pr_replaces_the_early_head_pinned_and_reuses_the_early_pull_request() {
    let rig = Rig::new();
    let host = FakeHost::new(Checks::Green);
    early(&rig, &host, "early1").unwrap();
    let spy = Spy::default();
    let report = rig
        .run_with(&host, true, "athena/bootstrap", "landing1", &spy)
        .unwrap();
    // The same branch, one pinned replace of exactly the early head, and no second push.
    assert_eq!(
        *rig.remote.replaces.borrow(),
        vec![(
            "athena/bootstrap".to_string(),
            "landing1".to_string(),
            "early1".to_string()
        )]
    );
    assert_eq!(rig.remote.pushes.borrow().len(), 1);
    // The replace went through check_replace, which asks how the early head relates to the new one.
    assert_eq!(
        *spy.0.borrow(),
        vec![("early1".to_string(), "landing1".to_string())]
    );
    // The early pull request is reused.
    assert_eq!(host.opened.get(), 1);
    assert_eq!(report.link.pr_number, 42);
    // The head was set to the landing commit before the head check, so the check passed and the merge
    // was guarded with it.
    assert_eq!(report.link.head, "landing1");
    assert_eq!(rig.stored().head, "landing1");
    assert_eq!(*host.merge_heads.borrow(), vec!["landing1".to_string()]);
    assert_eq!(*host.checked.borrow(), vec!["landing1".to_string()]);
    assert_eq!(report.link.state, LinkState::Landed);
    let state = StateDir::new(rig.dir.path().to_path_buf());
    assert_eq!(load_early(&state, &rig.job).unwrap(), None);
}

#[test]
fn land_pr_replaces_an_early_head_that_has_no_pull_request_and_opens_one() {
    // The early push worked and opening failed: the branch holds the early head, no link is stored.
    let rig = Rig::new();
    let host = FakeHost::new(Checks::Green);
    let state = StateDir::new(rig.dir.path().to_path_buf());
    *rig.remote.head.borrow_mut() = Some("early1".into());
    store_early(&state, &rig.job, "early1").unwrap();
    let report = rig
        .run_with(&host, true, "athena/bootstrap", "landing1", &Spy::default())
        .unwrap();
    assert_eq!(rig.remote.replaces.borrow().len(), 1);
    assert!(rig.remote.pushes.borrow().is_empty());
    assert_eq!(host.opened.get(), 1);
    assert_eq!(*host.merge_heads.borrow(), vec!["landing1".to_string()]);
    assert_eq!(report.link.state, LinkState::Landed);
}

#[test]
fn land_pr_still_refuses_a_foreign_head_over_a_stored_early_head() {
    let rig = Rig::new();
    let host = FakeHost::new(Checks::Green);
    early(&rig, &host, "early1").unwrap();
    // Someone else moved the branch.
    *rig.remote.head.borrow_mut() = Some("foreign1".into());
    let err = rig
        .run_with(&host, true, "athena/bootstrap", "landing1", &Anc(true))
        .unwrap_err()
        .to_string();
    assert!(err.contains("is not the job's landing commit"), "{err}");
    assert!(rig.remote.replaces.borrow().is_empty());
    assert_eq!(host.merges.get(), 0);
    assert_eq!(host.opened.get(), 1);
}

/// A host whose reads of the early commit's runs are scripted and logged. Everything else is `inner`.
struct RunHost {
    inner: FakeHost,
    /// Replies to the early commit's run looks, taken from the front; the last repeats. `Err` is an
    /// unreadable reply.
    script: RefCell<Vec<Look>>,
    log: EventLog,
    bound: Duration,
}
/// One look at the early commit's check runs: each job's name and state, or an unreadable reply.
type Look = std::result::Result<Vec<(String, CiRunState)>, ()>;
impl RunHost {
    fn new(rig: &Rig, script: Vec<Look>) -> Self {
        RunHost {
            inner: FakeHost::new(Checks::Green),
            script: RefCell::new(script),
            log: rig.log.clone(),
            bound: Duration::from_secs(60),
        }
    }
}
impl Host for RunHost {
    fn merged_commit(&self, link: &PrLink) -> Result<Option<String>> {
        self.inner.merged_commit(link)
    }
}
impl PrHost for RunHost {
    fn default_branch(&self) -> Result<String> {
        self.inner.default_branch()
    }
    fn open_pr(&self, pr: &NewPr) -> Result<u64> {
        self.inner.open_pr(pr)
    }
    fn checks(&self, commit: &str) -> Result<Checks> {
        self.inner.checks(commit)
    }
    fn merge(&self, number: u64, head: &str, text: &CommitText) -> Result<MergeMethod> {
        self.inner.merge(number, head, text)
    }
    fn ci_runs(&self, commit: &str) -> Result<Vec<CiRunState>> {
        self.inner.ci_runs(commit)
    }
    fn check_run(&self, commit: &str, name: &str) -> Result<Option<CiRunState>> {
        if commit != "early1" {
            return self.inner.check_run(commit, name);
        }
        self.log.borrow_mut().push(format!("check_run {commit}"));
        let mut script = self.script.borrow_mut();
        let reply = if script.len() > 1 {
            script.remove(0)
        } else {
            script[0].clone()
        };
        let jobs = reply.map_err(|()| anyhow::anyhow!("the host did not answer"))?;
        Ok(jobs.into_iter().find(|(n, _)| n == name).map(|(_, r)| r))
    }
    fn rerun_failed(&self, run_id: u64) -> Result<()> {
        self.inner.rerun_failed(run_id)
    }
    fn failing_test(&self, run_id: u64) -> Result<Option<String>> {
        self.inner.failing_test(run_id)
    }
    fn early_run_wait(&self) -> Duration {
        self.bound
    }
}

fn job(name: &str, id: u64, status: &str, conclusion: Option<&str>) -> (String, CiRunState) {
    (
        name.to_string(),
        CiRunState {
            id,
            status: status.into(),
            conclusion: conclusion.map(String::from),
            attempt: None,
        },
    )
}

/// The early commit's check runs where only the job land waits for is present.
fn run_state(status: &str, conclusion: Option<&str>) -> Vec<(String, CiRunState)> {
    vec![job(EARLY_RUN_JOB, 5, status, conclusion)]
}

/// Like [`run_state`], with the candidate's history job failed, as it always is on a candidate.
fn run_state_with_failed_history(
    status: &str,
    conclusion: Option<&str>,
) -> Vec<(String, CiRunState)> {
    let mut jobs = run_state(status, conclusion);
    jobs.push(job("the full history", 6, "completed", Some("failure")));
    jobs
}

#[test]
fn parse_check_run_picks_the_latest_run_of_that_name() {
    let reply = serde_json::json!({"check_runs": [
        {"id": 3, "name": "fmt, clippy, tests", "status": "completed", "conclusion": "failure"},
        {"id": 9, "name": "the full history", "status": "completed", "conclusion": "failure"},
        {"id": 7, "name": "fmt, clippy, tests", "status": "in_progress", "conclusion": null},
    ]});
    let run = parse_check_run(&reply, EARLY_RUN_JOB).unwrap();
    assert_eq!(run.id, 7);
    assert_eq!(run.status, "in_progress");
    assert_eq!(run.conclusion, None);
    assert!(parse_check_run(&reply, "absent").is_none());
    assert!(parse_check_run(&serde_json::json!({}), EARLY_RUN_JOB).is_none());
}

#[test]
fn land_pr_waits_for_the_named_check_run_when_the_history_job_failed() {
    let rig = Rig::new();
    let host = RunHost::new(
        &rig,
        vec![
            Ok(run_state_with_failed_history("in_progress", None)),
            Ok(run_state_with_failed_history("in_progress", None)),
            Ok(run_state_with_failed_history("completed", Some("success"))),
        ],
    );
    let report = land_over_early(&rig, &FakeHost::new(Checks::Green), &host);
    assert_eq!(
        log_of(&rig),
        [
            "check_run early1",
            "sleep 20",
            "check_run early1",
            "sleep 20",
            "check_run early1",
            "replace"
        ]
    );
    assert!(
        report.warnings[0].contains("waited 40s") && report.warnings[0].contains("completed"),
        "{:?}",
        report.warnings
    );
}

#[test]
fn land_pr_pushes_at_once_when_the_named_check_run_failed() {
    for others in ["in_progress", "completed"] {
        let rig = Rig::new();
        let mut jobs = run_state("completed", Some("failure"));
        jobs.push(job("the full history", 6, others, None));
        jobs.push(job("the pull request head", 8, others, None));
        let host = RunHost::new(&rig, vec![Ok(jobs)]);
        let report = land_over_early(&rig, &FakeHost::new(Checks::Green), &host);
        assert_eq!(log_of(&rig), ["check_run early1", "replace"], "{others}");
        assert!(
            report.warnings[0].contains("fmt, clippy, tests failed"),
            "{:?}",
            report.warnings
        );
    }
}

/// Opens the early pull request at `early1`, then lands `landing1` against `host`.
fn land_over_early(rig: &Rig, early_host: &FakeHost, host: &RunHost) -> PrReport {
    early(rig, early_host, "early1").unwrap();
    rig.log.borrow_mut().clear();
    rig.run_with(host, true, "athena/bootstrap", "landing1", &Anc(true))
        .unwrap()
}

fn log_of(rig: &Rig) -> Vec<String> {
    rig.log.borrow().clone()
}

#[test]
fn land_pr_waits_for_the_early_run_before_pushing() {
    let rig = Rig::new();
    let host = RunHost::new(
        &rig,
        vec![
            Ok(run_state("in_progress", None)),
            Ok(run_state("in_progress", None)),
            Ok(run_state("completed", Some("success"))),
        ],
    );
    let report = land_over_early(&rig, &FakeHost::new(Checks::Green), &host);
    assert_eq!(
        log_of(&rig),
        [
            "check_run early1",
            "sleep 20",
            "check_run early1",
            "sleep 20",
            "check_run early1",
            "replace"
        ]
    );
    assert_eq!(report.link.state, LinkState::Landed);
    assert_eq!(report.warnings.len(), 1);
    assert!(
        report.warnings[0].contains("waited 40s") && report.warnings[0].contains("completed"),
        "{:?}",
        report.warnings
    );
}

#[test]
fn land_pr_pushes_at_once_when_the_early_run_is_completed() {
    let rig = Rig::new();
    let host = RunHost::new(&rig, vec![Ok(run_state("completed", Some("success")))]);
    let report = land_over_early(&rig, &FakeHost::new(Checks::Green), &host);
    assert_eq!(log_of(&rig), ["check_run early1", "replace"]);
    assert!(
        report.warnings[0].contains("waited 0s")
            && report.warnings[0].contains("already completed"),
        "{:?}",
        report.warnings
    );
}

#[test]
fn land_pr_pushes_anyway_when_the_early_run_never_completes() {
    let rig = Rig::new();
    let host = RunHost::new(&rig, vec![Ok(run_state("in_progress", None))]);
    let report = land_over_early(&rig, &FakeHost::new(Checks::Green), &host);
    // A 60 second bound: looks at 0, 20, 40 and 60 seconds, three sleeps, then the push.
    let log = log_of(&rig);
    assert_eq!(
        log.iter().filter(|e| *e == "sleep 20").count(),
        3,
        "{log:?}"
    );
    assert_eq!(log.last().map(String::as_str), Some("replace"));
    assert!(report.warnings[0].contains("waited 60s") && report.warnings[0].contains("timed out"));
    assert_eq!(report.link.state, LinkState::Landed);
    assert_eq!(
        *host.inner.merge_heads.borrow(),
        vec!["landing1".to_string()]
    );
    // The default bound a real host uses.
    assert_eq!(
        FakeHost::new(Checks::Green).early_run_wait(),
        Duration::from_secs(600)
    );
}

#[test]
fn land_pr_early_run_failure_changes_nothing() {
    let cases: Vec<(&str, Look)> = vec![
        ("failed", Ok(run_state("completed", Some("failure")))),
        ("failed", Ok(run_state("completed", Some("timed_out")))),
        ("no \"fmt, clippy, tests\" check run", Ok(vec![])),
        ("could not be read", Err(())),
    ];
    // The baseline: the same landing where the early commit shows a plain success.
    let baseline = {
        let rig = Rig::new();
        let host = RunHost::new(&rig, vec![Ok(run_state("completed", Some("success")))]);
        land_over_early(&rig, &FakeHost::new(Checks::Green), &host)
    };
    for (why, reply) in cases {
        let rig = Rig::new();
        let host = RunHost::new(&rig, vec![reply]);
        let report = land_over_early(&rig, &FakeHost::new(Checks::Green), &host);
        assert_eq!(log_of(&rig), ["check_run early1", "replace"], "{why}");
        assert!(report.warnings[0].contains(why), "{:?}", report.warnings);
        assert_eq!(
            *host.inner.merge_heads.borrow(),
            vec!["landing1".to_string()]
        );
        assert_eq!(report.merge_requested, baseline.merge_requested);
        assert_eq!(report.link, baseline.link);
        assert_eq!(report.checks, baseline.checks);
        assert_eq!(report.reruns, baseline.reruns);
    }
}

#[test]
fn land_pr_reports_why_the_early_wait_stopped_only_when_there_is_an_early_head() {
    // No early head: the landing commit is pushed as before, with no look at any run and no note.
    let rig = Rig::new();
    let host = RunHost::new(&rig, vec![Ok(run_state("in_progress", None))]);
    let report = rig
        .run_with(&host, true, "athena/bootstrap", "landing1", &Anc(true))
        .unwrap();
    assert!(log_of(&rig).is_empty(), "{:?}", log_of(&rig));
    assert!(report.warnings.is_empty());
    // The early head is the landing commit: nothing is replaced, so nothing is waited for.
    let rig = Rig::new();
    let host = RunHost::new(&rig, vec![Ok(run_state("in_progress", None))]);
    early(&rig, &FakeHost::new(Checks::Green), "early1").unwrap();
    let report = rig
        .run_with(&host, true, "athena/bootstrap", "early1", &Anc(true))
        .unwrap();
    assert!(log_of(&rig).is_empty(), "{:?}", log_of(&rig));
    assert!(report.warnings.is_empty());
}

#[test]
fn land_pr_guards_the_merge_with_the_current_head_and_pushes_nothing_over_a_newer_one() {
    // Head equals the landing commit: the guard is that head.
    let rig = Rig::new();
    let host = FakeHost::new(Checks::Green);
    rig.run(&host, true, "athena/bootstrap").unwrap();
    assert_eq!(*host.merge_heads.borrow(), vec!["cand1".to_string()]);

    // A newer head: no merge, and no push of any kind after the first publish.
    let (rig, host) = pushed_fix();
    assert!(rig.run(&host, true, "athena/bootstrap").is_err());
    assert!(host.merge_heads.borrow().is_empty());
    assert_eq!(
        *rig.remote.pushes.borrow(),
        vec![("athena/bootstrap".to_string(), "cand1".to_string())]
    );
    assert_eq!(rig.remote.head.borrow().as_deref(), Some("fix1"));
    assert_eq!(rig.stored().head, "fix1");
}

#[test]
fn land_pr_refuses_any_other_head_naming_each_extra_commit_and_why() {
    let (rig, host) = pushed_fix();
    *rig.remote.extras.borrow_mut() = vec![
        ("a".repeat(40), "Fix the failing test".into()),
        ("b".repeat(40), "Declared intervention: hand edit".into()),
    ];
    let err = rig
        .run(&host, true, "athena/bootstrap")
        .unwrap_err()
        .to_string();
    assert!(err.contains(&format!("{} Fix the failing test", "a".repeat(12))));
    assert!(err.contains(&format!("{} Declared intervention", "b".repeat(12))));
    assert!(err.contains("records-history build (D111)"), "{err}");
    assert!(err.contains("declared intervention too"), "{err}");
    assert!(err.contains("squash"), "{err}");
    assert_eq!(host.merges.get(), 0);

    // A head the remote cannot list commits for is still refused, and named.
    *rig.remote.extras.borrow_mut() = vec![];
    let err = rig
        .run(&host, true, "athena/bootstrap")
        .unwrap_err()
        .to_string();
    assert!(err.contains("Refused head: fix1"), "{err}");
    assert_eq!(host.merges.get(), 0);
}

#[test]
fn a_missing_remote_branch_is_an_error_and_nothing_is_merged() {
    let (rig, host) = pushed_fix();
    *rig.remote.head.borrow_mut() = None;
    let err = rig
        .run(&host, true, "athena/bootstrap")
        .unwrap_err()
        .to_string();
    assert!(err.contains("not on the remote"), "{err}");
    assert_eq!(host.merges.get(), 0);
}

#[test]
fn git_remote_lists_the_commits_after_the_landing_commit() {
    let bare_dir = tempfile::tempdir().unwrap();
    let bare = Git::isolated(bare_dir.path());
    bare.run(["init", "-q", "--bare", "-b", "main"]).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let git = Git::isolated(dir.path());
    git.run(["init", "-q", "-b", "main"]).unwrap();
    let step = |text: &str| {
        std::fs::write(dir.path().join("a.txt"), text).unwrap();
        git.run(["add", "-A"]).unwrap();
        git.run(["commit", "-q", "-m", text]).unwrap();
        git.head().unwrap().unwrap()
    };
    let landed = step("landed");
    let x = step("extra one");
    let y = step("extra two");
    git.run(["remote", "add", "origin", bare_dir.path().to_str().unwrap()])
        .unwrap();
    git.run(["push", "-q", "origin", &format!("{y}:refs/heads/work")])
        .unwrap();
    let remote = GitRemote {
        git: &git,
        name: "origin",
    };
    assert_eq!(
        remote.commits_after(&landed, &y).unwrap(),
        vec![
            (x.clone(), "extra one".to_string()),
            (y.clone(), "extra two".to_string())
        ]
    );
    assert!(remote.commits_after(&y, &landed).unwrap().is_empty());
    assert!(remote.commits_after(&y, &y).unwrap().is_empty());
    // Nothing here can replace the remote branch.
    assert_eq!(remote.remote_head("work").unwrap(), Some(y));
}

#[test]
fn git_remote_deletes_a_pushed_branch_and_a_remote_without_delete_refuses() {
    let bare_dir = tempfile::tempdir().unwrap();
    let bare = Git::isolated(bare_dir.path());
    bare.run(["init", "-q", "--bare", "-b", "main"]).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let git = Git::isolated(dir.path());
    git.run(["init", "-q", "-b", "main"]).unwrap();
    std::fs::write(dir.path().join("a.txt"), "x").unwrap();
    git.run(["add", "-A"]).unwrap();
    git.run(["commit", "-q", "-m", "x"]).unwrap();
    let commit = git.head().unwrap().unwrap();
    git.run(["remote", "add", "origin", bare_dir.path().to_str().unwrap()])
        .unwrap();
    let remote = GitRemote {
        git: &git,
        name: "origin",
    };
    let branch = ci_branch(&JobId::parse("20261031-230906-3rze").unwrap());
    assert_eq!(branch, "athena/ci/20261031-230906-3rze");
    remote.push(&branch, &commit).unwrap();
    // A neighbouring branch must survive the delete.
    remote.push("athena/ci/other", &commit).unwrap();
    assert_eq!(remote.remote_head(&branch).unwrap(), Some(commit.clone()));

    remote.delete_branch(&branch).unwrap();
    assert_eq!(remote.remote_head(&branch).unwrap(), None);
    assert_eq!(
        remote.remote_head("athena/ci/other").unwrap(),
        Some(commit.clone())
    );
    // A remote that does not implement the delete refuses rather than doing nothing.
    let refusing = FakeRemote::default();
    let err = refusing.delete_branch(&branch).unwrap_err().to_string();
    assert!(err.contains("cannot delete"), "{err}");
}

/// End to end over real git: the branch holds the landing commit plus a declared-intervention commit.
/// Land refuses naming that commit, requests no merge, and leaves the remote branch untouched.
#[test]
fn land_pr_refuses_a_real_branch_with_a_declared_intervention_after_the_landing() {
    let bare_dir = tempfile::tempdir().unwrap();
    let bare = Git::isolated(bare_dir.path());
    bare.run(["init", "-q", "--bare", "-b", "main"]).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let git = Git::isolated(dir.path());
    git.run(["init", "-q", "-b", "main"]).unwrap();
    let step = |text: &str| {
        std::fs::write(dir.path().join("a.txt"), text).unwrap();
        git.run(["add", "-A"]).unwrap();
        git.run(["commit", "-q", "-m", text]).unwrap();
        git.head().unwrap().unwrap()
    };
    let landed = step("landed");
    let branch = "athena/bootstrap";
    git.run(["remote", "add", "origin", bare_dir.path().to_str().unwrap()])
        .unwrap();
    let remote = GitRemote {
        git: &git,
        name: "origin",
    };
    let rig = Rig::new();
    let host = FakeHost::new(Checks::Green);
    host.per_commit
        .borrow_mut()
        .insert(landed.clone(), Checks::Red);
    let run = |commit: &str| {
        let state = StateDir::new(rig.dir.path().to_path_buf());
        let nap = |_: Duration| {};
        land_pr(&LandPr {
            state: &state,
            job: &rig.job,
            branch,
            commit,
            verified_fingerprint: "verified",
            pr: PrDraft {
                title: "t",
                body: "b",
                head: branch,
            },
            squash: &text(),
            host_name: HOST,
            repository: "example/project",
            merge_via_rest: true,
            poll: Poll {
                attempts: 1,
                delay: Duration::ZERO,
                sleep: &nap,
            },
            ancestry: &git,
            remote: &remote,
            host: &host,
            content: &rig.content,
            records: None,
        })
    };
    // Publish the landing commit; it is red, so it is not merged.
    let first = run(&landed).unwrap();
    assert!(!first.merge_requested);
    let fix = step("fix the failure");
    let intervention = step("Declared intervention: edit by hand");
    git.run([
        "push",
        "-q",
        "origin",
        &format!("{intervention}:refs/heads/{branch}"),
    ])
    .unwrap();
    let err = run(&landed).unwrap_err().to_string();
    assert!(
        err.contains(&format!("{} fix the failure", &fix[..12])),
        "{err}"
    );
    assert!(
        err.contains(&format!(
            "{} Declared intervention: edit by hand",
            &intervention[..12]
        )),
        "{err}"
    );
    assert!(err.contains("records-history build (D111)"), "{err}");
    assert!(err.contains("are green"), "{err}");
    assert_eq!(host.merges.get(), 0);
    let held = bare.rev_parse(&format!("refs/heads/{branch}")).unwrap();
    assert_eq!(held.as_deref(), Some(intervention.as_str()));
}

#[test]
fn a_push_the_guard_refuses_opens_nothing() {
    // Another branch.
    let rig = Rig::new();
    let host = FakeHost::new(Checks::Green);
    assert!(rig.run(&host, true, "main").is_err());
    assert!(rig.remote.pushes.borrow().is_empty());
    assert_eq!(host.opened.get(), 0);

    // A remote branch that is not an ancestor of the candidate.
    let rig = Rig::new();
    *rig.remote.head.borrow_mut() = Some("rewritten".into());
    let state = StateDir::new(rig.dir.path().to_path_buf());
    let nap = |_: Duration| {};
    let host = FakeHost::new(Checks::Green);
    let refused = land_pr(&LandPr {
        state: &state,
        job: &rig.job,
        branch: "athena/bootstrap",
        commit: "cand1",
        verified_fingerprint: "verified",
        pr: PrDraft {
            title: "t",
            body: "b",
            head: "athena/bootstrap",
        },
        squash: &text(),
        host_name: HOST,
        repository: "example/project",
        merge_via_rest: true,
        poll: Poll {
            attempts: 1,
            delay: Duration::ZERO,
            sleep: &nap,
        },
        ancestry: &Anc(false),
        remote: &rig.remote,
        host: &host,
        content: &rig.content,
        records: None,
    });
    assert!(refused.is_err());
    assert!(rig.remote.pushes.borrow().is_empty());
    assert_eq!(host.opened.get(), 0);
    assert_eq!(load_link(&state, &rig.job).unwrap(), None);
}

// ---- refused host calls: the status, the record and the bounded retry ----

#[test]
fn the_status_is_read_from_the_text_gh_prints() {
    // The form `gh api` prints for a refused call.
    assert_eq!(parse_status("gh: Method Not Allowed (HTTP 405)"), Some(405));
    assert_eq!(parse_status("gh: Server Error (HTTP 500)\n"), Some(500));
    assert_eq!(
        parse_status("gh: Merge failed (HTTP 405) after HTTP 500"),
        Some(405)
    );
    assert_eq!(parse_status("gh: connection refused"), None);
    assert_eq!(parse_status("HTTP 4050"), None);
    assert_eq!(parse_status("HTTP 999"), None);
    assert_eq!(parse_status("HTTP 40"), None);
    assert_eq!(parse_status(""), None);
    for status in [500, 502, 503, 504] {
        assert!(is_transient(Some(status)));
    }
    for status in [400, 404, 405, 422, 501] {
        assert!(!is_transient(Some(status)));
    }
    assert!(!is_transient(None));
}

/// A host that fails the merge request with the given statuses, one per call, then (unless `always` is
/// set) lets it through.
struct Refusing {
    failures: RefCell<std::collections::VecDeque<Option<u16>>>,
    always: Option<Option<u16>>,
    merged: Cell<bool>,
    merge_calls: Cell<u32>,
    other_calls: Cell<u32>,
}
impl Refusing {
    fn new(failures: &[Option<u16>], always: Option<Option<u16>>) -> Self {
        Refusing {
            failures: RefCell::new(failures.iter().copied().collect()),
            always,
            merged: Cell::new(false),
            merge_calls: Cell::new(0),
            other_calls: Cell::new(0),
        }
    }
}
impl Runner for Refusing {
    fn gh(&self, args: &[String]) -> Result<String> {
        let path = args.iter().find(|a| a.starts_with("repos/")).unwrap();
        if !path.ends_with("/merge") {
            self.other_calls.set(self.other_calls.get() + 1);
            return Ok(if path == "repos/example/project" {
                ALL_METHODS.to_string()
            } else if path.ends_with("/pulls") {
                r#"{"number": 7}"#.to_string()
            } else if path.contains("/pulls/") {
                if self.merged.get() {
                    r#"{"merged": true, "merge_commit_sha": "merged1"}"#.to_string()
                } else {
                    r#"{"merged": false}"#.to_string()
                }
            } else if path.contains("check-runs") {
                required_green_reply()
            } else {
                r#"{"state": "success", "statuses": []}"#.to_string()
            });
        }
        self.merge_calls.set(self.merge_calls.get() + 1);
        let refusal = match self.always {
            Some(status) => Some(status),
            None => self.failures.borrow_mut().pop_front(),
        };
        match refusal {
            Some(status_code) => Err(GhFailure {
                call: "api".into(),
                status_code,
                text: "refused".into(),
            }
            .into()),
            None => {
                self.merged.set(true);
                Ok("{}".to_string())
            }
        }
    }
}

/// Lands over REST through a client on `runner`, with a log of its refusals.
fn land_through(runner: &Refusing, rig: &Rig) -> (Result<PrReport>, Vec<HostError>) {
    let log = HostErrorLog::new(rig.job.clone(), WorkPhase::Landing);
    let client = GhClient {
        log: Some(&log),
        retry: Retry {
            attempts: 3,
            delay: Duration::ZERO,
        },
        ..GhClient::new(runner, "example/project".into())
    };
    let result = rig.run_with(&client, true, "athena/bootstrap", "cand1", &Anc(true));
    (result, log.entries())
}

#[test]
fn a_500_twice_then_success_lands_with_two_host_errors_and_no_error_for_the_user() {
    let runner = Refusing::new(&[Some(500), Some(500)], None);
    let rig = Rig::new();
    let (result, errors) = land_through(&runner, &rig);
    let report = result.expect("a transient failure is retried, not shown");
    assert_eq!(report.link.state, LinkState::Landed);
    assert!(report.merge_requested);
    assert_eq!(runner.merge_calls.get(), 3);
    assert_eq!(errors.len(), 2);
    for error in &errors {
        assert_eq!(error.status_code, Some(500));
        assert_eq!(error.operation, HostOperation::Merge);
        assert_eq!(error.phase, WorkPhase::Landing);
        assert_eq!(error.job, rig.job);
        assert_eq!(error.message_class, MessageClass::ServerError);
    }
    assert_ne!(errors[0].id, errors[1].id);
}

#[test]
fn a_persistent_500_stops_at_the_bound_and_the_error_reaches_the_user() {
    let runner = Refusing::new(&[], Some(Some(500)));
    let rig = Rig::new();
    let (result, errors) = land_through(&runner, &rig);
    let error = result.unwrap_err();
    let failure = error.downcast_ref::<GhFailure>().expect("the host's error");
    assert_eq!(failure.status_code, Some(500));
    assert_eq!(runner.merge_calls.get(), 3, "three calls in all, then stop");
    assert_eq!(errors.len(), 3);
    // The pull request was opened and stays open: a rerun finds it by its number.
    assert_eq!(rig.stored().state, LinkState::Open);
}

#[test]
fn a_refusal_that_is_not_transient_is_recorded_once_and_not_retried() {
    for status in [Some(405), Some(404), Some(422), Some(403), Some(501), None] {
        let runner = Refusing::new(&[], Some(status));
        let rig = Rig::new();
        let (result, errors) = land_through(&runner, &rig);
        assert!(result.is_err(), "{status:?}");
        assert_eq!(runner.merge_calls.get(), 1, "{status:?}");
        assert_eq!(errors.len(), 1, "{status:?}");
        assert_eq!(errors[0].status_code, status);
        assert_eq!(errors[0].operation, HostOperation::Merge);
        assert_eq!(errors[0].message_class, MessageClass::of_status(status));
    }
}

/// A host that refuses the merge request with the scripted replies (status and text), one per call, then lets
/// it through. Its required check is green until a refusal other than a 5xx is answered, and then in progress
/// when `pending_after` is set. After that refusal one read of the commit status fails with a 500 (so a
/// check read is logged after the refusal and retried).
struct PendingMerge {
    refusals: RefCell<std::collections::VecDeque<(u16, &'static str)>>,
    pending_after: bool,
    pending: Cell<bool>,
    status_failures: Cell<u32>,
    merged: Cell<bool>,
    /// How many reads of the check runs still show the check in progress once it is pending; the next read
    /// shows it finished. Unset: it stays in progress.
    green_after_reads: Cell<Option<u32>>,
}
impl PendingMerge {
    fn new(refusals: &[(u16, &'static str)], pending_after: bool) -> Self {
        PendingMerge {
            refusals: RefCell::new(refusals.iter().copied().collect()),
            pending_after,
            pending: Cell::new(false),
            status_failures: Cell::new(0),
            merged: Cell::new(false),
            green_after_reads: Cell::new(None),
        }
    }

    /// The check turns green after `reads` reads of the check runs that find it in progress.
    fn turning_green_after(self, reads: u32) -> Self {
        self.green_after_reads.set(Some(reads));
        self
    }
}
impl Runner for PendingMerge {
    fn gh(&self, args: &[String]) -> Result<String> {
        let path = args.iter().find(|a| a.starts_with("repos/")).unwrap();
        if path.ends_with("/merge") {
            return match self.refusals.borrow_mut().pop_front() {
                Some((status, text)) => {
                    if status < 500 && self.pending_after {
                        self.pending.set(true);
                        self.status_failures.set(1);
                    }
                    Err(GhFailure {
                        call: "api".into(),
                        status_code: Some(status),
                        text: text.into(),
                    }
                    .into())
                }
                None => {
                    self.merged.set(true);
                    Ok("{}".to_string())
                }
            };
        }
        if path.ends_with("/status") && self.status_failures.get() > 0 {
            self.status_failures.set(self.status_failures.get() - 1);
            return Err(GhFailure {
                call: "api".into(),
                status_code: Some(500),
                text: "server error".into(),
            }
            .into());
        }
        Ok(if path == "repos/example/project" {
            ALL_METHODS.to_string()
        } else if path.ends_with("/pulls") {
            r#"{"number": 7}"#.to_string()
        } else if path.contains("/pulls/") {
            if self.merged.get() {
                r#"{"merged": true, "merge_commit_sha": "merged1"}"#.to_string()
            } else {
                r#"{"merged": false}"#.to_string()
            }
        } else if path.contains("check-runs") {
            if self.pending.get() {
                match self.green_after_reads.get() {
                    Some(0) => self.pending.set(false),
                    Some(left) => self.green_after_reads.set(Some(left - 1)),
                    None => {}
                }
            }
            if self.pending.get() {
                json!({"check_runs": [
                    {"id": 1, "name": EARLY_RUN_JOB, "status": "in_progress", "conclusion": null}
                ]})
                .to_string()
            } else {
                required_green_reply()
            }
        } else {
            r#"{"state": "success", "statuses": []}"#.to_string()
        })
    }
}

const RULES: &str = "Repository rule violations found";

/// Lands over REST through a client on `runner`; returns the result and the log of refusals.
fn land_pending(runner: &PendingMerge) -> (Result<PrReport>, Vec<HostError>) {
    let rig = Rig::new();
    let log = HostErrorLog::new(rig.job.clone(), WorkPhase::Landing);
    let client = GhClient {
        log: Some(&log),
        retry: Retry {
            attempts: 3,
            delay: Duration::ZERO,
        },
        ..GhClient::new(runner, "example/project".into())
    };
    let result = rig.run_with(&client, true, "athena/bootstrap", "cand1", &Anc(true));
    (result, log.entries())
}

#[test]
fn a_rule_refusal_while_checks_are_pending_is_marked_on_its_own_merge_entry() {
    for status in [405, 422] {
        let runner = PendingMerge::new(&[(status, RULES)], true);
        let (result, errors) = land_pending(&runner);
        let report = result.expect("a refusal while checks are pending is a wait");
        assert_eq!(report.checks, Some(Checks::Pending));
        let merge: Vec<usize> = (0..errors.len())
            .filter(|i| errors[*i].operation == HostOperation::Merge)
            .collect();
        assert_eq!(merge.len(), 1, "{status}");
        let at = merge[0];
        assert_eq!(errors[at].status_code, Some(status));
        assert!(errors[at].checks_pending, "{status}");
        // Entries come after the refusal (the failed read of the checks), and none of them is marked.
        assert!(at + 1 < errors.len(), "{status}: {errors:?}");
        assert!(
            errors
                .iter()
                .filter(|e| e.operation != HostOperation::Merge)
                .all(|e| !e.checks_pending && e.status_code == Some(500))
        );
        assert_eq!(errors.iter().filter(|e| e.checks_pending).count(), 1);
    }
}

#[test]
fn a_refused_then_accepted_landing_leaves_only_the_pending_marked_refusal_in_the_log_and_d87_does_not_match_turn_green()
 {
    // The check is in progress for the client's own read after the refusal and for the poll's read, then
    // finished: the retry in the same land_pr call is accepted.
    let runner = PendingMerge::new(&[(422, RULES)], true).turning_green_after(2);
    let (result, errors) = land_pending(&runner);
    let report = result.expect("the checks turned green inside the poll");
    assert_eq!(report.link.state, LinkState::Landed);
    assert_eq!(report.checks, Some(Checks::Green));
    assert!(runner.merged.get());
    let merges: Vec<&HostError> = errors
        .iter()
        .filter(|e| e.operation == HostOperation::Merge)
        .collect();
    assert_eq!(merges.len(), 1, "{errors:?}");
    assert_eq!(merges[0].status_code, Some(422));
    assert!(merges[0].checks_pending);
    for signal in crate::watcher::host_error_signals().unwrap() {
        assert!(
            errors.iter().all(|e| !signal.matches(e)),
            "{}: {errors:?}",
            signal.name
        );
    }
}

#[test]
fn only_the_pending_refusal_is_marked_when_an_earlier_merge_call_was_retried() {
    let runner = PendingMerge::new(&[(500, "server error"), (422, RULES)], true);
    let (result, errors) = land_pending(&runner);
    assert!(result.is_ok());
    let merges: Vec<&HostError> = errors
        .iter()
        .filter(|e| e.operation == HostOperation::Merge)
        .collect();
    assert_eq!(merges.len(), 2);
    assert_eq!(merges[0].status_code, Some(500));
    assert!(!merges[0].checks_pending);
    assert_eq!(merges[1].status_code, Some(422));
    assert!(merges[1].checks_pending);
    assert_eq!(errors.iter().filter(|e| e.checks_pending).count(), 1);
}

#[test]
fn a_rule_refusal_with_the_checks_settled_is_logged_unmarked() {
    for status in [405, 422] {
        let runner = PendingMerge::new(&[(status, RULES)], false);
        let (result, errors) = land_pending(&runner);
        assert!(result.is_err(), "{status}");
        assert_eq!(errors.len(), 1, "{status}");
        assert_eq!(errors[0].status_code, Some(status));
        assert!(!errors[0].checks_pending, "{status}");
    }
}

#[test]
fn a_refusal_that_is_not_a_rule_violation_is_unmarked_even_while_checks_are_pending() {
    for status in [405, 422] {
        let runner = PendingMerge::new(&[(status, "Merge commits are not allowed")], true);
        let (result, errors) = land_pending(&runner);
        assert!(result.is_err(), "{status}");
        assert!(errors.iter().all(|e| !e.checks_pending), "{status}");
        assert_eq!(errors[0].status_code, Some(status));
    }
}

#[test]
fn a_failed_read_of_the_checks_leaves_the_refusal_unmarked() {
    // The status read fails on every try, so the check read after the refusal gives no answer.
    struct NoStatus(PendingMerge);
    impl Runner for NoStatus {
        fn gh(&self, args: &[String]) -> Result<String> {
            let path = args.iter().find(|a| a.starts_with("repos/")).unwrap();
            if path.ends_with("/status") && self.0.pending.get() {
                return Err(GhFailure {
                    call: "api".into(),
                    status_code: Some(404),
                    text: "gone".into(),
                }
                .into());
            }
            self.0.gh(args)
        }
    }
    let runner = NoStatus(PendingMerge::new(&[(405, RULES)], true));
    let rig = Rig::new();
    let log = HostErrorLog::new(rig.job.clone(), WorkPhase::Landing);
    let client = GhClient {
        log: Some(&log),
        ..GhClient::new(&runner, "example/project".into())
    };
    assert!(
        rig.run_with(&client, true, "athena/bootstrap", "cand1", &Anc(true))
            .is_err()
    );
    let merge = log
        .entries()
        .into_iter()
        .find(|e| e.operation == HostOperation::Merge)
        .unwrap();
    assert_eq!(merge.status_code, Some(405));
    assert!(!merge.checks_pending);
}

#[test]
fn a_failure_that_is_not_a_host_refusal_is_not_recorded() {
    struct Missing;
    impl Runner for Missing {
        fn gh(&self, _: &[String]) -> Result<String> {
            bail!("running gh; is the GitHub client installed?")
        }
    }
    let log = HostErrorLog::new(JobId::parse("bootstrap").unwrap(), WorkPhase::Landing);
    let client = GhClient {
        log: Some(&log),
        ..GhClient::new(&Missing, "example/project".into())
    };
    assert!(client.default_branch().is_err());
    assert!(log.entries().is_empty());
}

/// A host whose check-runs reply is set by the test, and which logs every path it serves. A merge succeeds.
struct Reporting {
    runs: Value,
    paths: RefCell<Vec<String>>,
    merged: Cell<bool>,
}
impl Reporting {
    fn new(runs: Vec<Value>) -> Self {
        Reporting {
            runs: json!({"check_runs": runs}),
            paths: RefCell::new(Vec::new()),
            merged: Cell::new(false),
        }
    }
    fn reads_of(&self, part: &str) -> usize {
        self.paths
            .borrow()
            .iter()
            .filter(|p| p.contains(part))
            .count()
    }
}
impl Runner for Reporting {
    fn gh(&self, args: &[String]) -> Result<String> {
        let path = args.iter().find(|a| a.starts_with("repos/")).unwrap();
        self.paths.borrow_mut().push(path.clone());
        Ok(if path == "repos/example/project" {
            ALL_METHODS.to_string()
        } else if path.ends_with("/merge") {
            self.merged.set(true);
            "{}".to_string()
        } else if path.ends_with("/pulls") {
            r#"{"number": 7}"#.to_string()
        } else if path.contains("/pulls/") {
            if self.merged.get() {
                r#"{"merged": true, "merge_commit_sha": "merged1"}"#.to_string()
            } else {
                r#"{"merged": false}"#.to_string()
            }
        } else if path.contains("check-runs") {
            self.runs.to_string()
        } else if path.ends_with("/status") {
            r#"{"state": "success", "statuses": []}"#.to_string()
        } else {
            "{}".to_string()
        })
    }
}

#[test]
fn an_optional_red_check_reaches_the_report_as_a_warning_and_the_job_lands() {
    let runner = Reporting::new(vec![required_run(1, "success"), head_run("failure")]);
    let rig = Rig::new();
    let client = GhClient::new(&runner, "example/project".into());
    let report = rig
        .run_with(&client, true, "athena/bootstrap", "cand1", &Anc(true))
        .unwrap();
    assert_eq!(report.link.state, LinkState::Landed);
    assert!(report.merge_requested);
    assert_eq!(report.checks, Some(Checks::Green));
    let notes: Vec<_> = report
        .warnings
        .iter()
        .filter(|w| w.contains("pull request head"))
        .collect();
    assert_eq!(notes.len(), 1, "{:?}", report.warnings);
}

#[test]
fn an_optional_red_check_with_the_setting_off_leaves_the_pull_request_waiting_and_green() {
    let runner = Reporting::new(vec![required_run(1, "success"), head_run("failure")]);
    let rig = Rig::new();
    let client = GhClient::new(&runner, "example/project".into());
    let report = rig
        .run_with(&client, false, "athena/bootstrap", "cand1", &Anc(true))
        .unwrap();
    assert_eq!(report.link.state, LinkState::Open);
    assert!(!report.merge_requested);
    assert_eq!(report.checks, Some(Checks::Green));
    assert_eq!(report.reruns, 0);
    assert!(
        report
            .warnings
            .iter()
            .any(|w| w.contains("pull request head")),
        "{:?}",
        report.warnings
    );
}

#[test]
fn a_red_required_check_is_still_red_and_nothing_is_merged() {
    let runner = Reporting::new(vec![required_run(1, "failure"), head_run("success")]);
    let rig = Rig::new();
    let client = GhClient::new(&runner, "example/project".into());
    let report = rig
        .run_with(&client, true, "athena/bootstrap", "cand1", &Anc(true))
        .unwrap();
    assert_eq!(report.checks, Some(Checks::Red));
    assert!(!report.merge_requested);
    assert_eq!(report.link.state, LinkState::Open);
}

#[test]
fn a_missing_required_check_stays_pending_and_nothing_is_merged() {
    let runner = Reporting::new(vec![head_run("success")]);
    let rig = Rig::new();
    let client = GhClient::new(&runner, "example/project".into());
    let report = rig
        .run_with(&client, true, "athena/bootstrap", "cand1", &Anc(true))
        .unwrap();
    assert_eq!(report.checks, Some(Checks::Pending));
    assert!(!report.merge_requested);
}

#[test]
fn the_verdict_and_the_notes_come_from_one_read_of_the_check_runs_and_the_status() {
    let runner = Reporting::new(vec![required_run(1, "success"), head_run("failure")]);
    let client = GhClient::new(&runner, "example/project".into());
    let report = client.check_report("abc").unwrap();
    assert_eq!(report.checks, Checks::Green);
    assert_eq!(report.notes.len(), 1, "{:?}", report.notes);
    assert!(report.notes[0].contains("pull request head"));
    assert_eq!(runner.reads_of("commits/abc/check-runs"), 1);
    assert_eq!(runner.reads_of("commits/abc/status"), 1);
    assert_eq!(
        runner.paths.borrow().len(),
        2,
        "{:?}",
        runner.paths.borrow()
    );
}

fn failure(status_code: Option<u16>, text: &str) -> GhFailure {
    GhFailure {
        call: "repos/example/project".into(),
        status_code,
        text: text.into(),
    }
}

#[test]
fn timeouts_and_connection_resets_are_transient_and_auth_and_4xx_are_not() {
    let reason = |f: GhFailure| f.transient_reason();
    assert_eq!(reason(failure(Some(503), "")).as_deref(), Some("HTTP 503"));
    assert_eq!(
        reason(failure(None, "Get \"https://api.github.com\": i/o timeout")).as_deref(),
        Some("timeout")
    );
    assert_eq!(
        reason(failure(None, "read tcp: connection reset by peer")).as_deref(),
        Some("connection reset")
    );
    for (status, text) in [
        (Some(404), "Not Found"),
        (Some(401), "Bad credentials"),
        (Some(403), "Forbidden"),
        // A status decides on its own, whatever the words.
        (Some(404), "request timeout"),
        (
            None,
            "You are not logged into any GitHub hosts. Run gh auth login",
        ),
        (None, "gh: unknown failure"),
    ] {
        assert_eq!(reason(failure(status, text)), None, "{status:?} {text}");
    }
}

#[test]
fn the_wait_doubles_with_each_failure_and_jitter_adds_up_to_half() {
    let retry = Retry {
        attempts: 3,
        delay: Duration::from_secs(2),
    };
    assert_eq!(retry.wait(1, 0), Duration::from_secs(2));
    assert_eq!(retry.wait(2, 0), Duration::from_secs(4));
    assert_eq!(retry.wait(2, 999), Duration::from_millis(4000 + 1998));
    assert_eq!(retry.wait(1, 1000), retry.wait(1, 0));
    let none = Retry {
        attempts: 3,
        delay: Duration::ZERO,
    };
    assert_eq!(none.wait(3, 500), Duration::ZERO);
}

/// Fails each call with the given failures in turn, then answers with an empty object.
struct Scripted {
    failures: RefCell<std::collections::VecDeque<GhFailure>>,
    calls: Cell<u32>,
}
impl Runner for Scripted {
    fn gh(&self, _: &[String]) -> Result<String> {
        self.calls.set(self.calls.get() + 1);
        match self.failures.borrow_mut().pop_front() {
            Some(f) => Err(f.into()),
            None => Ok(r#"{"default_branch": "trunk"}"#.to_string()),
        }
    }
}

struct Lines(RefCell<Vec<String>>);
impl Ui for Lines {
    fn line(&self, text: &str) {
        self.0.borrow_mut().push(text.to_string());
    }
}

/// Calls `default_branch` against a runner that fails with `failures`; returns the outcome, the number of
/// calls and the retry lines.
fn scripted(failures: Vec<GhFailure>) -> (Result<String>, u32, Vec<String>) {
    let runner = Scripted {
        failures: RefCell::new(failures.into()),
        calls: Cell::new(0),
    };
    let lines = Lines(RefCell::new(vec![]));
    let client = GhClient {
        retry: Retry {
            attempts: 3,
            delay: Duration::ZERO,
        },
        ui: Some(&lines),
        ..GhClient::new(&runner, "example/project".into())
    };
    let result = client.default_branch();
    (result, runner.calls.get(), lines.0.into_inner())
}

#[test]
fn timeouts_and_resets_are_retried_and_404_and_auth_failures_are_not() {
    for text in ["dial tcp: i/o timeout", "read: connection reset by peer"] {
        let (result, calls, lines) = scripted(vec![failure(None, text)]);
        assert_eq!(result.unwrap(), "trunk", "{text}");
        assert_eq!(calls, 2, "{text}");
        assert_eq!(lines.len(), 1);
    }
    for (status, text) in [
        (Some(404), "Not Found"),
        (Some(401), "Bad credentials"),
        (Some(403), "Forbidden"),
        (None, "You are not logged into any GitHub hosts"),
    ] {
        let (result, calls, lines) = scripted(vec![failure(status, text); 3]);
        assert!(result.is_err());
        assert_eq!(calls, 1, "{status:?} {text}");
        assert!(lines.is_empty());
    }
}

#[test]
fn each_retry_is_logged_with_the_command_status_and_attempt_and_the_last_error_names_them() {
    let (result, calls, lines) = scripted(vec![failure(Some(500), "boom"); 3]);
    assert_eq!(calls, 3);
    assert_eq!(lines.len(), 2);
    assert!(lines[0].contains("repos/example/project"), "{lines:?}");
    assert!(lines[0].contains("HTTP 500"), "{lines:?}");
    assert!(lines[0].contains("attempt 1 of 3"), "{lines:?}");
    assert!(lines[1].contains("attempt 2 of 3"), "{lines:?}");
    let error = result.unwrap_err();
    let message = error.to_string();
    assert!(message.contains("repos/example/project"), "{message}");
    assert!(message.contains("HTTP 500"), "{message}");
    assert!(message.contains("3 attempts"), "{message}");
    assert!(error.downcast_ref::<GhFailure>().is_some());
}

#[test]
fn the_stored_record_has_no_text_of_the_host() {
    let runner = Refusing::new(&[], Some(Some(405)));
    let rig = Rig::new();
    let (_, errors) = land_through(&runner, &rig);
    let json = athena_data::records::AnyRecord::HostError(errors[0].clone()).to_json();
    assert!(!json.contains("refused"), "{json}");
    assert!(json.contains("\"status_code\": 405"), "{json}");
}

/// `land_pr` with the real records sink, a real repository, a bare remote and a fake host
/// (`docs/design/records-history.md` §5.2, §5.3, §6.1, §8).
mod records_flow {
    use super::*;
    use athena_git::records_branch::RECORDS_REF;
    use std::rc::Rc;

    const JOB: &str = "20261024-115923-02gf";
    /// The commit the fake host makes: a valid sha, as the landing record requires.
    const HOST_COMMIT: &str = "0123456789abcdef0123456789abcdef01234567";

    struct World {
        _bare_dir: tempfile::TempDir,
        bare: Git,
        _work_dir: tempfile::TempDir,
        git: Git,
        state_dir: tempfile::TempDir,
        /// The remote main's tip when the pull request was opened.
        base: String,
        head: String,
        remote: FakeRemote,
        content: FakeContent,
        job: JobId,
    }

    impl World {
        fn new() -> Self {
            let bare_dir = tempfile::tempdir().unwrap();
            let bare = Git::isolated(bare_dir.path());
            // The fake host's default branch is `trunk`.
            bare.run(["init", "-q", "--bare", "-b", "trunk"]).unwrap();
            let work_dir = tempfile::tempdir().unwrap();
            let git = Git::isolated(work_dir.path());
            git.run(["init", "-q", "-b", "trunk"]).unwrap();
            let url = bare_dir.path().to_str().unwrap().to_string();
            git.run(["remote", "add", "origin", &url]).unwrap();
            std::fs::write(work_dir.path().join("a.txt"), "a").unwrap();
            git.run(["add", "-A"]).unwrap();
            git.run(["commit", "-q", "-m", "init"]).unwrap();
            git.run(["push", "-q", "origin", "trunk"]).unwrap();
            let base = git.head().unwrap().unwrap();
            git.run(["checkout", "-q", "-b", &format!("athena/{JOB}")])
                .unwrap();
            let mut world = World {
                _bare_dir: bare_dir,
                bare,
                _work_dir: work_dir,
                git,
                state_dir: tempfile::tempdir().unwrap(),
                base,
                head: String::new(),
                remote: FakeRemote::default(),
                content: FakeContent(BTreeMap::from([(HOST_COMMIT, "verified")])),
                job: JobId::parse(JOB).unwrap(),
            };
            // The pull request's one commit lands the job: its work, with its candidate, verification
            // and landed outcome.
            let mut files = crate::land::fixtures::landed(&world.job);
            files.push(crate::land::fixtures::plain("b.txt", "b.txt"));
            world.add_files(&files, "Work");
            world
        }

        /// A commit on the work branch, pushed, so the pull request's head moves to it.
        fn add_commit(&mut self, file: &str, message: &str) -> String {
            self.add_files(&[crate::land::fixtures::plain(file, file)], message)
        }

        /// A commit of `files` on the work branch, pushed, so the pull request's head moves to it.
        fn add_files(&mut self, files: &[crate::land::fixtures::File], message: &str) -> String {
            self.head = crate::land::fixtures::commit(&self.git, files, message);
            self.git
                .run(["push", "-q", "-f", "origin", &format!("athena/{JOB}")])
                .unwrap();
            *self.remote.head.borrow_mut() = Some(self.head.clone());
            self.head.clone()
        }

        fn host(&self) -> FakeHost {
            let mut host = FakeHost::new(Checks::Green);
            host.merge_makes = HOST_COMMIT;
            host
        }

        fn sink(&self) -> GitLandingRecords<'_> {
            GitLandingRecords::for_remote(&self.git, "origin").unwrap()
        }

        fn run(&self, host: &FakeHost, records: Option<&dyn LandingRecords>) -> Result<PrReport> {
            self.run_polling(host, records, 1)
        }

        /// Lands with a poll of `attempts` looks.
        fn run_polling(
            &self,
            host: &FakeHost,
            records: Option<&dyn LandingRecords>,
            attempts: u32,
        ) -> Result<PrReport> {
            let state = StateDir::new(self.state_dir.path().to_path_buf());
            let nap = |_: Duration| {};
            land_pr(&LandPr {
                state: &state,
                job: &self.job,
                branch: &format!("athena/{JOB}"),
                commit: &self.head,
                verified_fingerprint: "verified",
                pr: PrDraft {
                    title: "t",
                    body: "b",
                    head: "athena/x",
                },
                squash: &text(),
                host_name: HOST,
                repository: "example/project",
                merge_via_rest: true,
                poll: Poll {
                    attempts,
                    delay: Duration::ZERO,
                    sleep: &nap,
                },
                ancestry: &Anc(true),
                remote: &self.remote,
                host,
                content: &self.content,
                records,
            })
        }

        fn remote_tip(&self) -> Option<String> {
            self.bare.rev_parse(RECORDS_REF).unwrap()
        }

        /// The records on the remote branch, oldest commit first, with the commit that added each.
        fn records(&self) -> Vec<(String, HistoryRecord)> {
            let Some(tip) = self.remote_tip() else {
                return Vec::new();
            };
            let mut out = Vec::new();
            for commit in self
                .bare
                .run(["rev-list", "--reverse", "--first-parent", &tip])
                .unwrap()
                .lines()
            {
                for path in self.bare.added_paths(commit).unwrap() {
                    // Other writers' files (the rival's, in one test) are not landing records.
                    if !path.starts_with("landing") {
                        continue;
                    }
                    let bytes = self.bare.show_file(commit, &path).unwrap().unwrap();
                    let record = HistoryRecord::parse(&String::from_utf8(bytes).unwrap());
                    out.push((commit.to_string(), record.unwrap()));
                }
            }
            out
        }
    }

    fn intents(records: &[(String, HistoryRecord)]) -> Vec<(String, LandingIntent)> {
        records
            .iter()
            .filter_map(|(c, r)| match r {
                HistoryRecord::LandingIntent(i) => Some((c.clone(), i.clone())),
                _ => None,
            })
            .collect()
    }

    fn landings(records: &[(String, HistoryRecord)]) -> Vec<(String, Landing)> {
        records
            .iter()
            .filter_map(|(c, r)| match r {
                HistoryRecord::Landing(l) => Some((c.clone(), l.clone())),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn land_pr_writes_the_intent_then_the_landing_with_the_head_as_second_parent() {
        let world = World::new();
        let host = world.host();
        let sink = world.sink();
        let report = world.run(&host, Some(&sink)).unwrap();
        assert_eq!(report.link.state, LinkState::Landed);
        assert!(report.warnings.is_empty(), "{:?}", report.warnings);

        let records = world.records();
        assert_eq!(records.len(), 2, "one intent, then one landing");
        let (intent_commit, intent) = &intents(&records)[0];
        let (landing_commit, landing) = &landings(&records)[0];
        assert!(matches!(records[0].1, HistoryRecord::LandingIntent(_)));
        assert!(matches!(records[1].1, HistoryRecord::Landing(_)));

        let job = JobId::parse(JOB).unwrap();
        assert_eq!(intent.pr_number, 42);
        assert_eq!(intent.head_sha, world.head);
        assert_eq!(
            intent.head_tree_sha,
            world.git.tree_of(&world.head).unwrap()
        );
        assert_eq!(intent.expected_base, world.base);
        assert_eq!(intent.job_ids, vec![job.clone()]);
        intent.validate().unwrap();

        assert_eq!(landing.pr_number, 42);
        assert_eq!(landing.head_sha, world.head);
        assert_eq!(landing.host_commit, HOST_COMMIT);
        assert_eq!(landing.merge_method, history::MergeMethod::Merge);
        assert_eq!(landing.intent, intent.id);
        assert_eq!(
            landing.commits,
            vec![LandingCommit {
                sha: world.head.clone(),
                tree: world.git.tree_of(&world.head).unwrap(),
                kind: LandingKind::JobLanding,
                job: Some(job),
                verification: Some(RecordId::parse(JOB).unwrap()),
            }]
        );
        landing.validate().unwrap();

        // The intent commit is the branch's root; the landing commit's parents are the intent commit and
        // the pull request's head, which keeps the head reachable (§6.1).
        assert!(world.bare.parents(intent_commit).unwrap().is_empty());
        assert_eq!(
            world.bare.parents(landing_commit).unwrap(),
            vec![intent_commit.clone(), world.head.clone()]
        );
        // The local branch holds what the remote holds.
        assert_eq!(
            world.git.rev_parse(RECORDS_REF).unwrap(),
            world.remote_tip()
        );
        assert_eq!(world.remote_tip().as_deref(), Some(landing_commit.as_str()));
    }

    #[test]
    fn a_refused_then_green_landing_writes_one_intent_and_one_landing_turn_green() {
        let world = World::new();
        let host = world.host();
        // The first merge is refused while a check is unfinished; the poll then reads green and the same
        // call merges.
        *host.script.borrow_mut() = vec![Checks::Green, Checks::Pending, Checks::Green];
        *host.merge_error.borrow_mut() = Some("Repository rule violations found".to_string());
        host.merge_error_limit.set(Some(1));
        let sink = world.sink();
        let report = world.run_polling(&host, Some(&sink), 4).unwrap();
        assert_eq!(report.link.state, LinkState::Landed);
        assert_eq!(host.merges.get(), 2);
        assert!(report.warnings.is_empty(), "{:?}", report.warnings);

        let records = world.records();
        let intents = intents(&records);
        let landings = landings(&records);
        assert_eq!(intents.len(), 1, "one intent for the one landing");
        assert_eq!(landings.len(), 1);
        let intent = &intents[0].1;
        let landing = &landings[0].1;
        assert_eq!(landing.intent, intent.id);
        assert_eq!(intent.expected_base, world.base);
        assert_eq!(landing.host_commit, HOST_COMMIT);
    }

    #[test]
    fn the_intent_is_on_the_remote_before_the_merge_and_the_landing_after() {
        let world = World::new();
        let host = world.host();
        let seen: Rc<RefCell<Vec<(usize, usize)>>> = Rc::new(RefCell::new(Vec::new()));
        let bare = world.bare.clone();
        let at_merge = Rc::clone(&seen);
        *host.on_merge.borrow_mut() = Some(Box::new(move || {
            let tip = bare.rev_parse(RECORDS_REF).unwrap().unwrap();
            let count = |dir: &str| bare.ls_tree_under(&tip, dir).unwrap().len();
            at_merge
                .borrow_mut()
                .push((count("landing-intents"), count("landings")));
        }));
        let sink = world.sink();
        world.run(&host, Some(&sink)).unwrap();
        assert_eq!(
            *seen.borrow(),
            vec![(1, 0)],
            "at merge time: intent, no landing"
        );
        // After land_pr returns, the bare remote itself holds the intent and the landing.
        let tip = world.bare.rev_parse(RECORDS_REF).unwrap().unwrap();
        assert_eq!(
            world
                .bare
                .ls_tree_under(&tip, "landing-intents")
                .unwrap()
                .len(),
            1
        );
        assert_eq!(world.bare.ls_tree_under(&tip, "landings").unwrap().len(), 1);
        let records = world.records();
        assert_eq!((intents(&records).len(), landings(&records).len()), (1, 1));
    }

    #[test]
    fn a_refused_merge_leaves_the_intent_on_both_branches_and_no_landing() {
        let world = World::new();
        let host = world.host();
        host.merge_refused.set(true);
        let sink = world.sink();
        let err = world.run(&host, Some(&sink)).unwrap_err();
        assert!(
            err.to_string().contains("the host refused the merge"),
            "{err:#}"
        );
        let records = world.records();
        assert_eq!((intents(&records).len(), landings(&records).len()), (1, 0));
        assert!(world.remote_tip().is_some());
        assert_eq!(
            world.git.rev_parse(RECORDS_REF).unwrap(),
            world.remote_tip()
        );
    }

    #[test]
    fn a_merge_that_is_not_confirmed_writes_no_landing_warns_and_a_rerun_adds_nothing() {
        let world = World::new();
        let host = world.host();
        host.merge_confirms.set(false);
        let sink = world.sink();
        let report = world.run(&host, Some(&sink)).unwrap();
        let records = world.records();
        assert_eq!((intents(&records).len(), landings(&records).len()), (1, 0));
        let intent_id = intents(&records)[0].1.id.to_string();
        assert_eq!(report.warnings.len(), 1, "{:?}", report.warnings);
        assert!(
            report.warnings[0].contains(&intent_id),
            "{:?}",
            report.warnings
        );
        // The result is the one the CLI already maps: an open pull request with a merge requested.
        assert_eq!(report.link.state, LinkState::Open);
        assert!(report.merge_requested);

        let tip = world.remote_tip();
        let again = world.run(&host, Some(&sink)).unwrap();
        assert_eq!(world.remote_tip(), tip, "a rerun makes no commit");
        let records = world.records();
        assert_eq!((intents(&records).len(), landings(&records).len()), (1, 0));
        assert!(again.warnings[0].contains(&intent_id));
    }

    #[test]
    fn a_leftover_local_records_branch_is_reset_to_the_remote_before_writing() {
        let world = World::new();
        let host = world.host();
        host.merge_refused.set(true);
        let sink = world.sink();
        world.run(&host, Some(&sink)).unwrap_err();
        let intent_tip = world.remote_tip().unwrap();

        // Ahead: a record that only the local branch has. Diverged: the remote also moves, through
        // another clone.
        let writer = RecordsWriter::new(&world.git);
        let leftover = writer
            .append("leftover", &[Change::put("leftover.json", "{}")])
            .unwrap();
        let other_dir = tempfile::tempdir().unwrap();
        let other = Git::isolated(other_dir.path());
        other.run(["init", "-q"]).unwrap();
        let url = world.bare.dir().to_str().unwrap().to_string();
        other.run(["remote", "add", "origin", &url]).unwrap();
        let rival = RecordsWriter::new(&other)
            .append_to_remote("origin", "rival", &[Change::put("rival.json", "r")], &[])
            .unwrap();
        assert_eq!(world.git.parents(&leftover).unwrap(), vec![intent_tip]);

        host.merge_refused.set(false);
        let report = world.run(&host, Some(&sink)).unwrap();
        assert_eq!(report.link.state, LinkState::Landed);
        let tip = world.remote_tip().unwrap();
        assert_eq!(
            world.git.rev_parse(RECORDS_REF).unwrap().as_deref(),
            Some(tip.as_str())
        );
        assert_eq!(
            world.bare.rev_parse(&leftover).unwrap(),
            None,
            "the leftover never left"
        );
        assert!(world.bare.is_ancestor(&rival, &tip).unwrap());
        let records = world.records();
        assert_eq!(
            (intents(&records).len(), landings(&records).len()),
            (1, 1),
            "the intent was reused"
        );
    }

    #[test]
    fn for_remote_builds_a_sink_that_writes_to_the_remote_records_branch() {
        let world = World::new();
        let sink = GitLandingRecords::for_remote(&world.git, "origin").unwrap();
        assert_eq!(sink.base_tip("trunk").unwrap(), world.base);
        assert!(sink.base_tip("nope").is_err());
        assert_eq!(world.remote_tip(), None);
        let intent = sink.intent(7, &world.head, &world.base).unwrap();
        let facts = LandingFacts {
            intent: intent.clone(),
            expected_base: world.base.clone(),
            pr_number: 7,
            head: world.head.clone(),
            host_commit: HOST_COMMIT.to_string(),
            merge_method: MergeMethod::Squash,
        };
        let landing = sink.landing(&facts).unwrap();
        assert_eq!(
            sink.landing(&facts).unwrap(),
            landing,
            "a repeat finds the same landing"
        );
        let records = world.records();
        assert_eq!(intents(&records)[0].1.id, intent);
        assert_eq!(landings(&records)[0].1.id, landing);
        assert_eq!(
            landings(&records)[0].1.merge_method,
            history::MergeMethod::Squash
        );
        let err = GitLandingRecords::for_remote(&world.git, "elsewhere").unwrap_err();
        assert!(err.to_string().contains("elsewhere"), "{err:#}");
    }

    #[test]
    fn commits_carry_their_kind_job_and_verification_and_pass_validation() {
        let mut world = World::new();
        let note = crate::land::fixtures::plain(
            "records/introspections/2026-10/20261024-120000-abcd.json",
            "{}\n",
        );
        let records_only = world.add_files(&[note], "Records");
        let intervention = RecordId::parse("20261024-121000-abcd").unwrap();
        let path = format!(
            "records/interventions/{}/{intervention}.json",
            intervention.month()
        );
        let declared = world.add_files(
            &[
                crate::land::fixtures::plain("c.txt", "by hand\n"),
                crate::land::fixtures::plain(&path, "{}\n"),
            ],
            "Hand work",
        );
        let commits = world.sink().commits(&world.base, &world.head).unwrap();
        for commit in &commits {
            commit.validate().unwrap();
        }
        assert_eq!(
            commits
                .iter()
                .map(|c| (c.kind, c.job.is_some(), c.verification.is_some()))
                .collect::<Vec<_>>(),
            [
                (LandingKind::JobLanding, true, true),
                (LandingKind::RecordsOnly, false, false),
                (LandingKind::DeclaredIntervention, false, false),
            ]
        );
        assert_eq!(commits[0].job.as_ref(), Some(&world.job));
        assert_eq!(commits[0].verification, Some(RecordId::parse(JOB).unwrap()));
        assert_eq!(commits[1].sha, records_only);
        assert_eq!(commits[2].sha, declared);
        // The intent names only the jobs that landed.
        let sink = world.sink();
        sink.intent(42, &world.head, &world.base).unwrap();
        let records = world.records();
        assert_eq!(intents(&records)[0].1.job_ids, vec![world.job.clone()]);
    }

    #[test]
    fn a_pull_request_that_lands_no_job_has_no_intent() {
        let mut world = World::new();
        // The only commit above the base is an intervention; nothing lands a job.
        world
            .git
            .run(["reset", "-q", "--hard", &world.base])
            .unwrap();
        let intervention = RecordId::parse("20261024-121000-abcd").unwrap();
        let path = format!(
            "records/interventions/{}/{intervention}.json",
            intervention.month()
        );
        world.add_files(
            &[
                crate::land::fixtures::plain("c.txt", "by hand\n"),
                crate::land::fixtures::plain(&path, "{}\n"),
            ],
            "Hand work",
        );
        let err = world
            .sink()
            .intent(42, &world.head, &world.base)
            .unwrap_err()
            .to_string();
        assert!(err.contains("lands a job"), "{err}");
        assert_eq!(world.remote_tip(), None);
    }

    #[test]
    fn a_governed_commit_no_record_covers_is_named_and_nothing_is_recorded_or_merged() {
        let mut world = World::new();
        let bad = world.add_commit("c.txt", "Hand edit with no records");
        let host = world.host();
        let sink = world.sink();
        let err = world.run(&host, Some(&sink)).unwrap_err().to_string();
        assert!(err.contains(&bad), "{err}");
        assert!(
            err.contains("lies between the remote base and the PR head"),
            "{err}"
        );
        assert_eq!(world.remote_tip(), None);
        assert_eq!(host.merges.get(), 0);
    }

    #[test]
    fn a_bootstrap_commit_has_no_verification_and_is_named() {
        let err = verification_id(&JobId::Bootstrap, "abc123").unwrap_err();
        assert!(err.to_string().contains("abc123"), "{err}");
        let id = RecordId::parse(JOB).unwrap();
        assert_eq!(verification_id(&JobId::Id(id.clone()), "abc").unwrap(), id);
    }

    /// The repository's own configuration with `[history] cutover_job` set to the test job, or removed.
    fn cutover_config(names_job: bool) -> String {
        athena_gate::BUILTIN_CONFIG
            .lines()
            .filter(|l| names_job || !l.starts_with("cutover_job = "))
            .map(|l| {
                if l.starts_with("cutover_job = ") {
                    format!("cutover_job = \"{JOB}\"")
                } else {
                    l.to_string()
                }
            })
            .collect::<Vec<_>>()
            .join("\n")
            + "\n"
    }

    /// A world whose pull request also adds `athena.toml` (naming the job as the cutover job when
    /// `names_job`), and whose host merge makes a real squash commit on the remote's default branch.
    /// Returns the world and that commit. The checkout the landing starts from has no `athena.toml`.
    fn cutover_world(names_job: bool) -> (World, &'static str) {
        let mut world = World::new();
        world
            .git
            .run(["reset", "-q", "--hard", &world.base])
            .unwrap();
        let mut files = crate::land::fixtures::landed(&world.job);
        files.push(crate::land::fixtures::plain("b.txt", "b.txt"));
        files.push(crate::land::fixtures::plain(
            "athena.toml",
            &cutover_config(names_job),
        ));
        world.add_files(&files, "Work");
        let tree = world.git.tree_of(&world.head).unwrap();
        let squash = world
            .git
            .commit_tree(&tree, &[&world.base], "Squash", false)
            .unwrap();
        world
            .git
            .run([
                "push",
                "-q",
                "origin",
                &format!("{squash}:refs/heads/trunk"),
            ])
            .unwrap();
        let squash: &'static str = Box::leak(squash.into_boxed_str());
        world.content = FakeContent(BTreeMap::from([(squash, "verified")]));
        (world, squash)
    }

    fn legacy_record_at(world: &World, tip: &str) -> history::LegacyExempt {
        let bytes = world
            .bare
            .show_file(tip, athena_gate::legacy::LEGACY_EXEMPT_PATH)
            .unwrap()
            .expect("the legacy-exempt record is on the records branch");
        match HistoryRecord::parse(&String::from_utf8(bytes).unwrap()).unwrap() {
            HistoryRecord::LegacyExempt(record) => record,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn cutover_job_is_read_from_the_commit_given_not_the_checkout() {
        let (world, squash) = cutover_world(true);
        assert_eq!(cutover_job_for(&world.git, squash).as_deref(), Some(JOB));
        // The base commit of the landing has no `athena.toml`, and the built-in configuration (which
        // names this repository's own cutover job) is not consulted for it.
        assert_eq!(cutover_job_for(&world.git, &world.base), None);
        let (without, squash) = cutover_world(false);
        assert_eq!(cutover_job_for(&without.git, squash), None);
    }

    #[test]
    fn cutover_land_imports_at_c0_and_writes_the_legacy_exempt_record() {
        let (world, squash) = cutover_world(true);
        let mut host = world.host();
        host.merge_makes = squash;
        let sink = world.sink();
        let report = world.run(&host, Some(&sink)).unwrap();
        assert_eq!(report.link.state, LinkState::Landed);
        assert_eq!(report.warnings.len(), 1, "{:?}", report.warnings);
        assert!(
            report.warnings[0].contains("cutover: imported records/ at C0"),
            "{:?}",
            report.warnings
        );

        // The landing record, then one commit: the import with its manifest and the legacy-exempt record.
        let records = world.records();
        let (landing_commit, landing) = landings(&records)[0].clone();
        assert_eq!(landing.host_commit, squash);
        let tip = world.remote_tip().unwrap();
        assert_eq!(
            world.bare.parents(&tip).unwrap(),
            vec![landing_commit],
            "the import is one commit on top of the landing"
        );

        // C0 is resolved from the landing record, and the import's self-check passes against it.
        let c0 = athena_gate::attribution::cutover_commit_at(&world.git, &tip, JOB)
            .unwrap()
            .expect("a landing of the cutover job");
        assert_eq!(c0, squash);
        crate::records_import::verify_cutover_import(&world.git, &c0, &tip).unwrap();
        let manifest = world
            .bare
            .show_file(&tip, crate::records_import::MANIFEST_PATH)
            .unwrap()
            .expect("the manifest is on the records branch");
        match HistoryRecord::parse(&String::from_utf8(manifest).unwrap()).unwrap() {
            HistoryRecord::ImportManifest(m) => {
                assert_eq!(m.c0, squash);
                assert!(!m.paths.is_empty());
                for path in &m.paths {
                    assert!(world.bare.show_file(&tip, &path.path).unwrap().is_some());
                }
            }
            other => panic!("{other:?}"),
        }
        assert!(
            athena_gate::attribution::manifest_names(&world.git, &tip, &c0).unwrap(),
            "the history check sees the cutover as shown"
        );

        // Seven entries, six listed in athena.toml plus 02837e0, each with a reason.
        let exempt = legacy_record_at(&world, &tip);
        assert_eq!(exempt.entries.len(), 7);
        assert!(
            exempt
                .entries
                .iter()
                .any(|e| e.sha.starts_with("02837e0") && !e.reason.is_empty())
        );
        assert!(exempt.entries.iter().all(|e| !e.reason.trim().is_empty()));

        // A landing of another job is not the cutover.
        assert_eq!(
            athena_gate::attribution::cutover_commit_at(&world.git, &tip, "20261024-100000-zzzz")
                .unwrap(),
            None
        );
    }

    #[test]
    fn a_land_whose_config_names_no_cutover_job_writes_no_import() {
        let (world, squash) = cutover_world(false);
        let mut host = world.host();
        host.merge_makes = squash;
        let sink = world.sink();
        let report = world.run(&host, Some(&sink)).unwrap();
        assert_eq!(report.link.state, LinkState::Landed);
        assert!(report.warnings.is_empty(), "{:?}", report.warnings);
        let tip = world.remote_tip().unwrap();
        assert!(
            world
                .bare
                .show_file(&tip, crate::records_import::MANIFEST_PATH)
                .unwrap()
                .is_none()
        );
        assert_eq!(world.records().len(), 2, "the intent and the landing only");
    }

    #[test]
    fn run_cutover_writes_import_and_exempt_record_once() {
        let (world, squash) = cutover_world(true);
        let mut host = world.host();
        host.merge_makes = squash;
        // Land without the cutover: the sink the land used does nothing on the hook.
        struct NoCutover<'a>(GitLandingRecords<'a>);
        impl LandingRecords for NoCutover<'_> {
            fn base_tip(&self, branch: &str) -> Result<String> {
                self.0.base_tip(branch)
            }
            fn intent(&self, pr: u64, head: &str, base: &str) -> Result<RecordId> {
                self.0.intent(pr, head, base)
            }
            fn landing(&self, facts: &LandingFacts) -> Result<RecordId> {
                self.0.landing(facts)
            }
        }
        let plain = NoCutover(world.sink());
        world.run(&host, Some(&plain)).unwrap();
        let landed_tip = world.remote_tip().unwrap();
        assert!(
            world
                .bare
                .show_file(&landed_tip, crate::records_import::MANIFEST_PATH)
                .unwrap()
                .is_none()
        );

        let sink = world.sink();
        let first = sink.run_cutover(JOB).unwrap().unwrap();
        assert!(first.import.is_some() && first.exempt_written, "{first:?}");
        let after = world.remote_tip().unwrap();
        assert_ne!(after, landed_tip);
        let second = sink.run_cutover(JOB).unwrap().unwrap();
        assert!(!second.wrote(), "{second:?}");
        assert_eq!(world.remote_tip().unwrap(), after, "nothing was written");
        assert_eq!(
            sink.run_cutover("20261024-100000-zzzz").unwrap(),
            None,
            "a job with no landing has no cutover"
        );
    }
}

/// The update of a green pull request that is behind its base (`update_open_pr`). Root cause under test: a
/// verified job's pull request that fell behind main was never updated, so the host kept refusing its merge
/// and no sweep could land it. The doubles are the host client's runner (it records each call and answers
/// from a script), the remote's head, and (in the first tests) the judge; the real-git tests at the end use
/// the real judge, the real remote and real content.
mod updating {
    use super::*;
    use crate::land::fixtures::{self, File, plain};
    use crate::pr::{GitContent, load_link, store_early, store_link};
    use std::time::Duration;

    use super::super::landing::{
        GitUpdateJudge, Made, Preview, UPDATE_WAIT_LOOKS, UpdateJudge, UpdateRequest,
        expected_fingerprint, update_branch, update_client, update_open_pr,
    };

    /// A runner for the update calls: `GET pulls/7` answers `mergeable_state`, the update call either moves
    /// the branch (`on_put`) or is refused. Every argument list is recorded.
    struct UpdateRunner<'a> {
        calls: RefCell<Vec<Vec<String>>>,
        state: &'static str,
        put_refusal: Option<&'static str>,
        on_put: RefCell<Option<Box<dyn Fn() + 'a>>>,
    }

    impl<'a> UpdateRunner<'a> {
        fn new(state: &'static str) -> Self {
            UpdateRunner {
                calls: RefCell::new(vec![]),
                state,
                put_refusal: None,
                on_put: RefCell::new(None),
            }
        }

        fn moving(self, hook: impl Fn() + 'a) -> Self {
            *self.on_put.borrow_mut() = Some(Box::new(hook));
            self
        }

        /// The method and path of each call.
        fn seen(&self) -> Vec<String> {
            self.calls
                .borrow()
                .iter()
                .map(|args| format!("{} {}", args[2], args[3]))
                .collect()
        }
    }

    impl Runner for UpdateRunner<'_> {
        fn gh(&self, args: &[String]) -> Result<String> {
            self.calls.borrow_mut().push(args.to_vec());
            let path = args[3].clone();
            if path.ends_with("/update-branch") {
                if let Some(text) = self.put_refusal {
                    return Err(GhFailure {
                        call: path,
                        status_code: Some(422),
                        text: text.to_string(),
                    }
                    .into());
                }
                if let Some(hook) = self.on_put.borrow().as_ref() {
                    hook();
                }
                return Ok(r#"{"message": "Updating pull request branch."}"#.to_string());
            }
            Ok(json!({"number": 7, "mergeable_state": self.state}).to_string())
        }
    }

    /// A judge that answers from a script and records what it was asked.
    struct FakeJudge {
        preview: Preview,
        made: Made,
        asked: RefCell<Vec<String>>,
    }

    impl FakeJudge {
        fn clean() -> Self {
            FakeJudge {
                preview: replay("t1", "fp1"),
                made: Made {
                    tree: "t1".into(),
                    fingerprint: "fp1".into(),
                    rebased: true,
                },
                asked: RefCell::new(vec![]),
            }
        }
    }

    impl UpdateJudge for FakeJudge {
        fn preview(&self, head: &str) -> Result<Preview> {
            self.asked.borrow_mut().push(format!("preview {head}"));
            Ok(self.preview.clone())
        }
        fn made(&self, old: &str, new: &str) -> Result<Made> {
            self.asked.borrow_mut().push(format!("made {old} {new}"));
            Ok(self.made.clone())
        }
    }

    fn replay(tree: &str, fingerprint: &str) -> Preview {
        Preview::Rebased {
            tree: tree.into(),
            fingerprint: fingerprint.into(),
            candidate: vec!["a.rs".into()],
            touched: vec!["b.rs".into()],
        }
    }

    /// A rig whose job has an open pull request 7 at `cand1`, with the branch on the remote at `cand1`.
    fn setup() -> (Rig, StateDir) {
        let rig = Rig::new();
        let state = StateDir::new(rig.dir.path().to_path_buf());
        let link = PrLink {
            pr_number: 7,
            host: HOST.into(),
            repository: "example/project".into(),
            head: "cand1".into(),
            job: rig.job.as_str().into(),
            state: LinkState::Open,
            merged_commit: None,
            base_jobs: Vec::new(),
        };
        store_link(&state, &rig.job, &link).unwrap();
        *rig.remote.head.borrow_mut() = Some("cand1".into());
        (rig, state)
    }

    fn mark_file(state: &StateDir, job: &JobId) -> std::path::PathBuf {
        state.job_dir(job).join("pr-update.json")
    }

    fn read_mark(state: &StateDir, job: &JobId) -> Option<Value> {
        std::fs::read(mark_file(state, job))
            .ok()
            .map(|bytes| serde_json::from_slice(&bytes).unwrap())
    }

    fn write_mark(state: &StateDir, job: &JobId, mark: Value) {
        std::fs::write(mark_file(state, job), mark.to_string()).unwrap();
    }

    /// Runs the update with `judge` against `runner`, with looks that sleep into the rig's log.
    fn update(
        rig: &Rig,
        state: &StateDir,
        runner: &UpdateRunner,
        judge: &dyn UpdateJudge,
    ) -> Result<Option<(Vec<String>, Vec<String>)>> {
        let client = GhClient::new(runner, "example/project".into());
        let nap = |d: Duration| rig.log.borrow_mut().push(format!("sleep {}", d.as_secs()));
        update_open_pr(
            &UpdateRequest {
                state,
                job: &rig.job,
                branch: "athena/bootstrap",
                landing: "cand1",
            },
            &client,
            &rig.remote,
            judge,
            &Poll {
                attempts: 3,
                delay: Duration::from_secs(5),
                sleep: &nap,
            },
        )
    }

    fn moves_head_to<'a>(rig: &'a Rig, head: &'static str) -> impl Fn() + 'a {
        move || *rig.remote.head.borrow_mut() = Some(head.into())
    }

    #[test]
    fn update_open_pr_the_update_step_makes_exactly_one_call_and_needs_no_login_or_producer() {
        let runner = UpdateRunner::new("behind");
        let client = GhClient::new(&runner, "example/project".into());
        update_branch(&client, 7, "abc").unwrap();
        let calls = runner.calls.borrow();
        assert_eq!(calls.len(), 1);
        assert_eq!(
            calls[0],
            [
                "api",
                "--method",
                "PUT",
                "repos/example/project/pulls/7/update-branch",
                "-f",
                "expected_head_sha=abc",
                "-f",
                "update_method=rebase"
            ]
        );
        for arg in &calls[0] {
            for forbidden in ["pr", "--auto", "auth", "login", "token", "producer"] {
                assert_ne!(arg, forbidden, "{:?}", calls[0]);
            }
        }
    }

    #[test]
    fn update_open_pr_a_behind_pull_request_with_a_clean_replay_is_updated_and_recorded() {
        let (rig, state) = setup();
        let runner = UpdateRunner::new("behind").moving(moves_head_to(&rig, "new1"));
        let judge = FakeJudge::clean();
        let moved = update(&rig, &state, &runner, &judge).unwrap();
        assert_eq!(moved, Some((vec!["a.rs".into()], vec!["b.rs".into()])));
        // One read of the pull request and the one update call: nothing else.
        assert_eq!(
            runner.seen(),
            [
                "GET repos/example/project/pulls/7",
                "PUT repos/example/project/pulls/7/update-branch"
            ]
        );
        assert_eq!(*judge.asked.borrow(), ["preview cand1", "made cand1 new1"]);
        let mark = read_mark(&state, &rig.job).unwrap();
        assert_eq!(mark["landing"], "cand1");
        assert_eq!(mark["updated"], "new1");
        assert_eq!(mark["fingerprint"], "fp1");
        assert!(mark["pending"].is_null(), "{mark}");
        assert_eq!(
            expected_fingerprint(&state, &rig.job, "cand1", "verified").unwrap(),
            "fp1"
        );
    }

    #[test]
    fn update_open_pr_a_pull_request_that_is_not_behind_gets_no_update_call() {
        for host_state in [
            "clean",
            "blocked",
            "unknown",
            "unstable",
            "has_hooks",
            "draft",
        ] {
            let (rig, state) = setup();
            let runner = UpdateRunner::new(host_state);
            let judge = FakeJudge::clean();
            assert_eq!(update(&rig, &state, &runner, &judge).unwrap(), None);
            assert_eq!(
                runner.seen(),
                ["GET repos/example/project/pulls/7"],
                "{host_state}"
            );
            assert!(read_mark(&state, &rig.job).is_none());
            assert!(judge.asked.borrow().is_empty());
        }
    }

    #[test]
    fn update_open_pr_a_conflict_the_host_reports_is_an_error_with_no_update_call() {
        let (rig, state) = setup();
        let runner = UpdateRunner::new("dirty");
        let error = update(&rig, &state, &runner, &FakeJudge::clean()).unwrap_err();
        let text = format!("{error:#}");
        assert!(text.contains("conflict"), "{text}");
        assert!(text.contains("athena retry bootstrap"), "{text}");
        assert_eq!(runner.seen(), ["GET repos/example/project/pulls/7"]);
    }

    #[test]
    fn update_open_pr_a_refused_update_is_an_error_with_the_hosts_words_and_no_pending_mark() {
        let (rig, state) = setup();
        let mut runner = UpdateRunner::new("behind");
        runner.put_refusal = Some("Validation Failed: expected head sha didn't match");
        let error = update(&rig, &state, &runner, &FakeJudge::clean()).unwrap_err();
        let text = format!("{error:#}");
        assert!(text.contains("expected head sha didn't match"), "{text}");
        let mark = read_mark(&state, &rig.job).unwrap();
        assert!(mark["pending"].is_null(), "{mark}");
        assert!(mark["updated"].is_null(), "{mark}");
    }

    #[test]
    fn update_open_pr_a_branch_that_never_moves_is_an_error_and_keeps_the_pending_mark() {
        let (rig, state) = setup();
        let runner = UpdateRunner::new("behind");
        let error = update(&rig, &state, &runner, &FakeJudge::clean()).unwrap_err();
        assert!(format!("{error:#}").contains("did not move"), "{error:#}");
        // Three looks, a sleep between each pair: the injected sleep, not the clock.
        assert_eq!(*rig.log.borrow(), ["sleep 5", "sleep 5"]);
        let mark = read_mark(&state, &rig.job).unwrap();
        assert_eq!(mark["pending"]["from"], "cand1");
        assert!(mark["updated"].is_null());
        assert_eq!(UPDATE_WAIT_LOOKS, 12);
    }

    #[test]
    fn update_open_pr_a_replay_that_conflicts_or_drops_code_sends_no_update_and_writes_nothing() {
        let (rig, state) = setup();
        let runner = UpdateRunner::new("behind");
        let judge = FakeJudge {
            preview: Preview::Conflict("commit c1 conflicts with main".into()),
            ..FakeJudge::clean()
        };
        let error = update(&rig, &state, &runner, &judge).unwrap_err();
        let text = format!("{error:#}");
        assert!(text.contains("commit c1 conflicts with main"), "{text}");
        assert!(text.contains("re-verify"), "{text}");
        assert_eq!(runner.seen(), ["GET repos/example/project/pulls/7"]);
        assert!(read_mark(&state, &rig.job).is_none());
    }

    #[test]
    fn update_open_pr_a_host_head_that_is_not_the_replay_is_not_recorded_and_not_merged() {
        let (rig, state) = setup();
        let runner = UpdateRunner::new("behind").moving(moves_head_to(&rig, "new1"));
        let judge = FakeJudge {
            made: Made {
                tree: "other-tree".into(),
                fingerprint: "other".into(),
                rebased: true,
            },
            ..FakeJudge::clean()
        };
        let error = update(&rig, &state, &runner, &judge).unwrap_err();
        assert!(
            format!("{error:#}").contains("not the replay Athena checked"),
            "{error:#}"
        );
        assert!(read_mark(&state, &rig.job).unwrap()["updated"].is_null());
        // The landing that follows refuses that head and asks the host for no merge.
        let host = FakeHost::new(Checks::Green);
        let landed = rig.run(&host, true, "athena/bootstrap");
        assert!(landed.is_err());
        assert_eq!(host.merges.get(), 0);
        assert!(format!("{:#}", landed.unwrap_err()).contains("is not the job's landing commit"));
    }

    #[test]
    fn update_open_pr_a_merge_commit_the_host_made_is_not_recorded() {
        let (rig, state) = setup();
        let runner = UpdateRunner::new("behind").moving(moves_head_to(&rig, "new1"));
        let judge = FakeJudge {
            made: Made {
                tree: "t1".into(),
                fingerprint: "fp1".into(),
                rebased: false,
            },
            ..FakeJudge::clean()
        };
        assert!(update(&rig, &state, &runner, &judge).is_err());
        assert!(read_mark(&state, &rig.job).unwrap()["updated"].is_null());
    }

    #[test]
    fn update_open_pr_an_early_head_and_a_foreign_head_get_no_update_call() {
        // The branch still holds the job's own early push: the landing replaces it, no update is sent.
        let (rig, state) = setup();
        store_early(&state, &rig.job, "early1").unwrap();
        *rig.remote.head.borrow_mut() = Some("early1".into());
        let runner = UpdateRunner::new("behind");
        assert_eq!(
            update(&rig, &state, &runner, &FakeJudge::clean()).unwrap(),
            None
        );
        assert!(runner.calls.borrow().is_empty());

        // A head somebody else pushed: not the landing commit and not recorded, so it is never rebased.
        let (rig, state) = setup();
        *rig.remote.head.borrow_mut() = Some("foreign".into());
        let runner = UpdateRunner::new("behind");
        assert_eq!(
            update(&rig, &state, &runner, &FakeJudge::clean()).unwrap(),
            None
        );
        assert!(runner.calls.borrow().is_empty());
        assert!(read_mark(&state, &rig.job).is_none());
    }

    #[test]
    fn update_open_pr_a_late_move_is_adopted_only_when_it_is_the_replay() {
        let pending = |state: &StateDir, rig: &Rig| {
            write_mark(
                state,
                &rig.job,
                json!({"landing": "cand1", "updated": null, "fingerprint": null,
                    "pending": {"from": "cand1", "tree": "t1", "fingerprint": "fp1",
                        "candidate": ["a.rs"], "touched": ["b.rs"]}}),
            );
            *rig.remote.head.borrow_mut() = Some("new1".into());
        };
        // The replay: adopted with no host call.
        let (rig, state) = setup();
        pending(&state, &rig);
        let runner = UpdateRunner::new("behind");
        let moved = update(&rig, &state, &runner, &FakeJudge::clean()).unwrap();
        assert_eq!(moved, Some((vec!["a.rs".into()], vec!["b.rs".into()])));
        assert!(runner.calls.borrow().is_empty());
        let mark = read_mark(&state, &rig.job).unwrap();
        assert_eq!(mark["updated"], "new1");
        assert!(mark["pending"].is_null());

        // A push on top of the old head (not a rebase), and a different tree: refused, nothing adopted.
        for made in [
            Made {
                tree: "t1".into(),
                fingerprint: "fp1".into(),
                rebased: false,
            },
            Made {
                tree: "t2".into(),
                fingerprint: "fp2".into(),
                rebased: true,
            },
        ] {
            let (rig, state) = setup();
            pending(&state, &rig);
            let judge = FakeJudge {
                made,
                ..FakeJudge::clean()
            };
            assert!(update(&rig, &state, &UpdateRunner::new("behind"), &judge).is_err());
            assert!(read_mark(&state, &rig.job).unwrap()["updated"].is_null());
        }
    }

    /// Runs `land_pr` over the rig with `content` and a green host that merges as `merged1`.
    fn land_with(
        rig: &mut Rig,
        content: &[(&'static str, &'static str)],
    ) -> (FakeHost, Result<PrReport>) {
        rig.content = FakeContent(content.iter().copied().collect());
        let host = FakeHost::new(Checks::Green);
        let report = rig.run(&host, true, "athena/bootstrap");
        (host, report)
    }

    fn recorded(state: &StateDir, rig: &Rig, landing: &str, updated: &str) {
        write_mark(
            state,
            &rig.job,
            json!({"landing": landing, "updated": updated, "fingerprint": "fp1", "pending": null}),
        );
    }

    #[test]
    fn update_open_pr_land_pr_merges_a_recorded_head_and_reads_the_merge_as_landed() {
        let (mut rig, state) = setup();
        recorded(&state, &rig, "cand1", "new1");
        *rig.remote.head.borrow_mut() = Some("new1".into());
        let (host, report) = land_with(&mut rig, &[("new1", "fp1"), ("merged1", "fp1")]);
        let report = report.unwrap();
        assert_eq!(*host.merge_heads.borrow(), ["new1"]);
        assert_eq!(report.link.state, LinkState::Landed);
        // Control: the same merged content with no mark is not the verified content.
        let (mut rig, _state) = setup();
        let (host, report) = land_with(&mut rig, &[("merged1", "fp1")]);
        assert_eq!(host.merges.get(), 1);
        assert_eq!(report.unwrap().link.state, LinkState::MergedUnverified);
    }

    #[test]
    fn update_open_pr_land_pr_refuses_a_recorded_head_whose_content_changed() {
        let (mut rig, state) = setup();
        recorded(&state, &rig, "cand1", "new1");
        *rig.remote.head.borrow_mut() = Some("new1".into());
        let (host, report) = land_with(&mut rig, &[("new1", "changed"), ("merged1", "fp1")]);
        assert!(report.is_err());
        assert_eq!(host.merges.get(), 0);
    }

    #[test]
    fn update_open_pr_land_pr_ignores_a_mark_of_another_landing_commit() {
        let (mut rig, state) = setup();
        recorded(&state, &rig, "older-landing", "new1");
        *rig.remote.head.borrow_mut() = Some("new1".into());
        let (host, report) = land_with(&mut rig, &[("new1", "fp1"), ("merged1", "fp1")]);
        assert!(report.is_err());
        assert_eq!(host.merges.get(), 0);
    }

    #[test]
    fn update_open_pr_land_pr_refuses_a_foreign_push_after_a_recorded_head_and_keeps_the_extras_text()
     {
        let (mut rig, state) = setup();
        recorded(&state, &rig, "cand1", "new1");
        *rig.remote.head.borrow_mut() = Some("newer".into());
        rig.remote
            .extras
            .borrow_mut()
            .push(("x".repeat(40), "an intervention".into()));
        let (host, report) = land_with(&mut rig, &[("newer", "fp1"), ("merged1", "fp1")]);
        let text = format!("{:#}", report.unwrap_err());
        assert!(
            text.contains("Extra commits after the landing commit"),
            "{text}"
        );
        assert!(text.contains("an intervention"), "{text}");
        assert_eq!(host.merges.get(), 0);
    }

    #[test]
    fn update_open_pr_confirm_existing_merge_uses_the_mark_only_for_the_linked_head() {
        let merged = |mark: Option<&str>| {
            let (mut rig, state) = setup();
            rig.content = FakeContent(BTreeMap::from([("merged1", "fp1")]));
            // The head land_pr last stored.
            let mut link = load_link(&state, &rig.job).unwrap().unwrap();
            link.head = "new1".into();
            store_link(&state, &rig.job, &link).unwrap();
            if let Some(updated) = mark {
                recorded(&state, &rig, "cand1", updated);
            }
            let host = FakeHost::new(Checks::Green);
            *host.merged.borrow_mut() = Some("merged1".into());
            confirm_existing_merge(&state, &rig.job, &host, &rig.content, "verified")
                .unwrap()
                .unwrap()
                .link
                .state
        };
        assert_eq!(merged(Some("new1")), LinkState::Landed);
        assert_eq!(merged(Some("an-older-head")), LinkState::MergedUnverified);
        assert_eq!(merged(None), LinkState::MergedUnverified);
    }

    #[test]
    fn update_open_pr_client_keeps_no_host_error_log() {
        let runner = UpdateRunner::new("behind");
        let client = update_client(&runner, "example/project".into(), &crate::Quiet);
        assert!(client.log.is_none());
    }

    // ---- real git: the real judge, the real remote and the real content; only the host is scripted ----

    const JOB: &str = "bootstrap";

    /// A bare origin whose default branch is `trunk` (as the fake host says), a work clone, and a second
    /// clone that moves trunk. `base` holds an owner path rule and `records/` as excluded.
    struct GitWorld {
        tmp: tempfile::TempDir,
        work: Git,
        base: String,
    }

    fn git_world() -> GitWorld {
        let tmp = tempfile::tempdir().unwrap();
        let dir = |name: &str| {
            let path = tmp.path().join(name);
            std::fs::create_dir_all(&path).unwrap();
            path
        };
        let bare = Git::isolated(dir("origin.git"));
        bare.run(["init", "-q", "--bare", "-b", "trunk"]).unwrap();
        let work = Git::isolated(dir("work"));
        work.run(["init", "-q", "-b", "trunk"]).unwrap();
        work.run(["remote", "add", "origin", bare.dir().to_str().unwrap()])
            .unwrap();
        let base = fixtures::commit(
            &work,
            &[
                plain(".gitattributes", "/PRIVATE.md athena-exclude\n"),
                plain("records/.gitattributes", "* athena-exclude\n"),
                plain("code.txt", "one\ntwo\nthree\n"),
            ],
            "base",
        );
        work.run(["push", "-q", "origin", "trunk"]).unwrap();
        GitWorld { tmp, work, base }
    }

    impl GitWorld {
        /// Another clone pushes a commit with `files` to origin's trunk; returns it.
        fn move_main(&self, files: &[File]) -> String {
            let path = self.tmp.path().join("other");
            std::fs::create_dir_all(&path).unwrap();
            let other = Git::isolated(path);
            if other.head().unwrap().is_none() {
                let url = self.work.run(["remote", "get-url", "origin"]).unwrap();
                other.run(["clone", "-q", url.trim(), "."]).unwrap();
            } else {
                other.run(["pull", "-q", "origin", "trunk"]).unwrap();
            }
            fixtures::commit(&other, files, "main moves");
            other.run(["push", "-q", "origin", "trunk"]).unwrap();
            other.head().unwrap().unwrap()
        }

        /// The job's landing commit on top of the base, publishing it as the work branch.
        fn landing(&self, files: &[File]) -> String {
            let id = JobId::parse(JOB).unwrap();
            let mut all = fixtures::landed(&id);
            all.extend(files.iter().cloned());
            let commit = fixtures::commit(&self.work, &all, "Job landing");
            self.work
                .run([
                    "push",
                    "-q",
                    "origin",
                    &format!("{commit}:refs/heads/athena/{JOB}"),
                ])
                .unwrap();
            commit
        }

        fn fingerprint(&self, commit: &str) -> String {
            athena_git::attrs::fingerprint(&self.work, commit, &self.base).unwrap()
        }

        /// What the host does for an update: replays the branch onto `onto` and publishes the result,
        /// adding `extra` to the tree when given (a host that does not make Athena's replay).
        fn host_rebase(&self, onto: &str, head: &str, extra: Option<File>) {
            let tip = match super::super::landing::plan_rebase(&self.work, onto, head, head, false)
                .unwrap()
            {
                super::super::landing::Rebase::Moved { tip, .. } => tip,
                other => panic!("expected a replay, got {other:?}"),
            };
            let tip = match extra {
                None => tip,
                Some((path, text)) => {
                    self.work.run(["checkout", "-q", "--detach", &tip]).unwrap();
                    fixtures::commit(&self.work, &[(path, text)], "the host adds a file")
                }
            };
            self.work
                .run([
                    "push",
                    "-q",
                    "--force",
                    "origin",
                    &format!("{tip}:refs/heads/athena/{JOB}"),
                ])
                .unwrap();
        }
    }

    fn judge<'a>(w: &'a GitWorld, host: &'a FakeHost) -> GitUpdateJudge<'a> {
        GitUpdateJudge {
            git: &w.work,
            host,
            remote_name: "origin",
            rules_commit: &w.base,
        }
    }

    #[test]
    fn update_open_pr_real_git_the_replay_of_each_kind_of_move_is_judged_as_it_is() {
        let host = FakeHost::new(Checks::Green);
        // A sibling's governed landing (a code file and the changelog): a clean replay whose governed content
        // is not the verified one, because main's governed content is now in it.
        let w = git_world();
        let job = w.landing(&[plain("feature.txt", "f\n")]);
        let sibling = w.move_main(&[plain("sibling.txt", "s\n"), plain("CHANGELOG.md", "c\n")]);
        let Preview::Rebased {
            tree,
            fingerprint,
            candidate,
            touched,
        } = judge(&w, &host).preview(&job).unwrap()
        else {
            panic!("expected a clean replay");
        };
        assert_eq!(touched, ["CHANGELOG.md", "sibling.txt"]);
        assert!(
            candidate.contains(&"feature.txt".to_string()),
            "{candidate:?}"
        );
        assert_ne!(
            fingerprint,
            w.fingerprint(&job),
            "main's governed content is in it"
        );
        // The replay is what the host's own rebase makes, and it is the same content.
        w.host_rebase(&sibling, &job, None);
        let head = GitRemote {
            git: &w.work,
            name: "origin",
        }
        .remote_head(&format!("athena/{JOB}"))
        .unwrap()
        .unwrap();
        let made = judge(&w, &host).made(&job, &head).unwrap();
        assert!(made.rebased);
        assert_eq!(made.tree, tree);
        assert_eq!(made.fingerprint, fingerprint);

        // An owner-path commit and a records-only commit on main: replayed, with the governed content
        // unchanged and nothing governed touched.
        for file in [
            plain("PRIVATE.md", "mine\n"),
            plain("records/introspections/x.json", "{}\n"),
        ] {
            let w = git_world();
            let job = w.landing(&[plain("feature.txt", "f\n")]);
            w.move_main(&[file]);
            match judge(&w, &host).preview(&job).unwrap() {
                Preview::Rebased {
                    fingerprint,
                    touched,
                    ..
                } => {
                    assert!(touched.is_empty(), "{touched:?}");
                    assert_eq!(fingerprint, w.fingerprint(&job));
                }
                other => panic!("expected a clean replay, got {other:?}"),
            }
        }

        // Main not moved: nothing to replay.
        let w = git_world();
        let job = w.landing(&[plain("feature.txt", "f\n")]);
        assert_eq!(judge(&w, &host).preview(&job).unwrap(), Preview::Nothing);

        // A conflicting edit.
        let w = git_world();
        let job = w.landing(&[plain("code.txt", "one\nJOB\nthree\n")]);
        w.move_main(&[plain("code.txt", "one\nMAIN\nthree\n")]);
        assert!(matches!(
            judge(&w, &host).preview(&job).unwrap(),
            Preview::Conflict(_)
        ));
    }

    #[test]
    fn update_open_pr_real_git_a_replay_that_drops_an_earlier_commits_code_is_a_conflict() {
        let host = FakeHost::new(Checks::Green);
        let w = git_world();
        // An earlier landing edits code.txt; the job's own landing adds a file.
        let earlier = fixtures::commit(
            &w.work,
            &[plain("code.txt", "one\nEARLIER\nthree\n")],
            "earlier landing",
        );
        let job = w.landing(&[plain("feature.txt", "f\n")]);
        w.move_main(&[plain("code.txt", "one\nMAIN\nthree\n")]);
        match judge(&w, &host).preview(&job).unwrap() {
            Preview::Conflict(text) => assert!(text.contains("dropped"), "{text} ({earlier})"),
            other => panic!("expected a conflict, got {other:?}"),
        }
    }

    #[test]
    fn update_open_pr_real_git_a_merge_commit_is_not_a_rebase() {
        let host = FakeHost::new(Checks::Green);
        let w = git_world();
        let job = w.landing(&[plain("feature.txt", "f\n")]);
        let main = w.move_main(&[plain("sibling.txt", "s\n")]);
        w.work.run(["fetch", "-q", "origin", "trunk"]).unwrap();
        let tree = w.work.tree_of(&job).unwrap();
        let merge = w
            .work
            .run(["commit-tree", &tree, "-p", &main, "-p", &job, "-m", "merge"])
            .unwrap()
            .trim()
            .to_string();
        assert!(!judge(&w, &host).made(&job, &merge).unwrap().rebased);
    }

    #[test]
    fn update_open_pr_real_git_a_sibling_governed_landing_is_updated_and_recorded_only_for_the_replay()
     {
        let host = FakeHost::new(Checks::Green);
        // The host's rebase is the replay: the head is recorded with the replay's fingerprint, which the real
        // content reads off the new head, and which is not the verified one.
        let w = git_world();
        let job = w.landing(&[plain("feature.txt", "f\n")]);
        let sibling = w.move_main(&[plain("sibling.txt", "s\n"), plain("CHANGELOG.md", "c\n")]);
        let state = StateDir::new(w.tmp.path().join("state"));
        let id = JobId::parse(JOB).unwrap();
        let link = PrLink {
            pr_number: 7,
            host: HOST.into(),
            repository: "example/project".into(),
            head: job.clone(),
            job: JOB.into(),
            state: LinkState::Open,
            merged_commit: None,
            base_jobs: Vec::new(),
        };
        store_link(&state, &id, &link).unwrap();
        let remote = GitRemote {
            git: &w.work,
            name: "origin",
        };
        let nap = |_: Duration| {};
        let poll = Poll {
            attempts: 1,
            delay: Duration::ZERO,
            sleep: &nap,
        };
        let request = UpdateRequest {
            state: &state,
            job: &id,
            branch: &format!("athena/{JOB}"),
            landing: &job,
        };
        let judge = judge(&w, &host);

        // Control: a host that adds a file to the replay makes another tree. It is refused and not recorded.
        let runner = UpdateRunner::new("behind").moving(|| {
            w.host_rebase(&sibling, &job, Some(plain("extra.txt", "x\n")));
        });
        let client = GhClient::new(&runner, "example/project".into());
        let error = update_open_pr(&request, &client, &remote, &judge, &poll).unwrap_err();
        assert!(format!("{error:#}").contains("not the replay"), "{error:#}");
        assert_eq!(
            expected_fingerprint(&state, &id, &job, "verified").unwrap(),
            "verified"
        );
        // Put the branch back at the landing commit for the real run.
        w.work
            .run([
                "push",
                "-q",
                "--force",
                "origin",
                &format!("{job}:refs/heads/athena/{JOB}"),
            ])
            .unwrap();
        std::fs::remove_file(mark_file(&state, &id)).unwrap();

        let runner = UpdateRunner::new("behind").moving(|| w.host_rebase(&sibling, &job, None));
        let client = GhClient::new(&runner, "example/project".into());
        let moved = update_open_pr(&request, &client, &remote, &judge, &poll)
            .unwrap()
            .expect("the branch moved");
        assert_eq!(moved.1, ["CHANGELOG.md", "sibling.txt"]);
        let head = remote
            .remote_head(&format!("athena/{JOB}"))
            .unwrap()
            .unwrap();
        let recorded = expected_fingerprint(&state, &id, &job, "verified").unwrap();
        assert_ne!(recorded, "verified");
        assert_ne!(recorded, w.fingerprint(&job));
        let content = GitContent {
            git: &w.work,
            rules_commit: &w.base,
            remote: "origin",
        };
        assert_eq!(content.fingerprint_of(&head).unwrap(), recorded);
        let mark = read_mark(&state, &id).unwrap();
        assert_eq!(mark["updated"], head.as_str());
    }
}

/// Jobs built on an earlier job's unmerged branch: the dependency is recorded when the later job lands, and
/// the earlier pull requests its merge carries are closed.
mod stacked {
    use super::*;
    use crate::pr::store_link;

    /// An ancestry that holds exactly the listed (ancestor, descendant) pairs. A commit named in `unknown`
    /// cannot be placed, as git cannot place a commit it does not have.
    struct Edges {
        pairs: Vec<(&'static str, &'static str)>,
        unknown: Vec<&'static str>,
    }
    impl Edges {
        fn new(pairs: &[(&'static str, &'static str)]) -> Self {
            Edges {
                pairs: pairs.to_vec(),
                unknown: vec![],
            }
        }
    }
    impl Ancestry for Edges {
        fn is_ancestor(&self, ancestor: &str, descendant: &str) -> Result<bool> {
            if self.unknown.contains(&ancestor) {
                bail!("unknown commit {ancestor}");
            }
            Ok(self
                .pairs
                .iter()
                .any(|(a, d)| *a == ancestor && *d == descendant))
        }
    }

    /// The nth job id of a made-up stack (1 to 9); nothing else in the tests names a job.
    fn id(n: u32) -> JobId {
        JobId::parse(&format!("2026100{n}-000000-aaa{n}")).unwrap()
    }

    fn state_of(rig: &Rig) -> StateDir {
        StateDir::new(rig.dir.path().to_path_buf())
    }

    fn put_link(rig: &Rig, job: &JobId, number: u64, head: &str, bases: &[JobId]) {
        let link = PrLink {
            pr_number: number,
            host: HOST.into(),
            repository: "example/project".into(),
            head: head.into(),
            job: job.as_str().into(),
            state: LinkState::Open,
            merged_commit: None,
            base_jobs: bases.iter().map(|b| b.as_str().to_string()).collect(),
        };
        store_link(&state_of(rig), job, &link).unwrap();
    }

    fn status(state: PrState, head: &str) -> PrStatus {
        PrStatus {
            state,
            head: head.into(),
        }
    }

    /// A rig for the newest job of a stack of `heads.len() + 1` jobs, with an open pull request stored for
    /// each earlier job (numbered from 101) whose head the host reports as given.
    struct Scene {
        rig: Rig,
        host: FakeHost,
        earlier: Vec<(JobId, u64)>,
    }

    fn scene(heads: &[&str]) -> Scene {
        let mut rig = Rig::new();
        rig.job = id(heads.len() as u32 + 1);
        let host = FakeHost::new(Checks::Green);
        let mut earlier = vec![];
        for (i, head) in heads.iter().enumerate() {
            let job = id(i as u32 + 1);
            let number = 101 + i as u64;
            put_link(&rig, &job, number, head, &[]);
            host.statuses
                .borrow_mut()
                .insert(number, status(PrState::Open, head));
            earlier.push((job, number));
        }
        Scene { rig, host, earlier }
    }

    impl Scene {
        fn try_land(&self, ancestry: &dyn Ancestry) -> Result<PrReport> {
            self.rig.run_with(
                &self.host,
                true,
                &work_branch(&self.rig.job),
                "cand1",
                ancestry,
            )
        }
        fn land(&self, ancestry: &dyn Ancestry) -> PrReport {
            self.try_land(ancestry).unwrap()
        }
        fn closed_numbers(&self) -> Vec<u64> {
            let mut numbers: Vec<u64> = self.host.closed.borrow().iter().map(|c| c.0).collect();
            numbers.sort();
            numbers
        }
    }

    #[test]
    fn landing_a_stacked_job_closes_the_earlier_pull_request() {
        // A merge commit has the earlier head as an ancestor; a squash commit does not, but the merge was
        // guarded by the merging pull request's own head, which does.
        for (kind, pairs) in [
            ("merge commit", vec![("e0", "cand1"), ("e0", "merged1")]),
            ("squash", vec![("e0", "cand1")]),
        ] {
            let scene = scene(&["e0"]);
            let report = scene.land(&Edges::new(&pairs));
            assert_eq!(report.link.state, LinkState::Landed, "{kind}");
            assert_eq!(scene.host.merges.get(), 1, "{kind}");
            let closed = scene.host.closed.borrow();
            assert_eq!(closed.len(), 1, "{kind}: {closed:?}");
            assert_eq!(closed[0].0, scene.earlier[0].1, "{kind}");
            // The comment names the pull request that carried it, and the merged commit.
            assert!(closed[0].1.contains("#42"), "{kind}: {}", closed[0].1);
            assert!(closed[0].1.contains("merged1"), "{kind}: {}", closed[0].1);
            assert!(
                report
                    .warnings
                    .iter()
                    .any(|w| w.contains("closed pull request #101")),
                "{kind}: {:?}",
                report.warnings
            );
            // The base was found at landing and is in the stored link.
            let earlier = scene.earlier[0].0.as_str().to_string();
            assert_eq!(scene.rig.stored().base_jobs, vec![earlier], "{kind}");
            assert_eq!(scene.rig.stored(), report.link, "{kind}");
            // The earlier job's own link file is not rewritten.
            let theirs = load_link(&state_of(&scene.rig), &scene.earlier[0].0)
                .unwrap()
                .unwrap();
            assert_eq!(theirs.state, LinkState::Open, "{kind}");
        }
    }

    #[test]
    fn nothing_is_asked_or_closed_when_no_earlier_job_is_carried() {
        // A job that is not built on any other job's unmerged branch: no status read, no close.
        let scene = scene(&["e0"]);
        let report = scene.land(&Edges::new(&[]));
        assert_eq!(report.link.state, LinkState::Landed);
        assert!(report.link.base_jobs.is_empty());
        assert!(scene.host.status_reads.borrow().is_empty());
        assert!(scene.host.closed.borrow().is_empty());
        assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    }

    #[test]
    fn an_earlier_pull_request_with_a_commit_the_merge_does_not_carry_stays_open() {
        // The earlier branch took a newer commit after the later job was cut: its head now is e2, which the
        // merge does not carry.
        let scene = scene(&["e1"]);
        scene
            .host
            .statuses
            .borrow_mut()
            .insert(101, status(PrState::Open, "e2"));
        let report = scene.land(&Edges::new(&[("e1", "cand1")]));
        assert_eq!(report.link.state, LinkState::Landed);
        assert_eq!(*scene.host.status_reads.borrow(), vec![101]);
        assert!(scene.host.closed.borrow().is_empty());
        assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    }

    #[test]
    fn a_head_git_cannot_place_leaves_the_pull_request_open_and_names_it() {
        let scene = scene(&["e0"]);
        scene
            .host
            .statuses
            .borrow_mut()
            .insert(101, status(PrState::Open, "bad"));
        let mut edges = Edges::new(&[("e0", "cand1")]);
        edges.unknown = vec!["bad"];
        let report = scene.land(&edges);
        assert_eq!(report.link.state, LinkState::Landed);
        assert!(scene.host.closed.borrow().is_empty());
        assert_eq!(report.warnings.len(), 1, "{:?}", report.warnings);
        assert!(report.warnings[0].contains("#101"), "{:?}", report.warnings);
        assert!(
            report.warnings[0].contains("left open"),
            "{:?}",
            report.warnings
        );
    }

    #[test]
    fn a_merged_or_closed_earlier_pull_request_is_not_touched() {
        let scene = scene(&["e0", "e1", "e2"]);
        {
            let mut statuses = scene.host.statuses.borrow_mut();
            statuses.insert(101, status(PrState::Merged, "e0"));
            statuses.insert(102, status(PrState::Closed, "e1"));
        }
        let edges = Edges::new(&[("e0", "cand1"), ("e1", "cand1"), ("e2", "cand1")]);
        let report = scene.land(&edges);
        assert_eq!(report.link.state, LinkState::Landed);
        // All three were asked; only the one that is open was closed.
        assert_eq!(*scene.host.status_reads.borrow(), vec![101, 102, 103]);
        assert_eq!(scene.closed_numbers(), vec![103]);
    }

    #[test]
    fn a_failure_to_close_is_a_warning_and_the_landing_stands() {
        for mode in ["status", "close", "comment"] {
            let scene = scene(&["e0"]);
            match mode {
                "status" => scene.host.status_fails.set(true),
                "close" => scene.host.close_fails.set(true),
                _ => scene.host.comment_fails.set(true),
            }
            let edges = Edges::new(&[("e0", "cand1")]);
            let report = scene.land(&edges);
            // The merge, the link and the landing state stand.
            assert_eq!(report.link.state, LinkState::Landed, "{mode}");
            assert_eq!(
                report.link.merged_commit.as_deref(),
                Some("merged1"),
                "{mode}"
            );
            assert_eq!(scene.host.merges.get(), 1, "{mode}");
            assert_eq!(scene.rig.stored(), report.link, "{mode}");
            let warning = report
                .warnings
                .iter()
                .find(|w| w.contains("#101"))
                .unwrap_or_else(|| panic!("{mode}: {:?}", report.warnings));
            let wanted = match mode {
                "status" => "could not be asked",
                "close" => "refused to close",
                _ => "was closed, but the comment could not be posted",
            };
            assert!(warning.contains(wanted), "{mode}: {warning}");
        }
    }

    #[test]
    fn a_close_that_failed_is_tried_again_by_the_next_landing_call() {
        let scene = scene(&["e0"]);
        scene.host.close_fails.set(true);
        let edges = Edges::new(&[("e0", "cand1")]);
        scene.land(&edges);
        assert!(scene.host.closed.borrow().is_empty());
        scene.host.close_fails.set(false);
        let again = scene.land(&edges);
        assert_eq!(again.link.state, LinkState::Landed);
        assert_eq!(scene.closed_numbers(), vec![101]);
        // The merge was not asked for again.
        assert_eq!(scene.host.merges.get(), 1);
    }

    #[test]
    fn the_walk_follows_the_earlier_links_own_bases() {
        // C records only B; B records only A. Both are closed. Nothing here says A is built under C.
        let scene = scene(&["a1", "b1"]);
        let (job_a, job_b) = (scene.earlier[0].0.clone(), scene.earlier[1].0.clone());
        put_link(&scene.rig, &job_b, 102, "b1", &[job_a]);
        put_link(&scene.rig, &scene.rig.job, 42, "cand1", &[job_b]);
        *scene.rig.remote.head.borrow_mut() = Some("cand1".into());
        // Only b1 is under the landing commit; a1 is under the merged commit only.
        let edges = Edges::new(&[("b1", "cand1"), ("b1", "merged1"), ("a1", "merged1")]);
        let report = scene.land(&edges);
        assert_eq!(report.link.state, LinkState::Landed);
        assert_eq!(scene.closed_numbers(), vec![101, 102]);
    }

    #[test]
    fn a_link_whose_pull_request_is_not_merged_stays_unconfirmed() {
        // The drain asks this for a job whose landing commit left the branch. A pull request that is not
        // merged gives no landing, whether it is open or was closed by a later job's merge.
        let rig = Rig::new();
        put_link(&rig, &rig.job, 7, "h1", &[]);
        let host = FakeHost::new(Checks::Green);
        let got =
            confirm_existing_merge(&state_of(&rig), &rig.job, &host, &rig.content, "verified")
                .unwrap();
        assert!(got.is_none());
        assert_eq!(rig.stored().state, LinkState::Open);
    }

    // ---- real git ----

    fn leak(text: String) -> &'static str {
        Box::leak(text.into_boxed_str())
    }

    /// A repository that holds the branch the jobs are stacked on.
    struct Repo {
        dir: tempfile::TempDir,
        git: Git,
        base: String,
    }

    impl Repo {
        fn new() -> Self {
            let dir = tempfile::tempdir().unwrap();
            let git = Git::isolated(dir.path());
            git.run(["init", "-q", "-b", "trunk"]).unwrap();
            let mut repo = Repo {
                dir,
                git,
                base: String::new(),
            };
            repo.base = repo.commit("base.txt", "base\n");
            repo
        }

        /// A commit on the branch.
        fn commit(&self, path: &str, text: &str) -> String {
            let file = self.dir.path().join(path);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, text).unwrap();
            self.git.run(["add", "-A"]).unwrap();
            self.git.run(["commit", "-q", "-m", path]).unwrap();
            self.git.head().unwrap().unwrap()
        }

        /// A commit with the tree of `like` and the parent `parent`, on no branch: what the early candidate
        /// is to the landing commit, or what a replay under a new hash is to the commit it replaced.
        fn sibling(&self, parent: &str, like: &str, message: &str) -> String {
            let tree = self.git.tree_of(like).unwrap();
            self.git
                .commit_tree(&tree, &[parent], message, false)
                .unwrap()
        }

        /// What the host's merge makes of the branch ending at `tip`: a squash (the default branch as the only
        /// parent) or a merge commit (it also has `tip` as a parent). It is leaked, as the fake's commit ids
        /// are static strings.
        fn merged(&self, tip: &str, squash: bool) -> &'static str {
            let tree = self.git.tree_of(tip).unwrap();
            let parents: Vec<&str> = if squash {
                vec![&self.base]
            } else {
                vec![&self.base, tip]
            };
            leak(
                self.git
                    .commit_tree(&tree, &parents, "Merged (#42)", false)
                    .unwrap(),
            )
        }
    }

    /// Lands the newest job of a stack on `repo`, the host merging as a squash or a merge commit.
    fn land_on(
        rig: &mut Rig,
        host: &mut FakeHost,
        repo: &Repo,
        tip: &str,
        squash: bool,
    ) -> Result<PrReport> {
        let merged = repo.merged(tip, squash);
        rig.content = FakeContent(BTreeMap::from([(merged, "verified")]));
        host.merge_makes = merged;
        rig.run_with(&*host, true, &work_branch(&rig.job), tip, &repo.git)
    }

    /// The jobs A, B and C: B is cut on A's landing commit and C on B's, with a records-only commit and an
    /// intervention commit between jobs. Returns the landing commit of each, oldest first.
    fn stack(repo: &Repo, jobs: usize) -> Vec<String> {
        let mut landing = vec![];
        for i in 0..jobs {
            if i > 0 {
                repo.commit("records/note.txt", &format!("records of job {}\n", i - 1));
                repo.commit("intervention.txt", &format!("intervention {i}\n"));
            }
            landing.push(repo.commit(&format!("job{i}.txt"), &format!("job {i}\n")));
        }
        landing
    }

    #[test]
    fn a_chain_of_stacked_jobs_closes_every_earlier_pull_request() {
        for squash in [true, false] {
            let repo = Repo::new();
            let landing = stack(&repo, 3);
            // The newest job is the last of three; the other two are its earlier jobs. The ids are made up
            // in a loop and never named in an assertion.
            let jobs: Vec<JobId> = (1..=3).map(id).collect();
            let mut rig = Rig::new();
            rig.job = jobs[2].clone();
            let mut host = FakeHost::new(Checks::Green);
            for (i, job) in jobs[..2].iter().enumerate() {
                let number = 101 + i as u64;
                put_link(&rig, job, number, &landing[i], &[]);
                host.statuses
                    .borrow_mut()
                    .insert(number, status(PrState::Open, &landing[i]));
            }
            // A fourth job whose pull request still holds its early candidate: a sibling of the stack.
            let other = id(4);
            let candidate = repo.sibling(&landing[0], &landing[1], "candidate");
            put_link(&rig, &other, 104, &candidate, &[]);
            host.statuses
                .borrow_mut()
                .insert(104, status(PrState::Open, &candidate));

            let report = land_on(&mut rig, &mut host, &repo, &landing[2], squash).unwrap();
            assert_eq!(report.link.state, LinkState::Landed, "squash={squash}");
            let mut closed: Vec<u64> = host.closed.borrow().iter().map(|c| c.0).collect();
            closed.sort();
            // Both earlier pull requests, not the sibling, and not the merging one.
            assert_eq!(closed, vec![101, 102], "squash={squash}");
            for (_, comment) in host.closed.borrow().iter() {
                assert!(comment.contains("#42"), "{comment}");
            }
            // The two bases were found from git alone, and recorded.
            let expected: Vec<String> = jobs[..2].iter().map(|j| j.as_str().to_string()).collect();
            assert_eq!(rig.stored().base_jobs, expected, "squash={squash}");
            // The warnings are the two close notices and nothing else.
            assert_eq!(report.warnings.len(), 2, "{:?}", report.warnings);
            assert!(
                report
                    .warnings
                    .iter()
                    .all(|w| w.starts_with("closed pull request #10")),
                "{:?}",
                report.warnings
            );
        }
    }

    #[test]
    fn shapes_the_rule_leaves_open_are_left_open() {
        let repo = Repo::new();
        let landing = stack(&repo, 5);
        // 0: an ordinary earlier job, closed. 1: its pull request holds the early candidate. 2: a stack
        // replayed under new hashes, so its old published head is on no branch. 3: its host head is a commit
        // this repository does not have. 4 is the newest job.
        let jobs: Vec<JobId> = (1..=5).map(id).collect();
        let mut rig = Rig::new();
        rig.job = jobs[4].clone();
        let mut host = FakeHost::new(Checks::Green);
        let candidate = repo.sibling(&landing[0], &landing[1], "candidate");
        let replayed = repo.sibling(&landing[1], &landing[2], "the old hash");
        let unknown = "0123456789abcdef0123456789abcdef01234567".to_string();
        let heads = [&landing[0], &candidate, &replayed, &landing[3]];
        let reported = [&landing[0], &candidate, &replayed, &unknown];
        for i in 0..4 {
            let number = 101 + i as u64;
            put_link(&rig, &jobs[i], number, heads[i], &[]);
            host.statuses
                .borrow_mut()
                .insert(number, status(PrState::Open, reported[i]));
        }

        let report = land_on(&mut rig, &mut host, &repo, &landing[4], true).unwrap();
        assert_eq!(report.link.state, LinkState::Landed);
        // The candidate and the replayed head are not under the landing commit, so they were never
        // recorded as bases and never asked about; the unplaceable head was, and named.
        let mut closed: Vec<u64> = host.closed.borrow().iter().map(|c| c.0).collect();
        closed.sort();
        assert_eq!(closed, vec![101]);
        assert_eq!(*host.status_reads.borrow(), vec![101, 104]);
        let names_104: Vec<_> = report
            .warnings
            .iter()
            .filter(|w| w.contains("#104"))
            .collect();
        assert_eq!(names_104.len(), 1, "{:?}", report.warnings);
        assert_eq!(report.warnings.len(), 2, "{:?}", report.warnings);
    }

    // ---- the client ----

    struct ScriptRunner {
        calls: RefCell<Vec<Vec<String>>>,
        /// The call (1-based) that fails.
        fails_at: Option<usize>,
    }
    impl Runner for ScriptRunner {
        fn gh(&self, args: &[String]) -> Result<String> {
            self.calls.borrow_mut().push(args.to_vec());
            if Some(self.calls.borrow().len()) == self.fails_at {
                bail!("the host said no");
            }
            Ok(r#"{"state": "open", "merged": false, "head": {"sha": "h1"}}"#.to_string())
        }
    }

    #[test]
    fn the_client_reads_a_status_and_closes_with_a_comment() {
        let runner = ScriptRunner {
            calls: RefCell::new(vec![]),
            fails_at: None,
        };
        let client = GhClient::new(&runner, "example/project".into());
        assert_eq!(client.pr_status(9).unwrap(), status(PrState::Open, "h1"));
        client.close_pr(9, "carried by #42").unwrap();
        let calls = runner.calls.borrow();
        assert_eq!(calls.len(), 3);
        assert_eq!(calls[0][2], "GET");
        assert_eq!(calls[0][3], "repos/example/project/pulls/9");
        // Closed first, then the comment.
        assert_eq!(calls[1][2], "PATCH");
        assert_eq!(calls[1][3], "repos/example/project/pulls/9");
        assert!(
            calls[1].contains(&"state=closed".to_string()),
            "{:?}",
            calls[1]
        );
        assert_eq!(calls[2][2], "POST");
        assert_eq!(calls[2][3], "repos/example/project/issues/9/comments");
        assert!(
            calls[2].contains(&"body=carried by #42".to_string()),
            "{:?}",
            calls[2]
        );
        for args in calls.iter() {
            assert_eq!(args[0], "api");
        }
    }

    #[test]
    fn a_comment_that_fails_after_the_close_says_the_pull_request_is_closed() {
        let runner = ScriptRunner {
            calls: RefCell::new(vec![]),
            fails_at: Some(2),
        };
        let client = GhClient::new(&runner, "example/project".into());
        let error = client.close_pr(9, "x").unwrap_err();
        assert!(
            format!("{error:#}").contains("was closed, but the comment"),
            "{error:#}"
        );
        // A refused close posts no comment.
        let runner = ScriptRunner {
            calls: RefCell::new(vec![]),
            fails_at: Some(1),
        };
        let client = GhClient::new(&runner, "example/project".into());
        assert!(client.close_pr(9, "x").is_err());
        assert_eq!(runner.calls.borrow().len(), 1);
    }

    #[test]
    fn a_status_reply_is_read_as_open_merged_or_closed() {
        let reply = |state: &str, merged: bool| json!({"state": state, "merged": merged, "head": {"sha": "h1"}});
        assert_eq!(
            parse_pr_status(&reply("open", false)).unwrap(),
            status(PrState::Open, "h1")
        );
        assert_eq!(
            parse_pr_status(&reply("closed", false)).unwrap(),
            status(PrState::Closed, "h1")
        );
        // The host calls a merged pull request closed and sets `merged`.
        assert_eq!(
            parse_pr_status(&reply("closed", true)).unwrap(),
            status(PrState::Merged, "h1")
        );
        assert!(parse_pr_status(&json!({"state": "open"})).is_err());
        assert!(parse_pr_status(&json!({"state": "weird", "head": {"sha": "h1"}})).is_err());
    }

    /// A regression note, not the evidence for the origin guard: a client built from the checked origin read
    /// sends every call to that repository's paths. The refusals are in
    /// `origin_repository_reads_only_the_parsed_owner_and_repo`.
    #[test]
    fn a_client_built_from_the_checked_origin_calls_only_that_repository() {
        let (_dir, git) = repo_with_origin("https://github.com/example/project.git");
        let (_, repository) = crate::gh::remote::own_origin_repository(&git).unwrap();
        let runner = ScriptRunner {
            calls: RefCell::new(vec![]),
            fails_at: None,
        };
        GhClient::new(&runner, repository)
            .close_pr(9, "carried")
            .unwrap();
        let calls = runner.calls.borrow();
        assert_eq!(calls.len(), 2);
        for args in calls.iter() {
            assert!(args[3].starts_with("repos/example/project/"), "{args:?}");
        }
    }
}

/// A host client that must not be reached: the job lookup fails or stops the landing before any call.
struct UnreachedHost;
impl Runner for UnreachedHost {
    fn gh(&self, args: &[String]) -> Result<String> {
        anyhow::bail!("the host was called: {args:?}")
    }
}

#[test]
fn land_pr_records_worktree_decides_which_job_is_found() {
    use crate::status::records_worktree_tests::{
        TREE_JOB, WORKTREE_JOB, commit_in_tree, job_record, remove_worktree, write_in_worktree,
    };
    let (_dir, _state, athena) = crate::code_health::tests::set_up();
    commit_in_tree(&athena, &[job_record(TREE_JOB, "class-tree")]);
    write_in_worktree(&athena, &[job_record(WORKTREE_JOB, "class-wt")]);
    let land = |job: &str| {
        let sleep = |_: Duration| {};
        let poll = Poll {
            attempts: 1,
            delay: Duration::ZERO,
            sleep: &sleep,
        };
        let error = athena
            .land_pr(job, &UnreachedHost, poll, &crate::Quiet)
            .unwrap_err();
        format!("{error:#}")
    };
    // A job the lookup finds goes on to the verification check, which it has none of; one it does not find
    // stops at the lookup.
    let found = |message: &str| message.contains("has no verification");
    let missing = |message: &str| message.contains("no job matches");

    // With the worktree: its job is found and the in-tree one is not.
    let worktree_job = land(WORKTREE_JOB);
    assert!(found(&worktree_job), "{worktree_job}");
    let tree_job = land(TREE_JOB);
    assert!(missing(&tree_job), "{tree_job}");

    // Without it: the in-tree job is found and the worktree's is not.
    remove_worktree(&athena);
    let tree_job = land(TREE_JOB);
    assert!(found(&tree_job), "{tree_job}");
    let worktree_job = land(WORKTREE_JOB);
    assert!(missing(&worktree_job), "{worktree_job}");
}

// ---- OLY-B-BND-01: Athena's writes reach only the repository's own origin ----

/// A clone with two bare remotes, `origin` and `upstream`, both holding the branch `seed`. `next` is a
/// local commit on top of `seed` that neither bare holds.
struct Remotes {
    _keep: Vec<tempfile::TempDir>,
    git: Git,
    origin: Git,
    upstream: Git,
    origin_url: String,
    upstream_url: String,
    seed: String,
    next: String,
}

fn remotes() -> Remotes {
    let mut keep = Vec::new();
    let mut bares = Vec::new();
    for _ in 0..2 {
        let dir = tempfile::tempdir().unwrap();
        let bare = Git::isolated(dir.path());
        bare.run(["init", "-q", "--bare", "-b", "main"]).unwrap();
        bares.push((dir.path().to_str().unwrap().to_string(), bare));
        keep.push(dir);
    }
    let (upstream_url, upstream) = bares.pop().unwrap();
    let (origin_url, origin) = bares.pop().unwrap();
    let work = tempfile::tempdir().unwrap();
    let git = Git::isolated(work.path());
    git.run(["init", "-q", "-b", "main"]).unwrap();
    let step = |text: &str| {
        std::fs::write(work.path().join("a.txt"), text).unwrap();
        git.run(["add", "-A"]).unwrap();
        git.run(["commit", "-q", "-m", text]).unwrap();
        git.head().unwrap().unwrap()
    };
    let seed = step("seed");
    for (name, url) in [("origin", &origin_url), ("upstream", &upstream_url)] {
        git.run(["remote", "add", name, url]).unwrap();
        git.run(["push", "-q", name, "main:refs/heads/seed"])
            .unwrap();
    }
    let next = step("next");
    keep.push(work);
    Remotes {
        _keep: keep,
        git,
        origin,
        upstream,
        origin_url,
        upstream_url,
        seed,
        next,
    }
}

/// Every ref of a bare repository, as one text.
fn heads(bare: &Git) -> String {
    bare.run(["for-each-ref"]).unwrap()
}

impl Remotes {
    /// What both bare repositories hold now.
    fn snapshot(&self) -> (String, String) {
        (heads(&self.origin), heads(&self.upstream))
    }

    /// Adds `url` as a push URL of `origin`.
    fn add_push_url(&self, url: &str) {
        self.git
            .run(["config", "--add", "remote.origin.pushurl", url])
            .unwrap();
    }

    /// The push URLs git lists for `origin`.
    fn push_urls(&self) -> Vec<String> {
        self.git
            .run(["remote", "get-url", "--push", "--all", "origin"])
            .unwrap()
            .lines()
            .map(str::to_string)
            .collect()
    }

    /// Asserts that a push, a replace and a delete through `GitRemote { name }` each fail with `needle` in the
    /// error, and that neither bare repository changed.
    fn assert_writes_refused(&self, name: &str, needle: &str) {
        let before = self.snapshot();
        let remote = GitRemote {
            git: &self.git,
            name,
        };
        for result in [
            remote.push("feature", &self.next),
            remote.replace("seed", &self.next, &self.seed),
            remote.delete_branch("seed"),
        ] {
            let error = format!("{:#}", result.unwrap_err());
            assert!(error.contains(needle), "{error}");
        }
        assert_eq!(self.snapshot(), before, "a refused write changed a remote");
    }
}

#[test]
fn git_remote_refuses_writes_to_any_remote_but_origin() {
    let f = remotes();
    // Control, same user and environment: git itself pushes to `upstream`, so only the guard stops Athena.
    f.git
        .run([
            "push",
            "-q",
            "upstream",
            &format!("{}:refs/heads/control", f.next),
        ])
        .unwrap();
    let before = heads(&f.upstream);
    assert!(before.contains("refs/heads/control"), "{before}");
    f.git
        .run(["remote", "add", "mirror", &f.upstream_url])
        .unwrap();

    f.assert_writes_refused("upstream", "only to the repository's own origin");
    f.assert_writes_refused("mirror", "only to the repository's own origin");
    assert_eq!(heads(&f.upstream), before);

    // The same three calls to origin succeed.
    let origin = GitRemote {
        git: &f.git,
        name: "origin",
    };
    origin.push("feature", &f.next).unwrap();
    assert_eq!(
        origin.remote_head("feature").unwrap().as_deref(),
        Some(f.next.as_str())
    );
    origin.replace("seed", &f.next, &f.seed).unwrap();
    assert_eq!(
        origin.remote_head("seed").unwrap().as_deref(),
        Some(f.next.as_str())
    );
    origin.delete_branch("seed").unwrap();
    assert_eq!(origin.remote_head("seed").unwrap(), None);
    assert_eq!(heads(&f.upstream), before, "origin writes reached upstream");
}

#[test]
fn git_remote_with_no_origin_refuses_and_writes_nothing() {
    let f = remotes();
    f.git.run(["remote", "remove", "origin"]).unwrap();
    f.assert_writes_refused("origin", "no origin remote");
}

#[test]
fn git_remote_refuses_a_doubled_push_url() {
    let f = remotes();
    let origin = GitRemote {
        git: &f.git,
        name: "origin",
    };
    // Control: a single-URL origin takes a push.
    origin.push("control", &f.next).unwrap();

    // Two push URLs, both naming origin's own repository: only the count can refuse.
    f.add_push_url(&f.origin_url);
    f.add_push_url(&f.origin_url);
    let urls = f.push_urls();
    assert_eq!(urls.len(), 2, "{urls:?}");
    assert_eq!(urls[0], f.origin_url);
    f.assert_writes_refused("origin", "more than one push URL");
}

#[test]
fn git_remote_refuses_a_second_push_url_on_another_repository() {
    let f = remotes();
    f.add_push_url(&f.origin_url);
    f.add_push_url(&f.upstream_url);
    assert_eq!(f.push_urls().len(), 2);
    f.assert_writes_refused("origin", "more than one push URL");
}

#[test]
fn git_remote_refuses_a_doubled_fetch_url() {
    let f = remotes();
    let origin = GitRemote {
        git: &f.git,
        name: "origin",
    };
    origin.push("control", &f.next).unwrap();
    // A second fetch URL and no push URL: git pushes to every fetch URL, so a push would reach both.
    f.git
        .run(["config", "--add", "remote.origin.url", &f.upstream_url])
        .unwrap();
    assert!(
        f.git
            .run(["config", "--get-all", "remote.origin.pushurl"])
            .is_err()
    );
    assert_eq!(f.push_urls().len(), 2);
    f.assert_writes_refused("origin", "more than one fetch URL");
}

#[test]
fn git_remote_refuses_a_push_url_naming_another_repository() {
    let f = remotes();
    // One push URL, so only the same-repository check can refuse.
    f.add_push_url(&f.upstream_url);
    assert_eq!(f.push_urls().len(), 1);
    f.assert_writes_refused("origin", "pushes to another repository");
}

/// An empty repository whose `origin` is `url` (nothing is contacted).
fn repo_with_origin(url: &str) -> (tempfile::TempDir, Git) {
    let dir = tempfile::tempdir().unwrap();
    let git = Git::isolated(dir.path());
    git.run(["init", "-q", "-b", "main"]).unwrap();
    git.run(["remote", "add", "origin", url]).unwrap();
    (dir, git)
}

#[test]
fn origin_repository_reads_only_the_parsed_owner_and_repo() {
    use super::remote::own_origin_repository;
    let at = '\u{40}';
    let good = |url: &str| {
        let (_dir, git) = repo_with_origin(url);
        own_origin_repository(&git).unwrap()
    };
    let host_and_repo = ("github.com".to_string(), "example/project".to_string());
    assert_eq!(
        good("https://github.com/example/project.git"),
        host_and_repo
    );
    assert_eq!(
        good(&format!("https://user:token{at}github.com/example/project")),
        host_and_repo
    );

    let refused = |git: &Git, secret: &str| {
        let error = format!("{:#}", own_origin_repository(git).unwrap_err());
        assert!(!error.contains(secret), "the error echoes the URL: {error}");
        error
    };
    // No origin at all.
    let dir = tempfile::tempdir().unwrap();
    let bare = Git::isolated(dir.path());
    bare.run(["init", "-q", "-b", "main"]).unwrap();
    assert!(refused(&bare, "nothing").contains("no origin"));
    // A local path, even one that holds the host name, and another host that names github.com in its path.
    let local = tempfile::tempdir().unwrap();
    let path = local.path().to_str().unwrap().to_string();
    for url in [
        path.clone(),
        format!("{path}/github.com/owner/repo"),
        "https://example.com/github.com/owner/repo".to_string(),
        "ssh://github.com/example/project.git".to_string(),
        "http://github.com/example/project.git".to_string(),
    ] {
        let (_dir, git) = repo_with_origin(&url);
        let error = refused(&git, "owner/repo");
        assert!(error.contains("https github.com"), "{error}");
    }
    // A GitHub origin with a doubled push URL, or a push URL on another repository.
    let github = "https://github.com/example/project.git";
    let (_dir, git) = repo_with_origin(github);
    for url in [github, github] {
        git.run(["config", "--add", "remote.origin.pushurl", url])
            .unwrap();
    }
    assert!(refused(&git, "example/project").contains("more than one push URL"));
    let (_dir, git) = repo_with_origin(github);
    git.run([
        "config",
        "--add",
        "remote.origin.pushurl",
        "https://github.com/upstream/project.git",
    ])
    .unwrap();
    assert!(refused(&git, "upstream/project").contains("another repository"));
}

/// What one run of the early steps does with the early seam holding a recording fake, given an origin set up
/// by `setup`: the fake and the lines shown.
fn early_steps(
    setup: impl FnOnce(&Git),
) -> (std::rc::Rc<crate::test_support::EarlyFake>, Vec<String>) {
    let (_dir, _state, athena) = crate::code_health::tests::set_up();
    setup(&athena.git);
    let fake = crate::test_support::EarlyFake::new(|| 0);
    let _seam = super::early_seam::install(fake.clone(), fake.clone());
    let lines = Lines(RefCell::new(vec![]));
    let job = JobId::parse("20261031-230906-3rze").unwrap();
    let commit = athena.git.head().unwrap().unwrap();
    athena.early_pr(&job, &commit, "title", &lines);
    athena.push_ci_branch(&job, &commit, &lines);
    athena.delete_ci_branch(&job, &lines);
    let shown = lines.0.borrow().clone();
    (fake, shown)
}

const NO_GITHUB_ORIGIN: &str = "there is no GitHub origin";
const REFUSED_ORIGIN: &str = "origin has more than one URL or names two repositories";

#[test]
fn a_single_url_github_origin_reaches_the_early_steps() {
    // The control for the three tests below: the fake is reachable, so an empty record there is a refusal.
    let (fake, lines) = early_steps(|git| {
        git.run([
            "remote",
            "add",
            "origin",
            "https://github.com/example/project.git",
        ])
        .unwrap();
    });
    assert_eq!(fake.of("push").len(), 1, "{lines:?}");
    assert_eq!(fake.of("open_pr").len(), 1, "{lines:?}");
    assert_eq!(fake.ci_of("push").len(), 1, "{lines:?}");
    assert_eq!(fake.ci_of("delete").len(), 1, "{lines:?}");
}

#[test]
fn a_local_path_origin_makes_no_host_or_remote_call() {
    let (fake, lines) = early_steps(|git| {
        git.run(["remote", "add", "origin", "/srv/some/local/origin"])
            .unwrap();
    });
    assert!(fake.calls.borrow().is_empty() && fake.ci_calls.borrow().is_empty());
    assert!(
        lines.iter().any(|l| l.contains(NO_GITHUB_ORIGIN)),
        "{lines:?}"
    );
    assert!(
        !lines.iter().any(|l| l.contains(REFUSED_ORIGIN)),
        "{lines:?}"
    );
}

#[test]
fn a_doubled_github_origin_makes_no_host_or_remote_call() {
    let (fake, lines) = early_steps(|git| {
        let url = "https://github.com/example/project.git";
        git.run(["remote", "add", "origin", url]).unwrap();
        for _ in 0..2 {
            git.run(["config", "--add", "remote.origin.pushurl", url])
                .unwrap();
        }
        // A real double: git lists two push URLs.
        let listing = git
            .run(["remote", "get-url", "--push", "--all", "origin"])
            .unwrap();
        assert_eq!(listing.lines().count(), 2, "{listing}");
    });
    assert!(fake.calls.borrow().is_empty() && fake.ci_calls.borrow().is_empty());
    assert!(
        lines.iter().any(|l| l.contains(REFUSED_ORIGIN)),
        "{lines:?}"
    );
    assert!(
        !lines.iter().any(|l| l.contains(NO_GITHUB_ORIGIN)),
        "{lines:?}"
    );
}

#[test]
fn a_mismatched_github_push_url_makes_no_host_or_remote_call() {
    let (fake, lines) = early_steps(|git| {
        git.run([
            "remote",
            "add",
            "origin",
            "https://github.com/example/project.git",
        ])
        .unwrap();
        git.run([
            "config",
            "--add",
            "remote.origin.pushurl",
            "https://github.com/upstream/project.git",
        ])
        .unwrap();
    });
    assert!(fake.calls.borrow().is_empty() && fake.ci_calls.borrow().is_empty());
    assert!(
        lines.iter().any(|l| l.contains(REFUSED_ORIGIN)),
        "{lines:?}"
    );
}

/// A source-text check of the order only: `Athena::land_pr` reads the checked origin before it builds the
/// remote and the records sink. That nothing is written earlier is not claimed here; the writes themselves
/// recheck origin (see `git_remote_refuses_writes_to_any_remote_but_origin`).
#[test]
fn land_pr_builds_the_remote_and_sink_only_after_the_checked_origin_read() {
    let source = include_str!("landing.rs");
    let start = source
        .find("    pub fn land_pr(\n        &self,")
        .expect("Athena::land_pr is in landing.rs");
    let body = &source[start..];
    let read = body
        .find("own_origin_repository(&self.git)")
        .expect("the checked read");
    let remote = body.find("GitRemote {").expect("the remote is built");
    let sink = body
        .find("GitLandingRecords::for_remote")
        .expect("the sink is built");
    assert!(read < remote && read < sink, "{read} {remote} {sink}");
    assert!(
        !body[..sink].contains("\"get-url\""),
        "land_pr must not read origin outside the checked read"
    );
}

#[test]
fn oly_b_bnd_01_names_the_origin_guard_as_its_mechanism() {
    let requirements =
        crate::hestia::parse_spec(include_str!("../../../../docs/spec.toml")).unwrap();
    let req = requirements
        .iter()
        .find(|r| r.id == "OLY-B-BND-01")
        .expect("OLY-B-BND-01 is in the spec");
    assert_ne!(req.mechanism, "none");
    assert!(req.mechanism.contains("gh/remote.rs"), "{}", req.mechanism);
    assert!(
        req.mechanism.contains("athena-git/src/lib.rs"),
        "{}",
        req.mechanism
    );
    assert_eq!(req.owner, "Themis");
    assert!(
        req.measure.ends_with("status: not shown"),
        "{}",
        req.measure
    );
    assert_eq!(crate::hestia::measure_problem(&req.measure), None);
    // The measure names a test that exists in this file.
    let name = req
        .measure
        .split("gh::tests::")
        .nth(1)
        .and_then(|rest| {
            rest.split(|c: char| !(c.is_alphanumeric() || c == '_'))
                .next()
        })
        .expect("the measure names a gh::tests test");
    assert!(
        include_str!("tests.rs").contains(&format!("fn {name}(")),
        "no test {name}"
    );
    assert!(
        crate::hestia::spec_gaps(&requirements)
            .iter()
            .all(|g| g.id != "OLY-B-BND-01")
    );
}
