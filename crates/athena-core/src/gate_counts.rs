//! Per-gate counters: how many jobs a gate ended, and how often a later try overruled it.
//!
//! A gate is a check or rule that can end a job: a failed check of a rejected job (`fmt`, `clippy`, `test`),
//! the verifier when a job was rejected with no failed check, or an admission rule that a rejected or failed
//! job violated. The counts come from the job records alone (`request`, `candidate`, `verification` and
//! `outcome`); nothing is stored or backfilled.
//!
//! - A gate **ended** a job once for each job it ended (a gate counts once per job, however many of its
//!   checks failed).
//! - A gate was **overruled** by a job when a later request job "try again on <job>" landed the same change
//!   the gate had ended. At most one overruling is counted for each ended job, so `disagreements <= ends`.
//!
//! "The same change" is judged without the whole-tree fingerprint when the base moved, because that
//! fingerprint covers the whole governed tree and differs as soon as any other job lands in between: when
//! both candidates were made on the same base fingerprint, their candidate fingerprints must be equal;
//! otherwise their sorted, non-empty change lists (path, status, mode, bytes) must be equal. The change list
//! has no content hash, so two different edits of the same size to the same files read as the same change on
//! a moved base. That is a known weakness of this signal.

use crate::reading::retried_job;
use crate::store::{JobRecords, JobState, Records};
use athena_data::records::{Candidate, OutcomeState, PRE_EXISTING_NOTE};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

/// The gate named when a job was rejected and no check failed: the verifier's own verdict.
pub const VERIFIER_GATE: &str = "verifier";

/// One gate's counters.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GateCount {
    pub gate: String,
    /// Jobs this gate ended.
    pub ends: u32,
    /// Ended jobs whose next attempt (a landed "try again on <job>") landed the same change.
    pub disagreements: u32,
}

impl GateCount {
    /// `ended 5 job(s), overruled 5 time(s)`: the figures Hestia's request and the introspection prompt cite.
    pub fn describe(&self) -> String {
        format!(
            "ended {} job(s), overruled {} time(s)",
            self.ends, self.disagreements
        )
    }
}

/// A gate name that can be written into a record line and read back: not empty, no `]`, no line break.
fn usable(name: &str) -> bool {
    !name.trim().is_empty() && name == name.trim() && !name.contains([']', '\n', '\r'])
}

/// The gates that ended `job`: empty unless it was rejected (failed checks, else the verifier; plus any
/// admission rule it violated) or failed (admission rules it violated).
fn gates_of(job: &JobRecords) -> BTreeSet<String> {
    let mut gates = BTreeSet::new();
    let Some(outcome) = &job.outcome else {
        return gates;
    };
    if outcome.state == OutcomeState::Rejected
        && let Some(verification) = &job.verification
    {
        let failed: Vec<&str> = verification
            .checks
            .iter()
            .filter(|c| {
                !c.passed
                    && c.revert_for.is_empty()
                    && !c
                        .note
                        .as_deref()
                        .is_some_and(|n| n.starts_with(PRE_EXISTING_NOTE))
            })
            .map(|c| c.name.as_str())
            .collect();
        if failed.is_empty() {
            gates.insert(VERIFIER_GATE.to_string());
        } else {
            gates.extend(failed.into_iter().map(str::to_string));
        }
    }
    if matches!(outcome.state, OutcomeState::Rejected | OutcomeState::Failed)
        && let Some(candidate) = &job.candidate
    {
        gates.extend(candidate.violations.iter().map(|v| v.rule.clone()));
    }
    gates.retain(|g| usable(g));
    gates
}

/// Whether two candidates are the same change; see the module comment for the rule.
fn same_change(earlier: &Candidate, later: &Candidate) -> bool {
    if let (Some(a), Some(b)) = (&earlier.base_fingerprint, &later.base_fingerprint)
        && a == b
    {
        return matches!((&earlier.fingerprint, &later.fingerprint), (Some(x), Some(y)) if x == y);
    }
    let sorted = |c: &Candidate| {
        let mut changes = c.changes.clone();
        changes.sort_by(|x, y| x.path.cmp(&y.path));
        changes
    };
    let (a, b) = (sorted(earlier), sorted(later));
    !a.is_empty() && a == b
}

/// The gate counters of `records`: most overruled first, then most ended, then by name.
pub fn gate_counts(records: &Records) -> Vec<GateCount> {
    // For each job, the request jobs that landed and retry it ("try again on <job>").
    let mut landed_retries: BTreeMap<String, Vec<&JobRecords>> = BTreeMap::new();
    for job in records.request_jobs() {
        if job.state() != JobState::Closed(OutcomeState::Landed) {
            continue;
        }
        let Some(request) = &job.request else {
            continue;
        };
        if let Some(retried) = retried_job(records, &request.text)
            && &retried != job.id()
        {
            landed_retries
                .entry(retried.as_str().to_string())
                .or_default()
                .push(job);
        }
    }
    let mut counts: BTreeMap<String, GateCount> = BTreeMap::new();
    for job in records.request_jobs() {
        let gates = gates_of(job);
        if gates.is_empty() {
            continue;
        }
        let overruled = match &job.candidate {
            Some(ended) => landed_retries
                .get(job.id().as_str())
                .into_iter()
                .flatten()
                .filter_map(|retry| retry.candidate.as_ref())
                .any(|landed| same_change(ended, landed)),
            None => false,
        };
        for gate in gates {
            let entry = counts.entry(gate.clone()).or_insert(GateCount {
                gate,
                ends: 0,
                disagreements: 0,
            });
            entry.ends += 1;
            entry.disagreements += u32::from(overruled);
        }
    }
    let mut counts: Vec<GateCount> = counts.into_values().collect();
    counts.sort_by(|a, b| {
        b.disagreements
            .cmp(&a.disagreements)
            .then(b.ends.cmp(&a.ends))
            .then(a.gate.cmp(&b.gate))
    });
    counts
}

/// Where a gate name comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum GateSource {
    /// A check in a capability of the check config (`fmt`, `clippy`, `test`).
    Check,
    /// The verifier's own verdict ([`VERIFIER_GATE`]).
    Verifier,
    /// An admission rule ([`crate::admission::ADMISSION_RULES`]).
    Admission,
    /// A reading rule ([`crate::reading::READING_RULES`]).
    Reading,
    /// A name seen in the records that no source lists (a renamed or removed gate).
    Unlisted,
}

/// A gate name and where it comes from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GateName {
    pub gate: String,
    pub source: GateSource,
}

/// Every gate by name, taken from the existing sources and never copied: the checks of every capability in
/// `config`, the verifier, [`crate::admission::ADMISSION_RULES`] and [`crate::reading::READING_RULES`]. A name
/// listed twice (the same check in two capabilities) appears once.
pub fn known_gate_names(config: &athena_data::Config) -> Vec<GateName> {
    let mut names: Vec<GateName> = Vec::new();
    let mut add = |gate: &str, source: GateSource| {
        if !names.iter().any(|n| n.gate == gate) {
            names.push(GateName {
                gate: gate.to_string(),
                source,
            });
        }
    };
    for capability in config.capabilities.values() {
        for check in &capability.checks {
            add(&check.name, GateSource::Check);
        }
    }
    add(VERIFIER_GATE, GateSource::Verifier);
    for rule in crate::admission::ADMISSION_RULES {
        add(rule, GateSource::Admission);
    }
    for rule in crate::reading::READING_RULES {
        add(rule, GateSource::Reading);
    }
    names
}

/// One row of the gate list report.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GateListEntry {
    pub gate: String,
    pub source: GateSource,
    /// Jobs this gate ended; 0 for a gate that never fired.
    pub ends: u32,
    /// Ended jobs a later landed try overruled (see the module comment).
    pub disagreements: u32,
    /// For a redundant gate: the other gates that ended every job this gate ended. Empty otherwise.
    pub also_ended_by: Vec<String>,
}

/// The gate list report: every gate in one or more groups. The groups answer different questions and are kept
/// apart.
///
/// - `never_fired`: ends is 0. No job in the records was ended by it. A gate that cannot show up in the records
///   at all (a reading rule refuses before any job exists) is listed here too, so its absence is not a
///   finding by itself.
/// - `overruled`: disagreements above 0. A later landed try made the same change this gate ended.
/// - `redundant`: every job it ended was also ended by another gate. A gate can be both overruled and
///   redundant; the two groups are not merged, because the first says the gate was wrong and the second says
///   it added nothing the other gate had not already caught.
///
/// This is evidence for a cut, not a decision. `gate_counts` is not a measure of overlap with the verifier:
/// the verifier is named as a gate only when a job was rejected with no failed check, so the counts cannot
/// say how often the verifier would have caught what a check caught.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct GateList {
    pub never_fired: Vec<GateListEntry>,
    pub overruled: Vec<GateListEntry>,
    pub redundant: Vec<GateListEntry>,
}

/// The gate list report of `records` for the gates in `names` (see [`known_gate_names`]). Every name is
/// returned with its ends and disagreements, including 0 ends. A gate that ended a job but is not in `names`
/// is added with source [`GateSource::Unlisted`], so a renamed gate is not lost.
pub fn gate_list(records: &Records, names: &[GateName]) -> GateList {
    let counts: BTreeMap<String, GateCount> = gate_counts(records)
        .into_iter()
        .map(|c| (c.gate.clone(), c))
        .collect();
    let mut ended: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for job in records.request_jobs() {
        for gate in gates_of(job) {
            ended
                .entry(gate)
                .or_default()
                .insert(job.id().as_str().to_string());
        }
    }
    let mut all: Vec<GateName> = names.to_vec();
    for gate in counts.keys() {
        if !all.iter().any(|n| &n.gate == gate) {
            all.push(GateName {
                gate: gate.clone(),
                source: GateSource::Unlisted,
            });
        }
    }
    let mut list = GateList::default();
    for name in all {
        let (ends, disagreements) = counts
            .get(&name.gate)
            .map_or((0, 0), |c| (c.ends, c.disagreements));
        let jobs = ended.get(&name.gate);
        let also_ended_by: Vec<String> = match jobs {
            Some(jobs) => ended
                .iter()
                .filter(|(other, other_jobs)| **other != name.gate && jobs.is_subset(other_jobs))
                .map(|(other, _)| other.clone())
                .collect(),
            None => Vec::new(),
        };
        let entry = GateListEntry {
            gate: name.gate,
            source: name.source,
            ends,
            disagreements,
            also_ended_by,
        };
        if entry.ends == 0 {
            list.never_fired.push(entry);
            continue;
        }
        if entry.disagreements > 0 {
            list.overruled.push(entry.clone());
        }
        if !entry.also_ended_by.is_empty() {
            list.redundant.push(entry);
        }
    }
    for group in [
        &mut list.never_fired,
        &mut list.overruled,
        &mut list.redundant,
    ] {
        group.sort_by(|a, b| {
            b.disagreements
                .cmp(&a.disagreements)
                .then(b.ends.cmp(&a.ends))
                .then(a.gate.cmp(&b.gate))
        });
    }
    list
}

/// The start of a prevention text that names a gate.
const GATE_PREFIX: &str = "[gate: ";

/// `text` with the gate it concerns written at its start: `[gate: NAME] text`. This is a stopgap until an
/// introspection record has a typed field for the gate.
pub fn mark_prevention(gate: &str, text: &str) -> String {
    format!("{GATE_PREFIX}{gate}] {text}")
}

/// The gate named at the start of a prevention text written by [`mark_prevention`]; `None` for any other
/// text. Anchored at the start and needs the closing `] `.
pub fn gate_of_prevention(text: &str) -> Option<&str> {
    let rest = text.strip_prefix(GATE_PREFIX)?;
    let (gate, after) = rest.split_once("] ")?;
    (usable(gate) && !after.trim().is_empty()).then_some(gate)
}

/// `text` without the gate prefix [`mark_prevention`] wrote; the text unchanged when it has none.
pub fn prevention_without_gate(text: &str) -> &str {
    match gate_of_prevention(text) {
        Some(_) => text.split_once("] ").map_or(text, |(_, rest)| rest),
        None => text,
    }
}

/// Test fixtures: job records for a gate that ended jobs and the tries that followed, shared with the
/// tests of other modules.
#[cfg(test)]
pub(crate) mod fixtures {
    use super::*;
    use athena_data::records::{
        AnyRecord, ChangeEntry, ChangeStatus, CheckRun, Outcome, PolicyViolation, Request, Verdict,
        Verification,
    };
    use athena_data::{JobId, Quantity, Unit};

    /// The id of test job `n`.
    pub fn job_id(n: u32) -> JobId {
        JobId::parse(&format!("20261001-10{:02}{:02}-k7q2", n / 60, n % 60)).unwrap()
    }

    fn at(n: u32) -> jiff::Timestamp {
        format!("2026-10-01T10:{:02}:{:02}Z", n / 60, n % 60)
            .parse()
            .unwrap()
    }

    pub fn request(job: &JobId, text: &str, n: u32) -> AnyRecord {
        AnyRecord::Request(Request {
            job: job.clone(),
            text: text.into(),
            received_at: at(n),
            channel: "cli".into(),
        })
    }

    /// A candidate made on `base` (its fingerprint) that has fingerprint `tree` and these changes (path and
    /// size of each added file) and violates these admission rules.
    pub fn candidate(
        job: &JobId,
        base: &str,
        tree: &str,
        changes: &[(&str, u64)],
        rules: &[&str],
    ) -> AnyRecord {
        AnyRecord::Candidate2(Box::new(Candidate {
            job: job.clone(),
            base_commit: "0".repeat(40),
            base_fingerprint: Some(base.repeat(64).chars().take(64).collect()),
            previous_job: None,
            candidate_commit: None,
            candidate_tree: None,
            changes: changes
                .iter()
                .map(|(path, bytes)| ChangeEntry {
                    path: (*path).into(),
                    status: ChangeStatus::Added,
                    mode: Some("100644".into()),
                    bytes: Some(*bytes),
                })
                .collect(),
            fingerprint: Some(tree.repeat(64).chars().take(64).collect()),
            violations: rules
                .iter()
                .map(|rule| PolicyViolation {
                    rule: (*rule).into(),
                    path: None,
                    detail: "violated".into(),
                })
                .collect(),
            producer_report: None,
        }))
    }

    pub fn check(name: &str, passed: bool, note: Option<&str>) -> CheckRun {
        CheckRun {
            name: name.into(),
            command: vec!["cargo".into(), name.into()],
            exit_code: Some(if passed { 0 } else { 101 }),
            passed,
            tests_ran: None,
            duration: Quantity::measured(1.0, Unit::Seconds, "test"),
            output_tail: String::new(),
            note: note.map(String::from),
            failed_tests: Vec::new(),
            reused: false,
            revert_for: Vec::new(),
            queued_s: None,
        }
    }

    /// A failed verification whose checks are these (name, passed, note).
    pub fn verification(job: &JobId, checks: Vec<CheckRun>) -> AnyRecord {
        AnyRecord::Verification(Box::new(Verification {
            job: job.clone(),
            candidate_commit: "0".repeat(40),
            verified_fingerprint: "f".repeat(64),
            tool_config_from_base: Vec::new(),
            checks,
            check_cleanup: Vec::new(),
            verifier_invocation: None,
            criteria: Vec::new(),
            findings: Vec::new(),
            request_reading_mismatch: None,
            agent_verdict: None,
            final_verdict: Verdict::Fail,
            reasons: Vec::new(),
            inputs: Vec::new(),
            summary: None,
        }))
    }

    pub fn outcome(job: &JobId, state: OutcomeState, n: u32) -> AnyRecord {
        AnyRecord::Outcome(Box::new(Outcome {
            job: job.clone(),
            state,
            reason: "ended".into(),
            at: at(n),
            totals: Some(crate::scoring::totals(&[], None)),
            branch: None,
            base_commit: None,
            candidate_commit: None,
            after_blocked: false,
            through_commit: None,
        }))
    }

    /// A job `n` that `gate` (a failed check) rejected, with its candidate on `base` with fingerprint `tree`
    /// and the one change `(path, bytes)`.
    pub fn rejected_by(
        n: u32,
        gate: &str,
        base: &str,
        tree: &str,
        change: (&str, u64),
    ) -> Vec<AnyRecord> {
        let job = job_id(n);
        vec![
            request(&job, "Add a thing", n),
            candidate(&job, base, tree, &[change], &[]),
            verification(&job, vec![check(gate, false, None)]),
            outcome(&job, OutcomeState::Rejected, n),
        ]
    }

    /// A job `n` that retried job `of` ("try again on <of>"), ended in `state`, with its candidate on `base`
    /// with fingerprint `tree` and the one change `(path, bytes)`.
    pub fn retry(
        n: u32,
        of: u32,
        state: OutcomeState,
        base: &str,
        tree: &str,
        change: (&str, u64),
    ) -> Vec<AnyRecord> {
        let job = job_id(n);
        let mut records = vec![
            request(&job, &format!("try again on {}", job_id(of)), n),
            candidate(&job, base, tree, &[change], &[]),
        ];
        if state == OutcomeState::Rejected {
            records.push(verification(&job, vec![check("test", false, None)]));
        }
        records.push(outcome(&job, state, n));
        records
    }

    /// Loads the records through the same assembly the commands use.
    pub fn load(records: &[AnyRecord]) -> Records {
        let dir = tempfile::tempdir().unwrap();
        for record in records {
            let path = dir.path().join(record.canonical_path());
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, record.to_json()).unwrap();
        }
        let loaded = Records::load_dir(dir.path()).unwrap();
        assert!(loaded.invalid.is_empty(), "{:?}", loaded.invalid);
        loaded
    }

    /// Jobs 1.. : `gate` ended `ends` jobs, and each of the first `overruled` of them was retried by a
    /// landed job on a moved base with a different tree and the same change; the others were retried by a
    /// job that failed. Returns the records.
    pub fn chain(gate: &str, first_job: u32, ends: u32, overruled: u32) -> Vec<AnyRecord> {
        let mut records = Vec::new();
        for i in 0..ends {
            let n = first_job + 2 * i;
            let file = format!("src/{gate}-{i}.rs");
            records.extend(rejected_by(n, gate, "a", "b", (&file, 10 + u64::from(i))));
            if i < overruled {
                records.extend(retry(
                    n + 1,
                    n,
                    OutcomeState::Landed,
                    "a",
                    "b",
                    (&file, 10 + u64::from(i)),
                ));
            } else {
                // Failed with no admission rule: it is not a gate of its own.
                records.extend(retry(
                    n + 1,
                    n,
                    OutcomeState::Failed,
                    "a",
                    "c",
                    (&file, 10 + u64::from(i)),
                ));
            }
        }
        records
    }
}

#[cfg(test)]
mod tests {
    use super::fixtures::*;
    use super::*;

    fn counts_of(records: &[athena_data::records::AnyRecord]) -> Vec<(String, u32, u32)> {
        gate_counts(&load(records))
            .into_iter()
            .map(|g| (g.gate, g.ends, g.disagreements))
            .collect()
    }

    fn row(gate: &str, ends: u32, disagreements: u32) -> (String, u32, u32) {
        (gate.to_string(), ends, disagreements)
    }

    #[test]
    fn a_gate_that_ended_five_jobs_each_retried_unchanged_has_five_ends_and_five_disagreements() {
        // Same base, same tree: the retry landed exactly what the gate had ended.
        let mut records = Vec::new();
        for i in 0..5 {
            let n = 2 * i + 1;
            let file = format!("src/f{i}.rs");
            records.extend(rejected_by(n, "test", "a", "b", (&file, 5)));
            records.extend(retry(n + 1, n, OutcomeState::Landed, "a", "b", (&file, 5)));
        }
        assert_eq!(counts_of(&records), [row("test", 5, 5)]);
    }

    #[test]
    fn a_gate_whose_ends_were_not_followed_by_an_unchanged_landing_has_no_disagreements() {
        let mut records = Vec::new();
        for i in 0..5 {
            let n = 2 * i + 1;
            let file = format!("src/f{i}.rs");
            records.extend(rejected_by(n, "fmt", "a", "b", (&file, 5)));
            if i < 3 {
                // Landed on the same base but a different tree: a changed landing.
                records.extend(retry(n + 1, n, OutcomeState::Landed, "a", "c", (&file, 5)));
            } else {
                // Rejected again: no landing at all.
                records.extend(retry(
                    n + 1,
                    n,
                    OutcomeState::Rejected,
                    "a",
                    "b",
                    (&file, 5),
                ));
            }
        }
        assert_eq!(counts_of(&records), [row("fmt", 5, 0), row("test", 2, 0)]);
    }

    #[test]
    fn a_moved_base_with_a_different_tree_and_the_same_change_list_is_a_disagreement() {
        let mut records = rejected_by(1, "clippy", "a", "b", ("src/x.rs", 7));
        records.extend(retry(2, 1, OutcomeState::Landed, "d", "e", ("src/x.rs", 7)));
        assert_eq!(counts_of(&records), [row("clippy", 1, 1)]);
    }

    #[test]
    fn a_moved_base_with_a_different_change_list_is_not_a_disagreement() {
        let mut records = rejected_by(1, "clippy", "a", "b", ("src/x.rs", 7));
        records.extend(retry(2, 1, OutcomeState::Landed, "d", "e", ("src/x.rs", 9)));
        let mut other_path = rejected_by(3, "fmt", "a", "b", ("src/x.rs", 7));
        other_path.extend(retry(4, 3, OutcomeState::Landed, "d", "e", ("src/y.rs", 7)));
        records.extend(other_path);
        assert_eq!(counts_of(&records), [row("clippy", 1, 0), row("fmt", 1, 0)]);
    }

    #[test]
    fn the_same_base_with_a_different_tree_is_not_a_disagreement_even_with_equal_change_lists() {
        let mut records = rejected_by(1, "test", "a", "b", ("src/x.rs", 7));
        records.extend(retry(2, 1, OutcomeState::Landed, "a", "c", ("src/x.rs", 7)));
        assert_eq!(counts_of(&records), [row("test", 1, 0)]);
    }

    #[test]
    fn a_rejected_job_with_no_failed_check_counts_under_the_verifier() {
        let job = job_id(1);
        let records = vec![
            request(&job, "Add a thing", 1),
            candidate(&job, "a", "b", &[("src/x.rs", 1)], &[]),
            verification(&job, vec![check("fmt", true, None)]),
            outcome(&job, athena_data::records::OutcomeState::Rejected, 1),
        ];
        assert_eq!(counts_of(&records), [row(VERIFIER_GATE, 1, 0)]);
    }

    #[test]
    fn a_pre_existing_failure_and_a_revert_demonstration_are_not_gates() {
        let job = job_id(1);
        let mut demo = check("demo", false, None);
        demo.revert_for = vec![1];
        let records = vec![
            request(&job, "Add a thing", 1),
            candidate(&job, "a", "b", &[("src/x.rs", 1)], &[]),
            verification(
                &job,
                vec![
                    check("test", false, Some(PRE_EXISTING_NOTE)),
                    demo,
                    check("clippy", false, None),
                ],
            ),
            outcome(&job, athena_data::records::OutcomeState::Rejected, 1),
        ];
        assert_eq!(counts_of(&records), [row("clippy", 1, 0)]);
    }

    #[test]
    fn an_admission_rule_that_ended_a_rejected_or_failed_job_is_a_gate() {
        let one = job_id(1);
        let two = job_id(2);
        let records = vec![
            request(&one, "Add a thing", 1),
            candidate(&one, "a", "b", &[], &["scope"]),
            outcome(&one, athena_data::records::OutcomeState::Rejected, 1),
            request(&two, "Add another thing", 2),
            candidate(&two, "a", "c", &[], &["scope", "banned-word"]),
            outcome(&two, athena_data::records::OutcomeState::Failed, 2),
        ];
        assert_eq!(
            counts_of(&records),
            [row("scope", 2, 0), row("banned-word", 1, 0)]
        );
    }

    #[test]
    fn the_most_overruled_gate_comes_first_then_the_one_that_ended_most_jobs() {
        let mut records = chain("fmt", 1, 4, 0);
        records.extend(chain("test", 20, 3, 2));
        records.extend(chain("clippy", 40, 2, 2));
        assert_eq!(
            counts_of(&records),
            [row("test", 3, 2), row("clippy", 2, 2), row("fmt", 4, 0)]
        );
    }

    #[test]
    fn a_gate_is_counted_once_per_job_and_a_job_with_two_retries_is_overruled_once() {
        let job = job_id(1);
        let mut records = vec![
            request(&job, "Add a thing", 1),
            candidate(&job, "a", "b", &[("src/x.rs", 1)], &[]),
            verification(
                &job,
                vec![check("test", false, None), check("test", false, None)],
            ),
            outcome(&job, athena_data::records::OutcomeState::Rejected, 1),
        ];
        records.extend(retry(2, 1, OutcomeState::Landed, "a", "b", ("src/x.rs", 1)));
        records.extend(retry(3, 1, OutcomeState::Landed, "a", "b", ("src/x.rs", 1)));
        assert_eq!(counts_of(&records), [row("test", 1, 1)]);
    }

    #[test]
    fn a_name_that_cannot_be_written_into_a_prefix_is_left_out() {
        let job = job_id(1);
        let records = vec![
            request(&job, "Add a thing", 1),
            candidate(&job, "a", "b", &[("src/x.rs", 1)], &[]),
            verification(
                &job,
                vec![check("a]b", false, None), check("line\nbreak", false, None)],
            ),
            outcome(&job, athena_data::records::OutcomeState::Rejected, 1),
        ];
        assert!(counts_of(&records).is_empty());
    }

    #[test]
    fn the_prevention_prefix_round_trips_and_only_the_start_counts() {
        let marked = mark_prevention("test", "Loosen it.");
        assert_eq!(marked, "[gate: test] Loosen it.");
        assert_eq!(gate_of_prevention(&marked), Some("test"));
        assert_eq!(gate_of_prevention("Loosen it. [gate: test] later"), None);
        assert_eq!(gate_of_prevention("[gate: test]no space"), None);
        assert_eq!(gate_of_prevention("[gate: ] x"), None);
        assert_eq!(gate_of_prevention("no prefix"), None);
        assert_eq!(prevention_without_gate(&marked), "Loosen it.");
        assert_eq!(prevention_without_gate("no prefix"), "no prefix");
    }

    fn name(gate: &str) -> GateName {
        GateName {
            gate: gate.into(),
            source: GateSource::Check,
        }
    }

    fn gates(group: &[GateListEntry]) -> Vec<&str> {
        group.iter().map(|e| e.gate.as_str()).collect()
    }

    #[test]
    fn the_gate_list_puts_never_fired_overruled_and_redundant_gates_in_their_own_groups() {
        // Job 1: `fmt` ended it and a landed retry made the same change, so `fmt` is overruled.
        let mut records = rejected_by(1, "fmt", "a", "b", ("src/x.rs", 7));
        records.extend(retry(2, 1, OutcomeState::Landed, "a", "b", ("src/x.rs", 7)));
        // Job 3: `clippy` and `test` both failed, so each ended the same job as the other.
        let job = job_id(3);
        records.extend([
            request(&job, "Add a thing", 3),
            candidate(&job, "a", "c", &[("src/y.rs", 1)], &[]),
            verification(
                &job,
                vec![check("clippy", false, None), check("test", false, None)],
            ),
            outcome(&job, OutcomeState::Rejected, 3),
        ]);
        let names = ["unused", "fmt", "clippy", "test"].map(name);
        let list = gate_list(&load(&records), &names);

        assert_eq!(gates(&list.never_fired), ["unused"]);
        assert_eq!(list.never_fired[0].ends, 0);
        assert_eq!(gates(&list.overruled), ["fmt"]);
        assert_eq!(
            (list.overruled[0].ends, list.overruled[0].disagreements),
            (1, 1)
        );
        assert_eq!(gates(&list.redundant), ["clippy", "test"]);
        assert_eq!(list.redundant[0].also_ended_by, ["test"]);
        assert_eq!(list.redundant[1].also_ended_by, ["clippy"]);
    }

    #[test]
    fn a_gate_in_the_records_but_not_in_the_names_is_listed_as_unlisted() {
        let mut records = rejected_by(1, "old-name", "a", "b", ("src/x.rs", 7));
        records.extend(retry(2, 1, OutcomeState::Landed, "a", "b", ("src/x.rs", 7)));
        let list = gate_list(&load(&records), &[name("fmt")]);
        assert_eq!(gates(&list.never_fired), ["fmt"]);
        assert_eq!(gates(&list.overruled), ["old-name"]);
        assert_eq!(list.overruled[0].source, GateSource::Unlisted);
        assert!(list.redundant.is_empty());
    }

    /// The text of `source` before its test module.
    fn production_part(source: &str) -> &str {
        source.split("#[cfg(test)]\nmod tests").next().unwrap()
    }

    fn sorted(names: impl IntoIterator<Item = String>) -> Vec<String> {
        let mut names: Vec<String> = names.into_iter().collect();
        names.sort();
        names.dedup();
        names
    }

    #[test]
    fn every_admission_rule_a_violation_names_is_in_the_list_and_every_listed_rule_is_named() {
        let source = production_part(include_str!("admission.rs"));
        let used = source.split("violation(").skip(1).filter_map(|rest| {
            let rest = rest.trim_start().strip_prefix('"')?;
            Some(rest.split('"').next()?.to_string())
        });
        assert_eq!(
            sorted(used),
            sorted(crate::admission::ADMISSION_RULES.map(String::from)),
            "ADMISSION_RULES in admission.rs must list exactly the rules `violation(..)` names"
        );
    }

    #[test]
    fn every_reading_check_run_by_refusing_check_is_in_the_list_and_every_listed_one_is_run() {
        let source = production_part(include_str!("reading/checks.rs"));
        // Code lines only: a doc comment line starts with `///`, so it never matches.
        let used = source.lines().filter_map(|line| {
            let rest = line.trim_start().strip_prefix("step!(")?;
            let name: String = rest
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                .collect();
            rest[name.len()..].starts_with('(').then_some(name)
        });
        assert_eq!(
            sorted(used),
            sorted(crate::reading::READING_RULES.map(String::from)),
            "READING_RULES in reading/checks.rs must list exactly the `step!` checks of refusing_check"
        );
    }

    #[test]
    fn the_known_gate_names_cover_the_configured_checks_the_verifier_and_both_rule_lists() {
        let config = athena_data::Config::parse(include_str!("../../../athena.toml")).unwrap();
        let names = known_gate_names(&config);
        let of = |source| -> Vec<&str> {
            names
                .iter()
                .filter(|n| n.source == source)
                .map(|n| n.gate.as_str())
                .collect()
        };
        assert_eq!(of(GateSource::Check), ["fmt", "clippy", "test"]);
        assert_eq!(of(GateSource::Verifier), [VERIFIER_GATE]);
        assert_eq!(of(GateSource::Admission), crate::admission::ADMISSION_RULES);
        assert_eq!(of(GateSource::Reading), crate::reading::READING_RULES);
    }

    #[test]
    fn describe_cites_both_counts() {
        let count = GateCount {
            gate: "test".into(),
            ends: 5,
            disagreements: 3,
        };
        assert_eq!(count.describe(), "ended 5 job(s), overruled 3 time(s)");
    }
}
