//! The shared records-history cutover fixture (`athena_core::test_support`, decision D111): its shape, and the
//! two history checks run on it with the real `athena` binary.
//!
//! The assertions here pin what the fixture is. A later job that reuses it (the trailer job, job 7 part 2)
//! changes the assertion that reads what it changed, and no other.

#![allow(clippy::field_reassign_with_default)]

mod common;

use athena_core::gh::cutover_job_for;
use athena_core::records_import::{MANIFEST_PATH, verify_cutover_import};
use athena_core::store::{JobState, Records};
use athena_data::history::HistoryRecord;
use athena_data::records::{OutcomeState, Verdict};
use athena_gate::attribution::cutover_commit_at;
use athena_gate::invariant::{JOB, VERIFIED_CONTENT};
use athena_gate::legacy::LEGACY_EXEMPT_PATH;
use common::*;

fn trailer(trailers: &[(String, String)], key: &str) -> Option<String> {
    trailers
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.clone())
}

#[test]
fn the_history_and_attribution_checks_pass_on_the_fixtures_main() {
    let fx = cutover_fixture();

    let history = athena_check(&fx, "--history");
    let text = String::from_utf8_lossy(&history.stdout).to_string();
    assert!(
        history.status.success(),
        "{text}{}",
        String::from_utf8_lossy(&history.stderr)
    );
    assert!(text.contains("0 violation(s)"), "{text}");

    let attribution = athena_check(&fx, "--attribution");
    let text = String::from_utf8_lossy(&attribution.stdout).to_string();
    assert!(
        attribution.status.success(),
        "{text}{}",
        String::from_utf8_lossy(&attribution.stderr)
    );
    assert!(text.contains("attribution pass"), "{text}");
    assert!(text.contains("0 finding(s)"), "{text}");
}

#[test]
fn the_old_way_job_landed_with_its_trailers_and_was_read_dispatched_and_verified() {
    let fx = cutover_fixture();
    let landing = &fx.old_way_landing;

    // The landing commit descends from the bootstrap commit (the job's own record commits lie between
    // them) and carries the trailers `go` wrote.
    assert!(fx.git.is_ancestor(&fx.bootstrap, landing).unwrap());
    let trailers = fx.trailers_of(landing).unwrap();
    assert_eq!(
        trailer(&trailers, JOB).as_deref(),
        Some(fx.old_way_job.as_str())
    );
    assert!(
        trailer(&trailers, VERIFIED_CONTENT).is_some_and(|v| !v.is_empty()),
        "{trailers:?}"
    );
    // It is on main, and the bootstrap commit is the root.
    let main = fx.git.rev_list_reverse("main").unwrap();
    assert_eq!(main.first(), Some(&fx.bootstrap));
    assert!(main.contains(landing));
    assert!(fx.git.is_ancestor(landing, &fx.c0).unwrap());
    assert_eq!(
        trailer(&fx.trailers_of(&fx.bootstrap).unwrap(), JOB).as_deref(),
        Some("bootstrap")
    );

    // The records at that commit show the job read, dispatched, verified and landed.
    let records = Records::load(&fx.git, landing).unwrap();
    let job = records.jobs.get(fx.old_way_job.as_str()).expect("the job");
    assert!(job.latest_reading().is_some(), "read");
    let candidate = job.candidate.as_ref().expect("dispatched: a candidate");
    assert!(
        fx.git
            .is_ancestor(&fx.bootstrap, &candidate.base_commit)
            .unwrap()
    );
    let verification = job.verification.as_ref().expect("verified");
    assert_eq!(verification.final_verdict, Verdict::Pass);
    assert_eq!(job.state(), JobState::Closed(OutcomeState::Landed));

    // The old way leaves no landing record: the records branch knows nothing of this job.
    let tip = fx.records_tip().unwrap();
    assert_eq!(
        cutover_commit_at(&fx.git, &tip, fx.old_way_job.as_str()).unwrap(),
        None
    );
}

#[test]
fn c0_resolves_from_the_cutover_landing_and_the_import_and_exempt_record_are_on_the_records_branch()
{
    let fx = cutover_fixture();
    let tip = fx.records_tip().unwrap();

    // C0 is the host commit of the cutover job's landing record, and it is main's tip.
    let c0 = cutover_commit_at(&fx.git, &tip, fx.cutover_job.as_str())
        .unwrap()
        .expect("a landing of the cutover job");
    assert_eq!(c0, fx.c0);
    assert_eq!(
        fx.git.rev_parse("main").unwrap().as_deref(),
        Some(c0.as_str())
    );
    // The code-health check wrote its baseline record after the old-way landing, so C0 sits on that record
    // commit, which sits on the old-way landing.
    let parents = fx.git.parents(&c0).unwrap();
    assert_eq!(parents.len(), 1);
    assert!(
        fx.git
            .is_ancestor(&fx.old_way_landing, &parents[0])
            .unwrap()
    );

    // The import is one commit on top of the landing record, whose second parent is the pull request's head.
    let import = tip.clone();
    let landing_record = fx.bare.parents(&import).unwrap();
    assert_eq!(
        landing_record.len(),
        1,
        "the import sits on the landing record"
    );
    let landing_commit = &landing_record[0];
    assert!(
        fx.bare
            .added_paths(landing_commit)
            .unwrap()
            .iter()
            .any(|p| p.starts_with("landings/")),
        "the commit before the import adds the landing record"
    );
    assert_eq!(
        fx.bare.parents(landing_commit).unwrap().last(),
        Some(&fx.cutover_local_landing)
    );

    // The import's self-check passes against C0, and the manifest names C0.
    verify_cutover_import(&fx.git, &c0, &tip).unwrap();
    let manifest = fx.bare.show_file(&import, MANIFEST_PATH).unwrap().unwrap();
    match HistoryRecord::parse(&String::from_utf8(manifest).unwrap()).unwrap() {
        HistoryRecord::ImportManifest(m) => {
            assert_eq!(m.c0, c0);
            assert!(!m.paths.is_empty());
        }
        other => panic!("{other:?}"),
    }
    assert!(athena_gate::attribution::manifest_names(&fx.git, &tip, &c0).unwrap());

    // The legacy-exempt record is there, in the same commit, with a reason for every entry.
    assert!(
        fx.bare
            .added_paths(&import)
            .unwrap()
            .contains(&LEGACY_EXEMPT_PATH.to_string())
    );
    let exempt = fx
        .bare
        .show_file(&tip, LEGACY_EXEMPT_PATH)
        .unwrap()
        .unwrap();
    match HistoryRecord::parse(&String::from_utf8(exempt).unwrap()).unwrap() {
        HistoryRecord::LegacyExempt(record) => {
            assert!(!record.entries.is_empty());
            assert!(record.entries.iter().all(|e| !e.reason.trim().is_empty()));
        }
        other => panic!("{other:?}"),
    }

    // The landing reported the cutover.
    assert!(
        fx.report
            .warnings
            .iter()
            .any(|w| w.starts_with("cutover: imported records/ at C0")),
        "{:?}",
        fx.report.warnings
    );
}

#[test]
fn the_fixture_has_a_bare_remote_a_bootstrap_commit_and_names_the_cutover_job() {
    let fx = cutover_fixture();
    assert_eq!(
        fx.bare
            .run(["rev-parse", "--is-bare-repository"])
            .unwrap()
            .trim(),
        "true"
    );
    // The remote holds the same main as the work repository, and the same records branch.
    assert_eq!(
        fx.bare.rev_parse("refs/heads/main").unwrap(),
        fx.git.rev_parse("main").unwrap()
    );
    assert_eq!(
        fx.git
            .rev_parse(athena_git::records_branch::RECORDS_REF)
            .unwrap()
            .as_deref(),
        Some(fx.records_tip().unwrap().as_str())
    );
    assert_eq!(
        fx.git.run(["remote", "get-url", "origin"]).unwrap().trim(),
        fx.bare_root().to_str().unwrap()
    );
    // The bootstrap names no cutover job; the cutover job's landed commit does, and names itself.
    assert_eq!(cutover_job_for(&fx.git, &fx.bootstrap), None);
    assert_eq!(cutover_job_for(&fx.git, &fx.old_way_landing), None);
    assert_eq!(
        cutover_job_for(&fx.git, "main").as_deref(),
        Some(fx.cutover_job.as_str())
    );
    assert_ne!(fx.cutover_job, fx.old_way_job);
}

/// After the cutover a code-only commit is covered only by records on `athena/records`: a hand commit with no
/// intervention record is a governed change, a job landing is refused while the branch is missing, and a hand
/// commit whose tree no intervention names is not covered by a record made for another tree.
#[test]
fn code_only_commits_without_covering_records_are_refused() {
    use athena_core::run::GoResult;
    use athena_data::history::LandingKind;
    use athena_data::records::AcceptedBy;
    use athena_gate::invariant::{Uncovered, classify_pre_merge};

    let fx = cutover_fixture();
    let mut scenario = Scenario::default();
    scenario.edits = vec![(
        "README.md".into(),
        Some("# Demo\n\nHello, reader.\n\nThis is the cutover.\n\nA line.\n".into()),
    )];
    let athena = fx.athena(athena_cli::wiring::capabilities(), scenario.script());
    let proposal = athena.ask("add a line", &Lines::default()).unwrap();
    let done = match athena
        .go(proposal.job.as_str(), AcceptedBy::User, &Lines::default())
        .unwrap()
    {
        GoResult::Finished(f) => *f,
        GoResult::Reread(_) => panic!("read again instead of run"),
    };
    let landed = done.landed_commit.unwrap();

    // With the branch, the job's landing is attributed to the job from its verification there.
    let covered = classify_pre_merge(&fx.git, &landed).unwrap().unwrap();
    assert_eq!(covered.kind, LandingKind::JobLanding);
    assert_eq!(covered.job.as_ref(), Some(&proposal.job));

    // A hand commit of governed code with no intervention record covers nothing.
    write(
        fx.root(),
        &[("src/lib.rs", "pub fn one() -> u32 {\n    12\n}\n")],
    );
    fx.git.run(["add", "src/lib.rs"]).unwrap();
    fx.git
        .run(["commit", "-q", "-m", "Change the constant by hand"])
        .unwrap();
    let hand = fx.git.head().unwrap().unwrap();
    assert_eq!(
        classify_pre_merge(&fx.git, &hand).unwrap().unwrap_err(),
        Uncovered::GovernedChange
    );
    let history = athena_check(&fx, "--history");
    assert!(
        !history.status.success(),
        "{}",
        String::from_utf8_lossy(&history.stdout)
    );

    // An intervention record that names no staged tree does not cover a later hand commit either, and nor
    // does a record made for another tree.
    athena
        .intervene(
            &athena_core::manage::InterveneArgs {
                what: "Noted a hand change".into(),
                why: "No hand commit goes with this record".into(),
                class: "code".into(),
                category: "did-work-themselves".into(),
                job: None,
                with_staged: false,
            },
            &Lines::default(),
        )
        .unwrap();
    write(
        fx.root(),
        &[("src/lib.rs", "pub fn one() -> u32 {\n    13\n}\n")],
    );
    fx.git.run(["add", "src/lib.rs"]).unwrap();
    fx.git
        .run(["commit", "-q", "-m", "Change it again by hand"])
        .unwrap();
    let again = fx.git.head().unwrap().unwrap();
    assert_eq!(
        classify_pre_merge(&fx.git, &again).unwrap().unwrap_err(),
        Uncovered::GovernedChange
    );

    // Without a records branch the job landing cannot be shown to be covered, and the refusal says so.
    for name in [
        athena_git::records_branch::RECORDS_REF,
        athena_git::records_branch::RECORDS_TRACKING_REF,
    ] {
        let _ = fx.git.exit(["update-ref", "-d", name], None, &[]);
    }
    assert_eq!(
        classify_pre_merge(&fx.git, &landed).unwrap().unwrap_err(),
        Uncovered::RecordsBranchMissing
    );
}

/// A landing that rebuilds the work branch onto an advanced main, while a second job's records are written
/// meanwhile, loses no record: every record written before the rebuild is at the tip of `athena/records`
/// afterwards, and the rebuilt branch holds code only.
#[test]
fn a_landing_rebuild_while_another_job_writes_records_loses_no_record() {
    use athena_core::run::GoResult;
    use athena_core::test_support::land_through_pr;
    use athena_data::records::AcceptedBy;

    let fx = cutover_fixture();
    let mut scenario = Scenario::default();
    scenario.edits = vec![(
        "README.md".into(),
        Some("# Demo\n\nHello, reader.\n\nThis is the cutover.\n\nA line.\n".into()),
    )];
    let athena = fx.athena(athena_cli::wiring::capabilities(), scenario.script());
    let first = athena.ask("add a line", &Lines::default()).unwrap();
    let done = match athena
        .go(first.job.as_str(), AcceptedBy::User, &Lines::default())
        .unwrap()
    {
        GoResult::Finished(f) => *f,
        GoResult::Reread(_) => panic!("read again instead of run"),
    };
    let landed = done.landed_commit.unwrap();
    let fingerprint = Records::current(&fx.git, "HEAD").unwrap().jobs[first.job.as_str()]
        .verification
        .as_ref()
        .unwrap()
        .verified_fingerprint
        .clone();
    let report = land_through_pr(
        &fx.git,
        &fx.state_root(),
        &first.job,
        &landed,
        &fx.c0,
        &fingerprint,
    )
    .unwrap();
    let merged = report.link.merged_commit.clone().unwrap();
    let before_rebuild = fx.records_tip().unwrap();

    // A second job's reading is written between the merge and the rebuild, then the rebuild runs.
    let second = athena.ask("add another line", &Lines::default()).unwrap();
    athena
        .resync_onto_merge(&landed, &merged, &Lines::default())
        .unwrap();

    let tip = fx.records_tip().unwrap();
    assert!(
        fx.bare.is_ancestor(&before_rebuild, &tip).unwrap(),
        "the rebuild did not rewrite the records branch"
    );
    for (job, name) in [
        (&first.job, "outcome.json"),
        (&first.job, "verification.json"),
        (&second.job, "reading-1.json"),
    ] {
        assert!(
            fx.bare
                .path_exists(&tip, &format!("{}/{name}", job.dir()))
                .unwrap(),
            "{name} of {job} is not at the tip of athena/records"
        );
    }
    let added = fx
        .git
        .run([
            "log",
            "--diff-filter=A",
            "--name-only",
            "--format=",
            &format!("{}..HEAD", fx.c0),
            "--",
            "records",
        ])
        .unwrap();
    assert!(
        added.trim().is_empty(),
        "records on the work branch: {added}"
    );
}

/// A records branch left ahead of the remote and a worktree left behind the tip by an interrupted write are
/// repaired by the next write, which pushes without error and leaves the worktree at the new tip.
#[test]
fn an_interrupted_records_write_is_repaired_by_the_next_write() {
    use athena_git::records_branch::{Change, RecordsWorktree, RecordsWriter};

    let fx = cutover_fixture();
    let athena = fx.athena(
        athena_cli::wiring::capabilities(),
        Scenario::default().script(),
    );
    let worktree = athena_data::paths::records_worktree(&fx.state_root());
    // A write that reached the local branch and never the remote, and a worktree at an older tip.
    let remote_tip = fx.records_tip().unwrap();
    RecordsWorktree::ensure_at(&fx.git, &worktree, &remote_tip).unwrap();
    let stray = RecordsWriter::new(&fx.git)
        .append("interrupted", &[Change::put("stray/one.json", "1")])
        .unwrap();
    assert_ne!(stray, remote_tip);

    let proposal = athena.ask("add a line", &Lines::default()).unwrap();
    let tip = fx.records_tip().unwrap();
    assert_ne!(tip, remote_tip, "the write reached the remote");
    assert!(
        fx.bare
            .path_exists(&tip, &format!("{}/reading-1.json", proposal.job.dir()))
            .unwrap()
    );
    assert_eq!(
        fx.git
            .rev_parse(athena_git::records_branch::RECORDS_REF)
            .unwrap()
            .as_deref(),
        Some(tip.as_str()),
        "the local branch follows the remote"
    );
    assert_eq!(
        athena_git::Git::at(&worktree).head().unwrap().as_deref(),
        Some(tip.as_str()),
        "the worktree is at the tip"
    );
}

/// What each commit of a post-C0 pull request is, from the records on `athena/records` alone (D111): the
/// shared fixture, extended with a staged hand commit, a job landing, and a job blocked once by a local edit and
/// landed on retry. No commit holds a path under `records/`; the history check and the attribution check pass.
#[test]
fn post_c0_commits_hold_code_only_and_are_judged_from_the_records_branch() {
    use athena_core::manage::InterveneArgs;
    use athena_core::run::GoResult;
    use athena_core::test_support::land_through_pr;
    use athena_data::history::LandingKind;
    use athena_data::records::AcceptedBy;
    use std::sync::Arc;

    let fx = cutover_fixture();
    let finished = |result: GoResult| match result {
        GoResult::Finished(f) => *f,
        GoResult::Reread(_) => panic!("read again instead of run"),
    };
    let readme = |text: &str| {
        let mut scenario = Scenario::default();
        scenario.edits = vec![("README.md".into(), Some(text.into()))];
        scenario
    };
    let first_text = "# Demo\n\nHello, reader.\n\nThis is the cutover.\n\nA first line.\n";
    let second_text = format!("{first_text}A second line.\n");

    // A staged hand commit, declared as an intervention.
    let athena = fx.athena(
        athena_cli::wiring::capabilities(),
        readme(first_text).script(),
    );
    write(
        fx.root(),
        &[("src/lib.rs", "pub fn one() -> u32 {\n    11\n}\n")],
    );
    fx.git.run(["add", "src/lib.rs"]).unwrap();
    athena
        .intervene(
            &InterveneArgs {
                what: "Changed the constant by hand".into(),
                why: "It was wrong".into(),
                class: "code".into(),
                category: "did-work-themselves".into(),
                job: None,
                with_staged: true,
            },
            &Lines::default(),
        )
        .unwrap();
    let hand = fx.git.head().unwrap().unwrap();

    // A records-only commit made by hand on the work branch (Athena writes none after the cutover).
    let focus = athena_data::records::AnyRecord::Focus(athena_data::records::FocusRecord {
        n: 1,
        at: athena_core::now(),
        text: "keep the records on the branch".into(),
        set_by: "Test User".into(),
    });
    let focus_path = focus.canonical_path();
    let tree = fx.git.tree_of(&hand).unwrap();
    let records_only = athena
        .build_commit(
            &tree,
            &hand,
            &[athena_core::commits::NewFile::record(&focus)],
            "Record a focus by hand",
        )
        .unwrap();
    athena.advance(&records_only, &hand).unwrap().unwrap();

    // A job landing.
    let first = athena.ask("add a first line", &Lines::default()).unwrap();
    let done = finished(
        athena
            .go(first.job.as_str(), AcceptedBy::User, &Lines::default())
            .unwrap(),
    );
    assert_eq!(done.state, OutcomeState::Landed, "{}", done.reason);
    let first_landing = done.landed_commit.unwrap();

    // A job blocked once by a conflicting local edit, then landed by the retry.
    let root = fx.root().to_path_buf();
    let mut blocked_once = readme(&second_text);
    blocked_once.during_verification = Some(Arc::new(move || {
        std::fs::write(root.join("README.md"), "# Demo\n\nmy own local edit\n").unwrap();
    }));
    let athena = fx.athena(athena_cli::wiring::capabilities(), blocked_once.script());
    let second = athena.ask("add a second line", &Lines::default()).unwrap();
    let blocked = finished(
        athena
            .go(second.job.as_str(), AcceptedBy::User, &Lines::default())
            .unwrap(),
    );
    assert_eq!(blocked.state, OutcomeState::Blocked, "{}", blocked.reason);
    fx.git.run(["checkout", "--", "README.md"]).unwrap();
    let retried = finished(
        athena
            .go(second.job.as_str(), AcceptedBy::User, &Lines::default())
            .unwrap(),
    );
    assert_eq!(retried.state, OutcomeState::Landed, "{}", retried.reason);
    let second_landing = retried.landed_commit.unwrap();

    // The work branch since C0 is exactly the three code commits, and none adds a path under records/.
    let since = format!("{}..HEAD", fx.c0);
    let commits: Vec<String> = fx
        .git
        .run(["rev-list", "--reverse", "--first-parent", &since])
        .unwrap()
        .lines()
        .map(str::to_string)
        .collect();
    assert_eq!(
        commits,
        vec![hand, records_only, first_landing, second_landing.clone()]
    );
    let added = fx
        .git
        .run([
            "log",
            "--diff-filter=A",
            "--name-only",
            "--format=",
            &since,
            "--",
            "records",
        ])
        .unwrap();
    assert_eq!(
        added.trim(),
        focus_path,
        "the hand-made records-only commit is the only one that adds a record to the work branch"
    );

    // The jobs' records are on athena/records, read from the tip.
    let tip = fx.records_tip().unwrap();
    for job in [&first.job, &second.job] {
        assert!(
            fx.bare
                .path_exists(&tip, &format!("{}/verification.json", job.dir()))
                .unwrap()
        );
    }
    assert!(
        fx.bare
            .path_exists(&tip, &format!("{}/outcome-landed.json", second.job.dir()))
            .unwrap()
    );

    // Landed through a pull request, each commit is classified from those records.
    let fingerprint = Records::current(&fx.git, "HEAD").unwrap().jobs[second.job.as_str()]
        .verification
        .as_ref()
        .unwrap()
        .verified_fingerprint
        .clone();
    let report = land_through_pr(
        &fx.git,
        &fx.state_root(),
        &second.job,
        &second_landing,
        &fx.c0,
        &fingerprint,
    )
    .unwrap();
    assert_eq!(report.link.state, athena_core::pr::LinkState::Landed);
    let merged = report.link.merged_commit.clone().unwrap();
    athena
        .resync_onto_merge(&second_landing, &merged, &Lines::default())
        .unwrap();
    let tip = fx.records_tip().unwrap();
    let mut landing = None;
    for commit in fx.bare.rev_list_reverse(&tip).unwrap() {
        for path in fx.bare.added_paths(&commit).unwrap() {
            if path.starts_with("landings/")
                && let Some(bytes) = fx.bare.show_file(&commit, &path).unwrap()
                && let Ok(HistoryRecord::Landing(l)) =
                    HistoryRecord::parse(&String::from_utf8_lossy(&bytes))
                && l.host_commit == merged
            {
                landing = Some(l);
            }
        }
    }
    let landing = landing.expect("a landing record for the squash commit");
    let kinds: Vec<LandingKind> = landing.commits.iter().map(|c| c.kind).collect();
    assert_eq!(
        kinds,
        vec![
            LandingKind::DeclaredIntervention,
            LandingKind::RecordsOnly,
            LandingKind::JobLanding,
            LandingKind::JobLanding
        ],
        "{landing:#?}"
    );

    let history = athena_check(&fx, "--history");
    let text = String::from_utf8_lossy(&history.stdout).to_string();
    assert!(
        history.status.success(),
        "{text}{}",
        String::from_utf8_lossy(&history.stderr)
    );
    assert!(text.contains("0 violation(s)"), "{text}");
    let attribution = athena_check(&fx, "--attribution");
    let text = String::from_utf8_lossy(&attribution.stdout).to_string();
    assert!(
        attribution.status.success(),
        "{text}{}",
        String::from_utf8_lossy(&attribution.stderr)
    );
    assert!(text.contains("0 finding(s)"), "{text}");
}
