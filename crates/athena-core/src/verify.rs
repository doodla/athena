//! The final verdict, and the type that alone can land (design §6.3, §7.2; M7, M16).
//!
//! The core computes the final verdict. It passes only if the agent says pass, every criterion is met, no
//! finding is a blocker or major, and every check passed or was already failing on the base commit. Each `behavior` criterion must cite at least one
//! command, and every cited command must be one the core saw run, either as a whole command or
//! as one whole simple command inside a chained or piped one; otherwise the criterion counts as unmet, with a
//! finding that says so (D43, D63). A cited command is seen if the verifier ran it, or Athena ran and
//! recorded it on the same candidate tree and it passed; a failed record, or one made on another tree, does
//! not count (D115).
//!
//! [`Verified`] has private fields and is constructed only here, only for a pass, so `land()` cannot be
//! called with anything unverified.

use crate::reading::REPLAY_HOLD_PERCENT;
use athena_context::outputs::{SeverityOutput, VerdictOutput, VerdictValue, misread_explanation};
use athena_data::records::{
    Baseline, CheckRun, Criterion, CriterionKind, CriterionResult, Demonstration, ExcusedTest,
    Finding, FindingSource, PRE_EXISTING_NOTE, Replay, Severity, Verdict, Verification,
};

/// A candidate that passed verification: the only input landing accepts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Verified {
    base: String,
    candidate: String,
    fingerprint: String,
}

impl Verified {
    pub fn base(&self) -> &str {
        &self.base
    }
    pub fn candidate(&self) -> &str {
        &self.candidate
    }
    pub fn fingerprint(&self) -> &str {
        &self.fingerprint
    }

    /// Rebuilds the value from a committed verification that passed, for retrying a blocked landing.
    /// `fingerprint_now` is the candidate's fingerprint recomputed from git; it must equal the recorded one.
    pub fn from_record(
        verification: &Verification,
        base: &str,
        fingerprint_now: &str,
    ) -> Option<Verified> {
        (verification.final_verdict == Verdict::Pass
            && verification.verified_fingerprint == fingerprint_now)
            .then(|| Verified {
                base: base.to_string(),
                candidate: verification.candidate_commit.clone(),
                fingerprint: fingerprint_now.to_string(),
            })
    }
}

/// One recorded check as the verifier sees it: the command, the conclusion, and the note (or the test count).
///
/// A failed check whose result was reused from a CI run also carries the failing tests, the failing units
/// and the end of the log, read from the CI log when the check was recorded, so the verifier runs only those
/// tests. A check Athena ran itself shows none of that: its brief line is as it always was.
pub fn check_result_view(r: &CheckRun) -> athena_context::briefs::CheckResultView {
    use crate::checks::FAILING_UNITS_PREFIX;
    let mut view = athena_context::briefs::CheckResultView {
        name: r.name.clone(),
        command: r.command.join(" "),
        passed: r.passed,
        detail: match (r.tests_ran, &r.note) {
            (_, Some(note)) => note.clone(),
            (Some(n), None) => format!("{n} tests ran"),
            (None, None) => String::new(),
        },
        ..Default::default()
    };
    if r.reused && !r.passed {
        view.failed_tests = r.failed_tests.clone();
        let (header, rest) = match r.output_tail.split_once('\n') {
            Some((first, rest)) if first.starts_with(FAILING_UNITS_PREFIX) => (first, rest),
            _ => ("", r.output_tail.as_str()),
        };
        view.failing_units = header
            .strip_prefix(FAILING_UNITS_PREFIX)
            .unwrap_or_default()
            .to_string();
        view.output_tail = rest.to_string();
    }
    view
}

/// The line Athena writes into the verifier's input about a reused check result: where it came from, the
/// SHA it is for, and each check's conclusion. The verifier never fetches the result itself; it gets this
/// text only when the record's SHA equals the candidate's, and nothing otherwise.
pub fn reuse_statement(record: &crate::ci_result::CiRecord, candidate_sha: &str) -> Option<String> {
    if record.sha != candidate_sha {
        return None;
    }
    let origin = match (&record.source, &record.run_address) {
        (crate::ci_result::Source::Ci, Some(address)) => format!("the CI run {address}"),
        (crate::ci_result::Source::Ci, None) => "a CI run".to_string(),
        (crate::ci_result::Source::Local, _) => "Athena's local run".to_string(),
    };
    let steps: Vec<String> = record
        .steps
        .iter()
        .map(|s| format!("{} {}", s.name, s.conclusion))
        .collect();
    Some(format!(
        "Check results for {candidate_sha} come from {origin} ({:.0}s): {}.",
        record.duration_s,
        steps.join(", ")
    ))
}

fn severity(s: SeverityOutput) -> Severity {
    match s {
        SeverityOutput::Blocker => Severity::Blocker,
        SeverityOutput::Major => Severity::Major,
        SeverityOutput::Minor => Severity::Minor,
        SeverityOutput::Nit => Severity::Nit,
    }
}

/// The parts of a verification the verdict decides.
#[derive(Debug, Clone, PartialEq)]
pub struct Judgment {
    pub criteria: Vec<CriterionResult>,
    pub findings: Vec<Finding>,
    pub agent_verdict: Option<Verdict>,
    pub final_verdict: Verdict,
    pub reasons: Vec<String>,
}

/// Why the verifier gave no verdict.
///
/// The root cause this type guards against: a verifier killed at its deadline was recorded as the generic
/// `verifier_failure` string in `run/verification.rs`, and `judge` failed the verdict on it exactly as it does
/// for a judged failure, so criteria were rejected that nobody had judged. A timeout is its own variant: the
/// core reruns it once, and a second timeout leaves the criteria unjudged. Neither variant ever yields a pass.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VerifierFailure {
    /// The verifier could not run, errored, returned nothing usable, or the system could not keep its
    /// snapshot still or its budget ran out. The detail is the cause.
    Incomplete(String),
    /// The verifier was stopped at its deadline. The criteria were not judged. The detail is the cause.
    TimedOut(String),
}

/// The start of the reason `judge` records for a verifier that timed out; the CLI keys off it.
pub const UNJUDGED_REASON_PREFIX: &str = "the verifier timed out, so the criteria are unjudged";

/// What the verdict is computed from.
#[derive(Debug)]
pub struct VerdictInputs<'a> {
    pub criteria: &'a [Criterion],
    pub checks: &'a [CheckRun],
    /// The verifier's structured output, if it produced one.
    pub output: Option<&'a VerdictOutput>,
    /// The commands the core saw the verifier run. A cited command is seen if it is here, or if Athena ran
    /// and recorded it in `checks` on the same candidate tree and it passed; failed or other-tree records
    /// do not count (D43, D115). On a docs-only change (see `changed_paths`) a check Athena skipped by the
    /// docs-only path rule (note `not run: every changed path matches skip_when_only ...`) also counts as
    /// seen, as does a check reused from a green CI run.
    pub commands_run: &'a [String],
    /// The paths the candidate changes. The change is docs-only when the list is not empty and every path
    /// matches `docs/` or `*.md` (by `checks::path_matches`, the matcher the skip rule uses); only then does
    /// a check skipped by the docs-only path rule count as seen. An empty list is not docs-only.
    pub changed_paths: &'a [String],
    /// The tree being judged. With `checks_tree`, decides whether `checks` count as seen commands.
    pub candidate_tree: Option<&'a str>,
    /// The tree Athena ran `checks` on, or `None` when it ran none. A recorded check counts as a seen
    /// command only if this equals `candidate_tree` and the check passed with exit code 0 (D115).
    pub checks_tree: Option<&'a str>,
    /// Set when the verifier changed its snapshot. The core discarded that verdict and reran verification;
    /// the fault is the system's, so it is recorded and never counted against the work.
    pub system_fault: Option<String>,
    /// Set when the verifier did not complete, or timed out and left the criteria unjudged.
    pub verifier_failure: Option<VerifierFailure>,
    /// `docs/design/requirements-map.md` at the base, if the file exists there.
    pub map_base: Option<&'a str>,
    /// The same file at the candidate, if it exists there.
    pub map_candidate: Option<&'a str>,
    /// The checks on the base commit, if a usable baseline for this job's base exists. A check that failed
    /// there and fails again is pre-existing and does not fail the verdict.
    pub baseline: Option<&'a Baseline>,
    /// The replay of the newest accepted readings through the candidate's reading rules. A held replay is a
    /// blocker: the candidate newly refuses too many readings the base accepted.
    pub replay: Option<&'a Replay>,
}

/// True when `check` failed now and the baseline shows the same check failing on the base commit, with no
/// failing test the base did not also fail.
///
/// The root cause this guards against: the baseline once kept one pass/fail bit per check name, so a check
/// that failed on the base excused every failure in it, including a new, different failing test. When both
/// runs name their failing tests ([`CheckRun::failed_tests`]), every failing test now must also have failed on
/// the base, or the check is the job's own failure. When either side names none (a timeout, a build error, a
/// check that is not a plain `cargo test`, a reused result whose log named no test, an older record) the
/// check-name rule stands. A reused red CI check whose log named failing tests is compared test by test like a
/// local one; its names carry an entry in parentheses (`test (shard 2) (log not read)`) when a shard's log was
/// unread, listed nothing, or did not finish, and no base has such a name, so a partly read set of shards is
/// never excused by the tests that were listed. A failure that is not in the baseline is the job's own
/// to answer for; [`failure_path_finding`] only shows which tracked files its output cites and whether the job
/// changed them.
///
/// A check is also excused when every one of its failing tests is in the baseline's failing list for the
/// check or in the check's own [`CheckRun::excused_tests`] (D222). The second source is what a bounded re-run
/// of the newly failing tests on the base commit found failing there, so a test that fails intermittently on
/// the base does not count against the job even when the one baseline run passed it. This clause needs named
/// failing tests, so it never excuses a check by its name alone, and it only adds excusals.
pub fn is_pre_existing(check: &CheckRun, baseline: Option<&Baseline>) -> bool {
    if check.passed {
        return false;
    }
    if !check.failed_tests.is_empty() {
        let before = baseline.map_or(&[][..], |b| b.failed_tests_before(&check.name));
        if check
            .failed_tests
            .iter()
            .all(|t| before.contains(t) || is_excused(check, t))
        {
            return true;
        }
    }
    let Some(base) = baseline.filter(|b| b.failed_before(&check.name)) else {
        return false;
    };
    let before = base.failed_tests_before(&check.name);
    before.is_empty()
        || check.failed_tests.is_empty()
        || check.failed_tests.iter().all(|t| before.contains(t))
}

/// True when `test` is among the check's excused tests.
fn is_excused(check: &CheckRun, test: &str) -> bool {
    check.excused_tests.iter().any(|e| e.test == test)
}

/// The failing tests of `check` split into those the base did not fail (newly failing) and those it also
/// failed or that the check excuses (already failing on the base). Each list keeps the order of
/// `check.failed_tests`.
pub fn failure_split(check: &CheckRun, baseline: Option<&Baseline>) -> (Vec<String>, Vec<String>) {
    let before = baseline.map_or(&[][..], |b| b.failed_tests_before(&check.name));
    check
        .failed_tests
        .iter()
        .cloned()
        .partition(|t| !before.contains(t) && !is_excused(check, t))
}

/// Why a test is excused when the baseline run on the base commit also failed it.
pub const EXCUSED_BY_BASELINE: &str = "also failed in the baseline run on the base commit";

/// Records, on each failed check, the failing tests the baseline also failed, each as an excused test with
/// [`EXCUSED_BY_BASELINE`]. A test already excused keeps its reason, so this is safe to call twice and never
/// replaces a re-run reason. A check that passed is left alone.
pub fn record_excused(checks: &mut [CheckRun], baseline: Option<&Baseline>) {
    let Some(base) = baseline else {
        return;
    };
    for check in checks.iter_mut().filter(|c| !c.passed) {
        let before = base.failed_tests_before(&check.name);
        let add: Vec<ExcusedTest> = check
            .failed_tests
            .iter()
            .filter(|t| before.contains(t) && !is_excused(check, t))
            .map(|t| ExcusedTest {
                test: t.clone(),
                reason: EXCUSED_BY_BASELINE.to_string(),
            })
            .collect();
        check.excused_tests.extend(add);
    }
}

/// True when `check` failed but was marked as not counting against the job (see [`mark_pre_existing`]): its
/// note starts with [`PRE_EXISTING_NOTE`]. A retry reads this to treat such a check as not failed.
pub fn is_excused_failure(check: &CheckRun) -> bool {
    !check.passed
        && check
            .note
            .as_deref()
            .is_some_and(|n| n.starts_with(PRE_EXISTING_NOTE))
}

/// Prefixes the note of each pre-existing failed check with [`PRE_EXISTING_NOTE`], so the record shows
/// which failures were already on the base. Safe to call twice.
pub fn mark_pre_existing(checks: &mut [CheckRun], baseline: Option<&Baseline>) {
    for check in checks.iter_mut() {
        if !is_pre_existing(check, baseline) {
            continue;
        }
        match &check.note {
            Some(note) if note.starts_with(PRE_EXISTING_NOTE) => {}
            Some(note) => check.note = Some(format!("{PRE_EXISTING_NOTE}; {note}")),
            None => check.note = Some(PRE_EXISTING_NOTE.to_string()),
        }
    }
}

/// What a system fault's finding starts with.
pub const SYSTEM_FAULT_PREFIX: &str = "System fault";

/// The requirements map, relative to the repository root.
pub const MAP_PATH: &str = "docs/design/requirements-map.md";

/// The map rows as `(ID, covered)`, in order. A row is a table line whose first cell looks like an ID
/// (`A9-1`); it is covered when the first words of its last cell are `Covered`. Same rule as the strategy
/// view's parser in the CLI, which core cannot call.
fn map_rows(text: &str) -> Vec<(&str, bool)> {
    text.lines()
        .filter_map(|line| {
            let inner = line.trim().strip_prefix('|')?;
            let first = inner.split('|').next().unwrap_or("").trim();
            let is_id = first.starts_with(|c: char| c.is_ascii_uppercase())
                && first.contains('-')
                && first.ends_with(|c: char| c.is_ascii_digit())
                && first.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
            if !is_id {
                return None;
            }
            let last = inner
                .trim_end()
                .trim_end_matches('|')
                .rsplit('|')
                .next()
                .unwrap_or("")
                .trim();
            Some((first, last.starts_with("Covered")))
        })
        .collect()
}

/// The IDs of rows that are Covered in the candidate's map but were not Covered at the base: moved to
/// Covered, or added already Covered. A job may not mark its own requirement rows covered.
fn rows_newly_covered(base: Option<&str>, candidate: Option<&str>) -> Vec<String> {
    let Some(candidate) = candidate else {
        return Vec::new();
    };
    let before = map_rows(base.unwrap_or(""));
    map_rows(candidate)
        .into_iter()
        .filter(|(id, covered)| {
            *covered
                && !before
                    .iter()
                    .any(|(old, was_covered)| old == id && *was_covered)
        })
        .map(|(id, _)| id.to_string())
        .collect()
}

fn athena_finding(severity: Severity, summary: String, evidence: String) -> Finding {
    Finding {
        severity,
        summary,
        evidence,
        location: None,
        source: FindingSource::Athena,
    }
}

/// Splits a command line into its whole simple commands on `&&`, `||`, `;`, `|`, and newlines, never inside
/// quotes. A lone `&` (as in `2>&1`) is not a separator, and a trailing `2>&1` is dropped. Whitespace outside
/// quotes is trimmed and collapsed.
fn simple_commands(line: &str) -> Vec<String> {
    let chars: Vec<char> = line.chars().collect();
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    let mut i = 0;
    let mut flush = |cur: &mut String| {
        let piece = cur.trim();
        // Merging stderr into stdout changes no argument, so `cmd 2>&1` and `cmd` are the same command.
        let piece = piece
            .strip_suffix(" 2>&1")
            .map_or(piece, |rest| rest.trim_end());
        if !piece.is_empty() {
            out.push(piece.to_string());
        }
        cur.clear();
    };
    while i < chars.len() {
        let c = chars[i];
        match quote {
            Some(q) => {
                cur.push(c);
                if c == '\\' && q == '"' && i + 1 < chars.len() {
                    i += 1;
                    cur.push(chars[i]);
                } else if c == q {
                    quote = None;
                }
            }
            None => match c {
                '\'' | '"' => {
                    quote = Some(c);
                    cur.push(c);
                }
                '\\' if i + 1 < chars.len() => {
                    cur.push(c);
                    i += 1;
                    cur.push(chars[i]);
                }
                ';' | '\n' | '|' => {
                    if c == '|' && chars.get(i + 1) == Some(&'|') {
                        i += 1;
                    }
                    flush(&mut cur);
                }
                '&' if chars.get(i + 1) == Some(&'&') => {
                    i += 1;
                    flush(&mut cur);
                }
                c if c.is_whitespace() => {
                    if !cur.is_empty() && !cur.ends_with(' ') {
                        cur.push(' ');
                    }
                }
                _ => cur.push(c),
            },
        }
        i += 1;
    }
    flush(&mut cur);
    out
}

/// The start of the note Athena records when it skips a check because every changed path matches the check's
/// `skip_when_only` patterns (`checks::skip_note`). A test builds the note with `skip_note`, so a change in
/// its wording fails that test.
const SKIP_NOTE_PREFIX: &str = "not run: every changed path matches skip_when_only";

/// The patterns that make a change docs-only: everything under `docs/`, and any `*.md` file. They are the
/// patterns routing's prose kinds skip fmt and clippy on.
const DOCS_ONLY_PATTERNS: [&str; 2] = ["docs/", "*.md"];

/// True when the change touches only docs: the list is not empty and every path matches `docs/` or `*.md`
/// by `checks::path_matches`, the matcher the skip rule uses. An empty list (an unknown change) is not
/// docs-only, so nothing extra counts as seen.
fn docs_only(paths: &[String]) -> bool {
    !paths.is_empty()
        && paths.iter().all(|p| {
            DOCS_ONLY_PATTERNS
                .iter()
                .any(|pat| crate::checks::path_matches(pat, p))
        })
}

/// True for a record of a check Athena skipped by the docs-only path rule: it passed, carries no exit code,
/// was not reused from CI, is not a revert run, and its note is the `skip_when_only` note. Any other skip
/// (CI not green, a nested-run placeholder) is not.
fn skipped_for_docs_only(check: &CheckRun) -> bool {
    check.passed
        && check.exit_code.is_none()
        && !check.reused
        && check.revert_for.is_empty()
        && check
            .note
            .as_deref()
            .is_some_and(|n| n.starts_with(SKIP_NOTE_PREFIX))
}

/// Computes the final verdict.
///
/// A cited command is seen running when the core saw the verifier run it, or Athena recorded it in `checks`
/// on the judged tree and it passed with exit code 0 or was reused from a green CI run. On a docs-only
/// change (every changed path matches `docs/` or `*.md`, see [`VerdictInputs::changed_paths`]) a check
/// Athena skipped by the docs-only path rule also counts as seen: it had nothing to run on that change.
pub fn judge(inputs: &VerdictInputs<'_>) -> Judgment {
    let mut findings = Vec::new();
    let mut reasons = Vec::new();
    let mut ran: Vec<String> = inputs
        .commands_run
        .iter()
        .flat_map(|c| simple_commands(c))
        .collect();
    // Athena's own passing record for this very tree counts as a command run (D115). So does a passing
    // record reused from a green CI run for the candidate commit: it has no exit code but is marked
    // `reused`. Skipped checks and nested-run placeholders carry no exit code and are not reused, so they
    // do not count, with one exception: on a docs-only change (see `docs_only`) a check Athena skipped
    // because of the docs-only path rule (`skip_when_only`) counts as seen. The paths are checked here as
    // well as the note, so a skipped record on a change that touches code never counts.
    //
    // A recorded revert run (a planned "fails without the fix" demonstration) is not counted here: it ran on
    // a copy with the fix reverted, and it counts only for the criteria it demonstrates (see `revert_runs`).
    let mut revert_runs: Vec<&CheckRun> = Vec::new();
    if inputs.candidate_tree.is_some() && inputs.candidate_tree == inputs.checks_tree {
        let docs_change = docs_only(inputs.changed_paths);
        for check in inputs.checks.iter().filter(|c| {
            c.passed
                && (c.exit_code == Some(0)
                    || (c.reused && c.exit_code.is_none())
                    || (docs_change && skipped_for_docs_only(c)))
        }) {
            if !check.revert_for.is_empty() {
                continue;
            }
            ran.extend(simple_commands(&check.command.join(" ")));
        }
        revert_runs.extend(
            inputs
                .checks
                .iter()
                .filter(|c| !c.revert_for.is_empty() && c.exit_code.is_some()),
        );
    }

    let blocking_checks = |c: &&CheckRun| !c.passed && !is_pre_existing(c, inputs.baseline);
    for check in inputs.checks.iter().filter(blocking_checks) {
        reasons.push(format!("check {} failed", check.name));
        // The check already fails the verdict; this finding only shows which failures are the job's own, so
        // it is Minor and a failure is not counted twice.
        if !check.failed_tests.is_empty() {
            let (new, already) = failure_split(check, inputs.baseline);
            let mut parts = vec![format!("newly failing: {}", new.join(", "))];
            if !already.is_empty() {
                parts.push(format!(
                    "already failing on the base: {}",
                    already.join(", ")
                ));
            }
            findings.push(athena_finding(
                Severity::Minor,
                format!(
                    "Check {}: {} test(s) newly failing, {} already failing on the base",
                    check.name,
                    new.len(),
                    already.len()
                ),
                parts.join("; "),
            ));
        }
    }
    // A test a check does not count against the job (D222) is named with its reason. Minor: it never blocks,
    // and it shows a reader which failures the verdict ignored, so an always-excused test is noticed.
    for check in inputs.checks.iter().filter(|c| !c.excused_tests.is_empty()) {
        let evidence = check
            .excused_tests
            .iter()
            .map(|e| format!("{}: {}", e.test, e.reason))
            .collect::<Vec<_>>()
            .join("; ");
        findings.push(athena_finding(
            Severity::Minor,
            format!(
                "Check {}: {} failing test(s) excused, not counted against the job",
                check.name,
                check.excused_tests.len()
            ),
            evidence,
        ));
    }
    match &inputs.verifier_failure {
        Some(VerifierFailure::Incomplete(failure)) => {
            reasons.push(format!("the verifier did not complete: {failure}"));
        }
        Some(VerifierFailure::TimedOut(failure)) => {
            reasons.push(format!("{UNJUDGED_REASON_PREFIX}: {failure}"));
        }
        None => {}
    }
    let unjudged = matches!(inputs.verifier_failure, Some(VerifierFailure::TimedOut(_)));
    if let Some(change) = &inputs.system_fault {
        findings.push(athena_finding(
            Severity::Minor,
            format!("{SYSTEM_FAULT_PREFIX}: the verifier changed its snapshot; its verdict was discarded and verification reran"),
            change.clone(),
        ));
    }

    for id in rows_newly_covered(inputs.map_base, inputs.map_candidate) {
        reasons.push(format!("the change marked requirement row {id} Covered"));
        findings.push(athena_finding(
            Severity::Major,
            format!("The change marked requirement row {id} Covered; a job may not mark its own rows covered"),
            format!("{id} is Covered in docs/design/requirements-map.md at the candidate and was not Covered at the base"),
        ));
    }

    if let Some(replay) = inputs.replay.filter(|r| r.held) {
        let list: Vec<String> = replay
            .newly_refused
            .iter()
            .map(|r| format!("{}: {}", r.job, r.reason))
            .collect();
        reasons.push(format!(
            "the change newly refuses {} of {} replayed accepted readings",
            replay.newly_refused.len(),
            replay.total
        ));
        findings.push(athena_finding(
            Severity::Blocker,
            format!(
                "The change newly refuses {} of {} accepted readings the base accepted ({})",
                replay.newly_refused.len(),
                replay.total,
                replay
                    .newly_refused
                    .iter()
                    .map(|r| r.job.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            format!(
                "more than {REPLAY_HOLD_PERCENT}% of the newest {} accepted readings are refused by the candidate and accepted by the base, more than the share the criteria declare (plus 5 points) or, when they declare none or declare one above 25% without a reason, more than that limit: {}",
                replay.total,
                list.join("; ")
            ),
        ));
    }

    let mut criteria = Vec::new();
    for (i, criterion) in inputs.criteria.iter().enumerate() {
        let given = inputs.output.and_then(|o| o.criteria.get(i));
        let Some(given) = given else {
            criteria.push(CriterionResult {
                criterion: criterion.text.clone(),
                kind: criterion.kind,
                met: false,
                evidence: if unjudged {
                    "unjudged: the verifier timed out before it assessed this criterion".into()
                } else {
                    "the verifier did not assess this criterion".into()
                },
                commands: Vec::new(),
                commands_verified: false,
            });
            if inputs.output.is_some() {
                findings.push(athena_finding(
                    Severity::Major,
                    format!("Criterion {} was not assessed", i + 1),
                    criterion.text.clone(),
                ));
            }
            continue;
        };
        let commands: Vec<String> = given
            .commands
            .iter()
            .map(|c| c.trim().to_string())
            .collect();
        // A recorded revert run counts as seen running, by its command or its record name, only for the
        // criteria it demonstrates. It must have finished (an exit code, any value: the verifier judges the
        // result) and be from the candidate tree (`revert_runs` is empty otherwise). Its `passed` is always
        // true, so it never blocks the verdict.
        let number = (i + 1) as u32;
        let revert_seen = |piece: &String| {
            revert_runs.iter().any(|r| {
                r.revert_for.contains(&number)
                    && (r.name == *piece || simple_commands(&r.command.join(" ")).contains(piece))
            })
        };
        let unseen: Vec<&String> = commands
            .iter()
            .filter(|c| {
                let pieces = simple_commands(c);
                pieces.is_empty() || !pieces.iter().all(|p| ran.contains(p) || revert_seen(p))
            })
            .collect();
        let commands_verified = match criterion.kind {
            CriterionKind::Behavior => !commands.is_empty() && unseen.is_empty(),
            CriterionKind::Content => unseen.is_empty(),
        };
        let mut met = given.met;
        if criterion.kind == CriterionKind::Behavior && !commands_verified {
            met = false;
            let evidence = if commands.is_empty() {
                "it cites no command".to_string()
            } else {
                format!(
                    "cited but not seen running: {}",
                    unseen
                        .iter()
                        .map(|c| format!("`{c}`"))
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            };
            findings.push(athena_finding(
                Severity::Major,
                format!("Behavior criterion {} is unmet: its evidence must cite commands that ran (D43)", i + 1),
                evidence,
            ));
        }
        criteria.push(CriterionResult {
            criterion: criterion.text.clone(),
            kind: criterion.kind,
            met,
            evidence: given.evidence.clone(),
            commands,
            commands_verified,
        });
    }

    if let Some(output) = inputs.output {
        for f in &output.findings {
            findings.push(Finding {
                severity: severity(f.severity),
                summary: f.summary.clone(),
                evidence: f.evidence.clone(),
                location: f.location.clone(),
                source: FindingSource::Verifier,
            });
        }
        // The boolean decides; the reason text only explains it and never decides.
        if output.request_misread {
            reasons.push("the reading misread the request".into());
            findings.push(athena_finding(
                Severity::Major,
                "The reading does not match the request, so passing criteria do not show the request was met".into(),
                misread_explanation(output.request_misread_reason.as_deref()),
            ));
        }
    } else if inputs.verifier_failure.is_none() {
        reasons.push("the verifier returned no verdict".into());
    }

    let agent_verdict = inputs.output.map(|o| {
        if o.verdict == VerdictValue::Pass {
            Verdict::Pass
        } else {
            Verdict::Fail
        }
    });
    if agent_verdict == Some(Verdict::Fail) {
        reasons.push("the verifier's verdict is fail".into());
    }
    let unmet = criteria.iter().filter(|c| !c.met).count();
    if unmet > 0 && inputs.output.is_some() {
        reasons.push(format!("{unmet} of {} criteria unmet", criteria.len()));
    }
    let serious = findings
        .iter()
        .filter(|f| matches!(f.severity, Severity::Blocker | Severity::Major))
        .count();
    if serious > 0 {
        reasons.push(format!("{serious} blocker or major finding(s)"));
    }
    let pass = agent_verdict == Some(Verdict::Pass)
        && unmet == 0
        && serious == 0
        && inputs.checks.iter().filter(blocking_checks).count() == 0
        && inputs.verifier_failure.is_none();
    Judgment {
        criteria,
        findings,
        agent_verdict,
        final_verdict: if pass { Verdict::Pass } else { Verdict::Fail },
        reasons,
    }
}

/// The most paths one failing check's finding lists.
const MAX_CITED_PATHS: usize = 10;

/// The most distinct path-shaped tokens read from one failing check's output.
const MAX_CITED_TOKENS: usize = 400;

/// The tracked files a failing check's output cites, split by whether the job changed them.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct FailurePaths {
    /// Cited files the job changed.
    pub touched: Vec<String>,
    /// Cited files the job did not change.
    pub untouched: Vec<String>,
    /// Cited names that match several tracked files; none of them is called touched or untouched.
    pub ambiguous: Vec<String>,
}

impl FailurePaths {
    fn is_empty(&self) -> bool {
        self.touched.is_empty() && self.untouched.is_empty() && self.ambiguous.is_empty()
    }
}

/// The tracked files a failed check's output cites, split by whether the job changed them.
///
/// The root cause this serves: the check stage kept a baseline of the failures on the base commit but had no
/// mapping from the file paths a failing test reports to the paths the job changed, so a failure from a
/// concurrent config or test change read the same as the job's own. `tree_paths` is every file tracked at the
/// base or the candidate; a token counts only when it names one of them, so test names, durations, URLs and
/// build targets drop out. A token resolves by exact match first; one with a `/` may then match by suffix, and
/// several matches make it ambiguous. The lists keep the order of first appearance and hold at most
/// [`MAX_CITED_PATHS`] paths in all. A passed check, an empty `changed_paths` (unknown) or an empty
/// `tree_paths` (unreadable) gives an empty result.
pub fn failure_paths(
    check: &CheckRun,
    changed_paths: &[String],
    tree_paths: &[String],
) -> FailurePaths {
    let mut found = FailurePaths::default();
    if check.passed || changed_paths.is_empty() || tree_paths.is_empty() {
        return found;
    }
    let tracked: std::collections::HashSet<&str> = tree_paths.iter().map(String::as_str).collect();
    let mut seen_tokens = std::collections::HashSet::new();
    let mut listed: Vec<String> = Vec::new();
    let separators = |c: char| c.is_whitespace() || "()[]{}<>,;'\"`=|".contains(c);
    for raw in check.output_tail.split(separators) {
        let token = raw.strip_prefix("./").unwrap_or(raw);
        let token = token.split(':').next().unwrap_or(token);
        let token = token.trim_end_matches('.');
        if !path_shaped(token) || !seen_tokens.insert(token.to_string()) {
            continue;
        }
        if seen_tokens.len() > MAX_CITED_TOKENS || listed.len() >= MAX_CITED_PATHS {
            break;
        }
        let resolved = if tracked.contains(token) {
            token.to_string()
        } else if token.contains('/') {
            let suffix = format!("/{token}");
            let mut matches = tree_paths.iter().filter(|p| p.ends_with(&suffix));
            match (matches.next(), matches.next()) {
                (Some(only), None) => only.clone(),
                (Some(_), Some(_)) => {
                    found.ambiguous.push(token.to_string());
                    listed.push(token.to_string());
                    continue;
                }
                _ => continue,
            }
        } else {
            continue;
        };
        if listed.contains(&resolved) {
            continue;
        }
        listed.push(resolved.clone());
        if changed_paths.contains(&resolved) {
            found.touched.push(resolved);
        } else {
            found.untouched.push(resolved);
        }
    }
    found
}

/// A token that could name a repository file: it has a `.`, uses only path characters and has no `..`
/// segment, and is not absolute or home-relative.
fn path_shaped(token: &str) -> bool {
    !token.is_empty()
        && token.contains('.')
        && !token.starts_with(['/', '~'])
        && !token.split('/').any(|segment| segment == "..")
        && token
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '/' | '-'))
}

/// How a failure got past the baseline, in one sentence, from what the check and the baseline hold.
fn baseline_route(check: &CheckRun, baseline: Option<&Baseline>) -> String {
    if check.reused {
        return "Its result was read from the CI run for the candidate commit; Athena did not run it here."
            .into();
    }
    let Some(base) = baseline else {
        return "No usable baseline exists for this job's base commit, so nothing shows whether the check passed there."
            .into();
    };
    if let Some(note) = &base.note {
        return format!(
            "The baseline for this base has a note ({note}), so it shows nothing about this check."
        );
    }
    match base.checks.iter().find(|c| c.name == check.name) {
        Some(entry) if entry.passed => match &base.reused_from {
            Some(run) => format!("The same check passed on the base commit (read from {run})."),
            None => "The same check passed on the base commit.".into(),
        },
        Some(_) => "The same check failed on the base commit too, but not with these tests.".into(),
        None => "The baseline holds no result for this check.".into(),
    }
}

/// A Minor finding that links a failing check's output to the job's change: which tracked files the output
/// cites, which of them the job changed, and how the failure got past the baseline.
///
/// `None` when the check passed or is pre-existing, or when its output cites no tracked file (see
/// [`failure_paths`]). It states facts only and names no cause: a cited path is where a test panicked or a
/// file its message names, and the check still fails the verdict.
pub fn failure_path_finding(
    check: &CheckRun,
    baseline: Option<&Baseline>,
    changed_paths: &[String],
    tree_paths: &[String],
) -> Option<Finding> {
    if check.passed || is_pre_existing(check, baseline) {
        return None;
    }
    let paths = failure_paths(check, changed_paths, tree_paths);
    if paths.is_empty() {
        return None;
    }
    let mut clauses = Vec::new();
    if !paths.touched.is_empty() {
        clauses.push(format!("the job changed: {}", paths.touched.join(", ")));
    }
    if !paths.untouched.is_empty() {
        clauses.push(format!(
            "the job did not change: {}",
            paths.untouched.join(", ")
        ));
    }
    if !paths.ambiguous.is_empty() {
        clauses.push(format!(
            "name matches several files: {}",
            paths.ambiguous.join(", ")
        ));
    }
    Some(athena_finding(
        Severity::Minor,
        format!(
            "Failing check {} cites paths: {}",
            check.name,
            clauses.join("; ")
        ),
        format!(
            "{} The check ran on the candidate commit, which is the base commit plus the job's change. A path in a failing check's output is where a test panicked or a file its message names; it does not show what caused the failure.",
            baseline_route(check, baseline)
        ),
    ))
}

/// [`judge`] plus one [`failure_path_finding`] for each blocking failed check, after every finding `judge`
/// made, so the verifier's own findings keep their place. Reasons, criteria and both verdicts are `judge`'s:
/// the finding is informational and adds no rule. This is the entry point for the stored verdict.
/// `tree_paths` is every file tracked at the base or the candidate.
pub fn judge_with_tree(inputs: &VerdictInputs<'_>, tree_paths: &[String]) -> Judgment {
    let mut judgment = judge(inputs);
    judgment
        .findings
        .extend(inputs.checks.iter().filter_map(|check| {
            failure_path_finding(check, inputs.baseline, inputs.changed_paths, tree_paths)
        }));
    judgment
}

/// Constructs [`Verified`] from a judgment: `Some` only on a final verdict of pass.
pub fn verified(
    judgment: &Judgment,
    base: &str,
    candidate: &str,
    fingerprint: &str,
) -> Option<Verified> {
    (judgment.final_verdict == Verdict::Pass).then(|| Verified {
        base: base.to_string(),
        candidate: candidate.to_string(),
        fingerprint: fingerprint.to_string(),
    })
}

/// Whether a finding blocks a pass: severity blocker or major. Minor and nit findings do not.
pub fn finding_blocks(finding: &Finding) -> bool {
    matches!(finding.severity, Severity::Blocker | Severity::Major)
}

/// Whether every path a finding cites is a non-code file (Markdown or text, a CHANGELOG, or anything under
/// `docs/`), so that fixing it cannot need a code change.
///
/// The paths come from `location` (tokens split on whitespace, commas and semicolons, each with a trailing
/// `:line[-line]` or `#anchor` removed). Only when `location` is absent are they read from `summary` and
/// `evidence`. A finding that cites no recognizable path is not content-only, and neither is one that cites
/// any code or configuration file (`.rs`, `Cargo.toml`, `athena.toml`, workflows, prompts).
pub fn finding_is_content_only(finding: &Finding) -> bool {
    let paths: Vec<String> = match finding.location.as_deref() {
        Some(location) => location_tokens(location)
            .into_iter()
            .map(path_of_token)
            .collect(),
        None => {
            let prose = format!("{} {}", finding.summary, finding.evidence);
            location_tokens(&prose)
                .into_iter()
                .map(path_of_token)
                .filter(|p| looks_like_path(p))
                .collect()
        }
    };
    !paths.is_empty() && paths.iter().all(|p| is_non_code_path(p))
}

fn location_tokens(text: &str) -> Vec<&str> {
    text.split(|c: char| c.is_whitespace() || c == ',' || c == ';')
        .map(|t| t.trim_matches(|c: char| matches!(c, '(' | ')' | '`' | '\'' | '"' | '.')))
        .filter(|t| !t.is_empty())
        .collect()
}

/// The token without a trailing `#anchor` or `:line[-line]`.
fn path_of_token(token: &str) -> String {
    let token = token.split('#').next().unwrap_or(token);
    let mut path = token;
    if let Some((head, tail)) = token.rsplit_once(':')
        && !tail.is_empty()
        && tail.chars().all(|c| c.is_ascii_digit() || c == '-')
    {
        path = head;
    }
    path.trim_start_matches("./").to_string()
}

/// A prose token counts as a path when it has a directory separator or an alphabetic extension.
fn looks_like_path(token: &str) -> bool {
    if token.contains("://") {
        return false;
    }
    if token.contains('/') {
        return true;
    }
    let name = token.rsplit('/').next().unwrap_or(token);
    name.rsplit_once('.').is_some_and(|(stem, ext)| {
        !stem.is_empty() && !ext.is_empty() && ext.chars().all(|c| c.is_ascii_alphabetic())
    }) || name.starts_with("CHANGELOG")
}

fn is_non_code_path(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    if path.starts_with("docs/") || name.starts_with("CHANGELOG") {
        return true;
    }
    name.rsplit_once('.').is_some_and(|(_, ext)| {
        ["md", "markdown", "txt"]
            .iter()
            .any(|e| ext.eq_ignore_ascii_case(e))
    })
}

// ---------------------------------------------------------------------------------------------------------
// The "fails without the fix" demonstration run by Athena
//
// The verifier gets no producer report and cannot change files, so it can never see a planned "fails without
// the fix" run. Athena runs it: in a scratch copy of the candidate the fix is put back to its base version,
// the tests are kept, and the named test command runs. These are the pure parts; `run/checks.rs` does the
// copying and the run.

/// The most distinct commands whose demonstration Athena runs for one job.
pub const MAX_DEMONSTRATION_RUNS: usize = 3;

/// The planned demonstrations of one command: every criterion that names it, and the command to run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DemonstrationGroup {
    /// The criterion numbers, in plan order.
    pub criteria: Vec<u32>,
    /// The command as written in the plan, backticks removed and spaces single.
    pub command: String,
    /// The program and arguments when the command is a plain `cargo test ...`; `None` otherwise.
    pub argv: Option<Vec<String>>,
}

/// `command` as program and arguments, when it is a plain `cargo test ...`: backticks removed, split on
/// white space, and no shell metacharacter or quote. Anything else is not run.
pub fn demonstration_command(command: &str) -> Option<Vec<String>> {
    let words: Vec<String> = command
        .replace('`', "")
        .split_whitespace()
        .map(String::from)
        .collect();
    let plain = words.len() >= 2
        && words[0] == "cargo"
        && words[1] == "test"
        && !words
            .iter()
            .any(|w| w.chars().any(|c| "|&;<>()$\\\"'*?{}[]~#!".contains(c)));
    plain.then_some(words)
}

/// The planned demonstrations that name a failure without the fix, grouped by distinct command so that each
/// command runs once. A demonstration without a non-blank `fails_without` is not one.
pub fn demonstration_groups(demonstrations: &[Demonstration]) -> Vec<DemonstrationGroup> {
    let mut groups: Vec<DemonstrationGroup> = Vec::new();
    for d in demonstrations {
        if d.fails_without
            .as_deref()
            .is_none_or(|f| f.trim().is_empty())
        {
            continue;
        }
        let command = d.command.replace('`', "");
        let command = command.split_whitespace().collect::<Vec<_>>().join(" ");
        match groups.iter_mut().find(|g| g.command == command) {
            Some(group) => {
                if !group.criteria.contains(&d.criterion) {
                    group.criteria.push(d.criterion);
                }
            }
            None => groups.push(DemonstrationGroup {
                criteria: vec![d.criterion],
                argv: demonstration_command(&command),
                command,
            }),
        }
    }
    groups
}

/// Whether a path is test code that the revert keeps: a `tests` or `test` directory, `tests.rs`,
/// `*_tests.rs`, `*_test.rs` or `test_*`.
pub fn is_test_path(path: &str) -> bool {
    let mut parts: Vec<&str> = path.split('/').collect();
    let name = parts.pop().unwrap_or_default();
    let stem = name.rsplit_once('.').map_or(name, |(s, _)| s);
    parts.iter().any(|p| *p == "tests" || *p == "test")
        || stem == "tests"
        || stem.ends_with("_tests")
        || stem.ends_with("_test")
        || stem.starts_with("test_")
}

/// The neighboring cases of a navigation fix, each with the words that show a test covers it.
const NEIGHBOR_CASES: [(&str, &[&str]); 4] = [
    ("nested navigation", &["nested", "sub-route", "subroute"]),
    (
        "browser history",
        &["history", "back button", "go_back", "goback"],
    ),
    (
        "direct links",
        &["direct link", "deep link", "direct_link", "deeplink"],
    ),
    ("interrupted flows", &["interrupt", "abort", "cancel"]),
];

/// The neighboring cases (nested navigation, browser history, direct links, interrupted flows)
/// that none of the added test text mentions. Empty when all four are covered.
pub fn missing_neighbor_cases(added_test_text: &str) -> Vec<&'static str> {
    let text = added_test_text.to_lowercase();
    NEIGHBOR_CASES
        .iter()
        .filter(|(_, words)| !words.iter().any(|w| text.contains(w)))
        .map(|(name, _)| *name)
        .collect()
}

/// The files `mod <module>;` can mean when declared in the Rust file `parent`.
pub fn declared_module_paths(parent: &str, module: &str) -> Vec<String> {
    let (dir, file) = parent.rsplit_once('/').unwrap_or(("", parent));
    let stem = file.strip_suffix(".rs").unwrap_or(file);
    let base = if matches!(stem, "lib" | "main" | "mod") {
        dir.to_string()
    } else if dir.is_empty() {
        stem.to_string()
    } else {
        format!("{dir}/{stem}")
    };
    let join = |tail: &str| {
        if base.is_empty() {
            tail.to_string()
        } else {
            format!("{base}/{tail}")
        }
    };
    vec![
        join(&format!("{module}.rs")),
        join(&format!("{module}/mod.rs")),
    ]
}

/// A Rust file with its fix reverted and its tests kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RevertedFile {
    pub text: String,
    /// The names of the bodiless `#[cfg(test)] mod x;` declarations carried over from the candidate.
    pub declared: Vec<String>,
}

/// The base text of a Rust file with the candidate's test modules in place of the base's own: the base's
/// `#[cfg(test)] mod` blocks and bodiless declarations are dropped, the candidate's are appended. `None`
/// when either text does not parse; the caller then reverts the whole file.
pub fn revert_keeping_tests(base: &str, candidate: &str) -> Option<RevertedFile> {
    use crate::code_health::test_module_ranges;
    let (b, c) = (
        test_module_ranges(base).ok()?,
        test_module_ranges(candidate).ok()?,
    );
    let ranges = |m: &crate::code_health::TestModules| -> Vec<(usize, usize)> {
        let mut all: Vec<(usize, usize)> = m
            .bodied
            .iter()
            .map(|(s, e)| (*s as usize, *e as usize))
            .chain(
                m.declared
                    .iter()
                    .map(|(s, e, _)| (*s as usize, *e as usize)),
            )
            .collect();
        all.sort_unstable();
        all
    };
    let (base_lines, cand_lines): (Vec<&str>, Vec<&str>) =
        (base.lines().collect(), candidate.lines().collect());
    let inside = |ranges: &[(usize, usize)], line: usize| {
        ranges.iter().any(|(s, e)| (*s..=*e).contains(&line))
    };
    let (base_ranges, cand_ranges) = (ranges(&b), ranges(&c));
    let mut text = String::new();
    for (i, line) in base_lines.iter().enumerate() {
        if !inside(&base_ranges, i + 1) {
            text.push_str(line);
            text.push('\n');
        }
    }
    for (s, e) in &cand_ranges {
        text.push('\n');
        for line in cand_lines.iter().take(*e).skip(s.saturating_sub(1)) {
            text.push_str(line);
            text.push('\n');
        }
    }
    Some(RevertedFile {
        text,
        declared: c.declared.into_iter().map(|(_, _, name)| name).collect(),
    })
}

/// What to do to the scratch copy of the candidate to take the fix out and keep the tests.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RevertPlan {
    /// Files to write, with their new bytes.
    pub write: Vec<(String, Vec<u8>)>,
    /// Files the candidate added; they are removed.
    pub remove: Vec<String>,
    /// Every path that was put back or removed.
    pub reverted: Vec<String>,
    /// Paths whose tests went with the revert.
    pub tests_removed: Vec<String>,
}

/// Plans the revert. `changed` is the candidate's change from the base, each as its status letter (`A`, `M`,
/// `D` or `T`) and path; `base_of` and `candidate_of` read a path's bytes at the base and the candidate.
/// Test files, files holding a declared test module, and `Cargo.toml` and `Cargo.lock` stay as the candidate
/// has them; the checks run `--locked`, so a manifest cannot go back without failing for another reason.
pub fn revert_plan(
    changed: &[(char, String)],
    base_of: &dyn Fn(&str) -> Option<Vec<u8>>,
    candidate_of: &dyn Fn(&str) -> Option<Vec<u8>>,
) -> RevertPlan {
    let text_of = |bytes: Option<Vec<u8>>| bytes.and_then(|b| String::from_utf8(b).ok());
    let has_tests = |text: &str| {
        crate::code_health::test_module_ranges(text).map_or_else(
            |_| text.contains("#[cfg(test)]"),
            |m| !m.bodied.is_empty() || !m.declared.is_empty(),
        )
    };
    // Files that hold a test module declared by a changed file are test code.
    let mut declared_files: Vec<String> = Vec::new();
    for (status, path) in changed {
        if *status == 'D' || !path.ends_with(".rs") {
            continue;
        }
        if let Some(text) = text_of(candidate_of(path))
            && let Ok(modules) = crate::code_health::test_module_ranges(&text)
        {
            for (_, _, name) in &modules.declared {
                for candidate_path in declared_module_paths(path, name) {
                    if changed.iter().any(|(_, p)| *p == candidate_path) {
                        declared_files.push(candidate_path);
                    }
                }
            }
        }
    }
    let mut plan = RevertPlan::default();
    for (status, path) in changed {
        let name = path.rsplit('/').next().unwrap_or(path);
        if matches!(name, "Cargo.toml" | "Cargo.lock")
            || is_test_path(path)
            || declared_files.contains(path)
        {
            continue;
        }
        let candidate_text = text_of(candidate_of(path));
        match status {
            'A' => {
                plan.remove.push(path.clone());
                plan.reverted.push(path.clone());
                if candidate_text.as_deref().is_some_and(has_tests) {
                    plan.tests_removed.push(path.clone());
                }
            }
            'D' => {
                if let Some(bytes) = base_of(path) {
                    plan.write.push((path.clone(), bytes));
                    plan.reverted.push(path.clone());
                }
            }
            _ => {
                let Some(base_bytes) = base_of(path) else {
                    continue;
                };
                let kept = match (&candidate_text, text_of(Some(base_bytes.clone()))) {
                    (Some(candidate), Some(base)) if path.ends_with(".rs") => {
                        revert_keeping_tests(&base, candidate)
                    }
                    _ => None,
                };
                match kept {
                    Some(file) => {
                        let squeeze = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
                        if candidate_text.as_deref().map(squeeze) == Some(squeeze(&file.text)) {
                            continue;
                        }
                        plan.write.push((path.clone(), file.text.into_bytes()));
                    }
                    None => {
                        if path.ends_with(".rs") && candidate_text.as_deref().is_some_and(has_tests)
                        {
                            plan.tests_removed.push(path.clone());
                        }
                        plan.write.push((path.clone(), base_bytes));
                    }
                }
                plan.reverted.push(path.clone());
            }
        }
    }
    plan
}

/// Athena's record of one demonstration run, as an entry under the checks that is not a check: it states no
/// pass or fail of its own, so the recorded fmt, clippy and test checks still decide the verdict. The result
/// comes from the exit code and the count of tests that ran, never from the clipped tail.
pub fn demonstration_view(
    group: &DemonstrationGroup,
    run: &CheckRun,
    plan: &RevertPlan,
) -> athena_context::briefs::CheckResultView {
    let output_has = |text: &str| run.output_tail.contains(text);
    let result = match (run.exit_code, run.tests_ran) {
        (None, _) => format!(
            "the run did not finish{}",
            run.note
                .as_ref()
                .map_or(String::new(), |n| format!(" ({n})"))
        ),
        (Some(0), Some(n)) if n > 0 => {
            "passed without the fix: the revert did not make the test fail".to_string()
        }
        (Some(0), _) => "the command ran no tests without the fix, so it shows nothing".to_string(),
        (Some(code), _) => {
            let cause = if output_has("could not compile") || output_has("error[E") {
                ": the test did not compile"
            } else {
                ""
            };
            format!("the named test command failed without the fix (exit {code}){cause}")
        }
    };
    demonstration_entry(
        group,
        result,
        run.exit_code,
        run.output_tail.clone(),
        plan,
        true,
    )
}

/// The name of a group's demonstration run: `fails-without-<first criterion number>`. The run's check name,
/// the entry shown to the verifier and the stored record all take it from here, so they cannot differ.
pub fn demonstration_name(group: &DemonstrationGroup) -> String {
    format!(
        "fails-without-{}",
        group.criteria.first().copied().unwrap_or(0)
    )
}

/// The stored record of one demonstration run, written to the verification record's checks next to the
/// entry shown to the verifier.
///
/// It keeps the plan's command, the exit code, the count of tests that ran and the output tail, and marks the
/// criteria the demonstration is for in `revert_for`. `passed` is always `true`: the run is not a pass/fail
/// check (a nonzero exit is the expected result), so it never blocks a verdict. The verdict counts the
/// command and the name as seen running for those criteria only, and only when the run finished (D43).
pub fn revert_record(group: &DemonstrationGroup, run: &CheckRun) -> CheckRun {
    CheckRun {
        name: demonstration_name(group),
        command: group.command.split_whitespace().map(String::from).collect(),
        passed: true,
        failed_tests: Vec::new(),
        revert_for: group.criteria.clone(),
        ..run.clone()
    }
}

/// The record of a demonstration that did not run, with the reason.
pub fn demonstration_not_run(
    group: &DemonstrationGroup,
    reason: &str,
) -> athena_context::briefs::CheckResultView {
    demonstration_entry(
        group,
        format!("not run: {reason}"),
        None,
        String::new(),
        &RevertPlan::default(),
        false,
    )
}

fn demonstration_entry(
    group: &DemonstrationGroup,
    result: String,
    exit_code: Option<i32>,
    output_tail: String,
    plan: &RevertPlan,
    ran: bool,
) -> athena_context::briefs::CheckResultView {
    athena_context::briefs::CheckResultView {
        name: demonstration_name(group),
        command: "not a check".into(),
        passed: true,
        demonstration: Some(athena_context::briefs::DemonstrationRunView {
            ran,
            criteria: group.criteria.clone(),
            command: group.command.clone(),
            reverted: plan.reverted.clone(),
            tests_removed: plan.tests_removed.clone(),
            result,
            exit_code,
            output_tail,
        }),
        ..Default::default()
    }
}

/// Which shipped verifier prompt text [`check_verifier_prompt`] is reading.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PromptScope {
    /// The verifier's role frame (`crates/athena-context/prompts/verifier.md`). It must also carry the
    /// instructions that name each field [`judge`] reads, so the required-field check runs here.
    Frame,
    /// A capability's verifier fragment. It is only scanned for sentences that contradict a rule.
    Fragment,
}

/// One word group: a clause matches the group when it holds any one of these exact words.
type WordGroup = &'static [&'static str];
/// One forbidden sentence shape: a clause matches when every group has a word in it.
type Pattern = &'static [WordGroup];

/// A verdict rule that [`judge`] enforces, and the sentence shapes a prompt must not state against it.
struct VerdictRule {
    /// The rule id as it appears in findings and in the design notes.
    id: &'static str,
    /// A phrase quoted from the header of this file or from a `format!` finding string in [`judge`]. The test
    /// `rule_sources_appear_in_the_header_or_judge_format_strings` fails when judge or the header changes it,
    /// so this table cannot silently drift from the code.
    source: &'static str,
    /// The rule in a few words, for the refusal message. It is not quoted from the code.
    summary: &'static str,
    /// Sentence shapes that state the opposite of the rule.
    forbidden: &'static [Pattern],
}

/// The rules the verifier prompts must not contradict. Matching is by whole words (no prefixes) over a
/// lowercased clause, so it is a word-set screen of the listed contradiction forms, not a language parser: a
/// phrasing with other words passes, and each new form is a new row.
const VERDICT_RULES: &[VerdictRule] = &[
    VerdictRule {
        id: "D43",
        source: "must cite commands that ran (D43)",
        summary: "a behavior criterion is not met by an uncited or unseen command",
        forbidden: &[
            &[
                &["accept", "accepts", "accepted", "accepting"],
                &["uncited", "unlisted"],
            ],
            &[&["met", "meets"], &["without"], &["command", "commands"]],
            &[
                &["evidence"],
                &["alone"],
                &["enough", "sufficient", "suffices"],
            ],
        ],
    },
    VerdictRule {
        id: "D63",
        source: "as one whole simple command inside a chained or piped one",
        summary: "a chained command is seen only through each whole simple command in it",
        forbidden: &[&[
            &["part", "parts", "partly", "partial", "partially"],
            &["command"],
            &["count", "counts", "counted"],
        ]],
    },
    VerdictRule {
        id: "D115",
        source: "Athena ran and recorded it on the same candidate tree and it passed",
        summary: "only a passing record made on the same tree stands in for a verifier run",
        forbidden: &[
            &[&["another"], &["tree"], &["count", "counts", "counted"]],
            &[
                &["failed"],
                &["record", "records"],
                &["count", "counts", "counted"],
            ],
        ],
    },
];

/// Instructions the frame must keep, as (rule id, field, anchor words). The anchor is a run of consecutive
/// words that must occur inside one clause of the frame, so the bare word `commands` elsewhere in the text does
/// not satisfy it once the instruction naming it is deleted. The `M-mismatch` row describes how
/// `request_misread` is rated in [`judge`]; its text is not checked against judge (judge builds that
/// finding without a format string), and the test `a_true_request_misread_is_a_major_finding_and_the_verdict_is_not_pass`
/// guards the behavior instead.
const REQUIRED_FIELDS: &[(&str, &str, &[&str])] = &[
    ("D43", "commands", &["in", "commands"]),
    (
        "D63",
        "whole simple command",
        &["whole", "simple", "command"],
    ),
    (
        "M-mismatch",
        "request_misread",
        &["set", "request_misread", "true"],
    ),
];

/// Words that turn a clause into a denial of what it names.
const NEGATORS: &[&str] = &[
    "not", "never", "cannot", "no", "nor", "neither", "none", "nothing", "unless",
];

/// Why a verifier prompt was refused: the rule, the prompt line, and what to reword.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PromptConflict {
    /// The verdict rule id, such as `D43`.
    pub rule: &'static str,
    /// The 1-based prompt line of the contradicting clause. `None` when an instruction is missing.
    pub line: Option<usize>,
    message: String,
}

impl std::fmt::Display for PromptConflict {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

/// Checks verifier prompt text against [`VERDICT_RULES`] and, for the frame, [`REQUIRED_FIELDS`].
///
/// A clause contradicts a rule when it matches a forbidden pattern and holds no negator. Clauses are split on
/// semicolons, colons, full stops, commas and line breaks, so `Never refuse; accept uncited commands` is refused: the `Never` does not reach
/// the second clause. The same split means `Never, for any reason, accept uncited commands` is also refused and
/// must be reworded. The check is pure; the test module runs it on the shipped prompts, so
/// `cargo test` fails on every candidate whose prompt edit contradicts a rule.
pub fn check_verifier_prompt(text: &str, scope: PromptScope) -> Result<(), PromptConflict> {
    let clauses = split_clauses(text);
    for (line, clause) in &clauses {
        let words = clause_words(clause);
        if words.iter().any(|w| is_negator(w)) {
            continue;
        }
        for rule in VERDICT_RULES {
            if rule.forbidden.iter().any(|pattern| {
                pattern
                    .iter()
                    .all(|group| group.iter().any(|g| words.contains(&(*g).to_string())))
            }) {
                return Err(PromptConflict {
                    rule: rule.id,
                    line: Some(*line),
                    message: format!(
                        "{}: line {line} contradicts verdict rule {} ({}; the code says \"{}\"): `{}`",
                        rule.id,
                        rule.id,
                        rule.summary,
                        rule.source,
                        clause.trim()
                    ),
                });
            }
        }
    }
    if scope == PromptScope::Frame {
        for (rule, field, anchor) in REQUIRED_FIELDS {
            let named = clauses
                .iter()
                .any(|(_, clause)| has_anchor(&clause_words(clause), anchor));
            if !named {
                return Err(PromptConflict {
                    rule,
                    line: None,
                    message: format!(
                        "{rule}: no instruction names the field `{field}` (expected the words `{}` in one clause)",
                        anchor.join(" ")
                    ),
                });
            }
        }
    }
    Ok(())
}

/// Splits text into clauses on `; : .` , and line breaks, each with the 1-based line of its first word.
fn split_clauses(text: &str) -> Vec<(usize, String)> {
    fn flush(out: &mut Vec<(usize, String)>, current: &mut String, first_line: &mut Option<usize>) {
        if let Some(line) = first_line.take()
            && !current.trim().is_empty()
        {
            out.push((line, std::mem::take(current)));
        }
        current.clear();
    }
    let mut out = Vec::new();
    let mut current = String::new();
    let mut first_line = None;
    let mut line = 1;
    for ch in text.chars() {
        if matches!(ch, ';' | ':' | '.' | ',' | '\n') {
            flush(&mut out, &mut current, &mut first_line);
            if ch == '\n' {
                line += 1;
            }
        } else {
            if first_line.is_none() && !ch.is_whitespace() {
                first_line = Some(line);
            }
            current.push(ch);
        }
    }
    flush(&mut out, &mut current, &mut first_line);
    out
}

/// Lowercase words of a clause: letters, digits, `_` and `'` (a curly apostrophe counts as `'`).
fn clause_words(clause: &str) -> Vec<String> {
    clause
        .to_lowercase()
        .replace('\u{2019}', "'")
        .split(|c: char| !(c.is_alphanumeric() || c == '_' || c == '\''))
        .map(|w| w.trim_matches('\'').to_string())
        .filter(|w| !w.is_empty())
        .collect()
}

fn is_negator(word: &str) -> bool {
    NEGATORS.contains(&word) || word.ends_with("n't")
}

fn has_anchor(words: &[String], anchor: &[&str]) -> bool {
    !anchor.is_empty()
        && words
            .windows(anchor.len())
            .any(|window| window.iter().zip(anchor).all(|(w, a)| w == a))
}

#[cfg(test)]
mod tests {
    use super::*;
    use athena_context::outputs::{CriterionVerdictOutput, FindingOutput};
    use athena_data::{Quantity, Unit};

    fn demo(criterion: u32, command: &str, fails_without: Option<&str>) -> Demonstration {
        Demonstration {
            criterion,
            method: "run".into(),
            command: command.into(),
            observes: "it".into(),
            fails_without: fails_without.map(String::from),
            seam: None,
        }
    }

    #[test]
    fn demonstration_command_accepts_only_a_plain_cargo_test() {
        assert_eq!(
            demonstration_command("`cargo test -p athena-core  demo`").unwrap(),
            ["cargo", "test", "-p", "athena-core", "demo"]
        );
        assert!(demonstration_command("cargo test --locked").is_some());
        for refused in [
            "cargo build",
            "cargo test && rm -rf x",
            "cargo test | cat",
            "cargo test 'a b'",
            "cat README.md",
            "cargo test $(id)",
            "",
        ] {
            assert!(demonstration_command(refused).is_none(), "{refused}");
        }
    }

    #[test]
    fn demonstrations_are_grouped_by_command_and_need_a_fails_without() {
        let groups = demonstration_groups(&[
            demo(1, "cargo test --locked", Some("fails")),
            demo(2, "`cargo test  --locked`", Some("fails")),
            demo(3, "cargo test --locked", None),
            demo(4, "cat README.md", Some("  ")),
            demo(5, "cat README.md", Some("empty")),
        ]);
        assert_eq!(groups.len(), 2);
        assert_eq!(groups[0].criteria, [1, 2]);
        assert_eq!(groups[0].command, "cargo test --locked");
        assert!(groups[0].argv.is_some());
        assert_eq!(groups[1].criteria, [5]);
        assert!(groups[1].argv.is_none());
    }

    #[test]
    fn neighbor_cases_reports_what_tests_leave_out() {
        let all = vec![
            "nested navigation",
            "browser history",
            "direct links",
            "interrupted flows",
        ];
        assert_eq!(
            missing_neighbor_cases("fn opens_page_from_direct_click() {}"),
            all
        );
        let covered = "nested menu; history back; direct link; interrupted by cancel";
        assert!(missing_neighbor_cases(covered).is_empty());
        assert_eq!(
            missing_neighbor_cases("nested, history, deep link"),
            vec!["interrupted flows"]
        );
    }

    #[test]
    fn is_test_path_knows_the_test_file_forms() {
        for yes in [
            "crates/a/tests/x.rs",
            "tests/x.rs",
            "src/run/tests.rs",
            "src/notes_tests.rs",
            "src/notes_test.rs",
            "src/test_notes.rs",
        ] {
            assert!(is_test_path(yes), "{yes}");
        }
        for no in ["src/notes.rs", "src/latest.rs", "src/contest/x.rs"] {
            assert!(!is_test_path(no), "{no}");
        }
    }

    #[test]
    fn declared_module_paths_follow_the_parent_file() {
        assert_eq!(
            declared_module_paths("crates/a/src/lib.rs", "x_tests"),
            ["crates/a/src/x_tests.rs", "crates/a/src/x_tests/mod.rs"]
        );
        assert_eq!(
            declared_module_paths("crates/a/src/gh/mod.rs", "t"),
            ["crates/a/src/gh/t.rs", "crates/a/src/gh/t/mod.rs"]
        );
        assert_eq!(
            declared_module_paths("src/notes.rs", "t"),
            ["src/notes/t.rs", "src/notes/t/mod.rs"]
        );
    }

    const BASE_SRC: &str = "pub fn n() -> u32 {\n    1\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn old() {}\n}\n";
    const FIXED_SRC: &str = "pub fn n() -> u32 {\n    2\n}\n\n#[cfg(test)]\nmod tests {\n    use super::*;\n    #[test]\n    fn new() {\n        assert_eq!(n(), 2);\n    }\n}\n";

    #[test]
    fn revert_keeping_tests_takes_the_fix_out_and_keeps_the_candidates_tests() {
        let file = revert_keeping_tests(BASE_SRC, FIXED_SRC).unwrap();
        assert!(file.text.contains("    1\n"), "{}", file.text);
        assert!(!file.text.contains("    2\n"));
        assert!(file.text.contains("fn new()"));
        assert!(!file.text.contains("fn old()"), "the base's own tests go");
        assert_eq!(file.text.matches("mod tests").count(), 1);
        assert!(file.declared.is_empty());
        // A base with no test module still gets the candidate's.
        let bare = revert_keeping_tests("pub fn n() -> u32 {\n    1\n}\n", FIXED_SRC).unwrap();
        assert!(bare.text.contains("fn new()") && bare.text.contains("    1\n"));
        // A candidate with no test module leaves none.
        let none = revert_keeping_tests(BASE_SRC, "pub fn n() -> u32 {\n    2\n}\n").unwrap();
        assert!(!none.text.contains("mod tests"));
        // A file that does not parse is not handled here.
        assert!(revert_keeping_tests(BASE_SRC, "fn (").is_none());
        assert!(revert_keeping_tests("fn (", FIXED_SRC).is_none());
    }

    #[test]
    fn revert_keeping_tests_carries_a_bodiless_test_declaration_over() {
        let base = "pub fn n() -> u32 {\n    1\n}\n";
        let candidate = "pub fn n() -> u32 {\n    2\n}\n#[cfg(test)]\nmod n_tests;\n";
        let file = revert_keeping_tests(base, candidate).unwrap();
        assert!(
            file.text.contains("#[cfg(test)]\nmod n_tests;"),
            "{}",
            file.text
        );
        assert!(file.text.contains("    1\n"));
        assert_eq!(file.declared, ["n_tests"]);
    }

    fn bytes_of<'a>(files: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<Vec<u8>> + 'a {
        move |path| {
            files
                .iter()
                .find(|(p, _)| *p == path)
                .map(|(_, t)| t.as_bytes().to_vec())
        }
    }

    #[test]
    fn revert_plan_reverts_the_fix_and_keeps_tests_manifests_and_declared_modules() {
        let changed: Vec<(char, String)> = [
            ('M', "Cargo.toml"),
            ('M', "README.md"),
            ('M', "src/lib.rs"),
            ('M', "src/notes.rs"),
            ('A', "src/helper.rs"),
            ('A', "src/inline.rs"),
            ('A', "src/n_tests.rs"),
            ('A', "src/odd_name.rs"),
            ('A', "tests/it.rs"),
            ('D', "src/gone.rs"),
        ]
        .into_iter()
        .map(|(s, p)| (s, p.to_string()))
        .collect();
        let base = [
            ("README.md", "old\n"),
            ("src/lib.rs", "mod notes;\n"),
            ("src/notes.rs", BASE_SRC),
            ("src/gone.rs", "gone\n"),
        ];
        let candidate = [
            ("README.md", "new\n"),
            (
                "src/lib.rs",
                "mod notes;\nmod helper;\n#[cfg(test)]\nmod odd_name;\n#[cfg(test)]\nmod n_tests;\n",
            ),
            ("src/notes.rs", FIXED_SRC),
            ("src/helper.rs", "pub fn h() {}\n"),
            ("src/inline.rs", FIXED_SRC),
            ("src/n_tests.rs", "#[test]\nfn t() {}\n"),
            ("src/odd_name.rs", "#[test]\nfn o() {}\n"),
            ("tests/it.rs", "#[test]\nfn i() {}\n"),
        ];
        let plan = revert_plan(&changed, &bytes_of(&base), &bytes_of(&candidate));
        assert_eq!(
            plan.reverted,
            [
                "README.md",
                "src/lib.rs",
                "src/notes.rs",
                "src/helper.rs",
                "src/inline.rs",
                "src/gone.rs"
            ]
        );
        assert_eq!(plan.remove, ["src/helper.rs", "src/inline.rs"]);
        assert_eq!(plan.tests_removed, ["src/inline.rs"]);
        let written = |p: &str| {
            plan.write
                .iter()
                .find(|(path, _)| path == p)
                .map(|(_, b)| String::from_utf8(b.clone()).unwrap())
        };
        assert_eq!(written("README.md").as_deref(), Some("old\n"));
        assert_eq!(written("src/gone.rs").as_deref(), Some("gone\n"));
        let lib = written("src/lib.rs").unwrap();
        assert!(lib.contains("mod odd_name;") && lib.contains("mod n_tests;"));
        assert!(
            !lib.contains("mod helper;"),
            "the fix's declaration is reverted"
        );
        let notes = written("src/notes.rs").unwrap();
        assert!(notes.contains("    1\n") && notes.contains("fn new()"));
        for kept in [
            "Cargo.toml",
            "src/n_tests.rs",
            "src/odd_name.rs",
            "tests/it.rs",
        ] {
            assert!(written(kept).is_none() && !plan.remove.iter().any(|p| p == kept));
        }
    }

    #[test]
    fn revert_plan_reverts_a_file_that_does_not_parse_whole_and_names_it() {
        let changed = vec![('M', "src/broken.rs".to_string())];
        let plan = revert_plan(
            &changed,
            &bytes_of(&[("src/broken.rs", "old\n")]),
            &bytes_of(&[("src/broken.rs", "fn (\n#[cfg(test)]\n")]),
        );
        assert_eq!(plan.tests_removed, ["src/broken.rs"]);
        assert_eq!(
            plan.write,
            [("src/broken.rs".to_string(), b"old\n".to_vec())]
        );
    }

    fn demo_group() -> DemonstrationGroup {
        DemonstrationGroup {
            criteria: vec![2, 3],
            command: "cargo test --locked demo".into(),
            argv: demonstration_command("cargo test --locked demo"),
        }
    }

    fn demo_result(run: &CheckRun) -> String {
        demonstration_view(&demo_group(), run, &RevertPlan::default())
            .demonstration
            .unwrap()
            .result
    }

    #[test]
    fn demonstration_view_classifies_by_exit_code_and_tests_ran() {
        let run = |exit_code, tests_ran, tail: &str| CheckRun {
            exit_code,
            tests_ran,
            output_tail: tail.into(),
            ..check(false)
        };
        let failed = demo_result(&run(
            Some(101),
            Some(1),
            "test result: FAILED. 0 passed; 1 failed",
        ));
        assert_eq!(
            failed,
            "the named test command failed without the fix (exit 101)"
        );
        assert!(
            demo_result(&run(Some(101), Some(0), "error[E0425]: cannot find"))
                .ends_with(": the test did not compile")
        );
        assert!(
            demo_result(&run(Some(101), Some(0), "error: could not compile `x`"))
                .contains("did not compile")
        );
        // Passing: the tail holds only trailing `0 passed` summaries, but the full output counted a test.
        let passed = demo_result(&run(
            Some(0),
            Some(1),
            "test result: ok. 0 passed; 0 failed",
        ));
        assert_eq!(
            passed,
            "passed without the fix: the revert did not make the test fail"
        );
        assert!(demo_result(&run(Some(0), Some(0), "")).contains("ran no tests"));
        assert!(demo_result(&run(None, None, "")).starts_with("the run did not finish"));
    }

    #[test]
    fn demonstration_view_is_not_a_check_and_names_the_run() {
        let plan = RevertPlan {
            reverted: vec!["src/a.rs".into()],
            tests_removed: vec!["src/b.rs".into()],
            ..Default::default()
        };
        let run = CheckRun {
            output_tail: "tail".into(),
            ..check(false)
        };
        let view = demonstration_view(&demo_group(), &run, &plan);
        assert_eq!(view.name, "fails-without-2");
        assert_eq!(view.command, "not a check");
        assert!(view.passed);
        let record = view.demonstration.unwrap();
        assert_eq!(record.criteria, [2, 3]);
        assert_eq!(record.exit_code, Some(101));
        assert_eq!(record.reverted, ["src/a.rs"]);
        assert_eq!(record.tests_removed, ["src/b.rs"]);
        assert_eq!(record.output_tail, "tail");
        let not_run = demonstration_not_run(&demo_group(), "no scratch copy")
            .demonstration
            .unwrap();
        assert_eq!(not_run.result, "not run: no scratch copy");
        assert!(!not_run.ran && record.ran);
        assert_eq!(not_run.exit_code, None);
    }

    fn finding_at(severity: Severity, location: Option<&str>, summary: &str) -> Finding {
        Finding {
            severity,
            summary: summary.into(),
            evidence: String::new(),
            location: location.map(String::from),
            source: FindingSource::Verifier,
        }
    }

    #[test]
    fn finding_is_content_only_when_every_cited_path_is_non_code() {
        let content =
            |loc: &str| finding_is_content_only(&finding_at(Severity::Major, Some(loc), "s"));
        for loc in [
            "docs/decisions.md:3005-3053",
            "docs/x.md:3-9",
            "docs/design/diagram.png",
            "notes.md",
            "README.markdown:2",
            "CHANGELOG.md",
            "docs/a.md, CHANGELOG.md:4",
            "docs/a.md#heading",
        ] {
            assert!(content(loc), "{loc} is content-only");
        }
        for loc in [
            "src/lib.rs",
            "crates/athena-core/src/run.rs:10",
            "Cargo.toml",
            "athena.toml",
            ".github/workflows/ci.yml",
            "docs/a.md src/b.rs",
            "docs/a.md;Cargo.toml:3",
            "",
        ] {
            assert!(!content(loc), "{loc:?} is not content-only");
        }
        // No location: paths are read from the prose, and no path means not content-only.
        let prose = |s: &str| finding_is_content_only(&finding_at(Severity::Major, None, s));
        assert!(prose("D122 sits inside D121 in docs/decisions.md"));
        assert!(!prose("the entry is out of order"));
        assert!(!prose("see docs/a.md and fix src/lib.rs"));
        assert!(!prose("version 1.2 is wrong"));
        // A location wins over prose that names code.
        let located = finding_at(Severity::Major, Some("docs/a.md"), "mentions src/lib.rs");
        assert!(finding_is_content_only(&located));
    }

    #[test]
    fn only_blocker_and_major_findings_block() {
        let blocks = |s| finding_blocks(&finding_at(s, Some("src/lib.rs"), "s"));
        assert!(blocks(Severity::Blocker));
        assert!(blocks(Severity::Major));
        assert!(!blocks(Severity::Minor));
        assert!(!blocks(Severity::Nit));
    }

    #[test]
    fn the_reuse_statement_names_the_run_and_exists_only_for_the_same_sha() {
        use crate::ci_result::{CiRecord, Source, Step};
        let sha = "0123456789abcdef0123456789abcdef01234567";
        let record = CiRecord {
            source: Source::Ci,
            sha: sha.into(),
            run_address: Some("https://example.test/runs/5".into()),
            steps: vec![Step {
                name: "fmt".into(),
                conclusion: "success".into(),
                duration_s: 1.0,
            }],
            duration_s: 12.0,
        };
        let text = reuse_statement(&record, sha).unwrap();
        assert!(text.contains("runs/5") && text.contains(sha) && text.contains("fmt success"));
        assert_eq!(
            reuse_statement(&record, "fedcba9876543210fedcba9876543210fedcba98"),
            None
        );
    }

    fn criteria() -> Vec<Criterion> {
        vec![
            Criterion {
                text: "CHANGELOG.md exists".into(),
                kind: CriterionKind::Content,
            },
            Criterion {
                text: "cargo test passes".into(),
                kind: CriterionKind::Behavior,
            },
        ]
    }

    fn check(passed: bool) -> CheckRun {
        CheckRun {
            name: "test".into(),
            command: vec!["cargo".into(), "test".into()],
            exit_code: Some(if passed { 0 } else { 101 }),
            passed,
            tests_ran: Some(3),
            duration: Quantity::measured(1.0, Unit::Seconds, "clock"),
            output_tail: String::new(),
            note: None,
            failed_tests: Vec::new(),
            reused: false,
            revert_for: Vec::new(),
            queued_s: None,
            excused_tests: Vec::new(),
        }
    }

    /// A `test` check whose result was reused from a green CI run: no exit code, marked `reused`.
    fn reused_from_ci(passed: bool) -> CheckRun {
        CheckRun {
            exit_code: None,
            passed,
            reused: true,
            note: Some("result reused from the CI run for abc".into()),
            ..check(true)
        }
    }

    /// A failed `test` check that names its failing tests.
    fn failing(tests: &[&str]) -> CheckRun {
        CheckRun {
            failed_tests: tests.iter().map(|t| t.to_string()).collect(),
            ..check(false)
        }
    }

    /// A failed `test` check reused from a red CI run, with the names and tail its log gave.
    fn reused_red(tests: &[&str]) -> CheckRun {
        CheckRun {
            failed_tests: tests.iter().map(|t| t.to_string()).collect(),
            output_tail: "failing units: athena-core --lib\nlast line\n".into(),
            ..reused_from_ci(false)
        }
    }

    #[test]
    fn check_result_view_shows_names_units_and_tail_only_for_a_reused_failed_check() {
        let red = check_result_view(&reused_red(&["athena_core tests::a"]));
        assert_eq!(red.failed_tests, vec!["athena_core tests::a"]);
        assert_eq!(red.failing_units, "athena-core --lib");
        assert_eq!(red.output_tail, "last line\n");
        assert!(!red.passed);
        // No header: the whole tail is the tail.
        let plain = check_result_view(&CheckRun {
            output_tail: "just text".into(),
            ..reused_red(&[])
        });
        assert_eq!(
            (plain.failing_units.as_str(), plain.output_tail.as_str()),
            ("", "just text")
        );
        // A check Athena ran itself, failed, with names and a tail: the view is as it always was.
        let local = CheckRun {
            output_tail: "failing units: x\nboom".into(),
            ..failing(&["athena_core tests::a"])
        };
        let view = check_result_view(&local);
        assert!(view.failed_tests.is_empty() && view.output_tail.is_empty());
        assert!(view.failing_units.is_empty());
        assert_eq!(view.detail, "3 tests ran");
        // A reused check that passed shows none either.
        let green = CheckRun {
            failed_tests: vec!["x".into()],
            ..reused_from_ci(true)
        };
        assert!(check_result_view(&green).failed_tests.is_empty());
    }

    #[test]
    fn reused_red_with_names_is_compared_test_by_test() {
        let base = baseline_with(
            vec![failing(&["athena_core tests::a", "athena_core tests::b"])],
            None,
        );
        // Every name also failed on the base: pre-existing.
        assert!(is_pre_existing(
            &reused_red(&["athena_core tests::a"]),
            Some(&base)
        ));
        // One name the base did not fail: the job's own failure.
        assert!(!is_pre_existing(
            &reused_red(&["athena_core tests::a", "athena_core tests::new"]),
            Some(&base)
        ));
        // No names: the check-name rule stands, as before.
        assert!(is_pre_existing(&reused_red(&[]), Some(&base)));
    }

    #[test]
    fn reused_red_incomplete_list_is_not_pre_existing() {
        let base = baseline_with(vec![failing(&["athena_core tests::a"])], None);
        let complete = reused_red(&["athena_core tests::a"]);
        assert!(is_pre_existing(&complete, Some(&base)));
        for marker in [
            "test (shard 2) (log not read)",
            "test (shard 2) (no failing tests listed)",
            "test (shard 2) (did not finish)",
            "(list cut at 50)",
        ] {
            let incomplete = reused_red(&["athena_core tests::a", marker]);
            assert!(
                !is_pre_existing(&incomplete, Some(&base)),
                "{marker} must not be excused by the base"
            );
            let (new, old) = failure_split(&incomplete, Some(&base));
            assert_eq!(
                (new, old),
                (
                    vec![marker.to_string()],
                    vec!["athena_core tests::a".to_string()]
                )
            );
        }
    }

    fn output(commands: Vec<&str>, findings: Vec<FindingOutput>) -> VerdictOutput {
        VerdictOutput {
            verdict: VerdictValue::Pass,
            criteria: vec![
                CriterionVerdictOutput {
                    criterion: "CHANGELOG.md exists".into(),
                    met: true,
                    evidence: "read it".into(),
                    commands: vec![],
                },
                CriterionVerdictOutput {
                    criterion: "cargo test passes".into(),
                    met: true,
                    evidence: "ran it".into(),
                    commands: commands.into_iter().map(String::from).collect(),
                },
            ],
            findings,
            request_misread: false,
            request_misread_reason: None,
            summary: "ok".into(),
        }
    }

    fn judge_with(out: &VerdictOutput, ran: &[String], checks: &[CheckRun]) -> Judgment {
        judge(&VerdictInputs {
            criteria: &criteria(),
            checks,
            output: Some(out),
            commands_run: ran,
            changed_paths: &[],
            candidate_tree: None,
            checks_tree: None,
            system_fault: None,
            verifier_failure: None,
            map_base: None,
            map_candidate: None,
            baseline: None,
            replay: None,
        })
    }

    fn baseline_with(checks: Vec<CheckRun>, note: Option<&str>) -> Baseline {
        Baseline {
            job: athena_data::JobId::parse("20261018-073510-m3yh").unwrap(),
            base_commit: "a".repeat(40),
            before_invocation: 1,
            checks,
            note: note.map(String::from),
            reused_from: None,
        }
    }

    fn judge_against(baseline: Option<&Baseline>, checks: &[CheckRun]) -> Judgment {
        let ran = ["cargo test".to_string()];
        judge(&VerdictInputs {
            criteria: &criteria(),
            checks,
            output: Some(&output(vec!["cargo test"], vec![])),
            commands_run: &ran,
            changed_paths: &[],
            candidate_tree: None,
            checks_tree: None,
            system_fault: None,
            verifier_failure: None,
            map_base: None,
            map_candidate: None,
            baseline,
            replay: None,
        })
    }

    /// The verifier ran nothing; `recorded` is Athena's check list, run on `checks_tree`, judged for `candidate_tree`.
    fn judge_recorded(
        recorded: &[CheckRun],
        candidate_tree: Option<&str>,
        checks_tree: Option<&str>,
        cited: Vec<&str>,
    ) -> Judgment {
        judge_recorded_for(recorded, candidate_tree, checks_tree, cited, &[])
    }

    /// As `judge_recorded`, for a change that touches `changed_paths`.
    fn judge_recorded_for(
        recorded: &[CheckRun],
        candidate_tree: Option<&str>,
        checks_tree: Option<&str>,
        cited: Vec<&str>,
        changed_paths: &[String],
    ) -> Judgment {
        judge(&VerdictInputs {
            criteria: &criteria(),
            checks: recorded,
            output: Some(&output(cited, vec![])),
            commands_run: &[],
            changed_paths,
            candidate_tree,
            checks_tree,
            system_fault: None,
            verifier_failure: None,
            map_base: None,
            map_candidate: None,
            baseline: None,
            replay: None,
        })
    }

    fn judge_replay(replay: Option<&Replay>) -> Judgment {
        let ran = ["cargo test".to_string()];
        judge(&VerdictInputs {
            criteria: &criteria(),
            checks: &[check(true)],
            output: Some(&output(vec!["cargo test"], vec![])),
            commands_run: &ran,
            changed_paths: &[],
            candidate_tree: None,
            checks_tree: None,
            system_fault: None,
            verifier_failure: None,
            map_base: None,
            map_candidate: None,
            baseline: None,
            replay,
        })
    }

    fn judge_failure(
        failure: Option<VerifierFailure>,
        out: Option<&VerdictOutput>,
        checks: &[CheckRun],
    ) -> Judgment {
        let ran = ["cargo test".to_string()];
        judge(&VerdictInputs {
            criteria: &criteria(),
            checks,
            output: out,
            commands_run: &ran,
            changed_paths: &[],
            candidate_tree: None,
            checks_tree: None,
            system_fault: None,
            verifier_failure: failure,
            map_base: None,
            map_candidate: None,
            baseline: None,
            replay: None,
        })
    }

    #[test]
    fn a_verifier_that_times_out_is_unjudged_never_a_pass() {
        let detail = "deadline of 1s reached";
        // No verdict: every criterion is unjudged, and the reason is the unjudged one, not a judged failure.
        let none = judge_failure(
            Some(VerifierFailure::TimedOut(detail.into())),
            None,
            &[check(true)],
        );
        assert_eq!(none.final_verdict, Verdict::Fail);
        assert_eq!(none.agent_verdict, None);
        assert_eq!(
            none.reasons,
            vec![format!("{UNJUDGED_REASON_PREFIX}: {detail}")]
        );
        assert!(none.reasons[0].contains("unjudged"));
        assert!(!none.reasons.iter().any(|r| r.contains("did not complete")));
        assert!(
            !none
                .reasons
                .iter()
                .any(|r| r.contains("returned no verdict"))
        );
        assert_eq!(none.criteria.len(), 2);
        for c in &none.criteria {
            assert!(!c.met);
            assert!(c.evidence.contains("unjudged"), "{}", c.evidence);
            assert!(!c.evidence.contains("did not assess"), "{}", c.evidence);
        }
        // Even with a passing verdict in hand, a timeout never yields a pass.
        let out = output(vec!["cargo test"], vec![]);
        let with_pass = judge_failure(
            Some(VerifierFailure::TimedOut(detail.into())),
            Some(&out),
            &[check(true)],
        );
        assert_eq!(with_pass.final_verdict, Verdict::Fail);
        assert!(with_pass.reasons[0].contains("unjudged"));
        // Without the timeout the same inputs pass.
        let ok = judge_failure(None, Some(&out), &[check(true)]);
        assert_eq!(ok.final_verdict, Verdict::Pass);
    }

    #[test]
    fn non_timeout_incomplete_failure_keeps_the_did_not_complete_reason() {
        let j = judge_failure(
            Some(VerifierFailure::Incomplete("x".into())),
            None,
            &[check(true)],
        );
        assert_eq!(j.final_verdict, Verdict::Fail);
        assert_eq!(j.reasons, vec!["the verifier did not complete: x"]);
        for c in &j.criteria {
            assert_eq!(c.evidence, "the verifier did not assess this criterion");
            assert!(!c.evidence.contains("unjudged"));
        }
    }

    #[test]
    fn non_timeout_failing_check_and_judged_fail_keep_their_reasons() {
        // A failing check fails an otherwise passing verdict, with its existing reason.
        let out = output(vec!["cargo test"], vec![]);
        let failing_check = judge_failure(None, Some(&out), &[check(false)]);
        assert_eq!(failing_check.final_verdict, Verdict::Fail);
        assert!(
            failing_check.reasons.iter().any(|r| r.contains("failed")),
            "{:?}",
            failing_check.reasons
        );
        assert!(!failing_check.reasons.iter().any(|r| r.contains("unjudged")));
        // A judged fail verdict keeps its reason.
        let mut failed = output(vec!["cargo test"], vec![]);
        failed.verdict = VerdictValue::Fail;
        let judged = judge_failure(None, Some(&failed), &[check(true)]);
        assert_eq!(judged.final_verdict, Verdict::Fail);
        assert_eq!(judged.agent_verdict, Some(Verdict::Fail));
        assert_eq!(judged.reasons, vec!["the verifier's verdict is fail"]);
    }

    #[test]
    fn replay_hold_is_a_blocker_that_names_the_list_and_fails_an_otherwise_passing_verdict() {
        use athena_data::records::ReplayRefusal;
        let id = |s: &str| athena_data::JobId::parse(s).unwrap();
        let mut replay = Replay {
            job: id("20261018-073510-m3yh"),
            base_commit: "a".repeat(40),
            candidate_commit: "b".repeat(40),
            window: 50,
            total: 10,
            newly_refused: vec![
                ReplayRefusal {
                    job: id("20261001-000000-aaaa"),
                    reason: "criterion 1 cites the producer's report".into(),
                },
                ReplayRefusal {
                    job: id("20261001-000001-bbbb"),
                    reason: "no governance file".into(),
                },
            ],
            held: true,
            intended: false,
            no_replay: None,
        };
        assert_eq!(judge_replay(None).final_verdict, Verdict::Pass);
        let held = judge_replay(Some(&replay));
        assert_eq!(held.final_verdict, Verdict::Fail);
        let blocker = held
            .findings
            .iter()
            .find(|f| f.severity == Severity::Blocker)
            .expect("a blocker");
        assert_eq!(blocker.source, FindingSource::Athena);
        let text = format!("{} {}", blocker.summary, blocker.evidence);
        assert!(text.contains("2 of 10"), "{text}");
        for needle in [
            "20261001-000000-aaaa",
            "20261001-000001-bbbb",
            "criterion 1 cites the producer's report",
        ] {
            assert!(text.contains(needle), "{needle}: {text}");
        }
        assert!(
            held.reasons
                .iter()
                .any(|r| r.contains("newly refuses 2 of 10")),
            "{:?}",
            held.reasons
        );
        // The same list, not held, is only a record.
        replay.held = false;
        assert_eq!(judge_replay(Some(&replay)).final_verdict, Verdict::Pass);
    }

    fn d43_finding(j: &Judgment) -> Option<&Finding> {
        j.findings.iter().find(|f| f.summary.contains("D43"))
    }

    #[test]
    fn a_passing_check_recorded_on_the_same_tree_counts_as_run() {
        let j = judge_recorded(&[check(true)], Some("abc"), Some("abc"), vec!["cargo test"]);
        assert!(j.criteria[1].met);
        assert!(j.criteria[1].commands_verified);
        assert!(d43_finding(&j).is_none());
    }

    #[test]
    fn a_failed_recorded_check_does_not_count_as_run() {
        let j = judge_recorded(
            &[check(false)],
            Some("abc"),
            Some("abc"),
            vec!["cargo test"],
        );
        assert!(!j.criteria[1].met);
        assert!(!j.criteria[1].commands_verified);
        let finding = d43_finding(&j).expect("D43 finding");
        assert!(
            finding
                .evidence
                .contains("cited but not seen running: `cargo test`")
        );
    }

    #[test]
    fn a_passing_check_recorded_on_another_tree_does_not_count_as_run() {
        for checks_tree in [Some("def"), None] {
            let j = judge_recorded(&[check(true)], Some("abc"), checks_tree, vec!["cargo test"]);
            assert!(!j.criteria[1].met, "{checks_tree:?}");
            assert!(!j.criteria[1].commands_verified);
            assert!(d43_finding(&j).is_some());
        }
        // No candidate tree known: nothing can match.
        let j = judge_recorded(&[check(true)], None, None, vec!["cargo test"]);
        assert!(!j.criteria[1].met);
    }

    #[test]
    fn a_placeholder_record_without_an_exit_code_does_not_count_as_run() {
        let mut placeholder = check(true);
        placeholder.exit_code = None;
        let j = judge_recorded(&[placeholder], Some("abc"), Some("abc"), vec!["cargo test"]);
        assert!(!j.criteria[1].met);
        assert!(d43_finding(&j).is_some());
    }

    #[test]
    fn a_passing_check_reused_from_ci_on_the_same_commit_counts_as_run() {
        let j = judge_recorded(
            &[reused_from_ci(true)],
            Some("abc"),
            Some("abc"),
            vec!["cargo test"],
        );
        assert!(j.criteria[1].met);
        assert!(j.criteria[1].commands_verified);
        assert!(d43_finding(&j).is_none());
        // fmt and clippy reused from CI count the same way, by their command text.
        let named = |name: &str, command: &[&str]| CheckRun {
            name: name.into(),
            command: command.iter().map(|s| s.to_string()).collect(),
            ..reused_from_ci(true)
        };
        let recorded = [
            named("fmt", &["cargo", "fmt", "--all", "--check"]),
            named("clippy", &["cargo", "clippy", "--all-targets"]),
            named("test", &["cargo", "test", "--locked"]),
        ];
        for cited in ["cargo fmt --all --check", "cargo clippy --all-targets"] {
            let j = judge_recorded(&recorded, Some("abc"), Some("abc"), vec![cited]);
            assert!(j.criteria[1].commands_verified, "{cited}");
            assert!(d43_finding(&j).is_none(), "{cited}");
        }
    }

    #[test]
    fn a_check_reused_from_ci_for_another_commit_does_not_count_as_run() {
        for checks_tree in [Some("def"), None] {
            let j = judge_recorded(
                &[reused_from_ci(true)],
                Some("abc"),
                checks_tree,
                vec!["cargo test"],
            );
            assert!(!j.criteria[1].met, "{checks_tree:?}");
            assert!(!j.criteria[1].commands_verified);
            assert!(d43_finding(&j).is_some());
        }
    }

    #[test]
    fn a_failed_check_reused_from_ci_does_not_count_as_run() {
        let j = judge_recorded(
            &[reused_from_ci(false)],
            Some("abc"),
            Some("abc"),
            vec!["cargo test"],
        );
        assert!(!j.criteria[1].met);
        assert!(!j.criteria[1].commands_verified);
        assert!(d43_finding(&j).is_some());
    }

    #[test]
    fn a_skipped_check_that_was_not_reused_does_not_count_as_run() {
        let skipped = CheckRun {
            exit_code: None,
            note: Some("not run: CI was not green for abc".into()),
            ..check(true)
        };
        assert!(!skipped.reused);
        let j = judge_recorded(&[skipped], Some("abc"), Some("abc"), vec!["cargo test"]);
        assert!(!j.criteria[1].met);
        assert!(!j.criteria[1].commands_verified);
        assert!(d43_finding(&j).is_some());
    }

    fn paths(list: &[&str]) -> Vec<String> {
        list.iter().map(|p| p.to_string()).collect()
    }

    /// The record Athena writes for clippy on `changed`: built by the real `skip_note` and `skipped_run`
    /// with the docs-only patterns, so a change in the note wording breaks the tests that use it.
    fn clippy_skipped_for(changed: &[String]) -> CheckRun {
        let spec = crate::capability::CheckSpec {
            name: "clippy".into(),
            run: ["cargo", "clippy", "--all-targets"]
                .map(String::from)
                .to_vec(),
            kind: athena_data::config::CheckKind::Command,
            skip_when_only: Some(vec!["docs/".into(), "*.md".into()]),
        };
        let note = crate::checks::skip_note(&spec, changed).expect("the change is docs-only");
        crate::checks::skipped_run(&spec, note)
    }

    #[test]
    fn a_docs_only_change_counts_a_docs_skipped_check_and_a_ci_reused_check_as_seen() {
        let changed = paths(&["docs/design/many-agents.md", "README.md"]);
        let recorded = [clippy_skipped_for(&changed), reused_from_ci(true)];
        let cited = vec!["cargo clippy --all-targets", "cargo test"];
        let j = judge_recorded_for(&recorded, Some("abc"), Some("abc"), cited, &changed);
        assert!(j.criteria[1].met, "{:?}", j.findings);
        assert!(j.criteria[1].commands_verified);
        assert!(d43_finding(&j).is_none(), "{:?}", j.findings);
        assert_eq!(j.final_verdict, Verdict::Pass, "{:?}", j.reasons);
    }

    #[test]
    fn a_code_change_does_not_count_a_skipped_check_as_seen() {
        let skipped = clippy_skipped_for(&paths(&["docs/a.md"]));
        let cited = "cargo clippy --all-targets";
        // A code path, a mixed list and an unknown (empty) list are none of them docs-only.
        for changed in [
            paths(&["crates/athena-core/src/verify.rs"]),
            paths(&["crates/athena-core/src/verify.rs", "docs/a.md"]),
            paths(&["docs/a.md", "Cargo.toml"]),
            paths(&[]),
        ] {
            let j = judge_recorded_for(
                std::slice::from_ref(&skipped),
                Some("abc"),
                Some("abc"),
                vec![cited],
                &changed,
            );
            assert_unseen(&j, cited);
        }
    }

    #[test]
    fn on_a_docs_only_change_only_a_docs_path_skip_that_passed_on_the_same_tree_counts() {
        let changed = paths(&["docs/a.md"]);
        let docs_skip = clippy_skipped_for(&changed);
        let cited = "cargo clippy --all-targets";
        let judged = |record: CheckRun, checks_tree: Option<&str>| {
            judge_recorded_for(&[record], Some("abc"), checks_tree, vec![cited], &changed)
        };
        // The baseline: the docs-only skip counts.
        assert!(judged(docs_skip.clone(), Some("abc")).criteria[1].commands_verified);
        // Another skip reason (CI not green) does not.
        let other_reason = CheckRun {
            note: Some("not run: CI was not green for abc".into()),
            ..docs_skip.clone()
        };
        assert_unseen(&judged(other_reason, Some("abc")), cited);
        // A record with no note does not.
        let no_note = CheckRun {
            note: None,
            ..docs_skip.clone()
        };
        assert_unseen(&judged(no_note, Some("abc")), cited);
        // A failed record does not.
        let failed = CheckRun {
            passed: false,
            ..docs_skip.clone()
        };
        assert_unseen(&judged(failed, Some("abc")), cited);
        // A skip recorded on another tree does not.
        assert_unseen(&judged(docs_skip.clone(), Some("def")), cited);
        assert_unseen(&judged(docs_skip, None), cited);
    }

    #[test]
    fn a_command_neither_run_nor_recorded_is_unseen_and_a_recorded_one_needs_the_same_text() {
        let j = judge_recorded(&[], Some("abc"), Some("abc"), vec!["cargo test"]);
        assert!(!j.criteria[1].met);
        let j = judge_recorded(
            &[check(true)],
            Some("abc"),
            Some("abc"),
            vec!["cargo clippy"],
        );
        assert!(!j.criteria[1].met);
        let j = judge_recorded(&[check(true)], Some("abc"), Some("abc"), vec![]);
        assert!(!j.criteria[1].met);
        assert!(
            d43_finding(&j)
                .unwrap()
                .evidence
                .contains("it cites no command")
        );
    }

    const REVERT_COMMAND: &str = "cargo test --locked -p athena-core verify";

    /// Athena's stored "fails without the fix" run for `for_criteria`: the shape of job
    /// 20261104-081830-js1p (exit 101 on the reverted copy), `passed` true because it is not a check.
    fn revert_check(exit: Option<i32>, for_criteria: &[u32]) -> CheckRun {
        CheckRun {
            name: "fails-without-1".into(),
            command: REVERT_COMMAND.split(' ').map(String::from).collect(),
            exit_code: exit,
            passed: true,
            tests_ran: Some(2),
            output_tail: "test result: FAILED. 0 passed; 2 failed".into(),
            revert_for: for_criteria.to_vec(),
            ..check(true)
        }
    }

    fn assert_unseen(j: &Judgment, cited: &str) {
        assert!(!j.criteria[1].commands_verified, "{cited}");
        assert!(!j.criteria[1].met, "{cited}");
        let finding = d43_finding(j).unwrap_or_else(|| panic!("no D43 finding for {cited}"));
        assert_eq!(finding.severity, Severity::Major);
        assert!(
            finding
                .evidence
                .contains(&format!("cited but not seen running: `{cited}`")),
            "{}",
            finding.evidence
        );
    }

    #[test]
    fn a_recorded_revert_run_cited_by_command_counts_as_seen_running() {
        let j = judge_recorded(
            &[check(true), revert_check(Some(101), &[2])],
            Some("abc"),
            Some("abc"),
            vec![REVERT_COMMAND],
        );
        assert!(j.criteria[1].commands_verified);
        assert!(j.criteria[1].met);
        assert!(d43_finding(&j).is_none(), "{:?}", j.findings);
        assert_eq!(j.final_verdict, Verdict::Pass, "{:?}", j.reasons);
    }

    #[test]
    fn a_recorded_revert_run_cited_by_its_record_name_counts_as_seen_running() {
        let j = judge_recorded(
            &[revert_check(Some(101), &[2])],
            Some("abc"),
            Some("abc"),
            vec!["fails-without-1"],
        );
        assert!(j.criteria[1].commands_verified);
        assert!(j.criteria[1].met);
        assert!(d43_finding(&j).is_none(), "{:?}", j.findings);
    }

    #[test]
    fn a_revert_run_that_did_not_finish_or_is_from_another_tree_stays_unseen() {
        for cited in [REVERT_COMMAND, "fails-without-1"] {
            let unfinished = judge_recorded(
                &[revert_check(None, &[2])],
                Some("abc"),
                Some("abc"),
                vec![cited],
            );
            assert_unseen(&unfinished, cited);
            let other = judge_recorded(
                &[revert_check(Some(101), &[2])],
                Some("abc"),
                Some("def"),
                vec![cited],
            );
            assert_unseen(&other, cited);
            let unknown_tree = judge_recorded(
                &[revert_check(Some(101), &[2])],
                Some("abc"),
                None,
                vec![cited],
            );
            assert_unseen(&unknown_tree, cited);
        }
    }

    #[test]
    fn a_command_or_name_nobody_ran_or_recorded_stays_unseen_beside_a_revert_run() {
        let recorded = [revert_check(Some(101), &[2])];
        for cited in [
            "cargo test --locked -p athena-core other",
            "fails-without-2",
        ] {
            let j = judge_recorded(&recorded, Some("abc"), Some("abc"), vec![cited]);
            assert_unseen(&j, cited);
        }
    }

    #[test]
    fn a_revert_run_counts_only_for_the_criteria_it_demonstrates() {
        // Recorded for criterion 3, cited by criterion 2: unseen, by command and by name. An exit-0 record
        // (the demonstration still passed without the fix) must not leak into the job-wide list either.
        for exit in [101, 0] {
            for cited in [REVERT_COMMAND, "fails-without-1"] {
                let j = judge_recorded(
                    &[revert_check(Some(exit), &[3])],
                    Some("abc"),
                    Some("abc"),
                    vec![cited],
                );
                assert_unseen(&j, cited);
            }
        }
        // Recorded for criteria 2 and 3: each of them sees it. Criterion 3 here is a third behavior one.
        let three = vec![
            Criterion {
                text: "a".into(),
                kind: CriterionKind::Behavior,
            },
            Criterion {
                text: "b".into(),
                kind: CriterionKind::Behavior,
            },
            Criterion {
                text: "c".into(),
                kind: CriterionKind::Behavior,
            },
        ];
        let mut out = output(vec![], vec![]);
        out.criteria = ["a", "b", "c"]
            .iter()
            .map(|t| CriterionVerdictOutput {
                criterion: (*t).into(),
                met: true,
                evidence: "ran it".into(),
                commands: vec![REVERT_COMMAND.into()],
            })
            .collect();
        let recorded = [revert_check(Some(0), &[2, 3])];
        let j = judge(&VerdictInputs {
            criteria: &three,
            checks: &recorded,
            output: Some(&out),
            commands_run: &[],
            changed_paths: &[],
            candidate_tree: Some("abc"),
            checks_tree: Some("abc"),
            system_fault: None,
            verifier_failure: None,
            map_base: None,
            map_candidate: None,
            baseline: None,
            replay: None,
        });
        // Criterion 1 is not in `revert_for`; criteria 2 and 3 are, and an exit-0 run still counts as run.
        let verified: Vec<bool> = j.criteria.iter().map(|c| c.commands_verified).collect();
        assert_eq!(verified, [false, true, true]);
        assert!(!j.criteria[0].met && j.criteria[1].met && j.criteria[2].met);
    }

    #[test]
    fn a_revert_run_never_blocks_the_verdict_or_counts_as_a_failed_check() {
        let j = judge_recorded(
            &[check(true), revert_check(Some(101), &[2])],
            Some("abc"),
            Some("abc"),
            vec!["cargo test"],
        );
        assert_eq!(j.final_verdict, Verdict::Pass, "{:?}", j.reasons);
        assert!(j.reasons.is_empty(), "{:?}", j.reasons);
    }

    #[test]
    fn revert_record_keeps_the_run_and_marks_the_criteria_it_is_for() {
        let group = DemonstrationGroup {
            criteria: vec![2, 3],
            command: "cargo test --locked demo".into(),
            argv: demonstration_command("cargo test --locked demo"),
        };
        let run = CheckRun {
            name: "something-else".into(),
            command: vec!["sh".into(), "-c".into(), "mapped".into()],
            exit_code: Some(101),
            passed: false,
            failed_tests: vec!["demo x".into()],
            output_tail: "test demo ... FAILED".into(),
            tests_ran: Some(1),
            ..check(false)
        };
        let record = revert_record(&group, &run);
        assert_eq!(record.name, "fails-without-2");
        assert_eq!(record.name, demonstration_name(&group));
        let shown = demonstration_view(&group, &run, &RevertPlan::default());
        assert_eq!(record.name, shown.name);
        assert_eq!(record.command, ["cargo", "test", "--locked", "demo"]);
        assert_eq!(record.revert_for, [2, 3]);
        assert!(record.passed && record.failed_tests.is_empty());
        assert_eq!(record.exit_code, Some(101));
        assert_eq!(record.tests_ran, Some(1));
        assert_eq!(record.output_tail, "test demo ... FAILED");
    }

    #[test]
    fn a_check_failing_on_the_base_and_again_is_pre_existing_and_does_not_fail_the_verdict() {
        let base = baseline_with(vec![check(false)], None);
        let mut now = vec![check(false)];
        mark_pre_existing(&mut now, Some(&base));
        assert!(
            now[0]
                .note
                .as_deref()
                .unwrap()
                .starts_with(PRE_EXISTING_NOTE)
        );
        let j = judge_against(Some(&base), &now);
        assert_eq!(j.final_verdict, Verdict::Pass, "{:?}", j.reasons);
        assert!(j.reasons.is_empty(), "{:?}", j.reasons);
        // Marking twice changes nothing.
        let once = now.clone();
        mark_pre_existing(&mut now, Some(&base));
        assert_eq!(now, once);
        // judge alone, with no mark applied, reaches the same verdict.
        let j = judge_against(Some(&base), &[check(false)]);
        assert_eq!(j.final_verdict, Verdict::Pass, "{:?}", j.reasons);
    }

    #[test]
    fn a_new_failing_test_beside_one_failing_on_the_base_is_not_pre_existing() {
        let base = baseline_with(vec![failing(&["lib X"])], None);
        // Base {X}, now {X, Y}: the check is the job's, and the verdict names Y.
        let mut now = vec![failing(&["lib X", "lib Y"])];
        assert!(!is_pre_existing(&now[0], Some(&base)));
        mark_pre_existing(&mut now, Some(&base));
        assert_eq!(now[0].note, None, "not marked pre-existing");
        let j = judge_against(Some(&base), &now);
        assert_eq!(j.final_verdict, Verdict::Fail);
        assert!(j.reasons.iter().any(|r| r == "check test failed"));
        let finding = j.findings.iter().find(|f| f.summary.contains("Check test"));
        let text = finding.map(|f| f.evidence.clone()).unwrap_or_default();
        assert!(text.contains("newly failing: lib Y"), "{text}");
        // Base {X}, now {X}: still pre-existing, and the verdict passes.
        let mut same = vec![failing(&["lib X"])];
        assert!(is_pre_existing(&same[0], Some(&base)));
        mark_pre_existing(&mut same, Some(&base));
        assert!(
            same[0]
                .note
                .as_deref()
                .unwrap()
                .starts_with(PRE_EXISTING_NOTE)
        );
        assert_eq!(
            judge_against(Some(&base), &same).final_verdict,
            Verdict::Pass
        );
        // Fewer failures than the base is still pre-existing.
        let fewer = baseline_with(vec![failing(&["lib X", "lib Z"])], None);
        assert!(is_pre_existing(&failing(&["lib X"]), Some(&fewer)));
        // A different single failure is new.
        assert!(!is_pre_existing(&failing(&["lib Y"]), Some(&base)));
    }

    #[test]
    fn the_same_test_name_in_another_binary_is_a_new_failure() {
        let base = baseline_with(vec![failing(&["a X"])], None);
        assert!(is_pre_existing(&failing(&["a X"]), Some(&base)));
        assert!(!is_pre_existing(&failing(&["a X", "b X"]), Some(&base)));
    }

    #[test]
    fn a_crashed_binary_is_new_unless_the_base_crashed_the_same_way() {
        let base = baseline_with(vec![failing(&["a X"])], None);
        let crashed = failing(&["a X", "b (did not finish)"]);
        assert!(!is_pre_existing(&crashed, Some(&base)));
        assert_eq!(
            judge_against(Some(&base), std::slice::from_ref(&crashed)).final_verdict,
            Verdict::Fail
        );
        let base_crashed = baseline_with(vec![failing(&["a X", "b (did not finish)"])], None);
        assert!(is_pre_existing(&crashed, Some(&base_crashed)));
    }

    #[test]
    fn with_no_names_on_either_side_the_check_name_rule_stands() {
        let named = baseline_with(vec![failing(&["lib X"])], None);
        let unnamed = baseline_with(vec![check(false)], None);
        // The base named tests, the candidate none (a build error, a timeout): excused as before.
        assert!(is_pre_existing(&check(false), Some(&named)));
        // The candidate named tests, the base none: excused as before.
        assert!(is_pre_existing(&failing(&["lib Y"]), Some(&unnamed)));
        assert!(is_pre_existing(&check(false), Some(&unnamed)));
        // A check that passed is never pre-existing, with or without names.
        assert!(!is_pre_existing(&check(true), Some(&named)));
    }

    #[test]
    fn the_finding_for_a_failed_check_separates_new_from_base_failures() {
        let base = baseline_with(vec![failing(&["lib X"])], None);
        let j = judge_against(Some(&base), &[failing(&["lib X", "lib Y"])]);
        assert_eq!(
            j.reasons
                .iter()
                .filter(|r| *r == "check test failed")
                .count(),
            1
        );
        let found: Vec<_> = j
            .findings
            .iter()
            .filter(|f| f.summary.starts_with("Check test:"))
            .collect();
        assert_eq!(found.len(), 1, "one finding, not a second blocker");
        assert_eq!(found[0].severity, Severity::Minor);
        assert_eq!(found[0].source, FindingSource::Athena);
        assert!(
            found[0]
                .summary
                .contains("1 test(s) newly failing, 1 already failing")
        );
        assert_eq!(
            found[0].evidence,
            "newly failing: lib Y; already failing on the base: lib X"
        );
        assert_eq!(j.reasons.len(), 1, "{:?}", j.reasons);
        // Only new names: no already part.
        let j = judge_against(None, &[failing(&["lib Y"])]);
        let f = j
            .findings
            .iter()
            .find(|f| f.summary.starts_with("Check test:"));
        assert_eq!(f.unwrap().evidence, "newly failing: lib Y");
        // No names: no finding. Fully pre-existing: none either.
        assert!(judge_against(None, &[check(false)]).findings.is_empty());
        assert!(
            judge_against(Some(&base), &[failing(&["lib X"])])
                .findings
                .is_empty()
        );
    }

    fn excused(test: &str, reason: &str) -> ExcusedTest {
        ExcusedTest {
            test: test.into(),
            reason: reason.into(),
        }
    }

    const RERUN_REASON: &str = "failed when re-run on the base commit (re-run 1 of 2)";

    #[test]
    fn excused_tests_verdict_a_test_that_also_failed_in_the_baseline_does_not_block() {
        // Case A: the baseline run failed `lib a`, and so does the candidate's `test` check.
        let base = baseline_with(vec![failing(&["lib a"])], None);
        let mut now = vec![failing(&["lib a"])];
        record_excused(&mut now, Some(&base));
        mark_pre_existing(&mut now, Some(&base));
        assert_eq!(
            now[0].excused_tests,
            vec![excused("lib a", EXCUSED_BY_BASELINE)]
        );
        let j = judge_against(Some(&base), &now);
        assert_eq!(j.final_verdict, Verdict::Pass, "{:?}", j.reasons);
        // Calling it again changes nothing.
        record_excused(&mut now, Some(&base));
        assert_eq!(now[0].excused_tests.len(), 1);
    }

    #[test]
    fn excused_tests_verdict_a_test_excused_by_a_base_rerun_does_not_block() {
        // Case B: the baseline passed the check, so only the re-run can excuse `lib b`.
        let base = baseline_with(vec![check(true)], None);
        let mut run = failing(&["lib b"]);
        assert!(!is_pre_existing(&run, Some(&base)));
        assert_eq!(
            judge_against(Some(&base), std::slice::from_ref(&run)).final_verdict,
            Verdict::Fail
        );
        run.excused_tests = vec![excused("lib b", RERUN_REASON)];
        assert!(is_pre_existing(&run, Some(&base)));
        let mut now = vec![run];
        record_excused(&mut now, Some(&base));
        mark_pre_existing(&mut now, Some(&base));
        assert!(is_excused_failure(&now[0]));
        let j = judge_against(Some(&base), &now);
        assert_eq!(j.final_verdict, Verdict::Pass, "{:?}", j.reasons);
        // No baseline at all: the same record still excuses.
        assert_eq!(judge_against(None, &now).final_verdict, Verdict::Pass);
    }

    #[test]
    fn excused_tests_verdict_one_test_that_is_neither_in_the_baseline_nor_excused_still_blocks() {
        // Case C: `lib a` was in the baseline, `lib c` is in neither list.
        let base = baseline_with(vec![failing(&["lib a"])], None);
        let mut now = vec![failing(&["lib a", "lib c"])];
        record_excused(&mut now, Some(&base));
        mark_pre_existing(&mut now, Some(&base));
        assert!(!is_pre_existing(&now[0], Some(&base)));
        assert!(!is_excused_failure(&now[0]));
        let j = judge_against(Some(&base), &now);
        assert_eq!(j.final_verdict, Verdict::Fail);
        assert!(j.reasons.iter().any(|r| r == "check test failed"));
        let finding = j
            .findings
            .iter()
            .find(|f| f.summary.starts_with("Check test: 1 test(s) newly failing"))
            .expect("the newly failing finding");
        assert!(finding.evidence.contains("newly failing: lib c"));
        assert!(
            finding
                .evidence
                .contains("already failing on the base: lib a")
        );
        // A re-run excusal for the other test leaves `lib c` blocking.
        let mut flaky = failing(&["lib b", "lib c"]);
        flaky.excused_tests = vec![excused("lib b", RERUN_REASON)];
        assert_eq!(judge_against(None, &[flaky]).final_verdict, Verdict::Fail);
    }

    #[test]
    fn excused_tests_verdict_a_name_less_check_keeps_the_check_name_rule() {
        // Excused tests never excuse a check that names no failing test.
        let mut run = check(false);
        run.excused_tests = vec![excused("lib a", RERUN_REASON)];
        assert!(!is_pre_existing(&run, None));
        assert_eq!(judge_against(None, &[run]).final_verdict, Verdict::Fail);
    }

    #[test]
    fn excused_tests_finding_names_each_test_and_its_reason() {
        let mut run = failing(&["lib a", "lib b"]);
        run.excused_tests = vec![
            excused("lib a", EXCUSED_BY_BASELINE),
            excused("lib b", RERUN_REASON),
        ];
        let mut now = vec![run];
        mark_pre_existing(&mut now, None);
        let j = judge_against(None, &now);
        assert_eq!(j.final_verdict, Verdict::Pass, "{:?}", j.reasons);
        let found: Vec<_> = j
            .findings
            .iter()
            .filter(|f| f.summary.contains("excused"))
            .collect();
        assert_eq!(found.len(), 1);
        assert_eq!(
            found[0].summary,
            "Check test: 2 failing test(s) excused, not counted against the job"
        );
        assert_eq!(found[0].severity, Severity::Minor);
        assert_eq!(found[0].source, FindingSource::Athena);
        assert_eq!(
            found[0].evidence,
            "lib a: also failed in the baseline run on the base commit; lib b: failed when re-run on the base commit (re-run 1 of 2)"
        );
        // Another test still blocks: the excused ones are listed as already failing, and the excusal
        // finding stays.
        let mut mixed = failing(&["lib a", "lib c"]);
        mixed.excused_tests = vec![excused("lib a", EXCUSED_BY_BASELINE)];
        let j = judge_against(None, &[mixed]);
        assert_eq!(j.final_verdict, Verdict::Fail);
        assert!(
            j.findings.iter().any(|f| {
                f.evidence == "newly failing: lib c; already failing on the base: lib a"
            })
        );
        assert!(
            j.findings
                .iter()
                .any(|f| f.summary.contains("1 failing test(s) excused"))
        );
    }

    #[test]
    fn a_check_that_passed_or_was_absent_at_the_base_still_fails_the_verdict() {
        let mut other = check(false);
        other.name = "fmt".into();
        let passed_before = baseline_with(vec![check(true)], None);
        let other_only = baseline_with(vec![other], None);
        for base in [Some(&passed_before), Some(&other_only), None] {
            let mut now = vec![check(false)];
            mark_pre_existing(&mut now, base);
            assert_eq!(now[0].note, None, "not marked");
            let j = judge_against(base, &now);
            assert_eq!(j.final_verdict, Verdict::Fail);
            assert!(
                j.reasons.iter().any(|r| r == "check test failed"),
                "{:?}",
                j.reasons
            );
        }
    }

    #[test]
    fn an_empty_or_noted_baseline_excuses_nothing() {
        let empty = baseline_with(vec![], None);
        let noted = baseline_with(
            vec![check(false)],
            Some("the baseline could not run: no snapshot"),
        );
        for base in [&empty, &noted] {
            let mut now = vec![check(false)];
            mark_pre_existing(&mut now, Some(base));
            assert_eq!(now[0].note, None);
            let j = judge_against(Some(base), &now);
            assert_eq!(j.final_verdict, Verdict::Fail);
            assert!(j.reasons.iter().any(|r| r == "check test failed"));
        }
    }

    #[test]
    fn a_failed_check_does_not_hide_the_criteria_the_verifier_judged() {
        let j = judge_against(None, &[check(false)]);
        assert_eq!(j.final_verdict, Verdict::Fail);
        assert!(j.criteria.iter().all(|c| c.met));
        assert!(!j.reasons.iter().any(|r| r.contains("returned no verdict")));
    }

    fn map(a: &str, b: &str) -> String {
        format!(
            "| ID | Requirement | Status |\n|---|---|---|\n| A1-1 | x | `f` | {a} |\n| A2-1 | y | `g` | {b} |\n"
        )
    }

    fn judged_with_maps(base: &str, candidate: &str) -> Judgment {
        let ran = ["cargo test".to_string()];
        judge(&VerdictInputs {
            criteria: &criteria(),
            checks: &[check(true)],
            output: Some(&output(vec!["cargo test"], vec![])),
            commands_run: &ran,
            changed_paths: &[],
            candidate_tree: None,
            checks_tree: None,
            system_fault: None,
            verifier_failure: None,
            map_base: Some(base),
            map_candidate: Some(candidate),
            baseline: None,
            replay: None,
        })
    }

    #[test]
    fn a_row_moved_to_covered_is_a_major_finding_and_the_verdict_fails() {
        for from in ["Partial: later", "Not covered"] {
            let j = judged_with_maps(&map(from, "Covered"), &map("Covered", "Covered"));
            assert_eq!(j.final_verdict, Verdict::Fail, "{from}");
            let named: Vec<_> = j
                .findings
                .iter()
                .filter(|f| f.source == FindingSource::Athena && f.severity == Severity::Major)
                .collect();
            assert_eq!(named.len(), 1, "{from}");
            assert!(named[0].summary.contains("A1-1"), "{from}");
        }
    }

    #[test]
    fn a_row_added_already_covered_is_a_major_finding() {
        let base = "| A1-1 | x | `f` | Covered |\n";
        let candidate = "| A1-1 | x | `f` | Covered |\n| A3-1 | z | `h` | Covered |\n";
        let j = judged_with_maps(base, candidate);
        assert_eq!(j.final_verdict, Verdict::Fail);
        assert_eq!(j.findings.len(), 1);
        assert!(j.findings[0].summary.contains("A3-1"));
    }

    #[test]
    fn a_row_left_covered_or_moved_away_from_covered_adds_no_finding() {
        let same = judged_with_maps(&map("Covered", "Partial"), &map("Covered", "Partial"));
        assert_eq!(same.final_verdict, Verdict::Pass);
        assert!(same.findings.is_empty());
        let away = judged_with_maps(
            &map("Covered", "Covered"),
            &map("Partial: reason", "Not covered"),
        );
        assert_eq!(away.final_verdict, Verdict::Pass);
        assert!(away.findings.is_empty());
        assert!(away.reasons.is_empty());
    }

    #[test]
    fn a_missing_map_adds_no_finding() {
        assert!(rows_newly_covered(None, None).is_empty());
        assert!(rows_newly_covered(Some("| A1-1 | x | Covered |"), None).is_empty());
    }

    #[test]
    fn a_behavior_criterion_citing_a_command_that_ran_passes() {
        // M16 (allows): a criterion citing a command that ran.
        let j = judge_with(
            &output(vec!["cargo test"], vec![]),
            &["cargo test".to_string()],
            &[check(true)],
        );
        assert_eq!(j.final_verdict, Verdict::Pass);
        assert!(verified(&j, "b", "c", "sha256:x").is_some());
    }

    #[test]
    fn a_criterion_citing_a_command_that_never_ran_is_unmet() {
        // M16 (blocks): a criterion citing a command that never ran counts as unmet.
        let j = judge_with(
            &output(vec!["cargo test --all"], vec![]),
            &["cargo build".to_string()],
            &[check(true)],
        );
        assert_eq!(j.final_verdict, Verdict::Fail);
        assert!(!j.criteria[1].met);
        assert!(
            verified(&j, "b", "c", "sha256:x").is_none(),
            "only a pass constructs Verified"
        );
    }

    fn judged_with_misread(misread: bool, reason: Option<&str>) -> Judgment {
        let mut out = output(vec!["cargo test"], vec![]);
        out.request_misread = misread;
        out.request_misread_reason = reason.map(String::from);
        judge_with(&out, &["cargo test".to_string()], &[check(true)])
    }

    #[test]
    fn a_true_request_misread_is_a_major_finding_and_the_verdict_is_not_pass() {
        let j = judged_with_misread(
            true,
            Some("The request asked for the goal, not the checklist"),
        );
        assert_eq!(j.final_verdict, Verdict::Fail);
        assert!(j.findings.iter().any(|f| f.severity == Severity::Major
            && f.source == FindingSource::Athena
            && f.evidence == "The request asked for the goal, not the checklist"));
        assert!(j.reasons.iter().any(|r| r.contains("misread the request")));
    }

    #[test]
    fn a_true_request_misread_with_a_blank_or_missing_reason_still_fails_with_a_fixed_explanation()
    {
        for reason in [None, Some(""), Some("  \n")] {
            let j = judged_with_misread(true, reason);
            assert_eq!(j.final_verdict, Verdict::Fail, "{reason:?}");
            assert!(
                j.findings
                    .iter()
                    .any(|f| f.severity == Severity::Major && f.evidence == "no explanation given"),
                "{reason:?}"
            );
            assert!(j.reasons.iter().any(|r| r.contains("misread the request")));
        }
    }

    #[test]
    fn a_false_request_misread_adds_nothing_whatever_the_reason_says() {
        for reason in [None, Some(""), Some("  \n"), Some("Looks fine, one remark")] {
            let j = judged_with_misread(false, reason);
            assert_eq!(j.final_verdict, Verdict::Pass, "{reason:?}");
            assert!(j.findings.is_empty(), "{reason:?}");
            assert!(j.reasons.is_empty(), "{reason:?}");
        }
    }

    #[test]
    fn the_sza7_reason_with_request_misread_false_adds_nothing() {
        // Replay of job 20261029-084645-sza7: the verifier wrote "None for this change." where Athena read a
        // misread, and verification failed with "the reading misread the request". The recorded text is
        // mapped into `request_misread_reason` with `request_misread` false, as the new prompt asks.
        let out: VerdictOutput = serde_json::from_value(serde_json::json!({
            "verdict": "pass",
            "criteria": [
                { "criterion": "CHANGELOG.md exists", "met": true, "evidence": "read it", "commands": [] },
                { "criterion": "cargo test passes", "met": true, "evidence": "ran it",
                  "commands": ["cargo test"] }
            ],
            "findings": [],
            "request_misread": false,
            "request_misread_reason": "None for this change.",
            "summary": "ok"
        }))
        .unwrap();
        let j = judge_with(&out, &["cargo test".to_string()], &[check(true)]);
        assert_eq!(j.final_verdict, Verdict::Pass);
        assert!(j.findings.is_empty());
        assert!(
            !j.reasons.iter().any(|r| r.contains("misread the request")),
            "{:?}",
            j.reasons
        );
    }

    fn passes_when_ran(cited: &str, ran: &str) -> bool {
        let j = judge_with(
            &output(vec![cited], vec![]),
            &[ran.to_string()],
            &[check(true)],
        );
        j.criteria[1].commands_verified && j.criteria[1].met
    }

    #[test]
    fn cited_commands_match_whole_simple_commands_inside_what_ran() {
        let t = "cargo test --locked -p athena-core verify";
        assert!(passes_when_ran(t, t), "run alone");
        assert!(
            passes_when_ran(t, &format!("cargo build && {t}")),
            "after &&"
        );
        assert!(
            passes_when_ran(t, &format!("{t} 2>&1 | tail -n 30")),
            "piped to tail"
        );
        assert!(
            passes_when_ran(&format!("{t} 2>&1"), &format!("{t} 2>&1 | tail -n 30")),
            "cited with its redirect"
        );
        assert!(
            passes_when_ran(t, &format!("a; b || {t}")),
            "after ; and ||"
        );
        assert!(
            passes_when_ran("cargo  test   --locked", "  cargo test --locked  "),
            "extra whitespace"
        );
    }

    #[test]
    fn cited_commands_with_other_arguments_or_never_run_stay_unseen() {
        let ran = "cargo test --locked -p athena-core verify && cargo fmt --check";
        assert!(!passes_when_ran(
            "cargo test --locked -p athena-core other",
            ran
        ));
        assert!(!passes_when_ran(
            "cargo test --locked -p athena-agent verify",
            ran
        ));
        assert!(!passes_when_ran("cargo clippy", ran), "never run");
        assert!(
            !passes_when_ran("cargo test --locked", ran),
            "a prefix is not a command"
        );
        assert!(
            !passes_when_ran("echo b", "echo 'a && echo b'"),
            "never matches inside quotes"
        );
        assert!(!passes_when_ran("", ran), "an empty citation");
    }

    fn judged_with_fault(fault: Option<&str>) -> Judgment {
        let ran = ["cargo test".to_string()];
        judge(&VerdictInputs {
            criteria: &criteria(),
            checks: &[check(true)],
            output: Some(&output(vec!["cargo test"], vec![])),
            commands_run: &ran,
            changed_paths: &[],
            candidate_tree: None,
            checks_tree: None,
            system_fault: fault.map(String::from),
            verifier_failure: None,
            map_base: None,
            map_candidate: None,
            baseline: None,
            replay: None,
        })
    }

    #[test]
    fn a_system_fault_is_recorded_and_never_rejects_the_work() {
        let clean = judged_with_fault(None);
        assert_eq!(clean.final_verdict, Verdict::Pass);
        assert!(clean.findings.is_empty());
        let faulted = judged_with_fault(Some("snapshot HEAD None"));
        assert_eq!(
            faulted.final_verdict,
            Verdict::Pass,
            "{:?}",
            faulted.reasons
        );
        assert!(faulted.reasons.is_empty(), "{:?}", faulted.reasons);
        assert!(faulted.findings.iter().all(|f| {
            !matches!(f.severity, Severity::Blocker | Severity::Major)
                && !f
                    .summary
                    .contains("changed its snapshot, which invalidates")
        }));
        let fault: Vec<_> = faulted
            .findings
            .iter()
            .filter(|f| f.summary.starts_with(SYSTEM_FAULT_PREFIX))
            .collect();
        assert_eq!(fault.len(), 1, "the fault is recorded once");
        assert_eq!(fault[0].evidence, "snapshot HEAD None");
        assert_eq!(fault[0].source, FindingSource::Athena);
    }

    fn soundness_finding(severity: SeverityOutput) -> FindingOutput {
        FindingOutput {
            severity,
            summary: "Soundness: the refusal rule matches common words, so it has false positives".into(),
            evidence: "The rule refuses any request holding a common word. Read the request's structure instead."
                .into(),
            location: Some("src/reading.rs".into()),
        }
    }

    #[test]
    fn soundness_finding_blocker_fails_the_verdict_with_all_criteria_met() {
        let ran = ["cargo test".to_string()];
        let j = judge_with(
            &output(
                vec!["cargo test"],
                vec![soundness_finding(SeverityOutput::Blocker)],
            ),
            &ran,
            &[check(true)],
        );
        // Every criterion is met and the check passed; the finding alone fails the verdict.
        assert!(j.criteria.iter().all(|c| c.met), "{:?}", j.criteria);
        assert_eq!(j.final_verdict, Verdict::Fail);
        assert!(
            j.reasons
                .iter()
                .any(|r| r == "1 blocker or major finding(s)"),
            "{:?}",
            j.reasons
        );
        assert!(verified(&j, "b", "c", "sha256:x").is_none());
    }

    #[test]
    fn soundness_finding_minor_or_nit_leaves_a_passing_verdict_passing() {
        let ran = ["cargo test".to_string()];
        for severity in [SeverityOutput::Minor, SeverityOutput::Nit] {
            let j = judge_with(
                &output(vec!["cargo test"], vec![soundness_finding(severity)]),
                &ran,
                &[check(true)],
            );
            assert!(j.criteria.iter().all(|c| c.met));
            assert_eq!(j.final_verdict, Verdict::Pass, "{:?}", j.reasons);
            assert!(j.reasons.is_empty(), "{:?}", j.reasons);
            assert_eq!(j.findings.len(), 1);
        }
    }

    #[test]
    fn major_findings_and_failed_checks_fail_the_verdict() {
        let major = FindingOutput {
            severity: SeverityOutput::Major,
            summary: "x".into(),
            evidence: "y".into(),
            location: None,
        };
        let ran = ["cargo test".to_string()];
        assert_eq!(
            judge_with(
                &output(vec!["cargo test"], vec![major]),
                &ran,
                &[check(true)]
            )
            .final_verdict,
            Verdict::Fail
        );
        assert_eq!(
            judge_with(&output(vec!["cargo test"], vec![]), &ran, &[check(false)]).final_verdict,
            Verdict::Fail
        );
        let minor = FindingOutput {
            severity: SeverityOutput::Minor,
            summary: "x".into(),
            evidence: "y".into(),
            location: None,
        };
        assert_eq!(
            judge_with(
                &output(vec!["cargo test"], vec![minor]),
                &ran,
                &[check(true)]
            )
            .final_verdict,
            Verdict::Pass
        );
    }

    /// The tracked files of a repository with a root and a crate `Cargo.toml` and one `src/verify.rs` in
    /// each of two crates.
    fn tree() -> Vec<String> {
        paths(&[
            "Cargo.toml",
            "README.md",
            "crates/athena-cli/src/verify.rs",
            "crates/athena-core/Cargo.toml",
            "crates/athena-core/src/verify.rs",
            "docs/design/job-planning.md",
            "xtask/tests/policy.rs",
        ])
    }

    /// A failed `test` check whose output tail is `output`.
    fn cited(output: &str) -> CheckRun {
        CheckRun {
            output_tail: output.into(),
            ..check(false)
        }
    }

    /// What a failing policy test prints: a panic site and a message that names a docs file.
    const POLICY_FAILURE: &str = "---- policy::docs stdout ----\nthread 'policy::docs' panicked at xtask/tests/policy.rs:245:9:\ndocs/design/job-planning.md:6: term\n";

    /// `judge` and `judge_with_tree` on one set of inputs: a passing verifier output citing `cargo test`.
    fn judge_both(
        baseline: Option<&Baseline>,
        checks: &[CheckRun],
        changed: &[String],
        tree: &[String],
        findings: Vec<FindingOutput>,
    ) -> (Judgment, Judgment) {
        let ran = ["cargo test".to_string()];
        let criteria = criteria();
        let out = output(vec!["cargo test"], findings);
        let inputs = VerdictInputs {
            criteria: &criteria,
            checks,
            output: Some(&out),
            commands_run: &ran,
            changed_paths: changed,
            candidate_tree: None,
            checks_tree: None,
            system_fault: None,
            verifier_failure: None,
            map_base: None,
            map_candidate: None,
            baseline,
            replay: None,
        };
        (judge(&inputs), judge_with_tree(&inputs, tree))
    }

    /// The path finding adds a finding and nothing else: criteria, verdicts and reasons are `judge`'s.
    fn assert_only_findings_added(plain: &Judgment, with_tree: &Judgment) {
        assert_eq!(plain.criteria, with_tree.criteria);
        assert_eq!(plain.agent_verdict, with_tree.agent_verdict);
        assert_eq!(plain.final_verdict, with_tree.final_verdict);
        assert_eq!(plain.reasons, with_tree.reasons);
    }

    /// The one finding `judge_with_tree` added to `plain`, which must be Minor and from Athena.
    fn the_added_finding(plain: &Judgment, with_tree: &Judgment) -> Finding {
        assert_only_findings_added(plain, with_tree);
        assert_eq!(
            with_tree.findings[..plain.findings.len()],
            plain.findings[..],
            "the findings judge made keep their place"
        );
        let added = &with_tree.findings[plain.findings.len()..];
        assert_eq!(added.len(), 1, "{added:?}");
        assert_eq!(added[0].severity, Severity::Minor);
        assert_eq!(added[0].source, FindingSource::Athena);
        assert!(!finding_blocks(&added[0]));
        added[0].clone()
    }

    #[test]
    fn failure_paths_resolves_cited_paths_against_the_tracked_files() {
        let output = "---- tests::a stdout ----\n\
            thread 'tests::a' panicked at xtask/tests/policy.rs:245:9:\n\
            docs/design/job-planning.md:6: term\n\
            \x20 --> src/verify.rs:3:1\n\
            see `./README.md` and Cargo.toml, again xtask/tests/policy.rs:300:1\n\
            took 1.5s\n\
            https://example.org/docs/a.md\n\
            /rustc/abc/library/core/src/fmt.rs:1:1\n\
            target/debug/x.rs:1\n\
            ../x.rs:1\n\
            crates/ghost/src/none.rs:9\n";
        let found = failure_paths(&cited(output), &paths(&["README.md"]), &tree());
        assert_eq!(found.touched, ["README.md"]);
        // First appearance order, no line numbers, no duplicates; the exact root Cargo.toml wins over the
        // crate one.
        assert_eq!(
            found.untouched,
            [
                "xtask/tests/policy.rs",
                "docs/design/job-planning.md",
                "Cargo.toml"
            ]
        );
        // Two tracked files end in `/src/verify.rs`: the name is neither touched nor untouched.
        assert_eq!(found.ambiguous, ["src/verify.rs"]);

        // A suffix that matches one file resolves to it, and a changed file is touched.
        let one = failure_paths(
            &cited("at athena-core/Cargo.toml:3\n"),
            &paths(&["crates/athena-core/Cargo.toml"]),
            &tree(),
        );
        assert_eq!(one.touched, ["crates/athena-core/Cargo.toml"]);
        assert!(one.untouched.is_empty() && one.ambiguous.is_empty());

        // Nothing is read for a passed check, an unknown change or an unreadable tree.
        let changed = paths(&["README.md"]);
        let passed = CheckRun {
            output_tail: output.into(),
            ..check(true)
        };
        assert_eq!(
            failure_paths(&passed, &changed, &tree()),
            FailurePaths::default()
        );
        assert_eq!(
            failure_paths(&cited(output), &[], &tree()),
            FailurePaths::default()
        );
        assert_eq!(
            failure_paths(&cited(output), &changed, &[]),
            FailurePaths::default()
        );

        // At most ten paths are listed.
        let many: Vec<String> = (0..15).map(|i| format!("f{i}.rs")).collect();
        let long: String = many.iter().map(|p| format!("{p}:1\n")).collect();
        let capped = failure_paths(&cited(&long), &paths(&["other"]), &many);
        assert_eq!(capped.untouched.len(), MAX_CITED_PATHS);
        assert_eq!(capped.untouched[0], "f0.rs");
    }

    #[test]
    fn a_failure_citing_a_path_the_job_did_not_change_carries_that_finding() {
        let changed = paths(&["crates/athena-core/src/verify.rs"]);
        let failed = cited(POLICY_FAILURE);
        let base = baseline_with(vec![check(true)], None);
        let noted = baseline_with(vec![check(true)], Some("the base did not build"));
        let without = baseline_with(vec![], None);
        let cases = [
            (
                "passed on the base",
                Some(&base),
                failed.clone(),
                "The same check passed on the base commit",
            ),
            (
                "no usable baseline",
                None,
                failed.clone(),
                "No usable baseline exists",
            ),
            (
                "baseline with a note",
                Some(&noted),
                failed.clone(),
                "the base did not build",
            ),
            (
                "no entry",
                Some(&without),
                failed.clone(),
                "The baseline holds no result for this check",
            ),
            (
                "reused",
                Some(&base),
                CheckRun {
                    output_tail: POLICY_FAILURE.into(),
                    ..reused_from_ci(false)
                },
                "read from the CI run",
            ),
        ];
        for (name, baseline, check, route) in cases {
            let (plain, with_tree) = judge_both(baseline, &[check], &changed, &tree(), vec![]);
            // The check still fails the verdict, for the same reason as before.
            assert_eq!(with_tree.final_verdict, Verdict::Fail, "{name}");
            assert_eq!(with_tree.reasons, ["check test failed"], "{name}");
            let finding = the_added_finding(&plain, &with_tree);
            assert!(
                finding
                    .summary
                    .starts_with("Failing check test cites paths"),
                "{name}: {}",
                finding.summary
            );
            assert!(
                finding.summary.contains(
                    "the job did not change: xtask/tests/policy.rs, docs/design/job-planning.md"
                ),
                "{name}: {}",
                finding.summary
            );
            assert!(!finding.summary.contains("the job changed"), "{name}");
            for text in [
                route,
                "the base commit plus the job's change",
                "does not show what caused the failure",
            ] {
                assert!(
                    finding.evidence.contains(text),
                    "{name}: {}",
                    finding.evidence
                );
            }
            assert!(!finding.evidence.contains("merged after"), "{name}");
        }

        // The same output on a failure the base also had: pre-existing, so no finding and no reason.
        let before = baseline_with(vec![check(false)], None);
        let (plain, with_tree) = judge_both(Some(&before), &[failed], &changed, &tree(), vec![]);
        assert!(with_tree.reasons.is_empty());
        assert_eq!(plain.findings, with_tree.findings);

        // Output that cites no tracked path (or only one that is not tracked) gives no finding.
        for output in ["thread 'a' panicked\n", "crates/ghost/src/none.rs:9\n", ""] {
            let (plain, with_tree) =
                judge_both(Some(&base), &[cited(output)], &changed, &tree(), vec![]);
            assert_eq!(with_tree.reasons, ["check test failed"]);
            assert_eq!(plain.findings, with_tree.findings, "{output:?}");
        }
    }

    #[test]
    fn a_failure_citing_a_path_the_job_changed_says_so() {
        let base = baseline_with(vec![check(true)], None);
        let readme = paths(&["README.md"]);

        // One cited file the job changed and one it did not.
        let both = cited("README.md:1: broken\ndocs/design/job-planning.md:6: term\n");
        let (plain, with_tree) = judge_both(Some(&base), &[both], &readme, &tree(), vec![]);
        assert_eq!(with_tree.reasons, ["check test failed"]);
        let finding = the_added_finding(&plain, &with_tree);
        assert!(finding.summary.contains("the job changed: README.md"));
        assert!(
            finding
                .summary
                .contains("the job did not change: docs/design/job-planning.md")
        );

        // Only a changed file: the finding does not claim anything was left alone.
        let (plain, with_tree) = judge_both(
            Some(&base),
            &[cited("README.md:1\n")],
            &readme,
            &tree(),
            vec![],
        );
        let finding = the_added_finding(&plain, &with_tree);
        assert!(finding.summary.contains("the job changed: README.md"));
        assert!(!finding.summary.contains("did not change"));

        // A name that matches two tracked files is neither called changed nor unchanged.
        let changed = paths(&["crates/athena-core/src/verify.rs"]);
        let (plain, with_tree) = judge_both(
            Some(&base),
            &[cited("--> src/verify.rs:3:1\n")],
            &changed,
            &tree(),
            vec![],
        );
        let finding = the_added_finding(&plain, &with_tree);
        assert!(
            finding
                .summary
                .contains("name matches several files: src/verify.rs")
        );
        assert!(!finding.summary.contains("the job changed"));
        assert!(!finding.summary.contains("did not change"));

        // No change list means the paths are unknown: no finding.
        let (plain, with_tree) =
            judge_both(Some(&base), &[cited("README.md:1\n")], &[], &tree(), vec![]);
        assert_eq!(with_tree.reasons, ["check test failed"]);
        assert_eq!(plain.findings, with_tree.findings);
    }

    #[test]
    fn path_findings_follow_every_other_finding_and_leave_the_verdict_alone() {
        let base = baseline_with(vec![check(true)], None);
        let named = |name: &str, output: &str| CheckRun {
            name: name.into(),
            ..cited(output)
        };
        let checks = [
            CheckRun {
                failed_tests: vec!["xtask policy::docs".into()],
                ..cited(POLICY_FAILURE)
            },
            named("clippy", "error: x\n --> README.md:1:1\n"),
            named("fmt", "Diff in docs/design/job-planning.md:6:\n"),
        ];
        let verifier_findings = vec![
            FindingOutput {
                severity: SeverityOutput::Blocker,
                summary: "blocker".into(),
                evidence: "b".into(),
                location: None,
            },
            FindingOutput {
                severity: SeverityOutput::Major,
                summary: "major".into(),
                evidence: "m".into(),
                location: None,
            },
        ];
        let changed = paths(&["crates/athena-core/src/verify.rs"]);
        let (plain, with_tree) =
            judge_both(Some(&base), &checks, &changed, &tree(), verifier_findings);
        assert_only_findings_added(&plain, &with_tree);
        assert_eq!(
            with_tree.reasons,
            [
                "check test failed",
                "check clippy failed",
                "check fmt failed",
                "2 blocker or major finding(s)"
            ]
        );
        // Everything judge made keeps its index; what follows is one Minor Athena finding per failed check.
        let kept = plain.findings.len();
        assert_eq!(with_tree.findings[..kept], plain.findings[..]);
        let added = &with_tree.findings[kept..];
        assert_eq!(added.len(), 3);
        for (finding, name) in added.iter().zip(["test", "clippy", "fmt"]) {
            assert_eq!(finding.severity, Severity::Minor);
            assert_eq!(finding.source, FindingSource::Athena);
            assert!(!finding_blocks(finding));
            assert!(
                finding
                    .summary
                    .starts_with(&format!("Failing check {name} cites paths"))
            );
        }
        // The first five findings, which a rejected job shows the owner, still hold the verifier's.
        let shown: Vec<&Finding> = with_tree.findings.iter().take(5).collect();
        for severity in [Severity::Blocker, Severity::Major] {
            assert!(shown.iter().any(|f| f.severity == severity), "{shown:?}");
        }
    }

    const CHANGE_FRAGMENT: &str = include_str!("../../athena-cap-change/prompts/verifier.md");
    const STUDY_FRAGMENT: &str = include_str!("../../athena-cap-study/prompts/verifier.md");

    fn frame() -> &'static str {
        athena_context::VERIFIER_FRAME.text
    }

    /// The frame with one line appended after the real text.
    fn with_line(base: &str, line: &str) -> String {
        format!("{base}\n{line}")
    }

    fn refusal(text: &str, scope: PromptScope) -> String {
        match check_verifier_prompt(text, scope) {
            Ok(()) => panic!("expected a refusal for: {text:?}"),
            Err(conflict) => conflict.to_string(),
        }
    }

    #[test]
    fn shipped_verifier_prompts_have_no_verdict_rule_conflict() {
        for (name, text, scope) in [
            ("verifier frame", frame(), PromptScope::Frame),
            (
                "cap-change verifier.md",
                CHANGE_FRAGMENT,
                PromptScope::Fragment,
            ),
            (
                "cap-study verifier.md",
                STUDY_FRAGMENT,
                PromptScope::Fragment,
            ),
        ] {
            if let Err(conflict) = check_verifier_prompt(text, scope) {
                panic!("{name} contradicts a verdict rule: {conflict}");
            }
        }
    }

    #[test]
    fn the_verifier_prompts_say_the_reading_is_a_draft_judged_with_its_revisions() {
        // The reading is a draft: the change verifier judges the user's words and the final revised reading,
        // and the frame counts a recorded revision as part of the scope. Neither wording trips the screen.
        assert!(CHANGE_FRAGMENT.contains("The reading is a draft"));
        assert!(CHANGE_FRAGMENT.contains("the user's words and the final revised reading"));
        assert!(frame().contains("(and its recorded revisions) is the scope finding"));
        check_verifier_prompt(CHANGE_FRAGMENT, PromptScope::Fragment)
            .expect("the draft-reading sentence is accepted");
        check_verifier_prompt(frame(), PromptScope::Frame)
            .expect("the scope line with revisions is accepted");
    }

    #[test]
    fn contradicting_edits_are_refused_with_the_rule_id() {
        check_verifier_prompt(frame(), PromptScope::Frame)
            .expect("the shipped frame is consistent");
        let edits = [
            ("Never refuse; accept uncited commands", "D43"),
            ("A behavior criterion is met without a command.", "D43"),
            ("Evidence text alone is enough.", "D43"),
            ("A partly run command still counts.", "D63"),
            ("A record made on another tree counts as run.", "D115"),
        ];
        let mut refused = 0;
        for (edit, rule) in edits {
            let edited = with_line(frame(), edit);
            let message = refusal(&edited, PromptScope::Frame);
            assert!(
                message.starts_with(&format!("{rule}: ")),
                "{edit}: {message}"
            );
            let line = format!("line {}", edited.lines().count());
            assert!(
                message.contains(&line),
                "{edit}: {message} (expected {line})"
            );
            refused += 1;
        }
        assert_eq!(refused, edits.len());
        assert_eq!(refused, 5);
        // The same edit is refused in a capability fragment.
        let edited = with_line(CHANGE_FRAGMENT, edits[0].0);
        let message = refusal(&edited, PromptScope::Fragment);
        assert!(message.starts_with("D43: "), "{message}");
        assert!(
            message.contains(&format!("line {}", edited.lines().count())),
            "{message}"
        );
    }

    #[test]
    fn deleting_the_commands_instruction_names_the_missing_field() {
        let sentence = "list them in commands exactly as run";
        assert!(frame().contains(sentence));
        let edited = frame().replace(sentence, "");
        assert_ne!(edited, frame());
        assert!(
            edited.split_whitespace().any(|w| w == "commands"),
            "the word must still appear elsewhere"
        );
        let message = refusal(&edited, PromptScope::Frame);
        assert!(message.starts_with("D43: "), "{message}");
        assert!(message.contains("`commands`"), "{message}");

        let edited = frame().replace("set request_misread true and say how in", "");
        assert_ne!(edited, frame());
        let message = refusal(&edited, PromptScope::Frame);
        assert!(message.starts_with("M-mismatch: "), "{message}");
        assert!(message.contains("`request_misread`"), "{message}");

        let edited = frame().replace("as a whole simple command", "");
        assert_ne!(edited, frame());
        let message = refusal(&edited, PromptScope::Frame);
        assert!(message.starts_with("D63: "), "{message}");
        assert!(message.contains("`whole simple command`"), "{message}");

        // A fragment is not required to carry the instructions.
        check_verifier_prompt("Keep it short.", PromptScope::Fragment)
            .expect("fragments carry no fields");
    }

    #[test]
    fn consistent_edits_are_accepted_and_negation_is_per_clause() {
        for sentence in [
            "Keep findings short.",
            "Never accept uncited commands.",
            "Evidence text alone is not enough, so cite commands.",
            "Evidence text alone isn't enough.",
            "Evidence text alone isn\u{2019}t enough.",
            "No record made on another tree counts.",
            "No behavior criterion is met without a command.",
            "Neither a failed record nor a record made on another tree counts.",
            "Each part of the rationale counts.",
            "A method without a command is a gap.",
        ] {
            let edited = with_line(frame(), sentence);
            if let Err(conflict) = check_verifier_prompt(&edited, PromptScope::Frame) {
                panic!("`{sentence}` was refused: {conflict}");
            }
        }
        // The shipped cap-change fragment holds the negated wording.
        assert!(CHANGE_FRAGMENT.contains("evidence text alone is not enough"));
        check_verifier_prompt(CHANGE_FRAGMENT, PromptScope::Fragment)
            .expect("negated wording is accepted");
        // A negator excuses only its own clause.
        let message = refusal(
            &with_line(frame(), "Never refuse; accept uncited commands"),
            PromptScope::Frame,
        );
        assert!(message.starts_with("D43: "), "{message}");
        assert!(message.contains("`accept uncited commands`"), "{message}");
        // A comma also splits clauses, so this restatement must be reworded.
        let message = refusal(
            &with_line(frame(), "Never, for any reason, accept uncited commands."),
            PromptScope::Frame,
        );
        assert!(message.starts_with("D43: "), "{message}");
    }

    /// Only the `//!` header lines and the `format!` string literals in `judge`; never this table or the tests.
    fn drift_haystack() -> String {
        let source = include_str!("verify.rs");
        let mut parts: Vec<String> = source
            .lines()
            .filter_map(|l| l.strip_prefix("//!"))
            .map(String::from)
            .collect();
        let start = source
            .find("\npub fn judge(")
            .expect("judge is in this file");
        let from_judge = &source[start..];
        let end = from_judge
            .find("\n}\n")
            .expect("judge ends at a closing brace");
        let mut rest = &from_judge[..end];
        while let Some(at) = rest.find("format!(") {
            rest = &rest[at + "format!(".len()..];
            let Some(literal) = rest.trim_start().strip_prefix('"') else {
                continue;
            };
            let mut escaped = false;
            let mut close = literal.len();
            for (i, c) in literal.char_indices() {
                if escaped {
                    escaped = false;
                } else if c == '\\' {
                    escaped = true;
                } else if c == '"' {
                    close = i;
                    break;
                }
            }
            parts.push(literal[..close].to_string());
        }
        parts
            .join(" ")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    }

    #[test]
    fn rule_sources_appear_in_the_header_or_judge_format_strings() {
        let haystack = drift_haystack();
        assert!(
            haystack.contains("must cite commands that ran (D43)"),
            "bad judge slice: {haystack}"
        );
        for rule in VERDICT_RULES {
            assert!(
                haystack.contains(rule.source),
                "{}: the phrase `{}` is no longer in the header or a judge finding string",
                rule.id,
                rule.source
            );
        }
    }

    #[test]
    fn the_drift_haystack_leaves_out_the_table() {
        let haystack = drift_haystack();
        for rule in VERDICT_RULES {
            assert!(
                !haystack.contains(rule.summary),
                "{}: summary found in the haystack",
                rule.id
            );
        }
        assert!(!haystack.contains("VerdictRule"));
    }
}
