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
//!
//! [`gate_list`] lists every gate by name, with the ends and overrulings above and, for a reading rule, its
//! refusals. "Overruled" (a later try landed the same change, so the gate may be wrong) is a different finding
//! from "redundant" (another gate ended exactly the same jobs), and the report keeps them apart. `gate_counts`
//! is not a measure of overlap with the verifier and is not used as one. A gate whose firings are not read is
//! `not measured`, never `never fired`.

use crate::admission::ADMISSION_RULES;
use crate::reading::{READING_RULES, retried_job};
use crate::store::{JobRecords, JobState, Records};
use athena_data::records::{Candidate, OutcomeState, PRE_EXISTING_NOTE, Role};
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

/// The check gates named in `athena.toml` for the `change` capability, in the order they run. The names come
/// from the check config, which this module does not read; a check seen in the records under another name is
/// added to the report as it is found.
pub const CHECK_GATES: [&str; 3] = ["fmt", "clippy", "test"];

/// What kind of gate a row is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum GateKind {
    /// A check of the check config, or the verifier's own verdict ([`VERIFIER_GATE`]).
    Check,
    /// An admission rule ([`crate::admission::ADMISSION_RULES`]).
    Admission,
    /// A reading rule ([`crate::reading::READING_RULES`]).
    Reading,
    /// A name found in the records that no list names.
    Seen,
}

/// One gate of the full gate list, with what the records show about it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GateRow {
    pub gate: String,
    pub kind: GateKind,
    /// Jobs this gate ended (0 for a gate that ended none).
    pub ends: u32,
    /// Ended jobs a later landed try overruled; see the module comment.
    pub disagreements: u32,
    /// For a reading rule: how many reader invocations, over all recorded readings and not a window, it
    /// refused (a first and a second reading each count). `None` for a gate that is not a reading rule, and
    /// for a reading rule whose records are not read ([`GateRow::measured`] is false).
    pub refusals: Option<u32>,
    /// Whether the records that would show this gate firing were read. A reading rule is not measured when no
    /// reader invocation recorded a reading attempt (records written before the attempt was recorded): its
    /// refusals cannot be told from none.
    pub measured: bool,
    /// The other gates that ended exactly the same jobs; empty when none or when this gate ended no job.
    pub same_jobs_as: Vec<String>,
}

impl GateRow {
    /// The row as one line; a gate that is not measured says `not measured`, never `never fired`.
    pub fn describe(&self) -> String {
        if !self.measured {
            return format!("{}: not measured", self.gate);
        }
        let mut line = format!(
            "{}: ended {} job(s), overruled {} time(s)",
            self.gate, self.ends, self.disagreements
        );
        if let Some(refusals) = self.refusals {
            line.push_str(&format!(", refused {refusals} reading(s)"));
        }
        line
    }
}

/// The full gate list: every check, admission rule and reading rule by name, with how many job records and
/// reader invocations were read.
///
/// `overruled` and `redundant` are different findings and stay apart. An *overruled* gate ended a job and a
/// later try landed the same change, so the gate may be wrong. A *redundant* gate ended exactly the same jobs as
/// another gate, so removing it would change no outcome. `gate_counts` is not a measure of overlap with the
/// verifier and the report does not use it as one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GateList {
    pub rows: Vec<GateRow>,
    /// Job records read for ends.
    pub jobs_read: usize,
    /// Reader invocations read for refusals.
    pub reader_invocations_read: usize,
}

impl GateList {
    /// Measured gates that ended no job and refused no reading.
    pub fn never_fired(&self) -> Vec<&GateRow> {
        self.rows
            .iter()
            .filter(|r| r.measured && r.ends == 0 && r.refusals.unwrap_or(0) == 0)
            .collect()
    }

    /// Gates a later landed try overruled at least once. Not "redundant".
    pub fn overruled(&self) -> Vec<&GateRow> {
        self.rows.iter().filter(|r| r.disagreements > 0).collect()
    }

    /// Gates that ended exactly the same jobs as another gate. Not "overruled".
    pub fn redundant(&self) -> Vec<&GateRow> {
        self.rows
            .iter()
            .filter(|r| !r.same_jobs_as.is_empty())
            .collect()
    }

    /// Gates whose firings the report cannot read. They are in no other group.
    pub fn not_measured(&self) -> Vec<&GateRow> {
        self.rows.iter().filter(|r| !r.measured).collect()
    }

    /// The report as text: the figures read, then one group at a time.
    pub fn text(&self) -> String {
        let mut out = format!(
            "gates: {} listed, {} job record(s) and {} reader invocation(s) read\n",
            self.rows.len(),
            self.jobs_read,
            self.reader_invocations_read
        );
        let mut group = |title: &str, rows: Vec<&GateRow>, extra: &dyn Fn(&GateRow) -> String| {
            out.push_str(&format!("{title}:\n"));
            if rows.is_empty() {
                out.push_str("  none\n");
            }
            for row in rows {
                out.push_str(&format!("  {}{}\n", row.describe(), extra(row)));
            }
        };
        group("never fired", self.never_fired(), &|_| String::new());
        group("overruled", self.overruled(), &|_| String::new());
        group("redundant", self.redundant(), &|r| {
            format!(" (same jobs as {})", r.same_jobs_as.join(", "))
        });
        group("not measured", self.not_measured(), &|_| String::new());
        out
    }
}

/// The refusals of every reading rule over all recorded reader invocations, and how many reader invocations
/// there are. A reader invocation with a recorded refusal counts once under the rule it names; this is the same
/// record `ReadingRuleStats` reads, without its window of the newest readings. The second element is `None`
/// when no reader invocation recorded a reading attempt.
fn reading_refusals(records: &Records) -> (Option<BTreeMap<String, u32>>, usize) {
    let mut by_rule: BTreeMap<String, u32> = BTreeMap::new();
    let (mut readers, mut attempts) = (0, 0);
    for job in records.jobs.values() {
        for inv in job.invocations.iter().filter(|i| i.role == Role::Reader) {
            readers += 1;
            let Some(attempt) = &inv.reading_attempt else {
                continue;
            };
            attempts += 1;
            if let Some(refusal) = &attempt.refusal {
                *by_rule.entry(refusal.rule.clone()).or_default() += 1;
            }
        }
    }
    ((attempts > 0).then_some(by_rule), readers)
}

/// The full gate list of `records`: every name of [`CHECK_GATES`], [`VERIFIER_GATE`],
/// [`crate::admission::ADMISSION_RULES`] and [`crate::reading::READING_RULES`], including a gate with 0 ends,
/// then any other gate that ended a job or refused a reading. Ends and disagreements come from [`gate_counts`];
/// a reading rule's refusals are counted from the `reading_attempt.refusal` of every reader invocation.
///
/// A gate whose firings cannot be read is `measured: false` and is never in [`GateList::never_fired`]. A
/// reading rule is measured only when some reader invocation recorded a reading attempt.
pub fn gate_list(records: &Records) -> GateList {
    let counts: BTreeMap<String, GateCount> = gate_counts(records)
        .into_iter()
        .map(|c| (c.gate.clone(), c))
        .collect();
    let mut jobs_of: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for job in records.request_jobs() {
        for gate in gates_of(job) {
            jobs_of
                .entry(gate)
                .or_default()
                .insert(job.id().as_str().to_string());
        }
    }
    let (refusals, reader_invocations_read) = reading_refusals(records);

    let mut listed: Vec<(String, GateKind)> = Vec::new();
    listed.extend(CHECK_GATES.iter().map(|g| (g.to_string(), GateKind::Check)));
    listed.push((VERIFIER_GATE.to_string(), GateKind::Check));
    listed.extend(
        ADMISSION_RULES
            .iter()
            .map(|g| (g.to_string(), GateKind::Admission)),
    );
    listed.extend(
        READING_RULES
            .iter()
            .map(|g| (g.to_string(), GateKind::Reading)),
    );
    // Gates found in the records that no list names: a check of another name, a rule that was removed, or a
    // refusal by the reader's own malformed output.
    let known: BTreeSet<String> = listed.iter().map(|(g, _)| g.clone()).collect();
    let seen_refusals = refusals.iter().flat_map(|r| r.keys());
    for gate in counts.keys().chain(seen_refusals) {
        if !known.contains(gate) && !listed.iter().any(|(g, _)| g == gate) {
            let kind = if counts.contains_key(gate) {
                GateKind::Seen
            } else {
                GateKind::Reading
            };
            listed.push((gate.clone(), kind));
        }
    }

    let rows = listed
        .into_iter()
        .map(|(gate, kind)| {
            let count = counts.get(&gate);
            let (ends, disagreements) = count.map_or((0, 0), |c| (c.ends, c.disagreements));
            let is_reading = kind == GateKind::Reading;
            let measured = !is_reading || refusals.is_some();
            let refusals = (is_reading && measured).then(|| {
                refusals
                    .as_ref()
                    .and_then(|r| r.get(&gate))
                    .copied()
                    .unwrap_or(0)
            });
            let mut same_jobs_as: Vec<String> = Vec::new();
            if let Some(mine) = jobs_of.get(&gate).filter(|m| !m.is_empty()) {
                same_jobs_as = jobs_of
                    .iter()
                    .filter(|(other, theirs)| **other != gate && *theirs == mine)
                    .map(|(other, _)| other.clone())
                    .collect();
            }
            GateRow {
                gate,
                kind,
                ends,
                disagreements,
                refusals,
                measured,
                same_jobs_as,
            }
        })
        .collect();
    GateList {
        rows,
        jobs_read: records.request_jobs().len(),
        reader_invocations_read,
    }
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
            excused_tests: Vec::new(),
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

    fn row_of<'a>(list: &'a GateList, gate: &str) -> &'a GateRow {
        list.rows.iter().find(|r| r.gate == gate).unwrap()
    }

    fn names(rows: Vec<&GateRow>) -> Vec<&str> {
        rows.into_iter().map(|r| r.gate.as_str()).collect()
    }

    #[test]
    fn a_reading_rule_that_refused_readings_shows_its_count_over_all_readings_and_is_not_never_fired()
     {
        use crate::status::reading_rule_tests::{reading_job, records_of};
        // 55 first readings refused by one rule, more than the 50 the status window covers, one of them read
        // again and refused again; a second rule refused nothing.
        let mut all = Vec::new();
        for n in 1..=55 {
            let second = (n == 1).then_some(Some(("check_code_survey", "again")));
            all.extend(reading_job(
                n,
                10 * i64::from(n),
                Some(("check_code_survey", "a Code survey line")),
                second,
            ));
        }
        all.extend(reading_job(56, 700, None, None));
        let list = gate_list(&records_of(all));
        let refusing = row_of(&list, "check_code_survey");
        assert_eq!(refusing.refusals, Some(56));
        assert!(refusing.measured);
        assert_eq!(
            refusing.describe(),
            "check_code_survey: ended 0 job(s), overruled 0 time(s), refused 56 reading(s)"
        );
        let silent = row_of(&list, "check_timing_claim");
        assert_eq!(silent.refusals, Some(0));
        let never = names(list.never_fired());
        assert!(!never.contains(&"check_code_survey"), "{never:?}");
        assert!(never.contains(&"check_timing_claim"), "{never:?}");
        assert_eq!(list.reader_invocations_read, 57);
    }

    #[test]
    fn reading_rules_are_not_measured_when_no_reading_attempt_was_recorded() {
        let list = gate_list(&load(&rejected_by(1, "test", "a", "b", ("src/x.rs", 1))));
        let not_measured = names(list.not_measured());
        for rule in READING_RULES {
            assert!(not_measured.contains(&rule), "{rule}");
            let row = row_of(&list, rule);
            assert_eq!(row.refusals, None);
            assert_eq!(row.describe(), format!("{rule}: not measured"));
        }
        let never = names(list.never_fired());
        assert!(
            READING_RULES.iter().all(|r| !never.contains(r)),
            "{never:?}"
        );
        // The checks and admission rules are read from the job records, so they are measured.
        assert!(
            never.contains(&"fmt") && never.contains(&"secret"),
            "{never:?}"
        );
        assert!(list.text().contains("check_code_survey: not measured"));
    }

    #[test]
    fn never_fired_overruled_and_redundant_gates_land_in_their_own_groups() {
        // clippy ended two jobs and both were retried unchanged; demo and doc ended the same one job.
        let mut records = chain("clippy", 1, 2, 2);
        let job = job_id(20);
        records.extend([
            request(&job, "Add a thing", 20),
            candidate(&job, "a", "b", &[("src/z.rs", 3)], &[]),
            verification(
                &job,
                vec![check("demo", false, None), check("doc", false, None)],
            ),
            outcome(&job, OutcomeState::Rejected, 20),
        ]);
        let list = gate_list(&load(&records));
        let (never, overruled, redundant) = (
            names(list.never_fired()),
            names(list.overruled()),
            names(list.redundant()),
        );
        assert!(never.contains(&"fmt"), "{never:?}");
        assert!(
            !never.contains(&"clippy") && !never.contains(&"demo"),
            "{never:?}"
        );
        assert_eq!(overruled, ["clippy"]);
        assert_eq!(redundant, ["demo", "doc"]);
        assert_eq!(row_of(&list, "demo").same_jobs_as, ["doc"]);
        assert_eq!(row_of(&list, "doc").same_jobs_as, ["demo"]);
        assert_eq!(
            (
                row_of(&list, "clippy").ends,
                row_of(&list, "clippy").disagreements
            ),
            (2, 2)
        );
        assert_eq!(row_of(&list, "fmt").ends, 0);
        // The two findings are kept apart: the overruled gate is not redundant, nor the redundant ones overruled.
        assert!(!redundant.contains(&"clippy") && !overruled.contains(&"demo"));
        assert_eq!(list.jobs_read, 5);
    }

    #[test]
    fn the_full_list_names_the_rules_that_the_code_can_record() {
        let list = gate_list(&Records::default());
        let listed = names(list.rows.iter().collect());
        for name in [
            "fmt",
            "clippy",
            "test",
            VERIFIER_GATE,
            "build-output",
            "study-outside-directory",
            "study-one-directory",
            "check_reading_size",
            "secret",
            "changelog",
            "check_code_survey",
        ] {
            assert!(listed.contains(&name), "{name} is not in the gate list");
        }
        let unique: BTreeSet<&str> = listed.iter().copied().collect();
        assert_eq!(unique.len(), listed.len(), "a gate is listed twice");
    }

    /// The names that source text uses inside `body` after `marker`, up to the next `(`.
    fn names_after<'a>(body: &'a str, marker: &str) -> Vec<&'a str> {
        body.lines()
            .map(str::trim)
            .filter_map(|l| l.strip_prefix(marker))
            .filter_map(|l| l.split('(').next())
            .collect()
    }

    // The two tests below read source text, because a Rust function name cannot be listed by the compiler. They
    // fail when a rule is added without being listed; a rule that is added by a route they do not scan (a name
    // built at run time) is the limit of this check, recorded in the decision for this report.

    #[test]
    fn every_reading_check_step_is_in_the_reading_rule_list() {
        let source = include_str!("reading/checks.rs");
        let body = source
            .split("pub fn refusing_check(")
            .nth(1)
            .and_then(|rest| rest.split("\n}\n").next())
            .unwrap();
        let steps = names_after(body, "step!(");
        assert!(steps.len() >= 14, "{steps:?}");
        for step in &steps {
            assert!(
                READING_RULES.contains(step),
                "{step} is not in READING_RULES"
            );
        }
        for rule in READING_RULES {
            assert!(
                steps.contains(&rule) || rule == crate::reading::READING_SIZE_RULE,
                "{rule} has no step in refusing_check"
            );
        }
    }

    #[test]
    fn every_admission_violation_uses_a_listed_rule_constant() {
        let source = include_str!("admission.rs");
        let code = source.split("#[cfg(test)]\nmod tests").next().unwrap();
        let mut calls = 0;
        for part in code.split("push(violation(").skip(1) {
            calls += 1;
            let first = part.trim_start();
            assert!(
                first.starts_with("RULE_"),
                "a violation names its rule by literal: {first:.30}"
            );
            let constant = first.split(',').next().unwrap();
            assert!(
                code.contains(&format!("{constant} = ")),
                "{constant} is not declared in admission_rules!"
            );
        }
        assert!(calls >= 11, "{calls}");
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
