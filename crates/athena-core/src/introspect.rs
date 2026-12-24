//! Introspection (`docs/design/defaults-loop.md` sections 3.1 to 3.4; build order step 1).
//!
//! This module holds two things that share one set of definitions:
//!
//! 1. **Shared reading code.** The reader of `records/` ([`read_records`]), the typed decision headers and
//!    their signals, the evidence-after-decision rule ([`after_start`]) and the citation validation
//!    ([`validate_citations`]). The read-only `athena backtest` and the introspection step both use these; the
//!    backtest re-exports them and keeps no copy. The `athena.introspection/1` schema is defined once, in
//!    `athena_data::records` ([`IntrospectionRecord`], [`INTROSPECTION_SCHEMA`]); [`Introspection`] is the view
//!    of its code-written fields that the backtest builds.
//! 2. **The introspection step.** After each of these events, Athena records one introspection with no request
//!    from the user: a job that ends `rejected` or `failed`, a correction of a reading (or an answer to its
//!    question), and any other intervention ([`Athena::introspect_job`], [`Athena::introspect_intervention`]).
//!    Host errors and landings are later builds. When Athena has a Jev (`Athena::jev`; the fake in tests), it
//!    is asked the failure-class and is-repeat questions in one call, in shadow ([`ask_jev`]): the answers
//!    are stored in the record's `jev` field so they can be scored later, and never change the class, the
//!    status or any outcome. A failed Jev call is stored as an error and blocks nothing.
//!
//! The reading code (section 3.3) is a function of Athena itself. It reads only the stored fields it lists:
//! `what`, `why`, `class_of_work`, `category`, job id and date of the event; for a rejected or failed job,
//! `what` also carries the job's stored `verification.json` failures: each unmet criterion's text, each blocker
//! or major finding (severity, summary, location), and, under a separate "Failed checks" heading, each failed
//! check's name and the end of its output tail, capped at [`DETAIL_CAP`] entries of [`TEXT_CAP`] and
//! [`TAIL_CAP`] characters (a verification with no failure detail says so; a job with none adds nothing).
//! This text is not redacted again; the check output was redacted when it was stored. For a failed job that has
//! a stored producer report, `what` also carries the report's summary, open issues, desires and the reason it
//! left the tree unchanged (`producer_report_block`), redacted again and clipped before it enters `what`. For
//! earlier cases it reads the record
//! id, job id, date, the one-line `what`, the class and the `cause`. It never reads transcripts, diffs,
//! standard-error text or files of other jobs. It narrows earlier cases by `class_of_work` and `category`,
//! caps them at [`CASE_CAP`], and passes only those fields to the model. On return, any id that was not on a
//! list passed in is dropped and logged, not repaired.
//!
//! After a recorded introspection is committed, Hestia's error review ([`Athena::error_review`]) groups it with
//! the earlier ones by cause and queues one urgent root-cause request when a cause repeats across jobs.
//!
//! A failed introspection (model error, invalid answer, a cause that restates the event) is recorded as
//! failed, never blocks the job that caused it, and is not itself introspected: only the events above start
//! one.

use crate::capability::JobConfig;
use crate::commits::{NewFile, message};
use crate::gate_counts::{GateCount, gate_counts, mark_prevention};
use crate::jev::{Answer as JevAnswer, Evaluate, Question};
use crate::store::Records as GitRecords;
use crate::watcher::{self, D87_SIGNAL, HostErrorSignal};
use crate::{Athena, Ui};
use anyhow::{Context, Result};
use athena_agent::env::{EnvSpec, Side};
use athena_agent::{AgentInvocation, NoSink};
use athena_context::briefs::plain_boundary_text;
use athena_data::records::{
    AnyRecord, CONTEXT_PREVENTION_OUTCOMES, ClassLabel, ClassStatus, FailureClass, HostError,
    INTROSPECTION_LIST_CAP, INTROSPECTION_PROSE_FIELDS, INTROSPECTION_SCHEMA, InterventionCategory,
    IntrospectionEvidence, IntrospectionJev, IntrospectionRecord, IntrospectionStatus,
    IntrospectionTrigger, JevClassAnswer, JevContextAnswer, OutcomeState, PreventionKind,
    ProducerReport, ProposalRecord, Role,
};
use athena_data::records::{
    CheckRun, CriterionResult, Finding as VerificationFinding, Severity, Verdict, Verification,
};
use athena_data::{JobId, RecordId};
use jiff::Timestamp;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// The most earlier cases passed to the model (an estimate; `defaults-loop.md` section 3.3).
pub const CASE_CAP: usize = 5;

// ---------------------------------------------------------------------------------------------------------
// A class kept despite the record's own contradictions (D216).
// ---------------------------------------------------------------------------------------------------------

/// The flag on a recorded introspection that kept its class although its own contradictions say the class fits
/// weakly or uncertainly, even after the class question was asked once more. Such a record is not counted as a
/// case of its class until a label from a person or a stronger model confirms the class ([`weak_fit_pending`]).
pub const WEAK_FIT_FLAG: &str = "the class fit is weak and was kept after a second look";
/// The flag added beside [`WEAK_FIT_FLAG`] when the second look could not be used (the call failed or its answer
/// was invalid), so the first answer stands.
pub const REASK_FAILED_FLAG: &str = "the second look at the class failed; the first answer stands";

/// Wordings of a weak or uncertain fit, matched in lower case. A bare "weak" or "uncertain" is not listed: the
/// evidence can be weak without the class being so.
const WEAK_FIT_PHRASES: [&str; 10] = [
    "fit is weak",
    "fits weakly",
    "weak fit",
    "poor fit",
    "fits poorly",
    "does not fit",
    "do not fit",
    "not a good fit",
    "match is uncertain",
    "fit is uncertain",
];

/// Whether `text` (lower case) holds `needle` with a non-alphanumeric character, or the edge of the text, on
/// both sides.
fn holds_whole_phrase(text: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return false;
    }
    text.match_indices(needle).any(|(at, found)| {
        let before = text[..at].chars().next_back();
        let after = text[at + found.len()..].chars().next();
        !before.is_some_and(char::is_alphanumeric) && !after.is_some_and(char::is_alphanumeric)
    })
}

/// Whether the contradiction (lower case) names the class: by its full id or its last segment as a word, or by
/// its registry name as a whole phrase.
fn names_class(text: &str, class: &ClassRow) -> bool {
    let id = class.id.to_lowercase();
    let suffix = id.rsplit('-').next().unwrap_or(&id).to_string();
    let by_id = text.split_whitespace().any(|token| {
        let token = token.trim_matches(|c: char| !c.is_alphanumeric());
        !token.is_empty() && (token == id || token == suffix)
    });
    by_id || holds_whole_phrase(text, &class.name.trim().to_lowercase())
}

/// The contradictions that say the chosen class fits weakly or uncertainly. A contradiction counts when it holds
/// a weak-fit wording and names no registry class, or names the chosen one. One that names other registry
/// classes only (a rejected alternative) is about them, not about the chosen class, and is left out. A class is
/// named by its id, by the last segment of its id or by its registry name.
///
/// The test is a fixed phrase list over the stored text. A short registry name that is also an ordinary phrase
/// can suppress a re-ask but never causes a flag, and a weak fit worded without a listed phrase is not caught.
pub fn weak_fit_contradictions(
    contradictions: &[String],
    chosen: &RecordId,
    classes: &[ClassRow],
) -> Vec<String> {
    contradictions
        .iter()
        .filter(|text| {
            let lower = text.to_lowercase();
            if !WEAK_FIT_PHRASES.iter().any(|p| lower.contains(p)) {
                return false;
            }
            let named: Vec<&ClassRow> = classes
                .iter()
                .filter(|class| names_class(&lower, class))
                .collect();
            named.is_empty() || named.iter().any(|class| class.id == chosen.as_str())
        })
        .cloned()
        .collect()
}

/// Whether a recorded introspection carries [`WEAK_FIT_FLAG`] and no label confirms its class. The label that
/// confirms is the counting label ([`crate::labeled::newest_labels`]) when it is from a person or a stronger
/// model and names the record's own class. An evidence-derived label never confirms: it carries the record's own
/// class without judging it.
pub fn weak_fit_pending(i: &IntrospectionRecord, labels: &[ClassLabel]) -> bool {
    if !i.flags.iter().any(|f| f == WEAK_FIT_FLAG) {
        return false;
    }
    let newest = crate::labeled::newest_labels(labels);
    !newest.get(&i.id.to_string()).is_some_and(|label| {
        label.labeled_by.is_judgement() && label.class.is_some() && label.class == i.failure_class
    })
}

/// The introspections that count toward a class's repeats: all of them, borrowed as they are, when none is
/// pending a label ([`weak_fit_pending`]); otherwise a copy without the pending ones.
pub fn counted_introspections<'a>(
    introspections: &'a [IntrospectionRecord],
    labels: &[ClassLabel],
) -> Cow<'a, [IntrospectionRecord]> {
    if introspections.iter().any(|i| weak_fit_pending(i, labels)) {
        Cow::Owned(
            introspections
                .iter()
                .filter(|i| !weak_fit_pending(i, labels))
                .cloned()
                .collect(),
        )
    } else {
        Cow::Borrowed(introspections)
    }
}

/// The class summaries of the producer brief, over the introspections that count.
pub fn counted_class_summaries(
    records: &crate::store::Records,
) -> Vec<athena_context::briefs::ClassSummary> {
    athena_context::briefs::class_summaries(
        &counted_introspections(&records.introspections, &records.class_labels),
        &records.classes,
    )
}

// ---------------------------------------------------------------------------------------------------------
// The typed header (decision-sets.md section 2), for D87 and D88 only.
// ---------------------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    Requirement,
    Expectation,
    Design,
    Process,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Status {
    Active,
    Proposed,
    Superseded,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Enforcement {
    CodeCheck,
    Brief,
    ProseOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Phase {
    Reading,
    Producing,
    Verifying,
    Landing,
}

/// An exact match on a stored intervention: the category and class of work are equal, and the job it names
/// landed. Nothing here is free text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct InterventionMatch {
    pub category: InterventionCategory,
    pub class_of_work: &'static str,
    pub on_landed_job: bool,
}

/// A watched condition. It is run when it has an exact match: on an intervention (`exact`) or on a host-error
/// record (`host_error`, the same signal the landing watcher evaluates). A signal with neither cannot be decided
/// from the records this reader reads (history checks have no record yet), so it is listed and not run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Signal {
    pub name: &'static str,
    pub threshold_jobs: usize,
    pub exact: Option<InterventionMatch>,
    pub host_error: Option<HostErrorSignal>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DecisionHeader {
    pub id: &'static str,
    pub kind: Kind,
    pub classes: Vec<&'static str>,
    pub paths: Vec<&'static str>,
    pub phases: Vec<Phase>,
    pub status: Status,
    pub superseded_by: Option<&'static str>,
    pub amended_by: Vec<&'static str>,
    pub enforcement: Enforcement,
    pub assumptions: Vec<&'static str>,
    pub signals: Vec<Signal>,
}

/// The typed headers known: D87 and D88, as `decision-sets.md` section 4 gives them. D87 stays `active` with
/// `amended_by = D88`, not `superseded`: it is superseded for its landing shape only, and its two rerun fixes
/// stand (review 1, section 3). Its enforcement is `brief` (finding F4).
pub fn headers() -> Vec<DecisionHeader> {
    vec![
        DecisionHeader {
            id: "D87",
            kind: Kind::Process,
            classes: vec!["*"],
            paths: vec!["crates/athena-core/src/gh/"],
            phases: vec![Phase::Landing],
            status: Status::Active,
            superseded_by: None,
            amended_by: vec!["D88"],
            enforcement: Enforcement::Brief,
            assumptions: vec![
                "The repository allows merge commits (allow_merge_commit is true).",
                "A user who merges by hand follows the recommendation.",
            ],
            signals: vec![
                // The hard signal: the host refusing a merge falsifies the first assumption. Its values are
                // the watcher's own, validated against the record vocabulary when they are loaded.
                Signal {
                    name: D87_SIGNAL.name,
                    threshold_jobs: D87_SIGNAL.threshold_jobs,
                    exact: None,
                    host_error: Some(
                        watcher::load(&D87_SIGNAL).expect("D87's signal is in the vocabulary"),
                    ),
                },
                Signal {
                    name: "check-failure: history violation after a pull request merge",
                    threshold_jobs: 1,
                    exact: None,
                    host_error: None,
                },
                Signal {
                    name: "intervention: did-work-themselves on a landed branch, class code",
                    threshold_jobs: 2,
                    exact: Some(InterventionMatch {
                        category: InterventionCategory::DidWorkThemselves,
                        class_of_work: "code",
                        on_landed_job: true,
                    }),
                    host_error: None,
                },
            ],
        },
        DecisionHeader {
            id: "D88",
            kind: Kind::Process,
            classes: vec!["*"],
            paths: vec!["crates/athena-core/src/gh/"],
            phases: vec![Phase::Landing],
            status: Status::Active,
            superseded_by: None,
            amended_by: vec![],
            enforcement: Enforcement::Brief,
            assumptions: vec![
                "The host reports the three allow flags accurately.",
                "The squash text is accepted as given (D88 says this was not observed).",
            ],
            signals: vec![Signal {
                name: "check-failure: history violation after a squash",
                threshold_jobs: 1,
                exact: None,
                host_error: None,
            }],
        },
    ]
}

// ---------------------------------------------------------------------------------------------------------
// Reading records/ (stored fields only).
// ---------------------------------------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
struct OutcomeRow {
    job: String,
    state: OutcomeState,
}

/// The stored fields of an `athena.intervention/1` record that the signals use.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct InterventionRow {
    pub id: String,
    pub at: String,
    pub class_of_work: String,
    pub category: InterventionCategory,
    pub job: Option<String>,
}

/// The stored fields of an earlier introspection that section 3.3 lets the reading pass on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CaseRow {
    pub id: String,
    pub job: Option<String>,
    pub at: String,
    pub class_of_work: String,
    pub category: String,
    /// The first line of `what_happened`.
    pub what: String,
    pub failure_class: String,
    pub cause: String,
}

/// One entry of the class registry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ClassRow {
    pub id: String,
    pub name: String,
    pub description: String,
}

#[derive(Debug, Default)]
pub struct Records {
    /// Every job that has an outcome record.
    pub jobs: BTreeSet<String>,
    /// Jobs with an outcome whose state is `landed` (including the retried landing of a blocked job).
    pub landed: BTreeSet<String>,
    pub interventions: Vec<InterventionRow>,
    /// Every observed `athena.host-error/1` record, oldest first.
    pub host_errors: Vec<HostError>,
    /// Host-error records derived from interventions, oldest first. Each is marked derived and cites its
    /// source intervention. They are held in memory and never written to `records/`.
    pub derived_host_errors: Vec<HostError>,
    /// Recorded introspections (a failed one has no class and is not a case), oldest first.
    pub cases: Vec<CaseRow>,
    /// The class registry, oldest first.
    pub classes: Vec<ClassRow>,
    /// For each case (by introspection id), the intervention its event recorded, if it has one.
    pub case_interventions: BTreeMap<String, String>,
    /// Every `athena.defaults-proposal/1` record, oldest first (`crate::proposals`).
    pub proposals: Vec<ProposalRecord>,
}

/// The children of a directory, sorted; a directory that does not exist has none.
fn children(dir: &Path) -> Result<Vec<PathBuf>> {
    if !dir.exists() {
        return Ok(Vec::new());
    }
    let mut paths = Vec::new();
    for entry in std::fs::read_dir(dir).with_context(|| format!("reading {}", dir.display()))? {
        paths.push(entry?.path());
    }
    paths.sort();
    Ok(paths)
}

fn read_json<T: DeserializeOwned>(path: &Path) -> Result<T> {
    let bytes = std::fs::read(path).with_context(|| format!("reading {}", path.display()))?;
    serde_json::from_slice(&bytes).with_context(|| format!("parsing {}", path.display()))
}

fn is_json(path: &Path) -> bool {
    path.extension().is_some_and(|e| e == "json")
}

/// The parsed records of the files in `records/<kind>/<month>/`, oldest path first.
pub(crate) fn month_files(root: &Path, kind: &str) -> Result<Vec<(String, Vec<u8>)>> {
    let mut files = Vec::new();
    for month in children(&root.join("records").join(kind))? {
        for file in children(&month)? {
            if !is_json(&file) {
                continue;
            }
            let bytes =
                std::fs::read(&file).with_context(|| format!("reading {}", file.display()))?;
            files.push((file.display().to_string(), bytes));
        }
    }
    Ok(files)
}

/// Read job outcomes (`records/jobs/<month>/<job>/outcome*.json`), interventions
/// (`records/interventions/<month>/<id>.json`), host errors, introspections and the class registry. A missing
/// `records/` reads as empty.
pub fn read_records(root: &Path) -> Result<Records> {
    let mut records = Records::default();
    for month in children(&root.join("records/jobs"))? {
        for job_dir in children(&month)? {
            if !job_dir.is_dir() {
                continue;
            }
            for file in children(&job_dir)? {
                let is_outcome = file
                    .file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.starts_with("outcome"));
                if !is_outcome || !is_json(&file) {
                    continue;
                }
                let row: OutcomeRow = read_json(&file)?;
                if row.state == OutcomeState::Landed {
                    records.landed.insert(row.job.clone());
                }
                records.jobs.insert(row.job);
            }
        }
    }
    for month in children(&root.join("records/interventions"))? {
        for file in children(&month)? {
            if !is_json(&file) {
                continue;
            }
            records.interventions.push(read_json(&file)?);
            // The derivation reads the whole record (its `what` and `why`). A file that is not a valid
            // intervention record derives nothing; the row above is read as before.
            let bytes =
                std::fs::read(&file).with_context(|| format!("reading {}", file.display()))?;
            if let Ok(AnyRecord::Intervention(intervention)) =
                AnyRecord::parse(&file.display().to_string(), &bytes)
                && let Some(derived) = watcher::derive_host_error(&intervention)
            {
                records.derived_host_errors.push(derived);
            }
        }
    }
    records
        .interventions
        .sort_by(|a, b| (&a.at, &a.id).cmp(&(&b.at, &b.id)));
    for month in children(&root.join("records/host-errors"))? {
        for file in children(&month)? {
            if !is_json(&file) {
                continue;
            }
            let bytes =
                std::fs::read(&file).with_context(|| format!("reading {}", file.display()))?;
            let path = file.display().to_string();
            match AnyRecord::parse(&path, &bytes)? {
                // A record on disk that is marked derived is kept with the derived ones, never as observed.
                AnyRecord::HostError(error) if error.derived => {
                    records.derived_host_errors.push(error)
                }
                AnyRecord::HostError(error) => records.host_errors.push(error),
                _ => anyhow::bail!("{path}: not an athena.host-error/1 record"),
            }
        }
    }
    records
        .host_errors
        .sort_by(|a, b| (a.at, &a.id).cmp(&(b.at, &b.id)));
    records
        .derived_host_errors
        .sort_by(|a, b| (a.at, &a.id).cmp(&(b.at, &b.id)));
    // The labels that can confirm a record flagged as a weak fit. A file that cannot be read or is not a class
    // label is ignored here: reading cases never fails because of a label.
    let labels: Vec<ClassLabel> = month_files(root, "class-labels")
        .unwrap_or_default()
        .into_iter()
        .filter_map(|(path, bytes)| match AnyRecord::parse(&path, &bytes) {
            Ok(AnyRecord::ClassLabel(label)) => Some(label),
            _ => None,
        })
        .collect();
    for (path, bytes) in month_files(root, "introspections")? {
        match AnyRecord::parse(&path, &bytes)? {
            AnyRecord::Introspection(i) => {
                // Only a written record in a class is a case; the fields kept are the listed ones. A proposal
                // to relax or remove a gate is evidence about a check, not a case for a new default. A record
                // flagged as a weak fit is not a case until a label confirms its class.
                if let (IntrospectionStatus::Recorded, Some(class), Some(what), Some(cause)) = (
                    i.status,
                    i.failure_class.as_ref(),
                    i.what_happened.as_deref(),
                    i.cause.as_deref(),
                ) && !i.prevention_kind.is_some_and(PreventionKind::loosens)
                    && !weak_fit_pending(&i, &labels)
                {
                    if let Some(intervention) = &i.intervention {
                        records
                            .case_interventions
                            .insert(i.id.to_string(), intervention.to_string());
                    }
                    records.cases.push(CaseRow {
                        id: i.id.to_string(),
                        job: i.job.as_ref().map(ToString::to_string),
                        at: i.at.to_string(),
                        class_of_work: i.class_of_work.clone(),
                        category: i.category.clone(),
                        what: what.lines().next().unwrap_or("").to_string(),
                        failure_class: class.to_string(),
                        cause: cause.to_string(),
                    });
                }
            }
            _ => anyhow::bail!("{path}: not an athena.introspection/1 record"),
        }
    }
    records
        .cases
        .sort_by(|a, b| (&a.at, &a.id).cmp(&(&b.at, &b.id)));
    for (path, bytes) in month_files(root, "failure-classes")? {
        match AnyRecord::parse(&path, &bytes)? {
            AnyRecord::FailureClass(c) => records.classes.push(ClassRow {
                id: c.id.to_string(),
                name: c.name,
                description: c.description,
            }),
            _ => anyhow::bail!("{path}: not an athena.failure-class/1 record"),
        }
    }
    records.classes.sort_by(|a, b| a.id.cmp(&b.id));
    for (path, bytes) in month_files(root, "defaults-proposals")? {
        match AnyRecord::parse(&path, &bytes)? {
            AnyRecord::DefaultsProposal(p) => records.proposals.push(*p),
            _ => anyhow::bail!("{path}: not an athena.defaults-proposal/1 record"),
        }
    }
    records
        .proposals
        .sort_by(|a, b| (a.at, &a.record).cmp(&(b.at, &b.record)));
    Ok(records)
}

// ---------------------------------------------------------------------------------------------------------
// The signal.
// ---------------------------------------------------------------------------------------------------------

/// One run of one exact-match signal over the records.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SignalRun {
    pub decision: String,
    pub signal: String,
    pub threshold_jobs: usize,
    /// The matching interventions, earliest first.
    pub events: Vec<InterventionRow>,
    /// The observed `athena.host-error/1` records a host-error signal matched, oldest first.
    pub host_error_records: Vec<String>,
    /// The derived host-error records the signal matched, oldest first. The client did not observe these.
    pub derived_records: Vec<DerivedCite>,
    pub jobs: BTreeSet<String>,
    pub fired: bool,
}

/// A derived host-error record that fired a signal, with the intervention it was derived from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DerivedCite {
    pub record: String,
    pub source_intervention: String,
}

impl DerivedCite {
    pub fn of(error: &HostError) -> Self {
        DerivedCite {
            record: error.id.to_string(),
            source_intervention: error
                .source_intervention
                .as_ref()
                .map(ToString::to_string)
                .unwrap_or_default(),
        }
    }

    /// How a decision's review cites the record: as derived, and through it the source intervention.
    pub fn citation(&self) -> String {
        format!(
            "{} (derived, not observed; from intervention {})",
            self.record, self.source_intervention
        )
    }
}

pub fn matches(m: &InterventionMatch, row: &InterventionRow, records: &Records) -> bool {
    row.category == m.category
        && row.class_of_work == m.class_of_work
        && match &row.job {
            Some(job) => !m.on_landed_job || records.landed.contains(job),
            None => false,
        }
}

/// The time each decision started: the first commit that introduced its id heading in `docs/decisions.md`. A
/// decision with no start counts every record.
pub type Starts = BTreeMap<String, Timestamp>;

/// The evidence-after-decision rule: true when a record at `at` is later than the start of `decision`. A
/// decision with no start counts every record; a record with no usable time is not later than any start.
pub fn after_start(starts: &Starts, decision: &str, at: Option<Timestamp>) -> bool {
    match starts.get(decision) {
        None => true,
        Some(start) => at.is_some_and(|at| at > *start),
    }
}

pub fn row_at(row: &InterventionRow) -> Option<Timestamp> {
    row.at.parse().ok()
}

/// The time of the first commit that introduced the id heading `## <id> ` in `docs/decisions.md` of the
/// repository at `root`, from `git log -S`. The heading is found by its id and the space after it, not by its
/// full text, so a heading that was renamed later still dates from the commit that first added the id. `None`
/// when no commit adds it.
pub fn decision_start(root: &Path, id: &str) -> Result<Option<Timestamp>> {
    let output = std::process::Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["log", "--reverse", "--format=%cI", "-S"])
        .arg(format!("## {id} "))
        .args(["--", "docs/decisions.md"])
        .output()
        .context("running git log to date a decision")?;
    if !output.status.success() {
        anyhow::bail!(
            "git log failed while dating {id}: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let Some(first) = text.lines().find(|l| !l.trim().is_empty()) else {
        return Ok(None);
    };
    let at = first
        .trim()
        .parse()
        .with_context(|| format!("reading the commit time {first:?} of {id}"))?;
    Ok(Some(at))
}

/// The start of every decision with a typed header, from the history of the repository at `root`. A decision
/// whose heading no commit adds is an error: its records cannot be dated.
pub fn starts_from_history(root: &Path) -> Result<Starts> {
    let mut starts = Starts::new();
    for header in headers() {
        let start = decision_start(root, header.id)?.with_context(|| {
            format!(
                "no commit in git history adds the heading `## {} `",
                header.id
            )
        })?;
        starts.insert(header.id.to_string(), start);
    }
    Ok(starts)
}

pub fn run_signals(
    headers: &[DecisionHeader],
    records: &Records,
    starts: &Starts,
) -> Vec<SignalRun> {
    let mut runs = Vec::new();
    for header in headers {
        let later = |at: Option<Timestamp>| after_start(starts, header.id, at);
        for signal in &header.signals {
            if let Some(host_error) = &signal.host_error {
                let matched: Vec<&HostError> = records
                    .host_errors
                    .iter()
                    .filter(|e| host_error.matches(e) && later(Some(e.at)))
                    .collect();
                let derived: Vec<&HostError> = records
                    .derived_host_errors
                    .iter()
                    .filter(|e| host_error.matches(e) && later(Some(e.at)))
                    .collect();
                let jobs: BTreeSet<String> = matched
                    .iter()
                    .chain(&derived)
                    .map(|e| e.job.to_string())
                    .collect();
                runs.push(SignalRun {
                    decision: header.id.to_string(),
                    signal: signal.name.to_string(),
                    threshold_jobs: signal.threshold_jobs,
                    fired: !jobs.is_empty() && jobs.len() >= signal.threshold_jobs,
                    events: Vec::new(),
                    host_error_records: matched.iter().map(|e| e.id.to_string()).collect(),
                    derived_records: derived.iter().map(|e| DerivedCite::of(e)).collect(),
                    jobs,
                });
                continue;
            }
            let Some(exact) = &signal.exact else { continue };
            let events: Vec<InterventionRow> = records
                .interventions
                .iter()
                .filter(|row| matches(exact, row, records) && later(row_at(row)))
                .cloned()
                .collect();
            let jobs: BTreeSet<String> = events.iter().filter_map(|e| e.job.clone()).collect();
            runs.push(SignalRun {
                decision: header.id.to_string(),
                signal: signal.name.to_string(),
                threshold_jobs: signal.threshold_jobs,
                fired: jobs.len() >= signal.threshold_jobs,
                events,
                host_error_records: Vec::new(),
                derived_records: Vec::new(),
                jobs,
            });
        }
    }
    runs
}

// ---------------------------------------------------------------------------------------------------------
// The code-written view of the introspection record, and the citation validation.
// ---------------------------------------------------------------------------------------------------------

/// The code-written fields of an `athena.introspection/1` record (`defaults-loop.md` section 3.2), as the
/// backtest builds them. The stored record is [`IntrospectionRecord`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Introspection {
    pub schema: &'static str,
    /// The intervention of the triggering event.
    pub intervention: String,
    pub job: String,
    pub class_of_work: String,
    pub at: String,
    /// Ids of earlier events of the same signal, by code.
    pub earlier_cases: Vec<String>,
    /// Typed decisions whose signal the event matched, by code.
    pub decisions_matched: Vec<String>,
    /// The fields a language model or a typed decision writes; not written by the backtest.
    pub pending_fields: Vec<&'static str>,
}

impl Introspection {
    /// The code-written fields of an event, with the model-written ones listed as pending.
    pub fn code_fields(
        intervention: &InterventionRow,
        job: String,
        earlier_cases: Vec<String>,
        decisions_matched: Vec<String>,
    ) -> Introspection {
        Introspection {
            schema: INTROSPECTION_SCHEMA,
            intervention: intervention.id.clone(),
            job,
            class_of_work: intervention.class_of_work.clone(),
            at: intervention.at.clone(),
            earlier_cases,
            decisions_matched,
            pending_fields: INTROSPECTION_PROSE_FIELDS.to_vec(),
        }
    }
}

/// A pass condition that did not hold, with the reason. A finding is reported as it is; nothing is retried or
/// relaxed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Finding {
    /// The review's condition: `a`, `b`, `c`, `d` or `e`.
    pub condition: &'static str,
    pub reason: String,
}

/// Validates every record a signal run cites, against the signal's own fields and the decision's time window
/// (condition `e`). A cited record is valid when it exists in `records`, matches the signal (a host error: the
/// operation, phase and status; an intervention: the category, class of work and landed job), and is later than
/// the start of the decision. A derived record must also cite a source intervention that exists and is later
/// than the start. Each invalid citation is a finding.
pub fn validate_citations(
    headers: &[DecisionHeader],
    runs: &[SignalRun],
    records: &Records,
    starts: &Starts,
) -> Vec<Finding> {
    let mut findings = Vec::new();
    let mut invalid = |decision: &str, record: &str, why: &str| {
        findings.push(Finding {
            condition: "e",
            reason: format!("{decision} cites {record}, which is not valid: {why}"),
        });
    };
    for run in runs {
        let signal = headers
            .iter()
            .filter(|h| h.id == run.decision)
            .flat_map(|h| &h.signals)
            .find(|s| s.name == run.signal);
        let Some(signal) = signal else {
            invalid(&run.decision, &run.signal, "no such signal on the decision");
            continue;
        };
        let later = |at: Option<Timestamp>| after_start(starts, &run.decision, at);
        for id in &run.host_error_records {
            let found = records.host_errors.iter().find(|e| e.id.as_str() == id);
            match (found, &signal.host_error) {
                (None, _) => invalid(
                    &run.decision,
                    id,
                    "no observed host-error record has this id",
                ),
                (Some(_), None) => {
                    invalid(&run.decision, id, "the signal is not a host-error signal")
                }
                (Some(e), Some(s)) if !s.matches(e) => invalid(
                    &run.decision,
                    id,
                    "it does not match the signal's operation, phase and status",
                ),
                (Some(e), Some(_)) if !later(Some(e.at)) => invalid(
                    &run.decision,
                    id,
                    "it is not later than the decision's start",
                ),
                _ => {}
            }
        }
        for cite in &run.derived_records {
            let id = cite.record.as_str();
            let found = records
                .derived_host_errors
                .iter()
                .find(|e| e.id.as_str() == id);
            let source = records
                .interventions
                .iter()
                .find(|i| i.id == cite.source_intervention);
            match (found, &signal.host_error) {
                (None, _) => invalid(
                    &run.decision,
                    id,
                    "no derived host-error record has this id",
                ),
                (Some(_), None) => {
                    invalid(&run.decision, id, "the signal is not a host-error signal")
                }
                (Some(e), Some(s)) if !s.matches(e) => invalid(
                    &run.decision,
                    id,
                    "it does not match the signal's operation, phase and status",
                ),
                (Some(e), Some(_)) if !later(Some(e.at)) => invalid(
                    &run.decision,
                    id,
                    "it is not later than the decision's start",
                ),
                _ => match source {
                    None => invalid(&run.decision, id, "its source intervention does not exist"),
                    Some(row) if !later(row_at(row)) => invalid(
                        &run.decision,
                        id,
                        "its source intervention is not later than the decision's start",
                    ),
                    Some(_) => {}
                },
            }
        }
        for event in &run.events {
            let found = records.interventions.iter().find(|i| i.id == event.id);
            match (found, &signal.exact) {
                (None, _) => invalid(&run.decision, &event.id, "no intervention has this id"),
                (Some(_), None) => invalid(
                    &run.decision,
                    &event.id,
                    "the signal has no intervention match",
                ),
                (Some(row), Some(m)) if !matches(m, row, records) => invalid(
                    &run.decision,
                    &event.id,
                    "it does not match the signal's category, class of work and landed job",
                ),
                (Some(row), Some(_)) if !later(row_at(row)) => invalid(
                    &run.decision,
                    &event.id,
                    "it is not later than the decision's start",
                ),
                _ => {}
            }
        }
    }
    findings
}

// ---------------------------------------------------------------------------------------------------------
// The introspection step.
// ---------------------------------------------------------------------------------------------------------

/// The stored fields of the event that started an introspection.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Event {
    pub trigger: IntrospectionTrigger,
    pub job: Option<JobId>,
    pub intervention: Option<RecordId>,
    pub class_of_work: String,
    /// The intervention category, or `rejected` or `failed`.
    pub category: String,
    pub what: String,
    pub why: String,
    pub at: Timestamp,
    /// True for a job that failed in planning, before any code was written.
    pub planning_stopped: bool,
}

/// The words a failed introspection carries when the kill switch stopped the model (`DriverError::Stopped`).
const KILL_SWITCH_TEXT: &str = "the kill switch is on";

/// The name of an event in the pending queue: one per job for a rejection or failure, one per intervention
/// otherwise. None when the event lacks the id its trigger needs.
fn event_key(
    trigger: IntrospectionTrigger,
    job: &Option<JobId>,
    intervention: &Option<RecordId>,
) -> Option<String> {
    match trigger {
        IntrospectionTrigger::Rejection | IntrospectionTrigger::Failure => {
            job.as_ref().map(|job| format!("job-{job}"))
        }
        IntrospectionTrigger::Correction | IntrospectionTrigger::Intervention => {
            intervention.as_ref().map(|id| format!("intervention-{id}"))
        }
    }
}

/// Decisions whose fired, valid signal cites the intervention `intervention`. The citation must be later than
/// the decision's start (the evidence-after-decision rule, through [`validate_citations`]). When the decisions
/// cannot be dated, none match.
pub fn decisions_matched(records: &Records, starts: &Starts, intervention: &str) -> Vec<String> {
    let headers = headers();
    let mut matched = BTreeSet::new();
    for run in run_signals(&headers, records, starts)
        .into_iter()
        .filter(|r| r.fired)
    {
        let cites = run.events.iter().any(|e| e.id == intervention)
            || run
                .derived_records
                .iter()
                .any(|d| d.source_intervention == intervention);
        if cites
            && validate_citations(&headers, std::slice::from_ref(&run), records, starts).is_empty()
        {
            matched.insert(run.decision);
        }
    }
    matched.into_iter().collect()
}

/// Earlier cases for an event: narrowed by `class_of_work` and `category`, newest first, at most
/// [`CASE_CAP`]. Only listed stored fields are in a [`CaseRow`].
pub fn narrow_cases<'a>(records: &'a Records, event: &Event) -> Vec<&'a CaseRow> {
    let mut cases: Vec<&CaseRow> = records
        .cases
        .iter()
        .filter(|c| c.class_of_work == event.class_of_work && c.category == event.category)
        .collect();
    cases.reverse();
    cases.truncate(CASE_CAP);
    cases
}

/// Lower case, letters and digits only, words joined by one space.
pub fn normalise(text: &str) -> String {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect::<Vec<_>>()
        .join(" ")
}

/// `text` with any boundary word reworded, for the model's own words that Athena copies into a failure
/// note: a note is a record, so it must pass the same scan. When the text cannot be reworded, a marker
/// stands in for it.
fn withheld_if_unclean(text: &str) -> String {
    plain_boundary_text(text).unwrap_or_else(|_| "[text withheld]".to_string())
}

/// Redacts every text, then rewords any word the admission scan rejects, in place. The first text that cannot
/// be cleaned stops the pass and gives the reason the introspection is recorded as failed. `reword` is the
/// boundary rewording of production code; it is a parameter so its refusal can be tested.
fn clean_texts(
    texts: &mut [String],
    redactor: &athena_gate::redact::Redactor,
    reword: impl Fn(&str) -> Result<String, String>,
) -> Result<(), String> {
    if redactor.redact_all(texts).is_err() {
        return Err("the answer could not be redacted".into());
    }
    // The fields become a record, and the proposed request becomes a request, so a word the admission
    // scan rejects is reworded here, after redaction (which can add none) and before anything is kept.
    for field in texts.iter_mut() {
        match reword(field) {
            Ok(plain) => *field = plain,
            Err(why) => return Err(format!("the answer could not be reworded: {why}")),
        }
    }
    Ok(())
}

/// The model's answer, before code checks it.
#[derive(Debug, Deserialize)]
struct Answer {
    what_happened: String,
    failure_class: String,
    new_class: Option<NewClass>,
    earlier_cases: Vec<String>,
    decisions_matched: Vec<String>,
    cause: String,
    /// Other contributing causes, open hypotheses and contradicting facts; empty when there are none.
    #[serde(default)]
    other_causes: Vec<String>,
    #[serde(default)]
    open_hypotheses: Vec<String>,
    #[serde(default)]
    contradictions: Vec<String>,
    prevention_kind: String,
    /// The gate a `relax` or `remove` answer is about; null for every other kind.
    #[serde(default)]
    gate: Option<String>,
    prevention: String,
    proposed_request: String,
}

#[derive(Debug, Deserialize)]
struct NewClass {
    name: String,
    description: String,
}

/// The most unmet criteria, blocker or major findings, and failed checks each listed in `what`.
pub const DETAIL_CAP: usize = 8;
/// The most characters of one criterion, finding summary or location in `what`.
pub const TEXT_CAP: usize = 400;
/// The most characters kept from the end of one failed check's output tail.
pub const TAIL_CAP: usize = 600;

/// `text` cut to at most `cap` characters, marked when cut.
fn clip(text: &str, cap: usize) -> String {
    let text = text.trim();
    if text.chars().count() <= cap {
        return text.to_string();
    }
    let cut: String = text.chars().take(cap).collect();
    format!("{cut}...")
}

/// Lower-case fragments of the CI runner's post-job lines, which say nothing about why a check failed.
const CLEANUP_MARKERS: [&str; 2] = ["post job cleanup", "node.js 20 actions are deprecated"];

/// What to show of a failed check's output tail: the text before the runner's post-job cleanup lines,
/// and from that text the cargo `failures:` section (its panic lines) when there is one, else its end.
fn failure_excerpt(output_tail: &str) -> String {
    let lines: Vec<&str> = output_tail.lines().collect();
    let end = lines
        .iter()
        .position(|l| {
            let l = l.to_lowercase();
            CLEANUP_MARKERS.iter().any(|m| l.contains(m))
        })
        .unwrap_or(lines.len());
    let body = &lines[..end];
    if end < lines.len() && body.iter().all(|l| l.trim().is_empty()) {
        return "(no output before the runner's cleanup lines)".to_string();
    }
    match body.iter().position(|l| l.trim() == "failures:") {
        Some(start) => clip(&body[start..].join("\n"), TAIL_CAP),
        None => clip_tail(&body.join("\n"), TAIL_CAP),
    }
}

/// The last `cap` characters of `text`, marked when the start was cut.
fn clip_tail(text: &str, cap: usize) -> String {
    let text = text.trim();
    let count = text.chars().count();
    if count <= cap {
        return text.to_string();
    }
    let kept: String = text.chars().skip(count - cap).collect();
    format!("...{kept}")
}

/// The phrase shown for an unmet criterion the producer's stored report does not cover.
const NO_PRE_VERDICT_CHECK: &str = "no pre-verdict check recorded";

/// A criterion's text reduced for comparison: no leading number (`1.`, `2)`, `3:`), no leading `[kind]`
/// tag, lowercase, single spaces, no trailing punctuation. Shared by the producer's send-back and the
/// introspection event, so both match a producer's criterion to an accepted one the same way.
pub(crate) fn criterion_key(text: &str) -> String {
    let mut rest = text.trim();
    let digits = rest.chars().take_while(char::is_ascii_digit).count();
    if digits > 0
        && let Some(after) = rest[digits..].strip_prefix(['.', ')', ':'])
    {
        rest = after.trim_start();
    }
    if let Some(inner) = rest.strip_prefix('[')
        && let Some(end) = inner.find(']')
        && inner[..end].chars().all(|c| c.is_ascii_alphabetic())
    {
        rest = inner[end + 1..].trim_start();
    }
    let words = rest.split_whitespace().collect::<Vec<_>>().join(" ");
    words
        .trim_end_matches(|c: char| c.is_ascii_punctuation() && c != '`' && c != ')')
        .trim_end()
        .to_lowercase()
}

/// The producer's own stored check of each unmet criterion, taken before the verdict.
fn pre_verdict_block(unmet: &[&CriterionResult], report: Option<&ProducerReport>) -> String {
    let heading = "\n\nProducer's own check of each unmet criterion, before the verdict:";
    let Some(report) = report else {
        return format!(
            "{heading} {NO_PRE_VERDICT_CHECK} (the job has no stored producer report)."
        );
    };
    let mut out = format!("{heading}\n");
    for c in unmet.iter().take(DETAIL_CAP) {
        let key = criterion_key(&c.criterion);
        let text = clip(&c.criterion, TEXT_CAP);
        match report
            .criteria_check
            .iter()
            .find(|r| criterion_key(&r.criterion) == key)
        {
            Some(r) => {
                let evidence = if r.evidence.trim().is_empty() {
                    "no evidence given".to_string()
                } else {
                    clip(&r.evidence, TEXT_CAP)
                };
                out.push_str(&format!(
                    "- {text}: the producer marked it {}; its evidence: {evidence}\n",
                    clip(&r.status, TEXT_CAP)
                ));
            }
            None => out.push_str(&format!("- {text}: {NO_PRE_VERDICT_CHECK}\n")),
        }
    }
    out.push_str(&more(unmet.len()));
    out
}

/// The producer's own final report of why it stopped: its summary, open issues, desires and the reason it left
/// the tree unchanged. All strings are redacted in one pass (with the redactor `make_redactor` builds, only
/// when there is text to show), then clipped, so a clip cannot leave half a secret. Lists are capped at
/// [`DETAIL_CAP`] and text at [`TEXT_CAP`]. An empty string when the report has nothing to show.
fn producer_report_block<R: FnOnce() -> Result<athena_gate::redact::Redactor>>(
    report: &ProducerReport,
    make_redactor: R,
) -> Result<String> {
    let nonblank = |items: &[String]| -> Vec<String> {
        items
            .iter()
            .filter(|s| !s.trim().is_empty())
            .cloned()
            .collect()
    };
    let issues = nonblank(&report.open_issues);
    let desires = nonblank(&report.desires);
    let mut texts: Vec<String> = Vec::new();
    let has_summary = !report.summary.trim().is_empty();
    if has_summary {
        texts.push(report.summary.trim().to_string());
    }
    let shown_issues = issues.len().min(DETAIL_CAP);
    let shown_desires = desires.len().min(DETAIL_CAP);
    texts.extend(issues.iter().take(DETAIL_CAP).cloned());
    texts.extend(desires.iter().take(DETAIL_CAP).cloned());
    let mut no_change_kind = None;
    if let Some(n) = &report.no_change {
        let detail = if n.detail.trim().is_empty() {
            "no detail given".to_string()
        } else {
            n.detail.trim().to_string()
        };
        no_change_kind = Some(n.kind.replace('_', " "));
        texts.push(detail);
    }
    if texts.is_empty() {
        return Ok(String::new());
    }
    make_redactor()?.redact_all(&mut texts)?;
    let mut texts = texts.into_iter().map(|t| clip(&t, TEXT_CAP));
    let mut out =
        "\n\nThe producer's final report (the producer's own words, not checked by Athena):\n"
            .to_string();
    if has_summary {
        out.push_str(&format!("Summary: {}\n", texts.next().unwrap_or_default()));
    }
    if shown_issues > 0 {
        out.push_str(&format!("Open issues ({}):\n", issues.len()));
        for t in texts.by_ref().take(shown_issues) {
            out.push_str(&format!("- {t}\n"));
        }
        out.push_str(&more(issues.len()));
    }
    if shown_desires > 0 {
        out.push_str(&format!("Desires ({}):\n", desires.len()));
        for t in texts.by_ref().take(shown_desires) {
            out.push_str(&format!("- {t}\n"));
        }
        out.push_str(&more(desires.len()));
    }
    if let Some(kind) = no_change_kind {
        out.push_str(&format!(
            "Why the producer left the tree unchanged ({kind}): {}\n",
            texts.next().unwrap_or_default()
        ));
    }
    Ok(out)
}

/// The policy denials of the job's producer and verifier invocations, each beside the invocation it stopped:
/// a denied command is often the reason a job ended with no change, and the invocation's own report says so
/// only in the model's words. Tool and detail are redacted in one pass (with the redactor `make_redactor`
/// builds, only when some invocation has a denial), then clipped at [`TEXT_CAP`], as in
/// [`producer_report_block`]. Denials are capped at [`DETAIL_CAP`] per invocation. An empty string when no
/// producer or verifier invocation has a denial.
fn policy_denials_block<R: FnOnce() -> Result<athena_gate::redact::Redactor>>(
    invocations: &[athena_data::records::Invocation],
    make_redactor: R,
) -> Result<String> {
    let denied: Vec<&athena_data::records::Invocation> = invocations
        .iter()
        .filter(|i| {
            matches!(i.role, Role::Producer | Role::Verifier) && !i.policy_denials.is_empty()
        })
        .collect();
    if denied.is_empty() {
        return Ok(String::new());
    }
    let mut texts: Vec<String> = Vec::new();
    for i in &denied {
        for d in i.policy_denials.iter().take(DETAIL_CAP) {
            texts.push(d.tool.clone());
            texts.push(d.detail.clone());
        }
    }
    make_redactor()?.redact_all(&mut texts)?;
    let mut texts = texts.into_iter().map(|t| clip(&t, TEXT_CAP));
    let mut out =
        "\n\nPolicy denials (commands or tools the policy hook refused during an invocation; \
                   the refusal can be why the work stopped):\n"
            .to_string();
    for i in denied {
        out.push_str(&format!(
            "{} invocation {} ({} denied):\n",
            i.role.as_str(),
            i.seq,
            i.policy_denials.len()
        ));
        for _ in i.policy_denials.iter().take(DETAIL_CAP) {
            let tool = texts.next().unwrap_or_default();
            let detail = texts.next().unwrap_or_default();
            out.push_str(&format!("- {tool}: {detail}\n"));
        }
        out.push_str(&more(i.policy_denials.len()));
    }
    Ok(out)
}

fn more(total: usize) -> String {
    if total > DETAIL_CAP {
        format!("- ({} more not shown)\n", total - DETAIL_CAP)
    } else {
        String::new()
    }
}

/// What a failed verification adds to an event's `what`: each unmet criterion, each blocker or major finding,
/// and, under their own heading, each failed check. Counts and text are capped. Nothing is added when the
/// verification passed. When a criterion is unmet, the producer's stored pre-verdict status and evidence for
/// it (from `report`) follow the list, or a statement that none was recorded. The rest of the text comes from
/// the stored `verification.json`; check output and the report were redacted when stored, and this function's
/// own text is not redacted again.
fn failure_details(v: &Verification, report: Option<&ProducerReport>) -> String {
    if v.final_verdict == Verdict::Pass {
        return String::new();
    }
    let unmet: Vec<&CriterionResult> = v.criteria.iter().filter(|c| !c.met).collect();
    let findings: Vec<&VerificationFinding> = v
        .findings
        .iter()
        .filter(|f| matches!(f.severity, Severity::Blocker | Severity::Major))
        .collect();
    // A pre-existing failure was already on the base and did not cause this verdict.
    let checks: Vec<&CheckRun> = v
        .checks
        .iter()
        .filter(|c| {
            !c.passed
                && !c
                    .note
                    .as_deref()
                    .is_some_and(|n| n.starts_with(athena_data::records::PRE_EXISTING_NOTE))
        })
        .collect();
    if unmet.is_empty() && findings.is_empty() && checks.is_empty() {
        return "\n\nThe stored verification lists no unmet criterion, blocker or major finding, or \
                failed check, so the cause is not in the stored result."
            .to_string();
    }
    let mut out = String::new();
    if !unmet.is_empty() {
        out.push_str(&format!(
            "\n\nUnmet acceptance criteria ({}):\n",
            unmet.len()
        ));
        for c in unmet.iter().take(DETAIL_CAP) {
            out.push_str(&format!("- {}\n", clip(&c.criterion, TEXT_CAP)));
        }
        out.push_str(&more(unmet.len()));
        out.push_str(&pre_verdict_block(&unmet, report));
    }
    if !findings.is_empty() {
        out.push_str(&format!(
            "\n\nBlocker and major findings ({}):\n",
            findings.len()
        ));
        for f in findings.iter().take(DETAIL_CAP) {
            let severity = if f.severity == Severity::Blocker {
                "blocker"
            } else {
                "major"
            };
            let location = f
                .location
                .as_deref()
                .map_or(String::new(), |l| format!(" at {}", clip(l, TEXT_CAP)));
            out.push_str(&format!(
                "- {severity}: {}{location}\n",
                clip(&f.summary, TEXT_CAP)
            ));
        }
        out.push_str(&more(findings.len()));
    }
    if !checks.is_empty() {
        out.push_str(&format!(
            "\n\nFailed checks (these are checks that ran, not acceptance criteria) ({}):\n",
            checks.len()
        ));
        for c in checks.iter().take(DETAIL_CAP) {
            let failed = if c.failed_tests.is_empty() {
                String::new()
            } else {
                let names: Vec<String> = c
                    .failed_tests
                    .iter()
                    .take(DETAIL_CAP)
                    .map(|t| clip(t, TEXT_CAP))
                    .collect();
                let rest = c.failed_tests.len().saturating_sub(DETAIL_CAP);
                let more = if rest > 0 {
                    format!(" (+{rest} more)")
                } else {
                    String::new()
                };
                format!("failed tests: {}{more}; ", names.join(", "))
            };
            out.push_str(&format!(
                "- {}: {failed}{}\n",
                clip(&c.name, TEXT_CAP),
                failure_excerpt(&c.output_tail)
            ));
        }
        out.push_str(&more(checks.len()));
    }
    out.truncate(out.trim_end().len());
    out
}

const SYSTEM_PROMPT: &str = "You write one introspection for the Athena work system. You are given the \
stored fields of one event (a rejected or failed job, a correction, or an intervention), the class \
registry, and up to five earlier cases. You have no tools and cannot read anything else. Say what happened \
in plain words. For a rejected or failed job, the event may list unmet acceptance criteria, blocker and \
major findings, and failed checks; criteria and checks are different things, so do not call a failed check \
an unmet criterion. Choose the failure class: the id of a registry class that fits, or `new` with a name \
and a one-line description when none fits. List the ids of earlier cases that are in the same class, and \
the ids of listed decisions the event matched; use only ids you were given. Give the cause beyond this \
instance: why the system allowed it, which must not restate what happened. Choose the prevention kind: \
default, code-check or design-change when a protection was missing, or relax or remove when a rule or \
check was wrong. A rule or check can be wrong. The input lists `gate_counts`: for each gate, the jobs it \
ended (`ends`) and the times a later try landed the same change it had ended (`disagreements`). Choose \
relax or remove only for a gate whose disagreements are 1 or more, name that gate in `gate`, and cite its \
counts in `prevention`; for every other kind set `gate` to null. Say exactly what would have prevented the \
whole class, and write a complete next request, ready to submit. Put the main cause in `cause`. List each \
other contributing cause in `other_causes`, each hypothesis the given fields cannot confirm or rule out in \
`open_hypotheses`, and each input fact that points against the cause in `contradictions`. Use an empty list \
when there is none, and do not invent entries.";

fn answer_schema() -> serde_json::Value {
    let text = json!({ "type": "string" });
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["what_happened", "failure_class", "new_class", "earlier_cases", "decisions_matched",
            "cause", "other_causes", "open_hypotheses", "contradictions", "prevention_kind", "gate",
            "prevention", "proposed_request"],
        "properties": {
            "what_happened": text,
            "failure_class": text,
            "new_class": {
                "type": ["object", "null"],
                "additionalProperties": false,
                "required": ["name", "description"],
                "properties": { "name": text, "description": text }
            },
            "earlier_cases": { "type": "array", "items": text },
            "decisions_matched": { "type": "array", "items": text },
            "cause": text,
            "other_causes": { "type": "array", "items": text },
            "open_hypotheses": { "type": "array", "items": text },
            "contradictions": { "type": "array", "items": text },
            "prevention_kind": { "type": "string", "enum": ["default", "code-check", "design-change", "relax", "remove"] },
            "gate": { "type": ["string", "null"] },
            "prevention": text,
            "proposed_request": text
        }
    })
}

/// Added to the prompt of a mistake event: what the prevention must name.
const MISTAKE_GUIDANCE: &str = "This event is a mistake. In `prevention`, name the check (prevention_kind \
code-check) or the knowledge (prevention_kind default) that would have prevented it. In `cause`, state the \
shared cause in the same words you would use for any other mistake with that cause, because mistakes with \
the same cause are counted together and get one proposal.";

/// What the model is given: the listed stored fields and nothing else.
fn user_prompt(
    event: &Event,
    classes: &[ClassRow],
    cases: &[&CaseRow],
    decisions: &[String],
    gates: &[GateCount],
) -> String {
    let mut value = json!({
        "event": {
            "trigger": event.trigger.as_str(),
            "what": event.what,
            "why": event.why,
            "class_of_work": event.class_of_work,
            "category": event.category,
            "job": event.job.as_ref().map(ToString::to_string),
            "date": event.at.to_string(),
        },
        "class_registry": classes,
        "earlier_cases": cases,
        "decisions_that_may_be_matched": decisions,
        "gate_counts": gates,
    });
    // A mistake (category `mistake`, or the legacy `other` with text starting "Mistake:") is asked for the check
    // or the knowledge that would have prevented it; mistakes with the same cause are then counted together.
    let is_mistake = InterventionCategory::parse(&event.category)
        .is_some_and(|c| athena_data::records::is_mistake(c, &event.what));
    if is_mistake {
        value["mistake_guidance"] = json!(MISTAKE_GUIDANCE);
    }
    serde_json::to_string_pretty(&value).expect("a JSON value serializes")
}

/// The key of the failure-class question in the call to Jev.
pub const JEV_CLASS_KEY: &str = "failure_class";
/// The key of the is-repeat question in the call to Jev.
pub const JEV_REPEAT_KEY: &str = "is_repeat";
/// The key of the post-mortem question in the call to Jev. Its answer is optional ([`crate::jev::OPTIONAL_QUESTIONS`]).
pub const JEV_CONTEXT_KEY: &str = "context_prevention";
/// The option of the failure-class question that means no registry class fits.
pub const JEV_NEW_OPTION: &str = "new";
/// The text of the post-mortem question.
pub const JEV_CONTEXT_QUESTION: &str =
    "What one piece of context, if the agent had read it, would have prevented this?";

/// What each outcome of the post-mortem question means, in the order of
/// [`CONTEXT_PREVENTION_OUTCOMES`].
const CONTEXT_OUTCOME_MEANINGS: [&str; 7] = [
    "A line in the system facts that every agent reads.",
    "A failure class, or a change to how classes are described.",
    "A change to how a brief is assembled or what it contains.",
    "A term defined in the shared vocabulary.",
    "A correction or addition to a design or specification document.",
    "A change to how the code or the documents are organised.",
    "No piece of context would have prevented it.",
];

/// The two introspection questions: the failure class (a choice over the registry ids, plus `new`) and whether
/// the event repeats an earlier case (a boolean).
pub fn jev_questions(classes: &[ClassRow]) -> BTreeMap<String, Question> {
    let mut criteria: BTreeMap<String, String> = classes
        .iter()
        .map(|c| (c.id.clone(), format!("{}: {}", c.name, c.description)))
        .collect();
    criteria.insert(
        JEV_NEW_OPTION.to_string(),
        "None of the registry classes fits this event; it is a new class.".to_string(),
    );
    let outcomes: BTreeMap<String, String> = CONTEXT_PREVENTION_OUTCOMES
        .iter()
        .zip(CONTEXT_OUTCOME_MEANINGS)
        .map(|(outcome, meaning)| (outcome.to_string(), meaning.to_string()))
        .collect();
    BTreeMap::from([
        (
            JEV_CONTEXT_KEY.to_string(),
            Question::Choice {
                instructions: JEV_CONTEXT_QUESTION.to_string(),
                criteria: outcomes,
            },
        ),
        (
            JEV_CLASS_KEY.to_string(),
            Question::Choice {
                instructions: "Which failure class does the event belong to? Choose the id of the \
                               registry class that fits, or `new` when none does."
                    .to_string(),
                criteria,
            },
        ),
        (
            JEV_REPEAT_KEY.to_string(),
            Question::Boolean {
                instructions:
                    "Is this event a repeat of one of the earlier cases listed, with the \
                               same underlying cause?"
                        .to_string(),
            },
        ),
    ])
}

/// Asks Jev both questions in one call over `state` (the text the model is given) and turns the reply into
/// the stored form. This never fails: a call that failed becomes a record with its error and no answers. The
/// result is stored and read by nothing that decides.
pub fn ask_jev(jev: &dyn Evaluate, state: &str, classes: &[ClassRow]) -> IntrospectionJev {
    let mut stored = IntrospectionJev {
        model: crate::jev::MODEL.to_string(),
        class: None,
        repeat_probability: None,
        context_prevention: None,
        input_tokens: 0,
        output_tokens: 0,
        cost_usd: None,
        error: None,
    };
    match jev.evaluate(state, &jev_questions(classes)) {
        Err(error) => stored.error = Some(error.to_string()),
        Ok(evaluation) => {
            stored.input_tokens = evaluation.usage.input_tokens;
            stored.output_tokens = evaluation.usage.output_tokens;
            stored.cost_usd = evaluation.cost_usd;
            match (
                evaluation.answers.get(JEV_CLASS_KEY),
                evaluation.answers.get(JEV_REPEAT_KEY),
            ) {
                (
                    Some(JevAnswer::Choice {
                        choice,
                        probabilities,
                        confidence,
                    }),
                    Some(JevAnswer::Boolean { probability }),
                ) => {
                    stored.class = Some(JevClassAnswer {
                        choice: choice.clone(),
                        probabilities: probabilities.clone(),
                        confidence: *confidence,
                    });
                    stored.repeat_probability = Some(*probability);
                }
                _ => stored.error = Some("Jev did not answer both questions".to_string()),
            }
            // The post-mortem answer is optional: a missing one leaves the field empty, and a bad one is kept
            // as an error in the field. Neither touches the class and repeat answers.
            if stored.error.is_none() {
                stored.context_prevention = match evaluation.answers.get(JEV_CONTEXT_KEY) {
                    None => None,
                    Some(JevAnswer::Choice { choice, .. })
                        if CONTEXT_PREVENTION_OUTCOMES.contains(&choice.as_str()) =>
                    {
                        Some(JevContextAnswer {
                            outcome: Some(choice.clone()),
                            error: None,
                        })
                    }
                    Some(JevAnswer::Choice { choice, .. }) => Some(JevContextAnswer {
                        outcome: None,
                        error: Some(format!("{choice:?} is not on the list of outcomes")),
                    }),
                    Some(_) => Some(JevContextAnswer {
                        outcome: None,
                        error: Some("the answer is not a choice".to_string()),
                    }),
                };
            }
        }
    }
    stored
}

impl Athena {
    /// Introspects a job that ended `rejected` or `failed`. A job in any other state is not an event. Never
    /// returns an error: a problem is a line to the user, since an introspection never blocks a job.
    pub fn introspect_job(&self, job: &JobId, ui: &dyn Ui) -> Option<IntrospectionRecord> {
        let result = self.event_of_job(job).and_then(|event| match event {
            Some(event) => self.run_or_defer(event, ui),
            None => Ok(None),
        });
        self.settle(result, ui)
    }

    /// Introspects an intervention (a correction, an answer, or any other). Never returns an error.
    pub fn introspect_intervention(
        &self,
        id: &RecordId,
        ui: &dyn Ui,
    ) -> Option<IntrospectionRecord> {
        let result = self
            .event_of_intervention(id)
            .and_then(|event| self.run_or_defer(event, ui));
        self.settle(result, ui)
    }

    /// Runs the introspection, unless the kill switch is on. The switch is read before the model can be
    /// reached: with it on, the event is kept in the pending queue (no record, no failed status) and `None` is
    /// returned. `athena start` runs the queue ([`Athena::run_pending_introspections`]).
    fn run_or_defer(&self, event: Event, ui: &dyn Ui) -> Result<Option<IntrospectionRecord>> {
        if self.state.registry().stopped() {
            self.defer(&event, ui)?;
            return Ok(None);
        }
        self.introspect(event, ui).map(Some)
    }

    /// Keeps `event` in the pending queue. An event already queued is not queued twice.
    fn defer(&self, event: &Event, ui: &dyn Ui) -> Result<()> {
        let Some(key) = event_key(event.trigger, &event.job, &event.intervention) else {
            return Ok(());
        };
        let dir = self.state.introspect_pending_dir();
        std::fs::create_dir_all(&dir)?;
        let path = dir.join(format!("{key}.json"));
        if path.exists() {
            return Ok(());
        }
        let bytes = serde_json::to_vec_pretty(event)?;
        std::fs::write(&path, bytes).context("keeping a deferred introspection")?;
        ui.line(&format!(
            "introspection of {key} deferred: the kill switch is on; it runs after `athena start`"
        ));
        Ok(())
    }

    /// The pending events with the files that hold them, oldest name first. A file that cannot be read is
    /// left out.
    fn pending_files(&self) -> Vec<(PathBuf, Event)> {
        let Ok(entries) = std::fs::read_dir(self.state.introspect_pending_dir()) else {
            return Vec::new();
        };
        let mut found: Vec<(PathBuf, Event)> = entries
            .filter_map(Result::ok)
            .filter_map(|entry| {
                let bytes = std::fs::read(entry.path()).ok()?;
                let event = serde_json::from_slice::<Event>(&bytes).ok()?;
                Some((entry.path(), event))
            })
            .collect();
        found.sort_by(|a, b| a.0.cmp(&b.0));
        found
    }

    /// The introspection events waiting for `athena start`.
    pub fn pending_introspections(&self) -> Vec<Event> {
        self.pending_files()
            .into_iter()
            .map(|(_, event)| event)
            .collect()
    }

    /// Queues every event whose only introspections failed with the kill switch on: they never reached the
    /// model, and nothing else records a diagnosis for the event. An event that has a recorded introspection,
    /// or a failure for another reason, is left alone, as is one already pending. Returns the number queued.
    fn requeue_kill_switch_failures(&self) -> Result<usize> {
        let Ok(head) = self.head() else {
            return Ok(0);
        };
        let records = GitRecords::current(&self.git, &head)?;
        let key_of = |r: &IntrospectionRecord| event_key(r.trigger, &r.job, &r.intervention);
        let not_kill_switch = |r: &IntrospectionRecord| {
            r.status != IntrospectionStatus::Failed
                || !r
                    .failure
                    .as_deref()
                    .is_some_and(|f| f.contains(KILL_SWITCH_TEXT))
        };
        let mut queued = BTreeSet::new();
        let mut count = 0;
        for failed in records
            .introspections
            .iter()
            .filter(|r| !not_kill_switch(r))
        {
            let Some(key) = key_of(failed) else { continue };
            let other_cause = records
                .introspections
                .iter()
                .any(|r| key_of(r).as_deref() == Some(key.as_str()) && not_kill_switch(r));
            if other_cause || !queued.insert(key.clone()) {
                continue;
            }
            if self
                .state
                .introspect_pending_dir()
                .join(format!("{key}.json"))
                .exists()
            {
                continue;
            }
            let event = match failed.trigger {
                IntrospectionTrigger::Rejection | IntrospectionTrigger::Failure => {
                    match failed.job.as_ref().map(|job| self.event_of_job(job)) {
                        Some(Ok(Some(event))) => event,
                        _ => continue,
                    }
                }
                _ => match failed
                    .intervention
                    .as_ref()
                    .map(|id| self.event_of_intervention(id))
                {
                    Some(Ok(event)) => event,
                    _ => continue,
                },
            };
            self.defer(&event, &crate::Quiet)?;
            count += 1;
        }
        Ok(count)
    }

    /// Runs the pending introspections, oldest first, once the kill switch is off. First queues the events
    /// whose introspection failed only because the switch was on. Each queue file is removed after its record
    /// is committed; an event whose run fails stays recorded as failed and is not queued again. Does nothing in
    /// a nested run, and stops when the switch is on again. Returns the number run. Never fails: a problem is
    /// a line to the user.
    pub fn run_pending_introspections(&self, ui: &dyn Ui) -> usize {
        if self.nested.is_some() {
            return 0;
        }
        if let Err(error) = self.requeue_kill_switch_failures() {
            ui.line(&format!(
                "could not look for introspections that need a rerun: {error:#}"
            ));
        }
        let mut ran = 0;
        for (path, event) in self.pending_files() {
            if self.state.registry().stopped() {
                break;
            }
            match self.introspect(event, ui) {
                Ok(_) => {
                    let _ = std::fs::remove_file(&path);
                    ran += 1;
                }
                Err(error) => ui.line(&format!("introspection could not be recorded: {error:#}")),
            }
        }
        ran
    }

    fn settle(
        &self,
        result: Result<Option<IntrospectionRecord>>,
        ui: &dyn Ui,
    ) -> Option<IntrospectionRecord> {
        match result {
            Ok(record) => record,
            Err(error) => {
                ui.line(&format!("introspection could not be recorded: {error:#}"));
                None
            }
        }
    }

    fn event_of_job(&self, job: &JobId) -> Result<Option<Event>> {
        let head = self.head()?;
        let records = GitRecords::current(&self.git, &head)?;
        let Some(job_records) = records.jobs.get(job.as_str()) else {
            return Ok(None);
        };
        let Some(outcome) = &job_records.outcome else {
            return Ok(None);
        };
        let (trigger, category) = match outcome.state {
            OutcomeState::Rejected => (IntrospectionTrigger::Rejection, "rejected"),
            OutcomeState::Failed => (IntrospectionTrigger::Failure, "failed"),
            _ => return Ok(None),
        };
        let mut what = format!(
            "{}: {}{}",
            job_records.title(),
            outcome.reason,
            job_records
                .verification
                .as_ref()
                .map(|v| failure_details(
                    v,
                    job_records
                        .candidate
                        .as_ref()
                        .and_then(|c| c.producer_report.as_ref())
                ))
                .unwrap_or_default()
        );
        // A failed job may have stopped with no verification: the producer's own stated reason is then the
        // only record of why, so the review sees it (redacted and clipped).
        if outcome.state == OutcomeState::Failed
            && let Some(report) = job_records
                .candidate
                .as_ref()
                .and_then(|c| c.producer_report.as_ref())
        {
            what.push_str(&producer_report_block(report, || {
                let config = JobConfig::at(&self.git, &head)?.config;
                self.redactor(&config, Some(job))
            })?);
        }
        what.push_str(&policy_denials_block(&job_records.invocations, || {
            let config = JobConfig::at(&self.git, &head)?.config;
            self.redactor(&config, Some(job))
        })?);
        Ok(Some(Event {
            trigger,
            job: Some(job.clone()),
            intervention: None,
            class_of_work: job_records.class().unwrap_or("unknown").to_string(),
            category: category.to_string(),
            what,
            why: format!("the job ended {category}"),
            at: outcome.at,
            planning_stopped: outcome
                .reason
                .starts_with(athena_data::records::PLANNING_STOPPED_PREFIX),
        }))
    }

    fn event_of_intervention(&self, id: &RecordId) -> Result<Event> {
        let records = GitRecords::current(&self.git, &self.head()?)?;
        let i = records
            .interventions
            .iter()
            .find(|i| &i.id == id)
            .with_context(|| format!("no intervention {id}"))?;
        let trigger = match i.category {
            InterventionCategory::CorrectedOutput | InterventionCategory::AnsweredQuestion => {
                IntrospectionTrigger::Correction
            }
            _ => IntrospectionTrigger::Intervention,
        };
        Ok(Event {
            trigger,
            job: i.job.clone(),
            intervention: Some(i.id.clone()),
            class_of_work: i.class_of_work.clone(),
            category: i.category.as_str().to_string(),
            what: i.what.clone(),
            why: i.why.clone(),
            at: i.at,
            planning_stopped: false,
        })
    }

    /// Reads the past records, asks the model for the prose, checks the answer, and commits the introspection
    /// (and a `proposed` class when the model named a new one). An answer that cannot be used is committed as a
    /// failed introspection. Only a failure to commit is an error.
    pub fn introspect(&self, event: Event, ui: &dyn Ui) -> Result<IntrospectionRecord> {
        let head = self.head()?;
        let root = self.git.dir().to_path_buf();
        let known = GitRecords::current(&self.git, &head)?;
        // The records as files: the records worktree at the branch tip once records live on it (D111), else
        // the working tree (`fresh_records_worktree` makes none before the cutover, so that path is absent).
        let records_root = self.fresh_records_worktree();
        let past = if records_root.is_dir() {
            read_records(&records_root)?
        } else {
            read_records(&root)?
        };
        let cases = narrow_cases(&past, &event);
        let candidates = match &event.intervention {
            Some(id) => match starts_from_history(&root) {
                Ok(starts) => decisions_matched(&past, &starts, id.as_str()),
                Err(_) => Vec::new(),
            },
            None => Vec::new(),
        };
        let mut id = RecordId::generate(crate::now());
        while known.has_record_id(&id) {
            id = RecordId::generate(crate::now());
        }
        let config = JobConfig::at(&self.git, &head)?.config;
        let redactor = self.redactor(&config, event.job.as_ref())?;
        let mut record = IntrospectionRecord {
            id: id.clone(),
            at: crate::now(),
            trigger: event.trigger,
            job: event.job.clone(),
            intervention: event.intervention.clone(),
            class_of_work: event.class_of_work.clone(),
            category: event.category.clone(),
            what_happened: None,
            failure_class: None,
            new_class: false,
            earlier_cases: Vec::new(),
            decisions_matched: Vec::new(),
            cause: None,
            other_causes: Vec::new(),
            open_hypotheses: Vec::new(),
            contradictions: Vec::new(),
            prevention_kind: None,
            prevention: None,
            proposed_request: None,
            evidence: None,
            status: IntrospectionStatus::Failed,
            failure: None,
            flags: Vec::new(),
            dropped_ids: Vec::new(),
            planning_stopped: event.planning_stopped,
            from_jev: false,
            jev: None,
        };
        let gates = gate_counts(&known);
        let prompt = user_prompt(&event, &past.classes, &cases, &candidates, &gates);
        // Shadow: Jev sees the same fields the model sees. Its answers are stored beside the model's and are
        // read by nothing in this function.
        let jev_answers = self
            .jev
            .as_deref()
            .map(|jev| ask_jev(jev, &prompt, &past.classes));
        let scratch = self.state.root().join("introspect").join(id.as_str());
        std::fs::create_dir_all(&scratch)?;
        let first_prompt = prompt.clone();
        let spec = self.introspection_spec(&config, &event, &id, prompt, &scratch)?;
        let model = spec.model.clone();
        let mut new_class = None;
        match self.driver.invoke(&spec, &mut NoSink) {
            Err(error) => record.failure = Some(format!("the model could not run: {error}")),
            Ok(output) => {
                record.evidence = Some(IntrospectionEvidence {
                    model,
                    cost_usd: output.cost_usd.unwrap_or(0.0),
                    input_tokens: output.usage.input,
                    output_tokens: output.usage.output,
                });
                match output.structured.map(serde_json::from_value::<Answer>) {
                    _ if output.outcome != athena_data::records::InvocationOutcome::Success => {
                        record.failure = Some(
                            output
                                .detail
                                .unwrap_or_else(|| "the model did not complete".into()),
                        )
                    }
                    None => record.failure = Some("the model returned no answer".into()),
                    Some(Err(error)) => {
                        record.failure = Some(format!("the model's answer is invalid: {error}"))
                    }
                    Some(Ok(answer)) => {
                        let passed: Vec<String> = cases.iter().map(|c| c.id.clone()).collect();
                        let before = record.clone();
                        new_class = self.apply_answer(
                            &mut record,
                            answer,
                            &past,
                            &passed,
                            &candidates,
                            &gates,
                            &redactor,
                            ui,
                        );
                        // A class kept against the record's own contradictions is asked again, once.
                        let chosen = record.failure_class.clone().filter(|_| {
                            record.status == IntrospectionStatus::Recorded && !record.new_class
                        });
                        if let Some(chosen) = chosen {
                            let weak = weak_fit_contradictions(
                                &record.contradictions,
                                &chosen,
                                &past.classes,
                            );
                            if !weak.is_empty() {
                                let look = SecondLook {
                                    event: &event,
                                    config: &config,
                                    id: &id,
                                    scratch: &scratch,
                                    first_prompt: &first_prompt,
                                    chosen: &chosen,
                                    contradictions: &weak,
                                };
                                let (second, spend) = self.ask_again(&look);
                                ui.line(&format!(
                                    "introspect {id} asked about the class again: its contradictions say the fit is weak"
                                ));
                                let mut trial = before;
                                let mut trial_class = None;
                                let mut why = None;
                                match second {
                                    Ok(answer) => {
                                        trial_class = self.apply_answer(
                                            &mut trial,
                                            answer,
                                            &past,
                                            &passed,
                                            &candidates,
                                            &gates,
                                            &redactor,
                                            ui,
                                        );
                                        if trial.status != IntrospectionStatus::Recorded {
                                            why =
                                                Some(trial.failure.clone().unwrap_or_else(|| {
                                                    "the answer was not usable".into()
                                                }));
                                        }
                                    }
                                    Err(error) => why = Some(error),
                                }
                                match why {
                                    None => {
                                        let kept = !trial.new_class
                                            && trial.failure_class.as_ref() == Some(&chosen);
                                        record = trial;
                                        new_class = trial_class;
                                        if kept {
                                            record.flags.push(WEAK_FIT_FLAG.into());
                                        }
                                    }
                                    Some(why) => {
                                        ui.line(&format!(
                                            "introspect {id} could not ask about the class again: {why}"
                                        ));
                                        record.flags.push(WEAK_FIT_FLAG.into());
                                        record.flags.push(REASK_FAILED_FLAG.into());
                                    }
                                }
                                add_spend(&mut record, spend);
                            }
                        }
                    }
                }
            }
        }
        let _ = std::fs::remove_dir_all(&scratch);
        record.jev = jev_answers;
        let mut files = Vec::new();
        if let Some(class) = new_class {
            files.push(NewFile::record(&AnyRecord::FailureClass(class)));
        }
        let path = AnyRecord::Introspection(Box::new(record.clone())).canonical_path();
        files.push(NewFile::record(&AnyRecord::Introspection(Box::new(
            record.clone(),
        ))));
        if record.status == IntrospectionStatus::Failed {
            ui.line(&format!(
                "introspect {} failed: {}",
                id,
                record.failure.as_deref().unwrap_or("")
            ));
        } else {
            ui.line(&format!("introspect {id} recorded"));
        }
        let subject = format!(
            "Record an introspection of a {} ({})",
            event.trigger.as_str(),
            record.status.as_str()
        );
        let body = "Why the event happened, the class it belongs to and what would have stopped the class. \
                    Written by a language model from the stored fields of the event and earlier cases. Jev, when asked, \
                    answered in shadow and decided nothing.";
        self.commit_records(&files, &message(&subject, body, &[("Athena-Record", path)]))?;
        // Hestia's error review: the introspection is committed, so it is grouped with the earlier ones by
        // cause. It never fails the introspection (`Athena::error_review`).
        if record.status == IntrospectionStatus::Recorded {
            self.error_review(&record, ui);
        }
        Ok(record)
    }

    /// Checks the model's answer and fills the record. Returns the class to add when the model named a new one.
    #[allow(clippy::too_many_arguments)]
    fn apply_answer(
        &self,
        record: &mut IntrospectionRecord,
        answer: Answer,
        past: &Records,
        passed_cases: &[String],
        passed_decisions: &[String],
        gates: &[GateCount],
        redactor: &athena_gate::redact::Redactor,
        ui: &dyn Ui,
    ) -> Option<FailureClass> {
        let mut text = vec![
            answer.what_happened.trim().to_string(),
            answer.cause.trim().to_string(),
            answer.prevention.trim().to_string(),
            answer.proposed_request.trim().to_string(),
        ];
        // The three lists follow the four prose fields so one redaction and one reword pass cover them all.
        // Blank entries are dropped and each list is cut to the cap.
        let mut kept = [0usize; 3];
        for (i, list) in [
            &answer.other_causes,
            &answer.open_hypotheses,
            &answer.contradictions,
        ]
        .into_iter()
        .enumerate()
        {
            let entries: Vec<&str> = list
                .iter()
                .map(|e| e.trim())
                .filter(|e| !e.is_empty())
                .collect();
            if entries.len() > INTROSPECTION_LIST_CAP {
                ui.line(&format!(
                    "introspect kept the first {INTROSPECTION_LIST_CAP} of {} entries in a list",
                    entries.len()
                ));
            }
            for entry in entries.into_iter().take(INTROSPECTION_LIST_CAP) {
                text.push(entry.to_string());
                kept[i] += 1;
            }
        }
        if let Err(why) = clean_texts(&mut text, redactor, plain_boundary_text) {
            record.failure = Some(why);
            return None;
        }
        let list_entries = text.split_off(4);
        let Some(kind) = PreventionKind::parse(&answer.prevention_kind) else {
            record.failure = Some(format!(
                "the model chose prevention_kind {:?}, which is not default, code-check, design-change, relax or remove",
                withheld_if_unclean(&answer.prevention_kind)
            ));
            return None;
        };
        if text.iter().any(String::is_empty) {
            record.failure = Some("the answer leaves a field empty".into());
            return None;
        }
        // A proposal to loosen a gate stands on the gate's own counts: it must name a gate that has ended jobs
        // and that a later try overruled at least once. The gate goes at the start of `prevention`.
        if kind.loosens() {
            let named = answer
                .gate
                .as_deref()
                .map(str::trim)
                .filter(|g| !g.is_empty());
            match named.and_then(|g| gates.iter().find(|c| c.gate == g)) {
                Some(count) if count.ends >= 1 && count.disagreements >= 1 => {
                    text[2] = mark_prevention(&count.gate, &text[2]);
                }
                Some(count) => {
                    record.failure = Some(format!(
                        "the model chose {} for gate {}, which no later try overruled",
                        kind.as_str(),
                        count.gate
                    ));
                    return None;
                }
                None => {
                    record.failure = Some(format!(
                        "the model chose {} but named no gate with counts ({:?})",
                        kind.as_str(),
                        withheld_if_unclean(named.unwrap_or(""))
                    ));
                    return None;
                }
            }
        }
        record.what_happened = Some(text[0].clone());
        record.cause = Some(text[1].clone());
        let mut entries = list_entries.into_iter();
        record.other_causes = entries.by_ref().take(kept[0]).collect();
        record.open_hypotheses = entries.by_ref().take(kept[1]).collect();
        record.contradictions = entries.by_ref().take(kept[2]).collect();
        record.prevention = Some(text[2].clone());
        record.proposed_request = Some(text[3].clone());
        record.prevention_kind = Some(kind);
        // Ids the model returned that code did not pass in are dropped and logged, not repaired.
        let class_id = RecordId::parse(&answer.failure_class).ok();
        let class_known = class_id
            .as_ref()
            .is_some_and(|c| past.classes.iter().any(|row| row.id == c.as_str()));
        for case in &answer.earlier_cases {
            let row = past.cases.iter().find(|c| &c.id == case);
            let in_class = class_known
                && row.is_some_and(|r| {
                    Some(r.failure_class.as_str()) == class_id.as_ref().map(RecordId::as_str)
                });
            match RecordId::parse(case) {
                Ok(id) if passed_cases.contains(case) && in_class => record.earlier_cases.push(id),
                _ => {
                    ui.line(&format!("introspect dropped earlier case {case}: not on the list passed in, or not in the class"));
                    record.dropped_ids.push(case.clone());
                }
            }
        }
        for decision in &answer.decisions_matched {
            if passed_decisions.contains(decision) {
                record.decisions_matched.push(decision.clone());
            } else {
                ui.line(&format!(
                    "introspect dropped decision {decision}: not on the list passed in"
                ));
                record.dropped_ids.push(decision.clone());
            }
        }
        if normalise(&text[0]) == normalise(&text[1]) {
            record.flags.push("the cause restates what_happened".into());
            record.failure =
                Some("the cause equals what happened after normalising; rated failed".into());
            return None;
        }
        let mut added = None;
        if answer.failure_class == "new" {
            match answer.new_class {
                Some(new) if !new.name.trim().is_empty() => {
                    let (name, description) = match (
                        plain_boundary_text(new.name.trim()),
                        plain_boundary_text(new.description.trim()),
                    ) {
                        (Ok(name), Ok(description)) => (name, description),
                        (Err(why), _) | (_, Err(why)) => {
                            record.failure =
                                Some(format!("the new class could not be reworded: {why}"));
                            return None;
                        }
                    };
                    let class = FailureClass {
                        id: RecordId::generate(crate::now()),
                        at: crate::now(),
                        name,
                        description,
                        status: ClassStatus::Proposed,
                        proposed_by: record.id.clone(),
                    };
                    record.failure_class = Some(class.id.clone());
                    record.new_class = true;
                    added = Some(class);
                }
                _ => {
                    record.failure = Some("the model chose a new class without naming it".into());
                    return None;
                }
            }
        } else if let (true, Some(id)) = (class_known, class_id) {
            record.failure_class = Some(id);
        } else {
            record.failure = Some(format!(
                "the model chose class {:?}, which is not in the registry",
                withheld_if_unclean(&answer.failure_class)
            ));
            return None;
        }
        record.status = IntrospectionStatus::Recorded;
        added
    }

    /// The one extra call of an introspection whose chosen class its own contradictions doubt: the first
    /// prompt plus a `recheck` key that quotes the contradictions. Returns the answer, or why it cannot be used,
    /// and what the call cost when it ran. It is called at most once per introspection and never retries.
    fn ask_again(
        &self,
        look: &SecondLook,
    ) -> (Result<Answer, String>, Option<IntrospectionEvidence>) {
        let mut value: serde_json::Value = match serde_json::from_str(look.first_prompt) {
            Ok(value) => value,
            Err(error) => {
                return (
                    Err(format!("the first prompt could not be read: {error}")),
                    None,
                );
            }
        };
        value["recheck"] = json!({
            "chosen_class": look.chosen.as_str(),
            "contradictions": look.contradictions,
            "instruction": RECHECK_INSTRUCTION,
        });
        let prompt = serde_json::to_string_pretty(&value).expect("a JSON value serializes");
        let mut spec =
            match self.introspection_spec(look.config, look.event, look.id, prompt, look.scratch) {
                Ok(spec) => spec,
                Err(error) => {
                    return (
                        Err(format!("the second call could not be built: {error}")),
                        None,
                    );
                }
            };
        // The real driver names its scratch files by `seq`; 1 keeps the second call's files apart.
        spec.seq = 1;
        let model = spec.model.clone();
        match self.driver.invoke(&spec, &mut NoSink) {
            Err(error) => (Err(format!("the model could not run: {error}")), None),
            Ok(output) => {
                let spend = IntrospectionEvidence {
                    model,
                    cost_usd: output.cost_usd.unwrap_or(0.0),
                    input_tokens: output.usage.input,
                    output_tokens: output.usage.output,
                };
                let answer = if output.outcome != athena_data::records::InvocationOutcome::Success {
                    Err(output
                        .detail
                        .unwrap_or_else(|| "the model did not complete".into()))
                } else {
                    match output.structured.map(serde_json::from_value::<Answer>) {
                        None => Err("the model returned no answer".into()),
                        Some(Err(error)) => Err(format!("the model's answer is invalid: {error}")),
                        Some(Ok(answer)) => Ok(answer),
                    }
                };
                (answer, Some(spend))
            }
        }
    }

    fn introspection_spec(
        &self,
        config: &athena_data::Config,
        event: &Event,
        id: &RecordId,
        prompt: String,
        scratch: &Path,
    ) -> Result<AgentInvocation> {
        let job_dir = scratch.to_path_buf();
        let env = athena_agent::env::build(
            &EnvSpec {
                agents: &config.agents,
                job: event.job.as_ref().map_or(id.as_str(), JobId::as_str),
                job_dir: &job_dir,
                snapshot: scratch,
                side: Side::Read,
                capability_env: &BTreeMap::new(),
            },
            |key| std::env::var(key).ok(),
        )
        .map_err(anyhow::Error::msg)?;
        Ok(AgentInvocation {
            job: event
                .job
                .as_ref()
                .map_or(id.as_str(), JobId::as_str)
                .to_string(),
            seq: 0,
            role: Role::Reader,
            model: config.models.reader.clone(),
            effort: config.models.reader_effort.clone(),
            system_prompt: SYSTEM_PROMPT.to_string(),
            user_prompt: prompt,
            tools: Vec::new(),
            allowed_tools: Vec::new(),
            permission_mode: "dontAsk".into(),
            workdir: scratch.to_path_buf(),
            env,
            hook: None,
            max_budget_usd: config.budget.reader_usd,
            timeout: Duration::from_secs(config.budget.reader_timeout_s),
            json_schema: answer_schema(),
            scratch: scratch.to_path_buf(),
        })
    }
}

/// What the second look at a doubted class is given.
struct SecondLook<'a> {
    event: &'a Event,
    config: &'a athena_data::Config,
    id: &'a RecordId,
    scratch: &'a Path,
    first_prompt: &'a str,
    chosen: &'a RecordId,
    contradictions: &'a [String],
}

/// What the `recheck` key of the second prompt asks. It travels in the user prompt as data.
const RECHECK_INSTRUCTION: &str = "Your first answer chose chosen_class, but your own contradictions (listed here) \
say it fits weakly or uncertainly. Look at the class registry again. Keep chosen_class only if it fits; \
otherwise name another registry class, or `new` with a name and description. Answer in the same schema.";

/// Adds what the second call cost to the record's evidence.
fn add_spend(record: &mut IntrospectionRecord, spend: Option<IntrospectionEvidence>) {
    let Some(spend) = spend else { return };
    match &mut record.evidence {
        Some(evidence) => {
            evidence.cost_usd += spend.cost_usd;
            evidence.input_tokens += spend.input_tokens;
            evidence.output_tokens += spend.output_tokens;
        }
        None => record.evidence = Some(spend),
    }
}

/// The ten dimensions along which Athena analyses a feedback item (OLY-3-05), in order.
pub const FEEDBACK_DIMENSIONS: [&str; 10] = [
    "observation",
    "expectation",
    "reproduction",
    "immediate defect",
    "scope",
    "cause",
    "escape",
    "systemic implication",
    "prevention",
    "validation",
];

/// The feedback dimensions an introspection record fills, in the order of [`FEEDBACK_DIMENSIONS`]. A dimension
/// is filled when its field holds content: observation is `what_happened`, expectation the matched decisions,
/// reproduction the earlier cases of the class, immediate defect the failure class, scope the intervention the
/// event concerns, cause the cause, escape the prevention kind (the gate that would have caught it), systemic
/// implication the proposed request, prevention the prevention text and validation the recorded model run.
/// Text counts only when it is not blank.
pub fn filled_feedback_dimensions(record: &IntrospectionRecord) -> Vec<&'static str> {
    let text = |t: &Option<String>| t.as_deref().is_some_and(|s| !s.trim().is_empty());
    let filled = [
        text(&record.what_happened),
        !record.decisions_matched.is_empty(),
        !record.earlier_cases.is_empty(),
        record.failure_class.is_some(),
        record.intervention.is_some(),
        text(&record.cause),
        record.prevention_kind.is_some(),
        text(&record.proposed_request),
        text(&record.prevention),
        record.evidence.is_some(),
    ];
    FEEDBACK_DIMENSIONS
        .into_iter()
        .zip(filled)
        .filter_map(|(name, on)| on.then_some(name))
        .collect()
}

/// How many hypotheses or work items an introspection record holds for each feedback dimension (OLY-3-06), in
/// the order of [`FEEDBACK_DIMENSIONS`]. List fields count one per entry (the matched decisions for expectation,
/// the earlier cases for reproduction); single-valued fields count 1 when filled and 0 when blank.
pub fn feedback_dimension_counts(record: &IntrospectionRecord) -> [(&'static str, usize); 10] {
    let text = |t: &Option<String>| usize::from(t.as_deref().is_some_and(|s| !s.trim().is_empty()));
    let counts = [
        text(&record.what_happened),
        record.decisions_matched.len(),
        record.earlier_cases.len(),
        usize::from(record.failure_class.is_some()),
        usize::from(record.intervention.is_some()),
        text(&record.cause),
        usize::from(record.prevention_kind.is_some()),
        text(&record.proposed_request),
        text(&record.prevention),
        usize::from(record.evidence.is_some()),
    ];
    std::array::from_fn(|i| (FEEDBACK_DIMENSIONS[i], counts[i]))
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::fake::CountingPinner;
    use crate::state::StateDir;
    use athena_agent::fake::{FakeAgentDriver, FakeTurn};
    use athena_data::records::{
        Build, Candidate, CriterionKind, FindingSource, Outcome, ReportedCriterion,
    };
    use athena_data::{Quantity, Unit};
    use athena_git::Git;

    const JOB: &str = "20261014-170031-2r9b";

    /// The ids of the headers whose `paths` cover `file`: an entry ending in `/` covers every file under that
    /// directory, any other entry covers exactly that file. Nothing in the program matches `paths` yet (the
    /// field is data; `decision-sets.md` section 3 only says they "match a deliverable"), so this states the
    /// match the entries are written for, and keeps them checked.
    fn selected_by_path(headers: &[DecisionHeader], file: &str) -> Vec<&'static str> {
        headers
            .iter()
            .filter(|h| {
                h.paths.iter().any(|p| {
                    if p.ends_with('/') {
                        file.starts_with(p)
                    } else {
                        file == *p
                    }
                })
            })
            .map(|h| h.id)
            .collect()
    }

    #[test]
    fn a_landing_touching_a_file_under_gh_selects_d87_and_d88() {
        let headers = headers();
        // The wrapper's module file and files later moved under it all select both decisions.
        for file in [
            "crates/athena-core/src/gh/mod.rs",
            "crates/athena-core/src/gh/pages.rs",
            "crates/athena-core/src/gh/land/poll.rs",
        ] {
            assert_eq!(selected_by_path(&headers, file), ["D87", "D88"], "{file}");
        }
        // Other files, and a sibling that only shares the name prefix, select neither.
        for file in [
            "crates/athena-core/src/gh.rs",
            "crates/athena-core/src/ghost/mod.rs",
            "crates/athena-core/src/run.rs",
        ] {
            assert!(selected_by_path(&headers, file).is_empty(), "{file}");
        }
    }

    fn verification(
        criteria: Vec<CriterionResult>,
        findings: Vec<VerificationFinding>,
        checks: Vec<CheckRun>,
        verdict: Verdict,
    ) -> Verification {
        Verification {
            job: JobId::parse(JOB).unwrap(),
            candidate_commit: "0".repeat(40),
            verified_fingerprint: "f".repeat(8),
            tool_config_from_base: Vec::new(),
            checks,
            check_cleanup: Vec::new(),
            verifier_invocation: None,
            criteria,
            findings,
            request_reading_mismatch: None,
            agent_verdict: None,
            final_verdict: verdict,
            reasons: Vec::new(),
            inputs: Vec::new(),
            summary: None,
        }
    }

    fn criterion(text: &str, met: bool) -> CriterionResult {
        CriterionResult {
            criterion: text.into(),
            kind: CriterionKind::Behavior,
            met,
            evidence: "evidence that must not be copied".into(),
            commands: Vec::new(),
            commands_verified: true,
        }
    }

    fn finding(severity: Severity, summary: &str, location: Option<&str>) -> VerificationFinding {
        VerificationFinding {
            severity,
            summary: summary.into(),
            evidence: "evidence that must not be copied".into(),
            location: location.map(String::from),
            source: FindingSource::Verifier,
        }
    }

    fn check(name: &str, passed: bool, tail: &str) -> CheckRun {
        CheckRun {
            name: name.into(),
            command: vec!["cargo".into(), name.into()],
            exit_code: Some(if passed { 0 } else { 101 }),
            passed,
            tests_ran: None,
            duration: Quantity::measured(1.0, Unit::Seconds, "test"),
            output_tail: tail.into(),
            note: None,
            failed_tests: Vec::new(),
            reused: false,
            revert_for: Vec::new(),
            queued_s: None,
            excused_tests: Vec::new(),
        }
    }

    /// An Athena over a new repository that holds the outcome (rejected) and, when given, the verification
    /// of the job, committed as stored records.
    fn athena_with(
        verification: Option<Verification>,
    ) -> (tempfile::TempDir, tempfile::TempDir, Athena) {
        athena_with_candidate(verification, None)
    }

    /// As [`athena_with`], and, when given, the job's candidate committed as a stored record.
    fn athena_with_candidate(
        verification: Option<Verification>,
        candidate: Option<Candidate>,
    ) -> (tempfile::TempDir, tempfile::TempDir, Athena) {
        athena_with_outcome(
            OutcomeState::Rejected,
            "verification failed",
            verification,
            candidate,
            false,
        )
    }

    /// As [`athena_with_candidate`], with the outcome's state and reason given, and, when `with_config`,
    /// the repository's `athena.toml` and `defaults.toml` committed (the redactor reads them).
    fn athena_with_outcome(
        state_of_outcome: OutcomeState,
        reason: &str,
        verification: Option<Verification>,
        candidate: Option<Candidate>,
        with_config: bool,
    ) -> (tempfile::TempDir, tempfile::TempDir, Athena) {
        athena_with_invocations(
            state_of_outcome,
            reason,
            verification,
            candidate,
            with_config,
            Vec::new(),
        )
    }

    /// As [`athena_with_outcome`], with the job's model invocations committed as stored records too.
    fn athena_with_invocations(
        state_of_outcome: OutcomeState,
        reason: &str,
        verification: Option<Verification>,
        candidate: Option<Candidate>,
        with_config: bool,
        invocations: Vec<athena_data::records::Invocation>,
    ) -> (tempfile::TempDir, tempfile::TempDir, Athena) {
        let dir = tempfile::tempdir().unwrap();
        let state = tempfile::tempdir().unwrap();
        let git = Git::at(dir.path());
        git.run(["init", "-q", "-b", "main"]).unwrap();
        for (key, value) in [
            ("user.name", "Test User"),
            ("user.email", "noreply@example.com"),
            ("commit.gpgsign", "false"),
            ("core.hooksPath", "/dev/null"),
        ] {
            git.run(["config", key, value]).unwrap();
        }
        std::fs::write(dir.path().join("README.md"), "# Demo\n").unwrap();
        git.run(["add", "-A"]).unwrap();
        git.run(["commit", "-q", "-m", "Start a demo repository"])
            .unwrap();
        let outcome = Outcome {
            job: JobId::parse(JOB).unwrap(),
            state: state_of_outcome,
            reason: reason.into(),
            at: "2026-10-14T17:30:00Z".parse().unwrap(),
            totals: Some(crate::scoring::totals(&[], None)),
            branch: None,
            base_commit: None,
            candidate_commit: None,
            after_blocked: false,
            through_commit: None,
        };
        if with_config {
            std::fs::write(
                dir.path().join("athena.toml"),
                include_str!("../../../athena.toml"),
            )
            .unwrap();
            std::fs::write(
                dir.path().join("defaults.toml"),
                include_str!("../../../defaults.toml"),
            )
            .unwrap();
        }
        let mut files = vec![NewFile::record(&AnyRecord::Outcome(Box::new(outcome)))];
        if let Some(v) = verification {
            files.push(NewFile::record(&AnyRecord::Verification(Box::new(v))));
        }
        if let Some(c) = candidate {
            files.push(NewFile::record(&AnyRecord::Candidate(Box::new(c))));
        }
        for i in invocations {
            files.push(NewFile::record(&AnyRecord::Invocation(Box::new(i))));
        }
        for file in &files {
            let path = dir.path().join(&file.path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, &file.bytes).unwrap();
        }
        git.run(["add", "-A"]).unwrap();
        git.run(["commit", "-q", "-m", "Record the job"]).unwrap();
        let driver = FakeAgentDriver::new(Box::new(|_| FakeTurn::output(json!({}))));
        let athena = Athena {
            git,
            state: StateDir::new(state.path().join("repo")),
            driver: std::sync::Arc::new(driver),
            capabilities: Vec::new(),
            build: Build {
                version: "0.1.0".into(),
                source_commit: "0".repeat(40),
                dirty: false,
            },
            athena_bin: "/bin/false".into(),
            nested: None,
            pinner: Box::new(CountingPinner::new(&"0".repeat(40))),
            jev: None,
        };
        (dir, state, athena)
    }

    /// A new, failed introspection record, as `introspect` starts one.
    fn blank_record() -> IntrospectionRecord {
        IntrospectionRecord {
            id: RecordId::parse("20261014-170100-1abc").unwrap(),
            at: "2026-10-14T17:31:00Z".parse().unwrap(),
            trigger: IntrospectionTrigger::Rejection,
            job: Some(JobId::parse(JOB).unwrap()),
            intervention: None,
            class_of_work: "code".into(),
            category: "rejected".into(),
            what_happened: None,
            failure_class: None,
            new_class: false,
            earlier_cases: Vec::new(),
            decisions_matched: Vec::new(),
            cause: None,
            other_causes: Vec::new(),
            open_hypotheses: Vec::new(),
            contradictions: Vec::new(),
            prevention_kind: None,
            prevention: None,
            proposed_request: None,
            evidence: None,
            status: IntrospectionStatus::Failed,
            failure: None,
            flags: Vec::new(),
            dropped_ids: Vec::new(),
            planning_stopped: false,
            from_jev: false,
            jev: None,
        }
    }

    #[test]
    fn feedback_dimensions_follow_the_fields_a_record_fills() {
        let mut full = blank_record();
        let other = RecordId::parse("20261014-170200-2abc").unwrap();
        full.what_happened = Some("the job was rejected".into());
        full.decisions_matched = vec!["D87".into()];
        full.earlier_cases = vec![other.clone()];
        full.failure_class = Some(other.clone());
        full.intervention = Some(other);
        full.cause = Some("a check was missing".into());
        full.prevention_kind = Some(PreventionKind::CodeCheck);
        full.proposed_request = Some("add the check".into());
        full.prevention = Some("a check before dispatch".into());
        full.evidence = Some(IntrospectionEvidence {
            model: "m".into(),
            cost_usd: 0.1,
            input_tokens: 1,
            output_tokens: 1,
        });
        assert_eq!(filled_feedback_dimensions(&full), FEEDBACK_DIMENSIONS);

        let mut sparse = blank_record();
        sparse.what_happened = Some("the job was rejected".into());
        assert_eq!(filled_feedback_dimensions(&sparse), vec!["observation"]);

        sparse.what_happened = Some("  ".into());
        assert!(filled_feedback_dimensions(&sparse).is_empty());
    }

    #[test]
    fn a_dimension_can_hold_several_items() {
        let mut rec = blank_record();
        rec.what_happened = Some("the job was rejected".into());
        rec.decisions_matched = vec!["D87".into(), "D88".into(), "D89".into()];
        rec.earlier_cases = vec![
            RecordId::parse("20261014-170200-2abc").unwrap(),
            RecordId::parse("20261014-170300-3abc").unwrap(),
        ];
        let counts = feedback_dimension_counts(&rec);
        let names: Vec<&str> = counts.iter().map(|(n, _)| *n).collect();
        assert_eq!(names, FEEDBACK_DIMENSIONS);
        let n: Vec<usize> = counts.iter().map(|(_, c)| *c).collect();
        assert_eq!(n, vec![1, 3, 2, 0, 0, 0, 0, 0, 0, 0]);
        assert!(n[1] > 1 && n[2] > 1);
    }

    fn boundary_answer(word: &str) -> Answer {
        Answer {
            what_happened: format!("The job was rejected after the {word} asked for a change."),
            failure_class: "new".into(),
            new_class: Some(NewClass {
                name: format!("The {word} is not told"),
                description: format!("Nothing tells the {word} what changed."),
            }),
            earlier_cases: Vec::new(),
            decisions_matched: Vec::new(),
            cause: format!("The {word}'s request was never read."),
            other_causes: Vec::new(),
            open_hypotheses: Vec::new(),
            contradictions: Vec::new(),
            prevention_kind: "code-check".into(),
            gate: None,
            prevention: format!("Add a check that reads what the {word} asked."),
            proposed_request: format!("Read the {word}'s request before the job starts."),
        }
    }

    #[test]
    fn an_introspection_with_a_boundary_word_is_written_without_it() {
        let word = ["oper", "ator"].concat();
        let (_dir, _state, athena) = athena_with(None);
        let config = athena_data::Config::parse(include_str!("../../../athena.toml")).unwrap();
        let redactor = athena.redactor(&config, None).unwrap();
        let answer = boundary_answer(&word);
        // The seed trips the admission scan, so the test would fail if nothing cleaned it.
        assert!(!crate::reading::scan_request_input(&answer.proposed_request).is_empty());

        let mut record = blank_record();
        let class = athena
            .apply_answer(
                &mut record,
                answer,
                &Records::default(),
                &[],
                &[],
                &[],
                &redactor,
                &crate::Quiet,
            )
            .expect("the answer names a new class");
        assert_eq!(
            record.status,
            IntrospectionStatus::Recorded,
            "{:?}",
            record.failure
        );
        let written = [
            record.what_happened.as_deref().unwrap(),
            record.cause.as_deref().unwrap(),
            record.prevention.as_deref().unwrap(),
            record.proposed_request.as_deref().unwrap(),
            &class.name,
            &class.description,
        ];
        for text in written {
            assert!(
                athena_context::briefs::boundary_scan(text).is_empty(),
                "{text}"
            );
            assert!(
                crate::reading::scan_request_input(text).is_empty(),
                "{text}"
            );
            assert!(text.contains("the person running Athena"), "{text}");
        }
        // The whole record, as it is committed, holds none either.
        let json = AnyRecord::Introspection(Box::new(record)).to_json();
        assert!(athena_context::briefs::boundary_scan(&json).is_empty());
    }

    fn apply_plain(answer: Answer) -> IntrospectionRecord {
        let (_dir, _state, athena) = athena_with(None);
        let config = athena_data::Config::parse(include_str!("../../../athena.toml")).unwrap();
        let redactor = athena.redactor(&config, None).unwrap();
        let mut record = blank_record();
        athena.apply_answer(
            &mut record,
            answer,
            &Records::default(),
            &[],
            &[],
            &[],
            &redactor,
            &crate::Quiet,
        );
        record
    }

    #[test]
    fn several_causes_hypotheses_and_contradictions_are_recorded() {
        let mut answer = boundary_answer("reviewer");
        answer.other_causes = vec![
            "No check reads the diff size.".into(),
            "The brief was vague.".into(),
        ];
        answer.open_hypotheses = vec!["The model may have run out of time.".into()];
        answer.contradictions = vec!["The same change passed on an earlier try.".into()];
        let record = apply_plain(answer);
        assert_eq!(
            record.status,
            IntrospectionStatus::Recorded,
            "{:?}",
            record.failure
        );
        assert_eq!(
            record.other_causes,
            ["No check reads the diff size.", "The brief was vague."]
        );
        assert_eq!(
            record.open_hypotheses,
            ["The model may have run out of time."]
        );
        assert_eq!(
            record.contradictions,
            ["The same change passed on an earlier try."]
        );
        assert_eq!(
            record.cause.as_deref(),
            Some("The reviewer's request was never read.")
        );
        assert!(record.validate().is_ok());
        let json = AnyRecord::Introspection(Box::new(record.clone())).to_json();
        assert_eq!(
            AnyRecord::parse("x", json.as_bytes()).unwrap(),
            AnyRecord::Introspection(Box::new(record))
        );

        // With nothing to list, the record holds empty lists and writes none of the keys.
        let control = apply_plain(boundary_answer("reviewer"));
        assert_eq!(control.status, IntrospectionStatus::Recorded);
        assert!(control.other_causes.is_empty() && control.open_hypotheses.is_empty());
        assert!(control.contradictions.is_empty());
        let json = AnyRecord::Introspection(Box::new(control)).to_json();
        assert!(!json.contains("other_causes") && !json.contains("contradictions"));
    }

    #[test]
    fn new_list_entries_are_reworded_blanks_dropped_and_lists_capped() {
        let word = ["oper", "ator"].concat();
        let mut answer = boundary_answer("reviewer");
        answer.other_causes = (0..7).map(|i| format!("Cause {i}.")).collect();
        answer.open_hypotheses = vec!["  ".into(), format!("The {word} may have waited.")];
        answer.contradictions = vec![format!("The {word} approved it.")];
        assert!(!crate::reading::scan_request_input(&answer.contradictions[0]).is_empty());
        let record = apply_plain(answer);
        assert_eq!(
            record.status,
            IntrospectionStatus::Recorded,
            "{:?}",
            record.failure
        );
        assert_eq!(record.other_causes.len(), INTROSPECTION_LIST_CAP);
        assert_eq!(record.open_hypotheses.len(), 1);
        assert_eq!(record.contradictions.len(), 1);
        for text in record.open_hypotheses.iter().chain(&record.contradictions) {
            assert!(
                athena_context::briefs::boundary_scan(text).is_empty(),
                "{text}"
            );
            assert!(
                crate::reading::scan_request_input(text).is_empty(),
                "{text}"
            );
            assert!(text.contains("the person running Athena"), "{text}");
        }
        assert!(record.validate().is_ok());
    }

    #[test]
    fn a_list_entry_that_cannot_be_cleaned_fails_the_answer() {
        let (_dir, _state, athena) = athena_with(None);
        let config = athena_data::Config::parse(include_str!("../../../athena.toml")).unwrap();
        let redactor = athena.redactor(&config, None).unwrap();
        let fresh = || -> Vec<String> {
            [
                "what",
                "cause",
                "prevention",
                "request",
                "another cause",
                "BAD entry",
            ]
            .iter()
            .map(|s| s.to_string())
            .collect()
        };
        let mut texts = fresh();
        let err = clean_texts(&mut texts, &redactor, |t| {
            if t.contains("BAD") {
                Err("cannot be reworded".into())
            } else {
                Ok(t.to_string())
            }
        })
        .unwrap_err();
        assert_eq!(err, "the answer could not be reworded: cannot be reworded");
        let mut texts = fresh();
        assert!(clean_texts(&mut texts, &redactor, |t| Ok(t.to_uppercase())).is_ok());
        assert_eq!(texts[4], "ANOTHER CAUSE");
    }

    #[test]
    fn the_schema_and_prompt_ask_for_the_three_lists() {
        let schema = answer_schema();
        for key in ["other_causes", "open_hypotheses", "contradictions"] {
            assert_eq!(schema["properties"][key]["type"], "array", "{key}");
            assert!(schema["required"].as_array().unwrap().contains(&json!(key)));
            assert!(SYSTEM_PROMPT.contains(key), "{key}");
        }
    }

    #[test]
    fn an_answer_without_the_three_lists_still_parses() {
        let answer: Answer = serde_json::from_value(json!({
            "what_happened": "w", "failure_class": "new", "new_class": null,
            "earlier_cases": [], "decisions_matched": [], "cause": "c",
            "prevention_kind": "default", "prevention": "p", "proposed_request": "r"
        }))
        .unwrap();
        assert!(answer.other_causes.is_empty() && answer.open_hypotheses.is_empty());
        assert!(answer.contradictions.is_empty());
    }

    fn gate(name: &str, ends: u32, disagreements: u32) -> GateCount {
        GateCount {
            gate: name.into(),
            ends,
            disagreements,
        }
    }

    /// Applies an answer of this kind and gate to a new record, with `test` overruled 5 of 5 times and `fmt`
    /// never overruled.
    fn apply_loosening(kind: &str, gate_name: Option<&str>) -> IntrospectionRecord {
        let (_dir, _state, athena) = athena_with(None);
        let config = athena_data::Config::parse(include_str!("../../../athena.toml")).unwrap();
        let redactor = athena.redactor(&config, None).unwrap();
        let mut answer = boundary_answer("reviewer");
        answer.prevention_kind = kind.into();
        answer.gate = gate_name.map(String::from);
        let mut record = blank_record();
        let gates = [gate("test", 5, 5), gate("fmt", 2, 0)];
        athena.apply_answer(
            &mut record,
            answer,
            &Records::default(),
            &[],
            &[],
            &gates,
            &redactor,
            &crate::Quiet,
        );
        record
    }

    #[test]
    fn a_relax_or_remove_answer_for_an_overruled_gate_is_recorded_with_the_gate_at_the_start() {
        for (kind, expected) in [
            ("relax", PreventionKind::Relax),
            ("remove", PreventionKind::Remove),
        ] {
            let record = apply_loosening(kind, Some("test"));
            assert_eq!(
                record.status,
                IntrospectionStatus::Recorded,
                "{kind}: {:?}",
                record.failure
            );
            assert_eq!(record.prevention_kind, Some(expected));
            let prevention = record.prevention.as_deref().unwrap();
            assert!(prevention.starts_with("[gate: test] "), "{prevention}");
            assert_eq!(
                crate::gate_counts::gate_of_prevention(prevention),
                Some("test")
            );
            // The record is one that the store accepts as written.
            let json = AnyRecord::Introspection(Box::new(record)).to_json();
            assert!(AnyRecord::parse("x", json.as_bytes()).is_ok());
        }
    }

    #[test]
    fn a_relax_answer_without_a_gate_with_a_disagreement_is_a_failed_record() {
        for (name, why) in [
            (Some("fmt"), "which no later try overruled"),
            (Some("lint"), "named no gate with counts"),
            (None, "named no gate with counts"),
            (Some("  "), "named no gate with counts"),
        ] {
            let record = apply_loosening("relax", name);
            assert_eq!(record.status, IntrospectionStatus::Failed, "{name:?}");
            let failure = record.failure.as_deref().unwrap();
            assert!(failure.contains(why), "{name:?}: {failure}");
            assert!(record.prevention.is_none() && record.prevention_kind.is_none());
        }
    }

    #[test]
    fn the_gate_of_an_answer_of_another_kind_is_ignored() {
        let record = apply_loosening("code-check", Some("nonsense"));
        assert_eq!(record.status, IntrospectionStatus::Recorded);
        assert!(!record.prevention.as_deref().unwrap().starts_with("[gate: "));
    }

    #[test]
    fn an_answer_with_no_gate_field_still_parses() {
        let answer: Answer = serde_json::from_value(json!({
            "what_happened": "w", "failure_class": "new", "new_class": null,
            "earlier_cases": [], "decisions_matched": [], "cause": "c",
            "prevention_kind": "default", "prevention": "p", "proposed_request": "r"
        }))
        .unwrap();
        assert_eq!(answer.gate, None);
    }

    #[test]
    fn the_system_prompt_lists_five_kinds_and_says_a_rule_or_check_can_be_wrong() {
        assert!(
            !SYSTEM_PROMPT.contains("(default, code-check or design-change)"),
            "the old three-kind phrase is gone"
        );
        for kind in PreventionKind::ALL {
            assert!(SYSTEM_PROMPT.contains(kind.as_str()), "{}", kind.as_str());
        }
        assert!(SYSTEM_PROMPT.contains("A rule or check can be wrong"));
        assert!(SYSTEM_PROMPT.contains("disagreements are 1 or more"));
        assert!(SYSTEM_PROMPT.contains("gate_counts"));
    }

    #[test]
    fn the_schema_lists_every_prevention_kind_and_a_required_nullable_gate() {
        let schema = answer_schema();
        let kinds: Vec<&str> = schema["properties"]["prevention_kind"]["enum"]
            .as_array()
            .unwrap()
            .iter()
            .map(|k| k.as_str().unwrap())
            .collect();
        assert_eq!(
            kinds,
            ["default", "code-check", "design-change", "relax", "remove"]
        );
        let all: Vec<&str> = PreventionKind::ALL.iter().map(|k| k.as_str()).collect();
        assert_eq!(kinds, all);
        assert!(
            schema["required"]
                .as_array()
                .unwrap()
                .contains(&json!("gate"))
        );
        assert_eq!(
            schema["properties"]["gate"]["type"],
            json!(["string", "null"])
        );
    }

    #[test]
    fn the_prompt_carries_each_gates_counts() {
        let event = Event {
            trigger: IntrospectionTrigger::Rejection,
            job: None,
            intervention: None,
            class_of_work: "code".into(),
            category: "rejected".into(),
            what: "w".into(),
            why: "y".into(),
            at: "2026-10-14T17:30:00Z".parse().unwrap(),
            planning_stopped: false,
        };
        let gates = [gate("test", 5, 5), gate("fmt", 2, 0)];
        let prompt = user_prompt(&event, &[], &[], &[], &gates);
        let value: serde_json::Value = serde_json::from_str(&prompt).unwrap();
        assert_eq!(
            value["gate_counts"],
            json!([
                { "gate": "test", "ends": 5, "disagreements": 5 },
                { "gate": "fmt", "ends": 2, "disagreements": 0 }
            ])
        );
        let none = user_prompt(&event, &[], &[], &[], &[]);
        let value: serde_json::Value = serde_json::from_str(&none).unwrap();
        assert_eq!(value["gate_counts"], json!([]));
    }

    // -------------------------------------------------------------------------------------------------
    // Relax and remove are not cases for a new default.

    const DEFAULTS: &str = "# header comment\nversion = 1\n\n[[default]]\nid = \"small\"\nstatement = \"Prefer one focused change.\"\napplies_to = [\"*\"]\nsource = \"user\"\n";

    fn put_record(root: &Path, record: &AnyRecord) {
        let path = root.join(record.canonical_path());
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, record.to_json()).unwrap();
    }

    fn put_class(root: &Path, class: &str, name: &str) {
        put_record(
            root,
            &AnyRecord::FailureClass(FailureClass {
                id: RecordId::parse(class).unwrap(),
                at: "2026-10-01T00:00:00Z".parse().unwrap(),
                name: name.into(),
                description: "A check ends jobs it should not.".into(),
                status: ClassStatus::Proposed,
                proposed_by: RecordId::parse("20261001-000000-1abc").unwrap(),
            }),
        );
    }

    /// A recorded introspection of `kind` in `class`, in job `job`, on day `job`.
    fn put_case(root: &Path, class: &str, kind: PreventionKind, job: u32) {
        let day = job;
        let mut record = blank_record();
        record.id = RecordId::parse(&format!("202610{day:02}-000000-1abc")).unwrap();
        record.at = format!("2026-10-{day:02}T00:00:00Z").parse().unwrap();
        record.job = Some(JobId::parse(&format!("202610{day:02}-000000-j{job:03}")).unwrap());
        record.what_happened = Some("The job was rejected.".into());
        record.failure_class = Some(RecordId::parse(class).unwrap());
        record.cause = Some("The check is stricter than the rule.".into());
        record.prevention_kind = Some(kind);
        record.prevention = Some("Change the check.".into());
        record.proposed_request = Some("Change the check.".into());
        record.status = IntrospectionStatus::Recorded;
        put_record(root, &AnyRecord::Introspection(Box::new(record)));
    }

    #[test]
    fn relax_and_remove_introspections_make_no_default_proposal() {
        const RELAX_CLASS: &str = "20261001-000000-c001";
        const REMOVE_CLASS: &str = "20261001-000000-c002";
        const DEFAULT_CLASS: &str = "20261001-000000-c003";
        let dir = tempfile::tempdir().unwrap();
        put_class(dir.path(), RELAX_CLASS, "A check is too strict");
        put_class(dir.path(), REMOVE_CLASS, "A check is not worth having");
        put_class(dir.path(), DEFAULT_CLASS, "A field has no reader");
        for job in [2, 3, 4] {
            put_case(dir.path(), RELAX_CLASS, PreventionKind::Relax, job);
        }
        for job in [5, 6, 7] {
            put_case(dir.path(), REMOVE_CLASS, PreventionKind::Remove, job);
        }
        let only_loosening = read_records(dir.path()).unwrap();
        assert!(
            only_loosening.cases.is_empty(),
            "{:?}",
            only_loosening.cases
        );
        assert!(only_loosening.case_interventions.is_empty());
        let mut n = 0;
        let generated = crate::proposals::generate(
            DEFAULTS,
            &only_loosening,
            &Starts::new(),
            "2026-10-20T00:00:00Z".parse().unwrap(),
            || {
                n += 1;
                RecordId::parse(&format!("20261020-0000{n:02}-1abc")).unwrap()
            },
        )
        .unwrap();
        assert!(generated.proposals.is_empty() && generated.refusals.is_empty());

        // The control: three default cases in another class do give one proposal.
        for job in [8, 9, 10] {
            put_case(dir.path(), DEFAULT_CLASS, PreventionKind::Default, job);
        }
        let with_default = read_records(dir.path()).unwrap();
        assert_eq!(with_default.cases.len(), 3);
        let generated = crate::proposals::generate(
            DEFAULTS,
            &with_default,
            &Starts::new(),
            "2026-10-20T00:00:00Z".parse().unwrap(),
            || RecordId::parse("20261020-000059-1abc").unwrap(),
        )
        .unwrap();
        assert_eq!(generated.proposals.len(), 1);
        assert_eq!(generated.proposals[0].failure_class.as_str(), DEFAULT_CLASS);
    }

    fn what_of(verification: Option<Verification>) -> String {
        let (_dir, _state, athena) = athena_with(verification);
        athena
            .event_of_job(&JobId::parse(JOB).unwrap())
            .unwrap()
            .unwrap()
            .what
    }

    #[test]
    fn an_event_carries_the_unmet_criterion_and_the_major_finding() {
        let what = what_of(Some(verification(
            vec![
                criterion("Tests call event_of_job itself", false),
                criterion("The changelog has an entry", true),
            ],
            vec![
                finding(
                    Severity::Major,
                    "No test reaches event_of_job",
                    Some("crates/athena-core/src/introspect.rs"),
                ),
                finding(Severity::Minor, "A small wording slip", None),
            ],
            vec![check("test", true, "all fine")],
            Verdict::Fail,
        )));
        assert!(what.starts_with(": verification failed"), "{what}");
        assert!(what.contains("Unmet acceptance criteria (1):"), "{what}");
        assert!(what.contains("- Tests call event_of_job itself"), "{what}");
        assert!(!what.contains("changelog has an entry"), "{what}");
        assert!(
            what.contains(
                "major: No test reaches event_of_job at crates/athena-core/src/introspect.rs"
            ),
            "{what}"
        );
        assert!(!what.contains("wording slip"), "{what}");
        assert!(!what.contains("must not be copied"), "{what}");
        assert!(!what.contains("Failed checks"), "{what}");
    }

    fn what_of_with(verification: Option<Verification>, candidate: Option<Candidate>) -> String {
        let (_dir, _state, athena) = athena_with_candidate(verification, candidate);
        athena
            .event_of_job(&JobId::parse(JOB).unwrap())
            .unwrap()
            .unwrap()
            .what
    }

    fn producer_report(entries: &[(&str, &str, &str)]) -> ProducerReport {
        ProducerReport {
            summary: String::new(),
            files: Vec::new(),
            checks_run: Vec::new(),
            criteria_check: entries
                .iter()
                .map(|(criterion, status, evidence)| ReportedCriterion {
                    criterion: (*criterion).into(),
                    status: (*status).into(),
                    evidence: (*evidence).into(),
                })
                .collect(),
            open_issues: Vec::new(),
            mistakes: Vec::new(),
            learnings: Vec::new(),
            desires: Vec::new(),
            no_change: None,
            revisions: Vec::new(),
        }
    }

    fn candidate_with(report: Option<ProducerReport>) -> Candidate {
        Candidate {
            job: JobId::parse(JOB).unwrap(),
            base_commit: "0".repeat(40),
            base_fingerprint: None,
            previous_job: None,
            candidate_commit: Some("1".repeat(40)),
            candidate_tree: None,
            changes: Vec::new(),
            fingerprint: None,
            violations: Vec::new(),
            producer_report: report,
        }
    }

    fn what_of_failed(candidate: Option<Candidate>) -> String {
        what_of_state(
            OutcomeState::Failed,
            "the producer made no change",
            candidate,
        )
    }

    fn what_of_state(state: OutcomeState, reason: &str, candidate: Option<Candidate>) -> String {
        let (_dir, _state, athena) = athena_with_outcome(state, reason, None, candidate, true);
        athena
            .event_of_job(&JobId::parse(JOB).unwrap())
            .unwrap()
            .unwrap()
            .what
    }

    fn no_change_report(summary: &str) -> ProducerReport {
        let mut report = producer_report(&[]);
        report.summary = summary.into();
        report.no_change = Some(athena_data::records::NoChange {
            kind: "blocked".into(),
            detail: "the base lacks the ledger schema that job 20261017-100000-abcd was to add"
                .into(),
        });
        report
    }

    fn denied_invocation(
        seq: u32,
        role: Role,
        denials: &[(&str, &str)],
    ) -> athena_data::records::Invocation {
        let mut i = crate::status::planning_cost_tests::invocation(
            &JobId::parse(JOB).unwrap(),
            seq,
            role,
            1.0,
        );
        i.policy_denials = denials
            .iter()
            .map(|(tool, detail)| athena_data::records::Denial {
                tool: (*tool).into(),
                detail: (*detail).into(),
            })
            .collect();
        i
    }

    fn what_with_invocations(
        state: OutcomeState,
        invocations: Vec<athena_data::records::Invocation>,
    ) -> String {
        let (_dir, _state, athena) = athena_with_invocations(
            state,
            "the producer made no change",
            None,
            Some(candidate_with(Some(no_change_report("Stopped")))),
            true,
            invocations,
        );
        athena
            .event_of_job(&JobId::parse(JOB).unwrap())
            .unwrap()
            .unwrap()
            .what
    }

    #[test]
    fn an_event_carries_the_policy_denials_of_producer_and_verifier_invocations() {
        let token = format!(
            "{}Zq8rT2vK9mW4xN7bP3cH6jL1sD5fG0aYuE2i",
            ["gh", "p_"].concat()
        );
        for state in [OutcomeState::Failed, OutcomeState::Rejected] {
            let what = what_with_invocations(
                state,
                vec![
                    denied_invocation(
                        1,
                        Role::Producer,
                        &[
                            ("Write", "output file /tmp/out.json blocked by the hook"),
                            ("Bash", &format!("export KEY={token}")),
                            ("Bash", &"z".repeat(3 * TEXT_CAP)),
                        ],
                    ),
                    denied_invocation(2, Role::Verifier, &[("Bash", "rm -rf target")]),
                    denied_invocation(3, Role::Reader, &[("Bash", "reader-only denial")]),
                    denied_invocation(4, Role::Producer, &[]),
                ],
            );
            assert!(what.contains("Policy denials"), "{what}");
            assert!(
                what.contains("- Write: output file /tmp/out.json blocked by the hook"),
                "{what}"
            );
            assert!(what.contains("- Bash: rm -rf target"), "{what}");
            assert!(what.contains("producer invocation 1 (3 denied)"), "{what}");
            assert!(!what.contains("reader-only denial"), "{what}");
            assert!(!what.contains(&token), "{what}");
            assert!(!what.contains(&"z".repeat(TEXT_CAP + 1)), "{what}");
            assert!(!what.contains("invocation 4"), "{what}");
        }
        let none = what_with_invocations(
            OutcomeState::Failed,
            vec![denied_invocation(1, Role::Producer, &[])],
        );
        assert!(!none.contains("Policy denials"), "{none}");
    }

    #[test]
    fn a_failed_job_event_carries_the_producers_stated_reason() {
        let mut report = no_change_report("Stopped: the base has no ledger schema");
        report.desires = vec!["a base that holds the ledger schema".into()];
        report.open_issues = std::iter::once("x".repeat(2000))
            .chain((2..=9).map(|n| format!("issue {n}")))
            .collect();
        let what = what_of_failed(Some(candidate_with(Some(report))));
        assert!(what.starts_with(": the producer made no change"), "{what}");
        assert!(
            what.contains(
                "the base lacks the ledger schema that job 20261017-100000-abcd was to add"
            ),
            "{what}"
        );
        assert!(what.contains("(blocked)"), "{what}");
        assert!(
            what.contains("Stopped: the base has no ledger schema"),
            "{what}"
        );
        assert!(
            what.contains("a base that holds the ledger schema"),
            "{what}"
        );
        assert!(
            what.contains(&format!("- {}...", "x".repeat(TEXT_CAP))),
            "{what}"
        );
        assert!(!what.contains(&"x".repeat(TEXT_CAP + 1)), "{what}");
        assert!(what.contains("issue 8"), "{what}");
        assert!(!what.contains("issue 9"), "{what}");
        assert!(what.contains("- (1 more not shown)"), "{what}");
        assert!(!what.contains("Failed checks"), "{what}");
    }

    #[test]
    fn the_report_text_in_an_event_is_redacted() {
        let token = format!(
            "{}Zq8rT2vK9mW4xN7bP3cH6jL1sD5fG0aYuE2i",
            ["gh", "p_"].concat()
        );
        let mut report = no_change_report(&format!("key {token}"));
        report.desires = vec![
            format!("use {token}"),
            format!("{} {token}", "y".repeat(390)),
        ];
        let what = what_of_failed(Some(candidate_with(Some(report))));
        assert!(what.contains("ledger schema"), "{what}");
        assert!(!what.contains(&token), "{what}");
        assert!(!what.contains(&token[..8]), "{what}");
        assert!(what.contains("[secret:github-pat]"), "{what}");
    }

    #[test]
    fn a_failed_job_without_a_report_keeps_the_old_text() {
        let old = ": the producer made no change";
        assert_eq!(what_of_failed(None), old);
        assert_eq!(what_of_failed(Some(candidate_with(None))), old);
        assert_eq!(
            what_of_failed(Some(candidate_with(Some(producer_report(&[]))))),
            old
        );
    }

    #[test]
    fn a_rejected_job_event_has_no_report_block() {
        let candidate = candidate_with(Some(no_change_report("Stopped early")));
        let what = what_of_state(
            OutcomeState::Rejected,
            "verification failed",
            Some(candidate),
        );
        assert_eq!(what, ": verification failed");
    }

    const C: &str = "Tests call event_of_job itself";

    fn failed_on_c() -> Verification {
        verification(
            vec![
                criterion(C, false),
                criterion("The changelog has an entry", true),
            ],
            vec![finding(
                Severity::Major,
                "No test reaches event_of_job",
                Some("crates/athena-core/src/introspect.rs"),
            )],
            Vec::new(),
            Verdict::Fail,
        )
    }

    #[test]
    fn an_unmet_criterion_shows_the_producers_pre_verdict_check() {
        for stored in [C, "[behavior] Tests call event_of_job itself."] {
            let report = producer_report(&[(stored, "met", "ran the new test and it passed")]);
            let what = what_of_with(Some(failed_on_c()), Some(candidate_with(Some(report))));
            assert!(what.contains("Unmet acceptance criteria (1):"), "{what}");
            assert!(
                what.contains(&format!("- {C}: the producer marked it met")),
                "{what}"
            );
            assert!(
                what.contains("its evidence: ran the new test and it passed"),
                "{what}"
            );
            assert!(
                what.contains(
                    "major: No test reaches event_of_job at crates/athena-core/src/introspect.rs"
                ),
                "{what}"
            );
            assert!(!what.contains("must not be copied"), "{what}");
            assert!(!what.contains("Failed checks"), "{what}");
            assert!(!what.contains(NO_PRE_VERDICT_CHECK), "{what}");
        }
    }

    #[test]
    fn an_unmet_criterion_with_no_pre_verdict_check_says_so() {
        let other = producer_report(&[("Something else", "met", "other evidence")]);
        for report in [Some(other), Some(producer_report(&[])), None] {
            let what = what_of_with(Some(failed_on_c()), Some(candidate_with(report)));
            assert!(what.contains(&format!("- {C}")), "{what}");
            assert!(what.contains(NO_PRE_VERDICT_CHECK), "{what}");
            assert!(!what.contains("other evidence"), "{what}");
            assert!(!what.contains("the producer marked it"), "{what}");
        }
    }

    #[test]
    fn a_job_without_a_candidate_says_no_pre_verdict_check_was_recorded() {
        let what = what_of(Some(failed_on_c()));
        assert!(what.contains(NO_PRE_VERDICT_CHECK), "{what}");
        assert!(what.contains("Unmet acceptance criteria (1):"), "{what}");
        assert!(what.contains(&format!("- {C}")), "{what}");
        assert!(
            what.contains(
                "major: No test reaches event_of_job at crates/athena-core/src/introspect.rs"
            ),
            "{what}"
        );
        assert!(!what.contains("Failed checks"), "{what}");
        let with_check = what_of(Some(verification(
            vec![criterion(C, false)],
            Vec::new(),
            vec![check("test", false, "thread panicked")],
            Verdict::Fail,
        )));
        assert!(with_check.contains(NO_PRE_VERDICT_CHECK), "{with_check}");
        assert!(with_check.contains("Failed checks"), "{with_check}");
        assert!(
            with_check.contains("- test: thread panicked"),
            "{with_check}"
        );
    }

    #[test]
    fn the_producers_pre_verdict_evidence_is_capped() {
        let texts: Vec<String> = (0..11).map(|i| format!("Criterion number {i}")).collect();
        let long = "e".repeat(3 * TEXT_CAP);
        let entries: Vec<(&str, &str, &str)> = texts
            .iter()
            .map(|t| (t.as_str(), "met", long.as_str()))
            .collect();
        let report = producer_report(&entries);
        let v = verification(
            texts.iter().map(|t| criterion(t, false)).collect(),
            Vec::new(),
            Vec::new(),
            Verdict::Fail,
        );
        let what = what_of_with(Some(v), Some(candidate_with(Some(report))));
        assert!(!what.contains(&"e".repeat(TEXT_CAP + 1)), "{what}");
        assert_eq!(what.matches("the producer marked it").count(), DETAIL_CAP);
    }

    #[test]
    fn a_failed_check_is_listed_apart_and_is_not_an_unmet_criterion() {
        let what = what_of(Some(verification(
            vec![criterion("The tests pass", true)],
            Vec::new(),
            vec![
                check("fmt", true, "clean"),
                check("test", false, "thread panicked: assertion failed"),
            ],
            Verdict::Fail,
        )));
        assert!(what.contains("Failed checks"), "{what}");
        assert!(
            what.contains("- test: thread panicked: assertion failed"),
            "{what}"
        );
        assert!(!what.contains("Unmet acceptance criteria"), "{what}");
        assert!(!what.contains("fmt"), "{what}");
    }

    #[test]
    fn a_pre_existing_failed_check_is_not_listed_as_a_cause() {
        let mut old = check("fmt", false, "already broken");
        old.note = Some(athena_data::records::PRE_EXISTING_NOTE.to_string());
        let what = what_of(Some(verification(
            vec![criterion("The tests pass", false)],
            Vec::new(),
            vec![old, check("test", false, "thread panicked")],
            Verdict::Fail,
        )));
        assert!(what.contains("- test: thread panicked"), "{what}");
        assert!(!what.contains("already broken"), "{what}");
    }

    #[test]
    fn a_job_without_verification_or_without_failures_keeps_the_old_what() {
        assert_eq!(what_of(None), ": verification failed");
        let passing = verification(
            vec![criterion("Fine", true)],
            Vec::new(),
            vec![check("test", true, "ok")],
            Verdict::Pass,
        );
        assert_eq!(what_of(Some(passing)), ": verification failed");
    }

    #[test]
    fn a_failed_verdict_without_details_says_so() {
        let what = what_of(Some(verification(
            Vec::new(),
            vec![finding(Severity::Nit, "style", None)],
            Vec::new(),
            Verdict::Fail,
        )));
        assert!(what.contains("lists no unmet criterion"), "{what}");
    }

    #[test]
    fn counts_and_text_are_capped() {
        let long = "x".repeat(TEXT_CAP * 3);
        let criteria = (0..DETAIL_CAP + 3)
            .map(|n| criterion(&format!("criterion {n} {long}"), false))
            .collect();
        let tail = format!("{}END", "y".repeat(TAIL_CAP * 3));
        let what = what_of(Some(verification(
            criteria,
            Vec::new(),
            vec![check("test", false, &tail)],
            Verdict::Fail,
        )));
        assert!(what.contains("- (3 more not shown)"), "{what}");
        assert!(!what.contains(&"x".repeat(TEXT_CAP + 1)), "{what}");
        assert!(what.contains("yEND"), "{what}");
        assert!(!what.contains(&"y".repeat(TAIL_CAP + 1)), "{what}");
    }

    #[test]
    fn a_failed_check_names_its_failed_tests_and_panic_without_cleanup_lines() {
        let tail = "test result: FAILED. 1 passed; 1 failed\n\nfailures:\n\n---- widget::breaks stdout ----\n\
thread 'widget::breaks' panicked at src/widget.rs:7:9:\nassertion failed: left == right\n\n\
failures:\n    widget::breaks\n\nPost job cleanup.\n[command]/usr/bin/git version\n\
##[warning]Node.js 20 actions are deprecated.";
        let mut failing = check("test", false, tail);
        failing.failed_tests = vec!["widget::breaks".into(), "widget::other".into()];
        let what = what_of(Some(verification(
            Vec::new(),
            Vec::new(),
            vec![failing],
            Verdict::Fail,
        )));
        assert!(what.contains("widget::breaks"), "{what}");
        assert!(what.contains("widget::other"), "{what}");
        assert!(what.contains("panicked at src/widget.rs:7:9"), "{what}");
        assert!(what.contains("assertion failed: left == right"), "{what}");
        assert!(!what.contains("Post job cleanup"), "{what}");
        assert!(!what.contains("Node.js 20"), "{what}");
        assert!(!what.contains("/usr/bin/git"), "{what}");
    }

    #[test]
    fn a_failed_check_without_failed_tests_still_shows_its_clipped_tail() {
        let tail = format!("{}plain end", "z".repeat(TAIL_CAP * 2));
        let what = what_of(Some(verification(
            Vec::new(),
            Vec::new(),
            vec![check("build", false, &tail)],
            Verdict::Fail,
        )));
        assert!(what.contains("plain end"), "{what}");
        assert!(!what.contains("failed tests:"), "{what}");
        assert!(!what.contains(&"z".repeat(TAIL_CAP + 1)), "{what}");
    }

    #[test]
    fn normalising_ignores_case_punctuation_and_spacing() {
        assert_eq!(normalise("The  job FAILED, twice."), "the job failed twice");
        assert_eq!(normalise("  "), "");
    }

    #[test]
    fn decisions_are_matched_only_by_evidence_after_the_decision_started() {
        let mut records = Records::default();
        records.landed.insert("20261001-000000-aaaa".into());
        records.landed.insert("20261001-000000-bbbb".into());
        for (id, at, job) in [
            (
                "20261001-000000-i001",
                "2026-10-01T00:00:00Z",
                "20261001-000000-aaaa",
            ),
            (
                "20261001-000100-i002",
                "2026-10-01T00:01:00Z",
                "20261001-000000-bbbb",
            ),
        ] {
            records.interventions.push(InterventionRow {
                id: id.into(),
                at: at.into(),
                class_of_work: "code".into(),
                category: InterventionCategory::DidWorkThemselves,
                job: Some(job.into()),
            });
        }
        let mut starts = Starts::new();
        starts.insert("D87".into(), "2026-09-30T00:00:00Z".parse().unwrap());
        assert_eq!(
            decisions_matched(&records, &starts, "20261001-000000-i001"),
            ["D87"]
        );
        // The decision started after the evidence: no match.
        starts.insert("D87".into(), "2026-10-02T00:00:00Z".parse().unwrap());
        assert!(decisions_matched(&records, &starts, "20261001-000000-i001").is_empty());
    }

    // -------------------------------------------------------------------------------------------------
    // A class kept against the record's own contradictions: asked again once, flagged, and left out of counts.

    const RWRH: &str = "20261017-075355-rwrh";
    const RWRH_NAME: &str = "A failing repo check blocks every criterion";
    const FIVE_RPP: &str = "20261016-161510-5rpp";
    const FIVE_RPP_NAME: &str = "Untracked long run killed by container reclaim";
    /// The first contradiction of introspection 20261220-171014-0nm0, which names the class it chose.
    const WEAK_0NM0: &str = "The registry class 20261017-075355-rwrh is about a failing repo check that blocks all criteria with no baseline. Here no check failed and the verifier judged the criteria individually, so the fit is weak. Only the earlier case 20261219-115856-m2x7 resembles this event, and that case also sits in this class.";
    /// The second contradiction of the same introspection: no wording of a weak fit.
    const NOT_WEAK_0NM0: &str = "The producer reported 9 passing tests in the critique_ledger test file, which points against a wholly untested job. The failure is limited to the non-array `entry` case.";

    fn class_row(id: &str, name: &str) -> ClassRow {
        ClassRow {
            id: id.into(),
            name: name.into(),
            description: "d".into(),
        }
    }

    /// The answer of introspection 20261220-171014-0nm0 in shape, in `class`, with these contradictions.
    fn weak_fit_answer(class: &str, contradictions: &[&str]) -> serde_json::Value {
        json!({
            "what_happened": "The retry of the critique ledger job was rejected at the final verdict with two unmet criteria.",
            "failure_class": class,
            "new_class": null,
            "earlier_cases": [],
            "decisions_matched": [],
            "cause": "Nothing ties a criterion's named case to a test that exercises it, so the producer reports it met on proxy evidence.",
            "other_causes": [],
            "open_hypotheses": [],
            "contradictions": contradictions,
            "prevention_kind": "code-check",
            "gate": null,
            "prevention": "Add a code check before the verifier that runs each named test on the base tree and on the final tree.",
            "proposed_request": "Retry the job and add a test that fails without the fix.",
        })
    }

    fn weak_fit_new_class_answer(contradictions: &[&str]) -> serde_json::Value {
        let mut answer = weak_fit_answer("new", contradictions);
        answer["new_class"] = json!({
            "name": "Proxy evidence stands for a named case",
            "description": "A criterion is reported met on evidence that does not exercise the named case."
        });
        answer
    }

    /// A turn with this answer, which cost `cost` and used `input` and `output` tokens.
    fn weak_fit_turn(answer: serde_json::Value, cost: f64, input: u64, output: u64) -> FakeTurn {
        let mut turn = FakeTurn::output(answer);
        turn.cost_usd = cost;
        turn.usage = athena_agent::Usage {
            input,
            output,
            ..athena_agent::Usage::default()
        };
        turn
    }

    /// What one `introspect` call left behind.
    struct WeakFitRun {
        record: IntrospectionRecord,
        /// The user prompt of each model call, in order.
        prompts: Vec<String>,
        /// The record and the classes as committed.
        stored: IntrospectionRecord,
        classes: Vec<FailureClass>,
        _dirs: (tempfile::TempDir, tempfile::TempDir),
    }

    fn weak_fit_event() -> Event {
        Event {
            trigger: IntrospectionTrigger::Rejection,
            job: Some(JobId::parse(JOB).unwrap()),
            intervention: None,
            class_of_work: "code".into(),
            category: "rejected".into(),
            what: "The job was rejected at the final verdict.".into(),
            why: "the job ended rejected".into(),
            at: "2026-10-14T17:30:00Z".parse().unwrap(),
            planning_stopped: false,
        }
    }

    /// A repository with a committed registry of two classes, driven by `driver`, and one introspection of
    /// a rejected job.
    fn weak_fit_run_with(
        driver: impl FnOnce(
            std::sync::Arc<std::sync::Mutex<Vec<String>>>,
        ) -> std::sync::Arc<dyn athena_agent::AgentDriver>,
    ) -> WeakFitRun {
        let (dir, state, mut athena) = athena_with_outcome(
            OutcomeState::Rejected,
            "verification failed",
            None,
            None,
            true,
        );
        put_class(dir.path(), RWRH, RWRH_NAME);
        put_class(dir.path(), FIVE_RPP, FIVE_RPP_NAME);
        athena.git.run(["add", "-A"]).unwrap();
        athena
            .git
            .run(["commit", "-q", "-m", "Add the classes"])
            .unwrap();
        let prompts = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        athena.driver = driver(prompts.clone());
        let record = athena.introspect(weak_fit_event(), &crate::Quiet).unwrap();
        let known = GitRecords::current(&athena.git, &athena.head().unwrap()).unwrap();
        let stored = known
            .introspections
            .iter()
            .find(|i| i.id == record.id)
            .expect("the record is committed")
            .clone();
        let prompts = prompts.lock().unwrap().clone();
        WeakFitRun {
            record,
            prompts,
            stored,
            classes: known.classes.clone(),
            _dirs: (dir, state),
        }
    }

    /// As [`weak_fit_run_with`], playing `turns` in order (the last one repeats).
    fn weak_fit_run(turns: Vec<FakeTurn>) -> WeakFitRun {
        weak_fit_run_with(move |prompts| {
            let count = std::sync::atomic::AtomicUsize::new(0);
            std::sync::Arc::new(FakeAgentDriver::new(Box::new(move |spec| {
                let n = count.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                prompts.lock().unwrap().push(spec.user_prompt.clone());
                turns[n.min(turns.len() - 1)].clone()
            })))
        })
    }

    #[test]
    fn weak_fit_class_is_asked_again_with_the_contradiction_and_flagged_when_kept() {
        let answer = weak_fit_answer(RWRH, &[WEAK_0NM0, NOT_WEAK_0NM0]);
        let run = weak_fit_run(vec![
            weak_fit_turn(answer.clone(), 0.10, 100, 10),
            weak_fit_turn(answer, 0.05, 50, 5),
        ]);
        assert_eq!(run.prompts.len(), 2, "the class question is asked twice");
        assert!(
            run.prompts[1].contains("so the fit is weak"),
            "{}",
            run.prompts[1]
        );
        assert!(run.prompts[1].contains("recheck"));
        assert!(
            !run.prompts[0].contains("recheck"),
            "the first prompt is unchanged"
        );
        for record in [&run.record, &run.stored] {
            assert_eq!(record.status, IntrospectionStatus::Recorded);
            assert_eq!(record.failure_class.as_ref().unwrap().as_str(), RWRH);
            assert!(!record.new_class);
            assert_eq!(record.flags, [WEAK_FIT_FLAG]);
            let evidence = record.evidence.as_ref().unwrap();
            assert!((evidence.cost_usd - 0.15).abs() < 1e-9, "{evidence:?}");
            assert_eq!(evidence.input_tokens, 150);
            assert_eq!(evidence.output_tokens, 15);
        }
    }

    #[test]
    fn weak_fit_second_answer_moves_to_another_class_is_not_flagged() {
        let run = weak_fit_run(vec![
            weak_fit_turn(weak_fit_answer(RWRH, &[WEAK_0NM0]), 0.10, 100, 10),
            weak_fit_turn(weak_fit_answer(FIVE_RPP, &[]), 0.05, 50, 5),
        ]);
        assert_eq!(run.prompts.len(), 2);
        for record in [&run.record, &run.stored] {
            assert_eq!(record.status, IntrospectionStatus::Recorded);
            assert_eq!(record.failure_class.as_ref().unwrap().as_str(), FIVE_RPP);
            assert!(record.flags.is_empty(), "{:?}", record.flags);
            assert!(
                record.contradictions.is_empty(),
                "the second answer is kept"
            );
            let evidence = record.evidence.as_ref().unwrap();
            assert!((evidence.cost_usd - 0.15).abs() < 1e-9, "{evidence:?}");
            assert_eq!(evidence.input_tokens, 150);
        }
    }

    #[test]
    fn weak_fit_second_answer_names_a_new_class_is_not_flagged() {
        let run = weak_fit_run(vec![
            weak_fit_turn(weak_fit_answer(RWRH, &[WEAK_0NM0]), 0.10, 100, 10),
            weak_fit_turn(weak_fit_new_class_answer(&[]), 0.05, 50, 5),
        ]);
        assert_eq!(run.prompts.len(), 2);
        for record in [&run.record, &run.stored] {
            assert_eq!(record.status, IntrospectionStatus::Recorded);
            assert!(record.new_class);
            assert_ne!(record.failure_class.as_ref().unwrap().as_str(), RWRH);
            assert!(record.flags.is_empty(), "{:?}", record.flags);
        }
        let new = run.stored.failure_class.as_ref().unwrap();
        assert!(
            run.classes
                .iter()
                .any(|c| &c.id == new && c.name == "Proxy evidence stands for a named case"),
            "the new class is committed with the record"
        );
    }

    /// One call, a kept class and no flag, for a first answer with these contradictions.
    fn weak_fit_makes_one_call(contradictions: &[&str]) {
        let run = weak_fit_run(vec![weak_fit_turn(
            weak_fit_answer(RWRH, contradictions),
            0.10,
            100,
            10,
        )]);
        assert_eq!(run.prompts.len(), 1, "{contradictions:?}");
        assert_eq!(run.stored.status, IntrospectionStatus::Recorded);
        assert_eq!(run.stored.failure_class.as_ref().unwrap().as_str(), RWRH);
        assert!(run.stored.flags.is_empty(), "{:?}", run.stored.flags);
        assert!(!run.prompts[0].contains("recheck"));
        assert_eq!(run.stored.evidence.as_ref().unwrap().input_tokens, 100);
    }

    #[test]
    fn weak_fit_absent_makes_one_call_and_no_flag() {
        weak_fit_makes_one_call(&[NOT_WEAK_0NM0]);
        weak_fit_makes_one_call(&[]);
    }

    #[test]
    fn weak_fit_phrase_beside_a_new_class_answer_makes_one_call() {
        let run = weak_fit_run(vec![weak_fit_turn(
            weak_fit_new_class_answer(&[WEAK_0NM0]),
            0.10,
            100,
            10,
        )]);
        assert_eq!(run.prompts.len(), 1);
        assert!(run.stored.new_class);
        assert!(run.stored.flags.is_empty());
    }

    #[test]
    fn weak_fit_phrase_about_another_class_makes_one_call() {
        weak_fit_makes_one_call(&[
            "The registry class 20261016-161510-5rpp does not fit this event.",
        ]);
    }

    #[test]
    fn weak_fit_phrase_about_another_class_by_name_makes_one_call() {
        weak_fit_makes_one_call(&[
            "The untracked long run killed by container reclaim class does not fit this event.",
        ]);
    }

    #[test]
    fn weak_fit_phrases_match_the_december_wordings() {
        let rows = [
            class_row(RWRH, RWRH_NAME),
            class_row(FIVE_RPP, FIVE_RPP_NAME),
            class_row(
                "20261213-192934-fgdy",
                "Producer ends on invalid structured output",
            ),
            class_row(
                "20261216-124835-870b",
                "Planner ends on invalid structured output",
            ),
            class_row("20261217-095536-3st6", "Drain re-exec refuses to start"),
        ];
        let id = |s: &str| RecordId::parse(s).unwrap();
        let matches = |text: &str, chosen: &str| -> bool {
            !weak_fit_contradictions(&[text.to_string()], &id(chosen), &rows).is_empty()
        };
        // Wordings of a weak fit that name the chosen class, or no class.
        assert!(matches(WEAK_0NM0, RWRH));
        // x3m7 (chosen 5rpp) and mckt name no registry class.
        assert!(matches(
            "The assigned class is about untracked background runs killed by a container reclaim, but this event never says the cause was a reclaim. It could instead fit the class for time-limited foreground calls, so the match is uncertain.",
            FIVE_RPP
        ));
        assert!(matches(
            "The earlier cases with the same hand-filed pattern are all about relaying the owner's chat messages. This event is about Athena's own review output and a PR, so it does not fit that class well.",
            RWRH
        ));
        assert!(matches("This does not fit.", RWRH));
        assert!(matches("THE FIT IS WEAK here.", RWRH));
        assert!(matches("The Fit Is Weak.", RWRH));
        // A phrase beside the chosen class's registry name, or beside both classes.
        assert!(matches(
            "The a failing repo check blocks every criterion class fits poorly.",
            RWRH
        ));
        assert!(matches(
            "Class rwrh and class 5rpp: the fit is weak for both.",
            RWRH
        ));
        // A phrase about another registry class only, by id, by abbreviation or by name, is about that class.
        assert!(!matches(
            "The registry class 20261016-161510-5rpp does not fit.",
            RWRH
        ));
        assert!(!matches(
            "The earlier cases in the registry class 5rpp are container-restart kills. This event was not a container restart, so that class does not fit even though the same drain was restarted by hand.",
            "20261217-095536-3st6"
        ));
        assert!(!matches("Class 5rpp, does not fit.", RWRH));
        assert!(!matches(
            "The registry class 20261213-192934-fgdy covers the same error, but it is defined for the producer, not the planner, so it does not fit this planning-stage event.",
            "20261216-124835-870b"
        ));
        assert!(!matches(
            "The untracked long run killed by container reclaim class does not fit.",
            RWRH
        ));
        assert!(!matches(
            "THE UNTRACKED LONG RUN KILLED BY CONTAINER RECLAIM class does not fit.",
            RWRH
        ));
        // No wording of a weak fit.
        assert!(!matches(NOT_WEAK_0NM0, RWRH));
        assert!(!matches("The evidence is weak.", RWRH));
        assert!(!matches("The result is uncertain.", RWRH));
        assert!(!matches(
            "The producer marked the criterion met with passing tests, but the tests pin the real h23t shape as accepted, which is the opposite of what the criterion asks for.",
            RWRH
        ));
        assert!(weak_fit_contradictions(&[], &id(RWRH), &rows).is_empty());
        // The matching ones come back, and only those.
        let both = [WEAK_0NM0.to_string(), NOT_WEAK_0NM0.to_string()];
        assert_eq!(
            weak_fit_contradictions(&both, &id(RWRH), &rows),
            [WEAK_0NM0]
        );
    }

    /// The second call fails in some way; the first answer stands, flagged twice, and nothing is retried.
    fn weak_fit_failed_reask(second: FakeTurn, spent: (f64, u64)) {
        let run = weak_fit_run(vec![
            weak_fit_turn(weak_fit_answer(RWRH, &[WEAK_0NM0]), 0.10, 100, 10),
            second,
        ]);
        assert_eq!(run.prompts.len(), 2, "one extra call and never a third");
        for record in [&run.record, &run.stored] {
            assert_eq!(record.status, IntrospectionStatus::Recorded);
            assert_eq!(record.failure_class.as_ref().unwrap().as_str(), RWRH);
            assert_eq!(record.flags, [WEAK_FIT_FLAG, REASK_FAILED_FLAG]);
            assert!(record.failure.is_none());
            assert!(record.cause.as_deref().unwrap().starts_with("Nothing ties"));
            let evidence = record.evidence.as_ref().unwrap();
            let (cost, input) = spent;
            assert!((evidence.cost_usd - cost).abs() < 1e-9, "{evidence:?}");
            assert_eq!(evidence.input_tokens, input);
        }
    }

    #[test]
    fn weak_fit_failed_reask_keeps_the_first_answer_and_flags_it_unparseable() {
        weak_fit_failed_reask(
            weak_fit_turn(json!({ "bogus": 1 }), 0.05, 50, 5),
            (0.15, 150),
        );
    }

    #[test]
    fn weak_fit_failed_reask_keeps_the_first_answer_and_flags_it_timed_out() {
        let mut turn = weak_fit_turn(json!({}), 0.05, 50, 5);
        turn.outcome = athena_data::records::InvocationOutcome::TimedOut;
        turn.structured = None;
        turn.detail = Some("the deadline passed".into());
        // The fake reports no cost for a call that did not succeed; its tokens are still counted.
        weak_fit_failed_reask(turn, (0.10, 150));
    }

    #[test]
    fn weak_fit_failed_reask_keeps_the_first_answer_and_flags_it_no_answer() {
        let mut turn = weak_fit_turn(json!({}), 0.05, 50, 5);
        turn.structured = None;
        weak_fit_failed_reask(turn, (0.15, 150));
    }

    #[test]
    fn weak_fit_failed_reask_keeps_the_first_answer_and_flags_it_rejected_answer() {
        let mut empty_cause = weak_fit_answer(RWRH, &[]);
        empty_cause["cause"] = json!("  ");
        weak_fit_failed_reask(weak_fit_turn(empty_cause, 0.05, 50, 5), (0.15, 150));
    }

    /// A driver that plays the first call from a fake and refuses every later one as the kill switch does.
    struct StopsAfterFirst {
        first: FakeAgentDriver,
        calls: std::sync::atomic::AtomicUsize,
    }

    impl athena_agent::AgentDriver for StopsAfterFirst {
        fn info(&self) -> athena_data::records::DriverInfo {
            self.first.info()
        }

        fn invoke(
            &self,
            spec: &AgentInvocation,
            sink: &mut dyn athena_agent::UsageSink,
        ) -> Result<athena_agent::AgentOutput, athena_agent::DriverError> {
            if self.calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst) == 0 {
                self.first.invoke(spec, sink)
            } else {
                Err(athena_agent::DriverError::Stopped)
            }
        }
    }

    #[test]
    fn weak_fit_failed_reask_keeps_the_first_answer_and_flags_it_stopped() {
        let run = weak_fit_run_with(|prompts| {
            let first = weak_fit_turn(weak_fit_answer(RWRH, &[WEAK_0NM0]), 0.10, 100, 10);
            std::sync::Arc::new(StopsAfterFirst {
                first: FakeAgentDriver::new(Box::new(move |spec| {
                    prompts.lock().unwrap().push(spec.user_prompt.clone());
                    first.clone()
                })),
                calls: std::sync::atomic::AtomicUsize::new(0),
            })
        });
        assert_eq!(
            run.prompts.len(),
            1,
            "the stopped call never reached the fake"
        );
        for record in [&run.record, &run.stored] {
            assert_eq!(record.status, IntrospectionStatus::Recorded);
            assert_eq!(record.failure_class.as_ref().unwrap().as_str(), RWRH);
            assert_eq!(record.flags, [WEAK_FIT_FLAG, REASK_FAILED_FLAG]);
            let evidence = record.evidence.as_ref().unwrap();
            assert!((evidence.cost_usd - 0.10).abs() < 1e-9, "{evidence:?}");
        }
    }

    /// A recorded introspection of `class` about job number `job`, flagged as a weak fit when `flagged`.
    fn weak_fit_case(class: &str, job: u32, flagged: bool) -> IntrospectionRecord {
        let mut record = blank_record();
        record.id = RecordId::parse(&format!("202610{job:02}-000000-1abc")).unwrap();
        record.at = format!("2026-10-{job:02}T00:00:00Z").parse().unwrap();
        record.job = Some(JobId::parse(&format!("202610{job:02}-000000-j{job:03}")).unwrap());
        record.what_happened = Some("The job was rejected.".into());
        record.failure_class = Some(RecordId::parse(class).unwrap());
        record.cause = Some("The check is stricter than the rule.".into());
        record.prevention_kind = Some(PreventionKind::CodeCheck);
        record.prevention = Some("Change the check.".into());
        record.proposed_request = Some("Change the check.".into());
        record.status = IntrospectionStatus::Recorded;
        if flagged {
            record.flags = vec![WEAK_FIT_FLAG.into()];
        }
        record
    }

    /// As [`weak_fit_case`], written under `root`; returns its id.
    fn put_weak_fit_case(root: &Path, class: &str, job: u32, flagged: bool) -> RecordId {
        let record = weak_fit_case(class, job, flagged);
        let id = record.id.clone();
        put_record(root, &AnyRecord::Introspection(Box::new(record)));
        id
    }

    /// A label for `of`, the `n`th second of 2026-10-31, from `by`, naming `class`.
    fn weak_fit_class_label(
        n: u32,
        of: &RecordId,
        class: Option<&str>,
        by: athena_data::records::Labeler,
    ) -> ClassLabel {
        use athena_data::records::{EvidenceKind, LabelBasis, Labeler};
        ClassLabel {
            id: RecordId::parse(&format!("20261031-0000{n:02}-1abc")).unwrap(),
            at: format!("2026-10-31T00:00:{n:02}Z").parse().unwrap(),
            introspection: of.clone(),
            class: class.map(|c| RecordId::parse(c).unwrap()),
            labeled_by: by,
            is_repeat: None,
            note: None,
            basis: if by == Labeler::Evidence {
                vec![LabelBasis {
                    kind: EvidenceKind::SameCauseFindings,
                    records: vec![of.to_string()],
                    detail: "the findings name the same cause".into(),
                }]
            } else {
                Vec::new()
            },
        }
    }

    #[test]
    fn weak_fit_read_records_leaves_out_an_unconfirmed_case() {
        use athena_data::records::Labeler;
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        put_class(root, RWRH, RWRH_NAME);
        put_class(root, FIVE_RPP, FIVE_RPP_NAME);
        let plain = put_weak_fit_case(root, RWRH, 2, false);
        let flagged = put_weak_fit_case(root, RWRH, 3, true);
        let ids = |root: &Path| -> Vec<String> {
            read_records(root)
                .unwrap()
                .cases
                .into_iter()
                .map(|c| c.id)
                .collect()
        };
        assert_eq!(ids(root), [plain.to_string()]);
        // An evidence label carries the record's own class without judging it.
        put_record(
            root,
            &AnyRecord::ClassLabel(weak_fit_class_label(
                1,
                &flagged,
                Some(RWRH),
                Labeler::Evidence,
            )),
        );
        assert_eq!(ids(root), [plain.to_string()]);
        // A person's label for the record's own class confirms it.
        put_record(
            root,
            &AnyRecord::ClassLabel(weak_fit_class_label(
                2,
                &flagged,
                Some(RWRH),
                Labeler::Person,
            )),
        );
        assert_eq!(ids(root), [plain.to_string(), flagged.to_string()]);
        // A later person's label for another class takes it out again.
        put_record(
            root,
            &AnyRecord::ClassLabel(weak_fit_class_label(
                3,
                &flagged,
                Some(FIVE_RPP),
                Labeler::Person,
            )),
        );
        assert_eq!(ids(root), [plain.to_string()]);
        // A file that is not a readable class label never fails the read.
        let bad = root.join("records/class-labels/2026-10");
        std::fs::write(bad.join("garbage.json"), "{ not json").unwrap();
        put_class(root, "20261001-000000-c009", "Not a label");
        std::fs::copy(
            root.join(
                AnyRecord::FailureClass(FailureClass {
                    id: RecordId::parse("20261001-000000-c009").unwrap(),
                    at: "2026-10-01T00:00:00Z".parse().unwrap(),
                    name: "Not a label".into(),
                    description: "d".into(),
                    status: ClassStatus::Proposed,
                    proposed_by: RecordId::parse("20261001-000000-1abc").unwrap(),
                })
                .canonical_path(),
            ),
            bad.join("wrong-type.json"),
        )
        .unwrap();
        assert_eq!(ids(root), [plain.to_string()]);
    }

    #[test]
    fn weak_fit_counted_class_summaries_leave_out_an_unconfirmed_case() {
        use athena_data::records::Labeler;
        let class = FailureClass {
            id: RecordId::parse(RWRH).unwrap(),
            at: "2026-10-01T00:00:00Z".parse().unwrap(),
            name: RWRH_NAME.into(),
            description: "d".into(),
            status: ClassStatus::Proposed,
            proposed_by: RecordId::parse("20261001-000000-1abc").unwrap(),
        };
        let mut records = crate::store::Records {
            classes: vec![class],
            introspections: vec![weak_fit_case(RWRH, 2, false), weak_fit_case(RWRH, 3, true)],
            ..crate::store::Records::default()
        };
        let counts = |records: &crate::store::Records| -> (usize, usize) {
            let summaries = counted_class_summaries(records);
            assert_eq!(summaries.len(), 1);
            (summaries[0].cases, summaries[0].jobs)
        };
        assert_eq!(counts(&records), (1, 1), "the flagged case is left out");
        // The unfiltered input counts both, so the filter is what leaves it out.
        let unfiltered =
            athena_context::briefs::class_summaries(&records.introspections, &records.classes);
        assert_eq!((unfiltered[0].cases, unfiltered[0].jobs), (2, 2));
        // A judgement label for the record's own class brings it back.
        let flagged = records.introspections[1].id.clone();
        records.class_labels = vec![weak_fit_class_label(
            1,
            &flagged,
            Some(RWRH),
            Labeler::Evidence,
        )];
        assert_eq!(
            counts(&records),
            (1, 1),
            "an evidence label does not confirm"
        );
        records.class_labels = vec![weak_fit_class_label(
            1,
            &flagged,
            Some(RWRH),
            Labeler::StrongerModel,
        )];
        assert_eq!(counts(&records), (2, 2));
    }
}
