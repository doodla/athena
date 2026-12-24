//! Code health: how big the files and functions of Athena's own sources are, how often they change, and how
//! often work on them failed. The check runs after every landing (`Athena::land_pr` and `note_finished`).
//!
//! - **Measuring.** Each tracked Rust source file under a `src/` directory is parsed with `syn`. Its production
//!   lines are its lines minus the `#[cfg(test)]` modules, and its longest function is the longest `fn` outside
//!   test code. A file that does not parse is left out of the table.
//! - **Landings.** A landing is a first-parent commit that carries both an `Athena-Job` and an
//!   `Athena-Verified-Content` trailer. Records-only commits carry the first and never the second, so they do
//!   not count. Both the 7-day churn of a file and the design-review cadence count landings this way.
//! - **Thresholds.** A file is over when it has more than [`MAX_FILE_LINES`] production lines, or a function of
//!   more than [`MAX_FN_LINES`] lines, or more than [`BUSY_FILE_LINES`] lines with [`BUSY_WEEKLY_LANDINGS`] or
//!   more landings in the last week.
//! - **Structural passes.** For each file over a threshold, one request is queued (`Structural pass: <path>`),
//!   unless one for the file is still open.
//! - **Design review.** The first check writes a [`CodeHealthBaseline`] record and queues nothing. Once
//!   [`REVIEW_EVERY`] landings stand beyond the latest baseline, a self-contained high-priority design review is
//!   queued and a new baseline is written. The baseline is a record in git, so it survives a fresh state
//!   directory.
//!
//! The check only queues requests and writes the baseline; a failure is shown as a warning and never changes the
//! result of the landing.

use crate::commits::{NewFile, message};
use crate::steward::StewardRequest;
use crate::store::{JobRecords, JobState, Records};
use crate::{Athena, Ui};
use anyhow::{Context, Result};
use athena_data::records::{
    AnyRecord, CodeHealthBaseline, Criterion, CriterionKind, OutcomeState, Reading, Request,
};
use athena_data::{JobId, RecordId};
use athena_gate::redact::Redactor;
use athena_git::Git;
use jiff::Timestamp;
use serde::Serialize;
use syn::visit::Visit;

/// A file with more production lines than this is over.
pub const MAX_FILE_LINES: u32 = 2000;
/// A function longer than this is over.
pub const MAX_FN_LINES: u32 = 200;
/// A file with more production lines than this is over when it also changes this often.
pub const BUSY_FILE_LINES: u32 = 1500;
/// Landings in the last [`WINDOW_DAYS`] days that make a large file busy.
pub const BUSY_WEEKLY_LANDINGS: u32 = 5;
/// The window of the churn count, in days.
pub const WINDOW_DAYS: i64 = 7;
/// Landings after a baseline that make a design review due. The throughput review
/// (`crate::hestia::throughput_due`) uses the same number as its cadence: it is due every `REVIEW_EVERY`
/// landings after the previous throughput review.
pub const REVIEW_EVERY: u32 = 10;
/// How many files the status table shows besides those that are over.
pub const SHOWN_FILES: usize = 12;
/// The first line of a structural-pass request, before the path.
pub const STRUCTURAL_MARKER: &str = "Structural pass: ";

// ---------------------------------------------------------------------------------------------------------
// Measuring

/// What one source file measures.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Measure {
    /// Lines of the file outside `#[cfg(test)]` modules.
    pub lines: u32,
    /// Lines of the longest function outside test code, from its `fn` to its closing brace.
    pub longest_fn: u32,
    pub longest_fn_name: String,
}

fn line_of(span: proc_macro2::Span) -> u32 {
    span.start().line as u32
}

fn end_line_of(span: proc_macro2::Span) -> u32 {
    span.end().line as u32
}

/// Whether the attributes mark an item as `#[cfg(test)]`. The one definition of test code, shared with the
/// caller scan in `run/planning.rs`.
pub(crate) fn is_cfg_test(attrs: &[syn::Attribute]) -> bool {
    attrs.iter().any(|a| {
        a.path().is_ident("cfg")
            && matches!(a.parse_args::<syn::Meta>(), Ok(syn::Meta::Path(p)) if p.is_ident("test"))
    })
}

/// Whether the attributes mark a function as test code (`#[test]` or `#[cfg(test)]`). Shared with the caller
/// scan in `run/planning.rs`.
pub(crate) fn is_test_fn(attrs: &[syn::Attribute]) -> bool {
    is_cfg_test(attrs) || attrs.iter().any(|a| a.path().is_ident("test"))
}

#[derive(Default)]
struct Scan {
    /// First and last line of each `#[cfg(test)]` module with a body.
    test_ranges: Vec<(u32, u32)>,
    longest: u32,
    longest_name: String,
}

impl Scan {
    fn note_fn(&mut self, attrs: &[syn::Attribute], sig: &syn::Signature, block: &syn::Block) {
        if is_test_fn(attrs) {
            return;
        }
        let start = line_of(sig.fn_token.span);
        let end = end_line_of(block.brace_token.span.close());
        let length = end.saturating_sub(start) + 1;
        if length > self.longest {
            self.longest = length;
            self.longest_name = sig.ident.to_string();
        }
    }
}

impl<'ast> Visit<'ast> for Scan {
    fn visit_item_mod(&mut self, m: &'ast syn::ItemMod) {
        if is_cfg_test(&m.attrs) {
            if let Some((brace, _)) = &m.content {
                let start = m.attrs.first().map_or_else(
                    || line_of(m.mod_token.span),
                    |a| line_of(a.pound_token.span),
                );
                self.test_ranges
                    .push((start, end_line_of(brace.span.close())));
            }
            return;
        }
        syn::visit::visit_item_mod(self, m);
    }

    fn visit_item_fn(&mut self, f: &'ast syn::ItemFn) {
        self.note_fn(&f.attrs, &f.sig, &f.block);
        syn::visit::visit_item_fn(self, f);
    }

    fn visit_impl_item_fn(&mut self, f: &'ast syn::ImplItemFn) {
        self.note_fn(&f.attrs, &f.sig, &f.block);
        syn::visit::visit_impl_item_fn(self, f);
    }

    fn visit_trait_item_fn(&mut self, f: &'ast syn::TraitItemFn) {
        if let Some(block) = &f.default {
            self.note_fn(&f.attrs, &f.sig, block);
        }
        syn::visit::visit_trait_item_fn(self, f);
    }
}

/// Measures the text of a Rust source file.
pub fn measure_source(text: &str) -> Result<Measure> {
    let file = syn::parse_file(text).context("the file does not parse as Rust")?;
    let mut scan = Scan::default();
    scan.visit_file(&file);
    let total = text.lines().count() as u32;
    let in_tests: u32 = scan.test_ranges.iter().map(|(s, e)| e - s + 1).sum();
    Ok(Measure {
        lines: total.saturating_sub(in_tests),
        longest_fn: scan.longest,
        longest_fn_name: scan.longest_name,
    })
}

/// The top-level `#[cfg(test)]` modules of a source file, as 1-based inclusive line ranges from the first
/// attribute to the closing brace or the `;`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TestModules {
    /// Modules with a body: `#[cfg(test)] mod tests { .. }`.
    pub bodied: Vec<(u32, u32)>,
    /// Modules declared without a body, whose code is in another file: `#[cfg(test)] mod x;`. Each has the
    /// module's name.
    pub declared: Vec<(u32, u32, String)>,
}

/// Finds the top-level test modules of a Rust source file, the one definition of a test module that
/// [`measure_source`] and the demonstration revert share.
pub fn test_module_ranges(text: &str) -> Result<TestModules> {
    let file = syn::parse_file(text).context("the file does not parse as Rust")?;
    let mut found = TestModules::default();
    for item in &file.items {
        let syn::Item::Mod(m) = item else { continue };
        if !is_cfg_test(&m.attrs) {
            continue;
        }
        let start = m.attrs.first().map_or_else(
            || line_of(m.mod_token.span),
            |a| line_of(a.pound_token.span),
        );
        match &m.content {
            Some((brace, _)) => found.bodied.push((start, end_line_of(brace.span.close()))),
            None => {
                let end = m.semi.as_ref().map_or(start, |semi| end_line_of(semi.span));
                found.declared.push((start, end, m.ident.to_string()));
            }
        }
    }
    Ok(found)
}

/// Whether a tracked path is production source the check measures: Rust under a `src/` directory, and not a
/// file that only holds tests.
pub fn is_measured(path: &str) -> bool {
    let Some(stem) = path.strip_suffix(".rs") else {
        return false;
    };
    let name = stem.rsplit('/').next().unwrap_or(stem);
    (path.starts_with("src/") || path.contains("/src/"))
        && !path.contains("/tests/")
        && name != "tests"
        && !name.ends_with("_tests")
}

// ---------------------------------------------------------------------------------------------------------
// Thresholds

/// Why a file is over.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Breach {
    /// More than [`MAX_FILE_LINES`] production lines.
    FileLength { lines: u32 },
    /// A function of more than [`MAX_FN_LINES`] lines.
    FunctionLength { name: String, lines: u32 },
    /// More than [`BUSY_FILE_LINES`] lines, and [`BUSY_WEEKLY_LANDINGS`] or more landings in a week.
    BusyFile { lines: u32, landings: u32 },
}

impl Breach {
    /// The breach in words, with the measured numbers.
    pub fn text(&self) -> String {
        match self {
            Breach::FileLength { lines } => {
                format!("{lines} production lines, over the limit of {MAX_FILE_LINES}")
            }
            Breach::FunctionLength { name, lines } => {
                format!("function {name} is {lines} lines, over the limit of {MAX_FN_LINES}")
            }
            Breach::BusyFile { lines, landings } => format!(
                "{lines} production lines with {landings} landings in the last {WINDOW_DAYS} days, \
                 over the limit of {BUSY_FILE_LINES} lines with {BUSY_WEEKLY_LANDINGS} landings in a week"
            ),
        }
    }

    fn short(&self) -> &'static str {
        match self {
            Breach::FileLength { .. } => "file length",
            Breach::FunctionLength { .. } => "function length",
            Breach::BusyFile { .. } => "busy and large",
        }
    }
}

/// The breaches of a file with these measurements.
pub fn breaches(measure: &Measure, weekly_landings: u32) -> Vec<Breach> {
    let mut out = Vec::new();
    if measure.lines > MAX_FILE_LINES {
        out.push(Breach::FileLength {
            lines: measure.lines,
        });
    }
    if measure.longest_fn > MAX_FN_LINES {
        out.push(Breach::FunctionLength {
            name: measure.longest_fn_name.clone(),
            lines: measure.longest_fn,
        });
    }
    if measure.lines > BUSY_FILE_LINES && weekly_landings >= BUSY_WEEKLY_LANDINGS {
        out.push(Breach::BusyFile {
            lines: measure.lines,
            landings: weekly_landings,
        });
    }
    out
}

// ---------------------------------------------------------------------------------------------------------
// The table

/// One file's row of the code-health table.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FileHealth {
    pub path: String,
    pub lines: u32,
    pub longest_fn: u32,
    pub longest_fn_name: String,
    /// Landings in the last [`WINDOW_DAYS`] days that changed the file.
    pub weekly_landings: u32,
    /// Rejected or failed jobs and stopped plans whose request or deliverables name the file.
    pub citations: u32,
    /// The production-line limit that applies to the file now: [`BUSY_FILE_LINES`] when it is busy.
    pub limit_lines: u32,
    pub limit_fn: u32,
    pub breaches: Vec<Breach>,
}

impl FileHealth {
    pub fn is_over(&self) -> bool {
        !self.breaches.is_empty()
    }
}

/// The code-health table: every measured file, and the time the test suite took.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CodeHealth {
    /// Largest file first.
    pub files: Vec<FileHealth>,
    /// How long the latest recorded run of the test check took, when one is recorded.
    pub suite_seconds: Option<f64>,
}

impl CodeHealth {
    /// The files that are over, then the largest others, up to [`SHOWN_FILES`] rows in all besides the over ones.
    pub fn shown(&self) -> CodeHealth {
        let files = self
            .files
            .iter()
            .enumerate()
            .filter(|(i, f)| f.is_over() || *i < SHOWN_FILES)
            .map(|(_, f)| f.clone())
            .collect();
        CodeHealth {
            files,
            suite_seconds: self.suite_seconds,
        }
    }

    pub fn over(&self) -> Vec<&FileHealth> {
        self.files.iter().filter(|f| f.is_over()).collect()
    }
}

/// The thresholds in one line.
pub fn thresholds_line() -> String {
    format!(
        "limits: {MAX_FILE_LINES} production lines per file; {MAX_FN_LINES} lines per function; \
         {BUSY_FILE_LINES} lines with {BUSY_WEEKLY_LANDINGS} or more landings in {WINDOW_DAYS} days"
    )
}

/// The suite time in words.
pub fn suite_line(seconds: Option<f64>) -> String {
    match seconds {
        Some(s) => format!("test suite run time: {s:.1}s (latest recorded run)"),
        None => "test suite run time: unknown (no run recorded)".to_string(),
    }
}

/// The table as aligned text, one row per line, header first. Columns are padded to the widest cell.
pub fn table_text(health: &CodeHealth) -> String {
    let header = [
        "FILE",
        "LINES",
        "LONGEST FN",
        "LANDINGS 7D",
        "CITED",
        "LIMITS",
        "OVER",
    ];
    let mut rows: Vec<[String; 7]> = vec![header.map(str::to_string)];
    for f in &health.files {
        let over = if f.is_over() {
            let why: Vec<&str> = f.breaches.iter().map(Breach::short).collect();
            format!("yes: {}", why.join(", "))
        } else {
            "no".to_string()
        };
        rows.push([
            f.path.clone(),
            f.lines.to_string(),
            f.longest_fn.to_string(),
            f.weekly_landings.to_string(),
            f.citations.to_string(),
            format!("{} / {}", f.limit_lines, f.limit_fn),
            over,
        ]);
    }
    let widths: Vec<usize> = (0..7)
        .map(|c| rows.iter().map(|r| r[c].chars().count()).max().unwrap_or(0))
        .collect();
    let mut out = String::new();
    for row in &rows {
        let cells: Vec<String> = row
            .iter()
            .enumerate()
            .map(|(c, cell)| format!("{cell:<width$}", width = widths[c]))
            .collect();
        out.push_str(cells.join("  ").trim_end());
        out.push('\n');
    }
    out
}

// ---------------------------------------------------------------------------------------------------------
// Landings and citations

/// One landing on the current branch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Landing {
    /// Commit time, in seconds since the epoch.
    pub at: i64,
    pub files: Vec<String>,
}

/// The landings on the first-parent history of `head`, newest first.
pub fn landings(git: &Git, head: &str) -> Result<Vec<Landing>> {
    let out = git
        .run([
            "log",
            "--first-parent",
            "-E",
            "--all-match",
            "--grep=^Athena-Job: ",
            "--grep=^Athena-Verified-Content: ",
            "--name-only",
            "--format=%x1e%ct",
            head,
        ])
        .context("listing the landings")?;
    Ok(out
        .split('\u{1e}')
        .filter(|chunk| !chunk.trim().is_empty())
        .filter_map(|chunk| {
            let mut lines = chunk.lines();
            let at = lines.next()?.trim().parse().ok()?;
            let files = lines
                .map(str::trim)
                .filter(|l| !l.is_empty())
                .map(str::to_string)
                .collect();
            Some(Landing { at, files })
        })
        .collect())
}

fn is_stopped_plan(job: &JobRecords) -> bool {
    crate::status::plan_state(job).is_some_and(|p| !p.accepted)
}

fn is_failure(job: &JobRecords) -> bool {
    matches!(
        job.state(),
        JobState::Closed(OutcomeState::Rejected | OutcomeState::Failed)
    ) || is_stopped_plan(job)
}

/// The text a job's citations are found in: its request and the paths of its readings' deliverables.
fn cited_text(job: &JobRecords) -> String {
    let mut text = job
        .request
        .as_ref()
        .map_or(String::new(), |r| r.text.clone());
    for reading in &job.readings {
        for d in &reading.deliverables {
            text.push('\n');
            text.push_str(&d.path);
        }
    }
    text
}

/// How many failed, rejected or plan-stopped jobs name `path`.
pub fn citations(records: &Records, path: &str) -> u32 {
    records
        .request_jobs()
        .iter()
        .filter(|job| is_failure(job) && cited_text(job).contains(path))
        .count() as u32
}

/// How long the latest recorded run of the test check took.
pub fn suite_seconds(records: &Records) -> Option<f64> {
    records.request_jobs().iter().find_map(|job| {
        let verification = job.verification.as_ref()?;
        verification
            .checks
            .iter()
            .find(|c| c.name == "test")
            .and_then(|c| c.duration.value())
    })
}

/// Measures the repository at `head` as of `now`.
pub fn compute(git: &Git, head: &str, records: &Records, now: Timestamp) -> Result<CodeHealth> {
    let landed = landings(git, head)?;
    let since = now.as_second() - WINDOW_DAYS * 24 * 3600;
    let mut files = Vec::new();
    for path in git.ls_files()?.into_iter().filter(|p| is_measured(p)) {
        let Ok(text) = std::fs::read_to_string(git.dir().join(&path)) else {
            continue;
        };
        let Ok(measure) = measure_source(&text) else {
            continue;
        };
        files.push(file_health(path, measure, &landed, since, records));
    }
    files.sort_by(|a, b| b.lines.cmp(&a.lines).then_with(|| a.path.cmp(&b.path)));
    Ok(CodeHealth {
        files,
        suite_seconds: suite_seconds(records),
    })
}

/// One file's row: its measure, its landings since `since` (seconds since the epoch) and its citations. The
/// one place a row is built, shared by [`compute`] and [`remeasure_structural`].
fn file_health(
    path: String,
    measure: Measure,
    landed: &[Landing],
    since: i64,
    records: &Records,
) -> FileHealth {
    let weekly_landings = landed
        .iter()
        .filter(|l| l.at >= since && l.files.contains(&path))
        .count() as u32;
    let breaches = breaches(&measure, weekly_landings);
    FileHealth {
        citations: citations(records, &path),
        limit_lines: if weekly_landings >= BUSY_WEEKLY_LANDINGS {
            BUSY_FILE_LINES
        } else {
            MAX_FILE_LINES
        },
        limit_fn: MAX_FN_LINES,
        lines: measure.lines,
        longest_fn: measure.longest_fn,
        longest_fn_name: measure.longest_fn_name,
        weekly_landings,
        breaches,
        path,
    }
}

// ---------------------------------------------------------------------------------------------------------
// The requests

/// The start of each criterion that names a limit a file breached. A criterion that starts like this is one
/// code health wrote, so a fresh measure may replace it.
pub const LIMIT_CRITERION_PREFIX: &str = "The file is under the limit it breached";

/// One criterion for each breach of `f`, as the request lists them.
pub fn limit_criteria(f: &FileHealth) -> Vec<String> {
    f.breaches
        .iter()
        .map(|b| {
            format!(
                "{LIMIT_CRITERION_PREFIX}, as measured by code health: {}",
                b.text()
            )
        })
        .collect()
}

/// The request that asks for a structural pass on one file, with the measured numbers.
pub fn structural_text(f: &FileHealth) -> String {
    let reasons: Vec<String> = f.breaches.iter().map(Breach::text).collect();
    let mut acceptance = limit_criteria(f);
    acceptance.push("No behavior change; the existing tests pass".to_string());
    acceptance.push("fmt, clippy and test pass".to_string());
    let body = format!(
        "Code health found {path} over a limit: {reasons}.\n\n\
         Measured: {lines} production lines (test modules excluded); longest function {name} at {longest} \
         lines; {weekly} landings in the last {WINDOW_DAYS} days; {cited} failure or rejection citations.\n\
         {limits}.\n\n\
         Restructure the file so it is under its limits: split it by responsibility or break up the long \
         function, without changing behavior. Existing tests keep passing.",
        path = f.path,
        reasons = reasons.join("; "),
        lines = f.lines,
        name = if f.longest_fn_name.is_empty() {
            "(none)"
        } else {
            &f.longest_fn_name
        },
        longest = f.longest_fn,
        weekly = f.weekly_landings,
        cited = f.citations,
        limits = thresholds_line(),
    );
    StewardRequest::new(
        None,
        &format!("{STRUCTURAL_MARKER}{}", f.path),
        &body,
        &acceptance,
        std::slice::from_ref(&f.path),
    )
    .expect("a structural-pass request is well formed")
    .render()
}

fn first_line(job: &JobRecords) -> &str {
    job.request
        .as_ref()
        .and_then(|r| r.text.lines().next())
        .unwrap_or("")
        .trim()
}

/// Whether a structural-pass request for `path` is still open. A pass that was closed with any outcome
/// (landed, rejected, failed or abandoned) is not open, so the next check queues a new one for a file that is
/// still over its limits. A queued pass that `athena plan` refused is not closed and stays open until a person
/// closes it.
pub fn structural_pass_open(records: &Records, path: &str) -> bool {
    let marker = format!("{STRUCTURAL_MARKER}{path}");
    records
        .request_jobs()
        .iter()
        .any(|job| first_line(job) == marker && !matches!(job.state(), JobState::Closed(_)))
}

/// Every open structural-pass request: the job and its first line.
pub fn open_structural_passes(records: &Records) -> Vec<(String, String)> {
    records
        .request_jobs()
        .iter()
        .filter(|job| {
            first_line(job).starts_with(STRUCTURAL_MARKER)
                && !matches!(job.state(), JobState::Closed(_))
        })
        .map(|job| (job.id().as_str().to_string(), first_line(job).to_string()))
        .collect()
}

// ---------------------------------------------------------------------------------------------------------
// Measuring a queued pass again

/// What a fresh measure of the file a structural-pass request names found.
#[derive(Debug, Clone, PartialEq)]
pub enum Remeasured {
    /// Not a structural-pass request, or its file cannot be measured at this snapshot (not a measured path,
    /// absent, or not Rust that parses). The request stays as it was queued.
    NotApplicable,
    /// The file is still over a limit: the request and criteria carry the fresh numbers.
    Over(Box<Fresh>),
    /// The file is under every limit. The text says so, naming the file.
    Clean(String),
}

/// The request text and criteria of a structural pass, built from a fresh measure and not from the text it
/// was queued with.
#[derive(Debug, Clone, PartialEq)]
pub struct Fresh {
    /// The request as [`structural_text`] writes it for the fresh measure.
    pub text: String,
    /// One criterion for each limit the file is over now ([`limit_criteria`]).
    pub criteria: Vec<String>,
    /// The fresh row of the file.
    pub health: FileHealth,
    /// The stored request with `text` in place of its text, when the fresh measure was made for one.
    pub request: Option<Request>,
}

impl Fresh {
    /// The same, with the secrets the redactor finds removed from the text and each criterion.
    pub fn redacted(mut self, redactor: &Redactor) -> Result<Fresh> {
        let mut all = vec![std::mem::take(&mut self.text)];
        all.append(&mut self.criteria);
        redactor.redact_all(&mut all)?;
        self.text = all.remove(0);
        self.criteria = all;
        if let Some(request) = &mut self.request {
            request.text = self.text.clone();
        }
        Ok(self)
    }

    /// Whether `reading` lacks one of the fresh criteria, so it was made on other numbers.
    pub fn stale_for(&self, reading: &Reading) -> bool {
        self.criteria
            .iter()
            .any(|c| !reading.acceptance_criteria.iter().any(|r| &r.text == c))
    }

    /// The job's records with the fresh text as the request text. The stored request is not changed.
    pub fn refreshed_job(&self, job: &JobRecords) -> JobRecords {
        let mut job = job.clone();
        if let Some(request) = &mut job.request {
            request.text = self.text.clone();
        }
        job
    }

    /// The request the reader and the checks of a reading work from: the fresh one, or `stored`.
    pub fn request_or<'a>(fresh: Option<&'a Fresh>, stored: &'a Request) -> &'a Request {
        fresh.and_then(|f| f.request.as_ref()).unwrap_or(stored)
    }
}

/// Replaces the limit criteria in `criteria` with the fresh ones: every criterion code health wrote for a
/// limit ([`LIMIT_CRITERION_PREFIX`]) is removed and the fresh criteria are put first. Nothing changes when
/// there is no fresh measure.
pub fn apply_fresh_criteria(criteria: &mut Vec<Criterion>, fresh: Option<&Fresh>) {
    let Some(fresh) = fresh else { return };
    criteria.retain(|c| !c.text.starts_with(LIMIT_CRITERION_PREFIX));
    let fresh_first = fresh.criteria.iter().map(|text| Criterion {
        text: text.clone(),
        kind: CriterionKind::Content,
    });
    criteria.splice(0..0, fresh_first);
}

/// Measures the file a structural-pass request names, on the snapshot `head`, as of `now`. The path is the
/// only thing taken from `request_text`; every number is measured now.
pub fn remeasure_structural(
    git: &Git,
    head: &str,
    records: &Records,
    request_text: &str,
    now: Timestamp,
) -> Result<Remeasured> {
    let Some(path) = request_text
        .lines()
        .next()
        .and_then(|line| line.trim().strip_prefix(STRUCTURAL_MARKER))
        .map(str::trim)
    else {
        return Ok(Remeasured::NotApplicable);
    };
    if !is_measured(path) {
        return Ok(Remeasured::NotApplicable);
    }
    let Some(bytes) = git.show_file(head, path)? else {
        return Ok(Remeasured::NotApplicable);
    };
    let Ok(text) = String::from_utf8(bytes) else {
        return Ok(Remeasured::NotApplicable);
    };
    let Ok(measure) = measure_source(&text) else {
        return Ok(Remeasured::NotApplicable);
    };
    let landed = landings(git, head)?;
    let since = now.as_second() - WINDOW_DAYS * 24 * 3600;
    let health = file_health(path.to_string(), measure, &landed, since, records);
    if !health.is_over() {
        return Ok(Remeasured::Clean(format!(
            "{path} is no longer over any limit: {} production lines (limit {}), longest function {} at {} \
             lines (limit {}); {}",
            health.lines,
            health.limit_lines,
            if health.longest_fn_name.is_empty() {
                "(none)"
            } else {
                &health.longest_fn_name
            },
            health.longest_fn,
            health.limit_fn,
            thresholds_line(),
        )));
    }
    Ok(Remeasured::Over(Box::new(Fresh {
        text: structural_text(&health),
        criteria: limit_criteria(&health),
        health,
        request: None,
    })))
}

/// The start of the reason a pass retired by code health is closed with.
pub const RETIRED_WHY: &str = "retired by code health: ";

/// The error `go` returns for a structural pass it retired: the file is under every limit, so the request was
/// closed and not dispatched.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StructuralRetired {
    pub job: JobId,
    pub reason: String,
}

impl std::fmt::Display for StructuralRetired {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "job {} retired: {}", self.job, self.reason)
    }
}

impl std::error::Error for StructuralRetired {}

/// The reason a structural pass was retired by code health, when this job is one.
pub fn retired_reason(job: &JobRecords) -> Option<String> {
    if !matches!(job.state(), JobState::Closed(OutcomeState::Dropped))
        || !first_line(job).starts_with(STRUCTURAL_MARKER)
    {
        return None;
    }
    job.outcome
        .as_ref()?
        .reason
        .strip_prefix("closed: ")?
        .strip_prefix(RETIRED_WHY)
        .map(str::to_string)
}

impl Athena {
    /// The fresh measure of a structural-pass request, redacted, with the request carrying its text. `None`
    /// when the request is no structural pass, its file cannot be measured, or the file is under every
    /// limit (the retirement is decided at `go`).
    pub(crate) fn fresh_structural(
        &self,
        head: &str,
        records: &Records,
        request: Option<&Request>,
        redactor: &Redactor,
    ) -> Result<Option<Fresh>> {
        let Some(request) = request else {
            return Ok(None);
        };
        match remeasure_structural(&self.git, head, records, &request.text, crate::now())? {
            Remeasured::Over(mut fresh) => {
                fresh.request = Some(request.clone());
                Ok(Some((*fresh).redacted(redactor)?))
            }
            Remeasured::Clean(_) | Remeasured::NotApplicable => Ok(None),
        }
    }

    /// Closes a queued or proposed structural pass whose file is under every limit, as `dropped` with the
    /// reason, and returns [`StructuralRetired`] so it is not read or dispatched. Returns at once for any
    /// other job.
    pub(crate) fn retire_clean_structural_pass(
        &self,
        head: &str,
        records: &Records,
        id: &JobId,
        ui: &dyn Ui,
    ) -> Result<()> {
        let Some(job) = records.jobs.get(id.as_str()) else {
            return Ok(());
        };
        if !matches!(job.state(), JobState::Queued | JobState::Proposed) {
            return Ok(());
        }
        let Some(request) = &job.request else {
            return Ok(());
        };
        let Remeasured::Clean(reason) =
            remeasure_structural(&self.git, head, records, &request.text, crate::now())?
        else {
            return Ok(());
        };
        self.close_with(id.as_str(), &format!("{RETIRED_WHY}{reason}"), false, ui)?;
        Err(StructuralRetired {
            job: id.clone(),
            reason,
        }
        .into())
    }
}

/// The self-contained design-review request. `since_review` holds the landings after the previous baseline.
pub fn design_review_text(
    health: &CodeHealth,
    records: &Records,
    since_review: &[Landing],
    total_landings: u32,
) -> String {
    let mut changed: std::collections::BTreeMap<&str, u32> = std::collections::BTreeMap::new();
    for landing in since_review {
        for file in landing.files.iter().filter(|f| !f.starts_with("records/")) {
            *changed.entry(file.as_str()).or_default() += 1;
        }
    }
    let mut changed: Vec<(&str, u32)> = changed.into_iter().collect();
    changed.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
    let mut broken: Vec<&FileHealth> = health.files.iter().filter(|f| f.citations > 0).collect();
    broken.sort_by(|a, b| {
        b.citations
            .cmp(&a.citations)
            .then_with(|| a.path.cmp(&b.path))
    });

    // No body line starts with a dash, a star or a number and a dot: `athena plan` would read it as
    // acceptance, and the builder refuses a body that has one.
    let mut out = String::new();
    out.push_str(
        "This request is self-contained. Athena queues it every ten landings so the shape of its own code \
         is looked at on a schedule, not only when a limit is crossed.\n\n",
    );
    out.push_str("What to review:\n\n");
    out.push_str("Item 1, the code-health table as it stands now:\n\n");
    out.push_str(&table_text(&health.shown()));
    out.push_str(&format!(
        "\n{}\n{}\n\n",
        thresholds_line(),
        suite_line(health.suite_seconds)
    ));
    out.push_str(
        "Item 2, the files most changed since the last review (landings that touched each):\n",
    );
    if changed.is_empty() {
        out.push_str("   none\n");
    }
    for (file, n) in changed.iter().take(8) {
        out.push_str(&format!("   {file}: {n}\n"));
    }
    out.push_str("\nItem 3, the files most broken since the last review (failure, rejection and plan-stop citations):\n");
    if broken.is_empty() {
        out.push_str("   none\n");
    }
    for f in broken.iter().take(8) {
        out.push_str(&format!("   {}: {}\n", f.path, f.citations));
    }
    out.push_str("\nItem 4, the open structural-pass requests:\n");
    let open = open_structural_passes(records);
    if open.is_empty() {
        out.push_str("   none\n");
    }
    for (job, line) in &open {
        out.push_str(&format!("   {job}: {line}\n"));
    }
    out.push_str("\nItem 5, the recent rejections and planning stops:\n");
    let mut any = false;
    for job in records
        .request_jobs()
        .iter()
        .filter(|j| is_failure(j))
        .take(8)
    {
        any = true;
        let what = match job.state() {
            JobState::Closed(state) => state.as_str().to_string(),
            _ => crate::status::plan_state(job).map_or("stopped".to_string(), |p| p.text()),
        };
        out.push_str(&format!("   {} ({what}): {}\n", job.id(), job.title()));
    }
    if !any {
        out.push_str("   none\n");
    }
    out.push_str(
        "\nWhat to produce: a short design note with proposed changes, naming each file or module to split, \
         merge or reshape and why, ordered by value. This is a design-only job: change no code and no tests, \
         and add only the note (under docs/design/). Each proposed change is something a later request can \
         carry out.\n",
    );
    let acceptance = [
        "A design note under docs/design/ proposes changes, each naming the file or module to split, merge or reshape and why, ordered by value".to_string(),
        "No code and no tests are changed".to_string(),
        "fmt, clippy and test pass".to_string(),
    ];
    StewardRequest::new(
        Some(crate::plan::Priority::High),
        &format!(
            "Design review after {} landings ({total_landings} in all)",
            since_review.len()
        ),
        &out,
        &acceptance,
        &["docs/design/".to_string()],
    )
    .expect("a design-review request is well formed")
    .render()
}

// ---------------------------------------------------------------------------------------------------------
// The check

/// What one run of the check did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CheckReport {
    pub files_measured: usize,
    /// The files a structural-pass request was queued for, with the job.
    pub structural: Vec<(String, JobId)>,
    /// The design review queued by this run.
    pub review: Option<JobId>,
    /// Whether this run wrote the first baseline.
    pub first_baseline: bool,
    pub landings: u32,
}

/// The lines that tell the user what one run of the check did.
pub fn report_lines(report: &CheckReport) -> Vec<String> {
    let mut said = format!(
        "code health  {} file(s) measured, {} structural pass request(s) queued",
        report.files_measured,
        report.structural.len()
    );
    for (path, job) in &report.structural {
        said.push_str(&format!("; {path} as {job}"));
    }
    let mut lines = vec![said];
    if let Some(job) = &report.review {
        lines.push(format!(
            "code health  design review queued as {job} ({REVIEW_EVERY} landings since the last)"
        ));
    }
    if report.first_baseline {
        lines.push(format!(
            "code health  baseline set at {} landings; the first design review is due {REVIEW_EVERY} landings later",
            report.landings
        ));
    }
    lines
}

impl Athena {
    /// The landing hook: runs the recurring duties that are due after a landing (Hestia's sweep owns the
    /// schedule, `docs/design/hestia.md` section 13) and tells the user what they did. The code-health check is
    /// one of them; a failure of it is shown as a warning. Both landing paths call this for one landing, and the
    /// second call finds nothing due because the landing total is recorded with each pass.
    pub fn code_health_after_landing(&self, ui: &dyn Ui) {
        for line in self.run_due_duties(crate::hestia::Occasion::Landing, ui) {
            ui.line(&line);
        }
    }

    /// The check, as of `now`: queues one structural-pass request for each file over a threshold that has none
    /// open, and keeps the design-review cadence.
    pub fn code_health_check(&self, now: Timestamp) -> Result<CheckReport> {
        let head = self.head()?;
        let records = Records::current(&self.git, &head)?;
        let health = compute(&self.git, &head, &records, now)?;
        let landed = landings(&self.git, &head)?;
        let total = landed.len() as u32;
        let mut report = CheckReport {
            files_measured: health.files.len(),
            landings: total,
            ..CheckReport::default()
        };
        for file in health.over() {
            if structural_pass_open(&records, &file.path) {
                continue;
            }
            let (job, _) = self.queue(&structural_text(file))?;
            report.structural.push((file.path.clone(), job));
        }
        match CodeHealthBaseline::latest(&records.code_health_baselines) {
            None => {
                self.write_code_health_baseline(&records, total, false, now)?;
                report.first_baseline = true;
            }
            Some(baseline) if total >= baseline.landings + REVIEW_EVERY => {
                // The queued structural passes are open work the review should list.
                let records = Records::current(&self.git, &self.head()?)?;
                let since = &landed[..(total - baseline.landings) as usize];
                let (job, _) = self.queue(&design_review_text(&health, &records, since, total))?;
                report.review = Some(job);
                self.write_code_health_baseline(&records, total, true, now)?;
            }
            Some(_) => {}
        }
        Ok(report)
    }

    fn write_code_health_baseline(
        &self,
        known: &Records,
        landings: u32,
        review_queued: bool,
        now: Timestamp,
    ) -> Result<()> {
        let mut id = RecordId::generate(now);
        while known.has_record_id(&id) {
            id = RecordId::generate(now);
        }
        let record = AnyRecord::CodeHealthBaseline(CodeHealthBaseline {
            id,
            at: now,
            landings,
            review_queued,
        });
        self.commit_records(
            &[NewFile::record(&record)],
            &message(
                &format!("Code health baseline at {landings} landings"),
                "Where the design-review cadence counts from: a review is queued when ten landings stand beyond the latest baseline.",
                &[("Athena-Record", record.canonical_path())],
            ),
        )?;
        Ok(())
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use athena_agent::fake::FakeAgentDriver;
    use athena_data::records::Build;

    /// A function of `body` statement lines, `body + 2` lines in all.
    pub(crate) fn function(name: &str, body: usize) -> String {
        let mut text = format!("fn {name}() {{\n");
        for i in 0..body {
            text.push_str(&format!("    let _v{i} = {i};\n"));
        }
        text.push_str("}\n");
        text
    }

    pub(crate) fn filler(lines: usize) -> String {
        (0..lines)
            .map(|i| format!("const C{i}: u32 = {i};\n"))
            .collect()
    }

    #[test]
    fn measuring_excludes_cfg_test_modules_and_finds_the_longest_function() {
        let source = format!(
            "//! A fixture.\n{}{}\n#[cfg(test)]\nmod tests {{\n    {}\n    fn huge() {{\n{}    }}\n}}\n",
            function("short", 3),
            function("long", 10),
            "use super::*;",
            "        let _x = 1;\n".repeat(50),
        );
        let total = source.lines().count() as u32;
        let measure = measure_source(&source).unwrap();
        // 1 doc line, 5 + 12 function lines, one blank line.
        assert_eq!(measure.lines, 1 + 5 + 12 + 1, "of {total} lines");
        assert_eq!(measure.longest_fn, 12);
        assert_eq!(measure.longest_fn_name, "long");
    }

    #[test]
    fn test_module_ranges_finds_bodied_and_declared_top_level_test_modules() {
        let source = "fn a() {}\n\
                      #[cfg(test)]\nmod tests {\n    #[test]\n    fn t() {}\n}\n\
                      mod plain {\n    #[cfg(test)]\n    mod nested {}\n}\n\
                      #[cfg(test)]\n#[path = \"x.rs\"]\nmod x_tests;\n\
                      /// Docs.\n#[cfg(test)]\nmod more { }\n";
        let found = test_module_ranges(source).unwrap();
        assert_eq!(found.bodied, vec![(2, 6), (14, 16)]);
        assert_eq!(found.declared, vec![(11, 13, "x_tests".to_string())]);
        assert!(test_module_ranges("fn (").is_err());
    }

    #[test]
    fn measuring_finds_methods_and_ignores_braces_in_strings() {
        let source =
            "struct S;\nimpl S {\n    fn m(&self) -> &'static str {\n        \"}}}}\"\n    }\n}\n";
        let measure = measure_source(source).unwrap();
        assert_eq!(measure.longest_fn, 3);
        assert_eq!(measure.longest_fn_name, "m");
        assert_eq!(measure.lines, 6);
        assert!(measure_source("fn broken( {").is_err());
    }

    #[test]
    fn only_production_sources_are_measured() {
        assert!(is_measured("crates/athena-core/src/run.rs"));
        assert!(is_measured("src/lib.rs"));
        assert!(!is_measured("crates/athena-cli/tests/lifecycle.rs"));
        assert!(!is_measured("crates/athena-gate/src/landing_tests.rs"));
        assert!(!is_measured("crates/athena-core/src/README.md"));
    }

    #[test]
    fn breach_reports_each_threshold_and_spares_a_file_under_them() {
        let measure = |lines, longest_fn| Measure {
            lines,
            longest_fn,
            longest_fn_name: "f".into(),
        };
        // Over: 2001 lines, a 201-line function, 1501 lines with 5 landings.
        assert_eq!(
            breaches(&measure(2001, 10), 0),
            vec![Breach::FileLength { lines: 2001 }]
        );
        assert_eq!(
            breaches(&measure(100, 201), 0),
            vec![Breach::FunctionLength {
                name: "f".into(),
                lines: 201
            }]
        );
        assert_eq!(
            breaches(&measure(1501, 10), 5),
            vec![Breach::BusyFile {
                lines: 1501,
                landings: 5
            }]
        );
        // Not over: at the limits, or large but quiet, or busy but small.
        assert!(breaches(&measure(2000, 200), 0).is_empty());
        assert!(breaches(&measure(1501, 10), 4).is_empty());
        assert!(breaches(&measure(1500, 10), 9).is_empty());
        assert!(breaches(&measure(300, 30), 20).is_empty());
        assert!(
            Breach::BusyFile {
                lines: 1501,
                landings: 5
            }
            .text()
            .contains("1501")
        );
    }

    #[test]
    fn the_table_aligns_its_columns_under_the_headers() {
        let file = |path: &str, lines, over: bool| FileHealth {
            path: path.into(),
            lines,
            longest_fn: 12,
            longest_fn_name: "f".into(),
            weekly_landings: 3,
            citations: 2,
            limit_lines: MAX_FILE_LINES,
            limit_fn: MAX_FN_LINES,
            breaches: if over {
                vec![Breach::FileLength { lines }]
            } else {
                vec![]
            },
        };
        let health = CodeHealth {
            files: vec![
                file("a/very/long/path/to/file.rs", 2100, true),
                file("b.rs", 30, false),
            ],
            suite_seconds: Some(540.0),
        };
        let table = table_text(&health);
        let lines: Vec<&str> = table.lines().collect();
        assert_eq!(lines.len(), 3);
        let column = |line: &str, text: &str| line.find(text).unwrap();
        assert_eq!(column(lines[0], "LINES"), column(lines[1], "2100"));
        assert_eq!(column(lines[0], "LINES"), column(lines[2], "30"));
        assert_eq!(
            column(lines[0], "OVER"),
            column(lines[1], "yes: file length")
        );
        assert_eq!(column(lines[0], "OVER"), column(lines[2], "no"));
        assert!(suite_line(health.suite_seconds).contains("540.0s"));
        assert!(suite_line(None).contains("unknown"));
    }

    // -------------------------------------------------------------------------------------------------
    // A scratch repository

    /// An Athena over the repository at `dir` with the state directory `state`.
    pub(crate) fn athena_over(dir: &std::path::Path, state: &std::path::Path) -> Athena {
        Athena {
            git: Git::at(dir),
            state: crate::state::StateDir::new(state.join("repo"))
                .with_free_space(crate::test_support::plenty_of_space),
            driver: std::sync::Arc::new(FakeAgentDriver::deterministic()),
            capabilities: vec![],
            build: Build {
                version: "0.1.0".into(),
                source_commit: "0".repeat(40),
                dirty: false,
            },
            athena_bin: "/bin/false".into(),
            nested: None,
            pinner: Box::new(crate::fake::CountingPinner::new(&"0".repeat(40))),
            jev: None,
        }
    }

    pub(crate) fn athena_in(dir: &std::path::Path, state: &std::path::Path) -> Athena {
        let git = Git::at(dir);
        git.run(["init", "-q", "-b", "main"]).unwrap();
        for (key, value) in [
            ("user.name", "Test User"),
            ("user.email", "noreply@example.com"),
            ("commit.gpgsign", "false"),
            ("core.hooksPath", "/dev/null"),
        ] {
            git.run(["config", key, value]).unwrap();
        }
        // The disk guard compares against the machine's free space; tests run with no minimum.
        std::fs::write(
            dir.join("athena.toml"),
            format!(
                "{}\n[disk]\nmin_free_gb = 0\n",
                include_str!("../../../athena.toml")
            ),
        )
        .unwrap();
        std::fs::write(
            dir.join("defaults.toml"),
            include_str!("../../../defaults.toml"),
        )
        .unwrap();
        git.run(["add", "-A"]).unwrap();
        git.run(["commit", "-q", "-m", "Start"]).unwrap();
        athena_over(dir, state)
    }

    /// Writes `files` and commits them as a landing made `days_ago` days before `now`.
    pub(crate) fn land(
        athena: &Athena,
        files: &[(&str, String)],
        job: &str,
        now: Timestamp,
        days_ago: i64,
    ) {
        let when = now.as_second() - days_ago * 24 * 3600;
        let dated = Git::at(athena.git.dir())
            .with_env("GIT_COMMITTER_DATE", format!("{when} +0000"))
            .with_env("GIT_AUTHOR_DATE", format!("{when} +0000"));
        for (path, text) in files {
            let full = athena.git.dir().join(path);
            std::fs::create_dir_all(full.parent().unwrap()).unwrap();
            std::fs::write(full, text).unwrap();
        }
        dated.run(["add", "-A"]).unwrap();
        dated
            .run([
                "commit",
                "-q",
                "-m",
                &format!("Land {job}\n\nAthena-Job: {job}\nAthena-Verified-Content: fp-{job}\n"),
            ])
            .unwrap();
    }

    pub(crate) fn big_file() -> String {
        // 2001 production lines and a test module that does not count.
        format!(
            "{}#[cfg(test)]\nmod tests {{\n    #[test]\n    fn t() {{}}\n}}\n",
            filler(2001)
        )
    }

    pub(crate) fn open_requests(athena: &Athena) -> Vec<String> {
        let records = Records::current(&athena.git, &athena.head().unwrap()).unwrap();
        let mut out: Vec<String> = records
            .request_jobs()
            .iter()
            .map(|j| j.request.as_ref().unwrap().text.clone())
            .collect();
        out.sort();
        out
    }

    pub(crate) fn set_up() -> (tempfile::TempDir, tempfile::TempDir, Athena) {
        let dir = tempfile::tempdir().unwrap();
        let state = tempfile::tempdir().unwrap();
        let athena = athena_in(dir.path(), state.path());
        (dir, state, athena)
    }

    #[test]
    fn code_health_counts_lines_functions_weekly_landings_and_citations() {
        let (_dir, _state, athena) = set_up();
        let now = crate::now();
        let source = format!(
            "{}{}#[cfg(test)]\nmod tests {{\n{}}}\n",
            function("small", 2),
            function("larger", 20),
            filler(40)
        );
        land(
            &athena,
            &[
                ("crates/x/src/a.rs", source),
                ("crates/x/src/b.rs", function("b", 1)),
            ],
            "j1",
            now,
            2,
        );
        land(
            &athena,
            &[("crates/x/src/a.rs", function("small", 3))],
            "j2",
            now,
            1,
        );
        // Too old to count in the week.
        land(
            &athena,
            &[("crates/x/src/b.rs", function("b", 2))],
            "j3",
            now,
            30,
        );
        // A landing without the verified-content trailer is no landing.
        std::fs::write(athena.git.dir().join("crates/x/src/b.rs"), function("b", 3)).unwrap();
        athena.git.run(["add", "-A"]).unwrap();
        athena
            .git
            .run(["commit", "-q", "-m", "Records only\n\nAthena-Job: j9"])
            .unwrap();
        // The last landing rewrote a.rs: restore the measured source for the numbers below.
        let source = format!(
            "{}{}#[cfg(test)]\nmod tests {{\n{}}}\n",
            function("small", 2),
            function("larger", 20),
            filler(40)
        );
        land(&athena, &[("crates/x/src/a.rs", source)], "j4", now, 0);

        // Two rejected jobs and a failed one cite a.rs; a closed-as-landed one and an unrelated one do not.
        athena.queue("Fix crates/x/src/a.rs").unwrap();

        let head = athena.head().unwrap();
        let records = Records::current(&athena.git, &head).unwrap();
        let health = compute(&athena.git, &head, &records, now).unwrap();
        let a = health
            .files
            .iter()
            .find(|f| f.path == "crates/x/src/a.rs")
            .unwrap();
        // 4 + 22 function lines; the test module is not counted.
        assert_eq!(a.lines, 26);
        assert_eq!(a.longest_fn, 22);
        assert_eq!(a.longest_fn_name, "larger");
        // j1, j2 and j4 touched it in the week.
        assert_eq!(a.weekly_landings, 3);
        assert_eq!(a.citations, 0, "a queued request is no failure");
        let b = health
            .files
            .iter()
            .find(|f| f.path == "crates/x/src/b.rs")
            .unwrap();
        assert_eq!(
            b.weekly_landings, 1,
            "j1 only: j3 is old and the records-only commit is no landing"
        );
        assert!(health.over().is_empty());
        assert_eq!(health.suite_seconds, None);
    }

    /// Closes a queued job with an outcome record.
    pub(crate) fn close_job(athena: &Athena, job: &JobId, state: OutcomeState, now: Timestamp) {
        let outcome = AnyRecord::Outcome(Box::new(athena_data::records::Outcome {
            job: job.clone(),
            state,
            reason: "test".into(),
            at: now,
            totals: Some(crate::scoring::totals(&[], None)),
            branch: None,
            base_commit: None,
            candidate_commit: None,
            after_blocked: false,
            through_commit: None,
        }));
        athena
            .commit_records(
                &[NewFile::record(&outcome)],
                &message(
                    "Close a test job",
                    "A test outcome.",
                    &[("Athena-Job", job.as_str().to_string())],
                ),
            )
            .unwrap();
    }

    /// `now` and `seconds` later: baselines are ordered by time.
    fn later(now: Timestamp, seconds: i64) -> Timestamp {
        now.checked_add(jiff::SignedDuration::from_secs(seconds))
            .unwrap()
    }

    #[test]
    fn citations_count_rejected_failed_and_plan_stopped_jobs_that_name_the_file() {
        let (_dir, _state, athena) = set_up();
        let now = crate::now();
        land(
            &athena,
            &[("crates/x/src/a.rs", function("a", 1))],
            "j1",
            now,
            0,
        );
        let mut ids = Vec::new();
        for text in [
            "Rework crates/x/src/a.rs",
            "Also crates/x/src/a.rs please",
            "Other work on crates/x/src/other.rs",
            "Fine work on crates/x/src/a.rs",
        ] {
            ids.push(athena.queue(text).unwrap().0);
        }
        for (job, state) in [
            (&ids[0], OutcomeState::Rejected),
            (&ids[1], OutcomeState::Failed),
            (&ids[2], OutcomeState::Rejected),
            (&ids[3], OutcomeState::Abandoned),
        ] {
            close_job(&athena, job, state, now);
        }
        let head = athena.head().unwrap();
        let records = Records::current(&athena.git, &head).unwrap();
        let health = compute(&athena.git, &head, &records, now).unwrap();
        assert_eq!(health.files[0].citations, 2);
    }

    fn structural_requests(athena: &Athena) -> Vec<String> {
        open_requests(athena)
            .into_iter()
            .filter(|t| t.starts_with(STRUCTURAL_MARKER))
            .collect()
    }

    #[test]
    fn structural_pass_queues_one_request_citing_the_numbers_and_none_on_a_rerun() {
        let (_dir, _state, athena) = set_up();
        let now = crate::now();
        land(
            &athena,
            &[
                ("crates/x/src/big.rs", big_file()),
                ("crates/x/src/ok.rs", function("ok", 3)),
            ],
            "j1",
            now,
            0,
        );
        let first = athena.code_health_check(now).unwrap();
        assert_eq!(first.structural.len(), 1);
        assert_eq!(first.structural[0].0, "crates/x/src/big.rs");
        let requests = structural_requests(&athena);
        assert_eq!(requests.len(), 1, "{requests:?}");
        let text = &requests[0];
        assert!(
            text.starts_with("Structural pass: crates/x/src/big.rs\n"),
            "{text}"
        );
        assert!(text.contains("2001 production lines"), "{text}");
        assert!(text.contains("1 landings in the last 7 days"), "{text}");
        assert!(text.contains("0 failure or rejection citations"), "{text}");
        // The file under the limits has no request.
        assert!(!text.contains("ok.rs"));

        // A second run queues none: the first request is still open.
        let second = athena.code_health_check(now).unwrap();
        assert!(second.structural.is_empty());
        assert_eq!(structural_requests(&athena).len(), 1);
    }

    #[test]
    fn structural_pass_queues_nothing_for_a_file_with_an_open_request() {
        let (_dir, _state, athena) = set_up();
        let now = crate::now();
        land(
            &athena,
            &[("crates/x/src/big.rs", big_file())],
            "j1",
            now,
            0,
        );
        athena
            .queue("Structural pass: crates/x/src/big.rs\n\nQueued by hand earlier.")
            .unwrap();
        let report = athena.code_health_check(now).unwrap();
        assert!(report.structural.is_empty());
        assert_eq!(structural_requests(&athena).len(), 1);
    }

    #[test]
    fn structural_pass_is_queued_again_after_the_old_one_is_closed() {
        let (_dir, _state, athena) = set_up();
        let now = crate::now();
        land(
            &athena,
            &[("crates/x/src/big.rs", big_file())],
            "j1",
            now,
            0,
        );
        let first = athena.code_health_check(now).unwrap();
        assert_eq!(first.structural.len(), 1);
        let old = first.structural[0].1.clone();
        assert!(athena.code_health_check(now).unwrap().structural.is_empty());

        close_job(&athena, &old, OutcomeState::Rejected, now);
        let records = Records::current(&athena.git, &athena.head().unwrap()).unwrap();
        assert!(!structural_pass_open(&records, "crates/x/src/big.rs"));

        let again = athena.code_health_check(now).unwrap();
        assert_eq!(
            again.structural.len(),
            1,
            "the file is still over its limits"
        );
        assert_eq!(again.structural[0].0, "crates/x/src/big.rs");
        assert_ne!(again.structural[0].1, old);
        let records = Records::current(&athena.git, &athena.head().unwrap()).unwrap();
        let open = open_structural_passes(&records);
        assert_eq!(open.len(), 1, "only the new one is open: {open:?}");
        assert_eq!(open[0].0, again.structural[0].1.as_str());
    }

    #[test]
    fn structural_text_lists_acceptance_naming_the_breached_limits() {
        let f = FileHealth {
            path: "crates/x/src/huge.rs".into(),
            lines: 2500,
            longest_fn: 230,
            longest_fn_name: "sprawl".into(),
            weekly_landings: 6,
            citations: 0,
            limit_lines: BUSY_FILE_LINES,
            limit_fn: MAX_FN_LINES,
            breaches: vec![
                Breach::FileLength { lines: 2500 },
                Breach::FunctionLength {
                    name: "sprawl".into(),
                    lines: 230,
                },
                Breach::BusyFile {
                    lines: 2500,
                    landings: 6,
                },
            ],
        };
        let text = structural_text(&f);
        assert!(
            text.starts_with("Structural pass: crates/x/src/huge.rs\n"),
            "{text}"
        );
        let acceptance = crate::reading::request_text_acceptance(&text);
        let all = acceptance.join("\n");
        for phrase in [
            "2500 production lines, over the limit of 2000",
            "function sprawl is 230 lines, over the limit of 200",
            "6 landings in the last 7 days",
            "over the limit of 1500 lines with 5 landings in a week",
            "No behavior change; the existing tests pass",
            "fmt, clippy and test pass",
        ] {
            assert!(all.contains(phrase), "missing {phrase:?} in {all}");
        }
        assert_eq!(acceptance.len(), 5, "{acceptance:?}");
        assert!(acceptance.iter().all(|a| a.starts_with("- ")));
        assert!(text.contains("\nAcceptance:\n- "), "{text}");
        assert!(text.contains("\nFiles: crates/x/src/huge.rs\n"), "{text}");
        assert_eq!(
            crate::reading::request_text_touches(&text),
            ["crates/x/src/huge.rs"]
        );
    }

    /// Queues the structural pass for a 2001-line `big.rs` and returns the job and its queued text.
    fn queue_big_pass(athena: &Athena, now: Timestamp) -> (JobId, String) {
        land(athena, &[("crates/x/src/big.rs", big_file())], "j1", now, 0);
        let report = athena.code_health_check(now).unwrap();
        assert_eq!(report.structural.len(), 1);
        let text = structural_requests(athena).remove(0);
        assert!(text.contains("2001 production lines"), "{text}");
        (report.structural[0].1.clone(), text)
    }

    fn remeasure(athena: &Athena, text: &str, now: Timestamp) -> Remeasured {
        let head = athena.head().unwrap();
        let records = Records::current(&athena.git, &head).unwrap();
        remeasure_structural(&athena.git, &head, &records, text, now).unwrap()
    }

    #[test]
    fn remeasure_grown_file_names_the_new_count_and_both_limits_not_the_old_count() {
        let (_dir, _state, athena) = set_up();
        let now = crate::now();
        let (_job, old) = queue_big_pass(&athena, now);
        // The file grows past a second limit: 2100 + 252 lines, and a 252-line function.
        let grown = format!("{}{}", filler(2100), function("sprawl", 250));
        land(&athena, &[("crates/x/src/big.rs", grown)], "j2", now, 0);

        let Remeasured::Over(fresh) = remeasure(&athena, &old, now) else {
            panic!("the file is still over a limit");
        };
        for phrase in [
            "2352 production lines, over the limit of 2000",
            "function sprawl is 252 lines, over the limit of 200",
        ] {
            assert!(fresh.text.contains(phrase), "{phrase}: {}", fresh.text);
            assert!(
                fresh.criteria.iter().any(|c| c.contains(phrase)),
                "{phrase}: {:?}",
                fresh.criteria
            );
        }
        assert_eq!(fresh.criteria.len(), 2, "{:?}", fresh.criteria);
        assert!(!fresh.text.contains("2001"), "{}", fresh.text);
        assert!(fresh.criteria.iter().all(|c| !c.contains("2001")));
        assert_eq!(fresh.health.lines, 2352);
        assert_eq!(fresh.health.longest_fn_name, "sprawl");
        // The fresh text is what `structural_text` writes: its acceptance lists the same criteria.
        let acceptance = crate::reading::request_text_acceptance(&fresh.text).join("\n");
        for criterion in &fresh.criteria {
            assert!(acceptance.contains(criterion.as_str()), "{acceptance}");
        }
    }

    #[test]
    fn apply_fresh_criteria_replaces_only_the_limit_criteria() {
        let (_dir, _state, athena) = set_up();
        let now = crate::now();
        let (_job, old) = queue_big_pass(&athena, now);
        let grown = format!("{}{}", filler(2100), function("sprawl", 250));
        land(&athena, &[("crates/x/src/big.rs", grown)], "j2", now, 0);
        let Remeasured::Over(fresh) = remeasure(&athena, &old, now) else {
            panic!("the file is still over a limit");
        };
        let criterion = |text: &str, kind| Criterion {
            text: text.to_string(),
            kind,
        };
        let mut criteria = vec![
            criterion(
                &format!("{LIMIT_CRITERION_PREFIX}: 2001 production lines"),
                CriterionKind::Content,
            ),
            criterion("The split files compile", CriterionKind::Behavior),
        ];
        apply_fresh_criteria(&mut criteria, None);
        assert_eq!(criteria.len(), 2, "no fresh measure changes nothing");
        apply_fresh_criteria(&mut criteria, Some(&fresh));
        let texts: Vec<&str> = criteria.iter().map(|c| c.text.as_str()).collect();
        assert_eq!(texts.len(), 3, "{texts:?}");
        assert_eq!(texts[0], fresh.criteria[0]);
        assert_eq!(texts[1], fresh.criteria[1]);
        assert_eq!(texts[2], "The split files compile");
        assert_eq!(criteria[2].kind, CriterionKind::Behavior);
        assert!(criteria.iter().all(|c| !c.text.contains("2001")));
    }

    #[test]
    fn remeasure_clean_file_gives_a_reason_naming_the_file() {
        let (_dir, _state, athena) = set_up();
        let now = crate::now();
        let (_job, old) = queue_big_pass(&athena, now);
        land(
            &athena,
            &[("crates/x/src/big.rs", function("big", 3))],
            "j2",
            now,
            0,
        );
        let Remeasured::Clean(reason) = remeasure(&athena, &old, now) else {
            panic!("the file is under every limit");
        };
        assert!(reason.contains("crates/x/src/big.rs"), "{reason}");
        assert!(reason.contains("no longer over any limit"), "{reason}");
        assert!(reason.contains("5 production lines"), "{reason}");
    }

    #[test]
    fn remeasure_leaves_other_requests_alone() {
        let (_dir, _state, athena) = set_up();
        let now = crate::now();
        land(
            &athena,
            &[("crates/x/src/big.rs", big_file())],
            "j1",
            now,
            0,
        );
        for text in [
            "Fix the build",
            "Design review after 10 landings",
            "Structural pass: crates/x/src/gone.rs\n\nThe file is gone.",
            "Structural pass: README.md\n\nNot a source file.",
            "Structural pass: crates/x/src/tests.rs\n\nA test file.",
        ] {
            assert_eq!(
                remeasure(&athena, text, now),
                Remeasured::NotApplicable,
                "{text}"
            );
        }
        // A file that does not parse is not measured either.
        land(
            &athena,
            &[("crates/x/src/broken.rs", "fn broken( {".to_string())],
            "j2",
            now,
            0,
        );
        assert_eq!(
            remeasure(&athena, "Structural pass: crates/x/src/broken.rs\n\nx", now),
            Remeasured::NotApplicable
        );
    }

    #[test]
    fn go_retires_a_clean_structural_pass_and_never_reads_it() {
        let (_dir, _state, athena) = set_up();
        let now = crate::now();
        // A hand commit with no trailers sits in the history.
        std::fs::write(athena.git.dir().join("NOTES.txt"), "a note\n").unwrap();
        athena.git.run(["add", "-A"]).unwrap();
        athena
            .git
            .run(["commit", "-q", "-m", "A hand edit"])
            .unwrap();
        let (job, _old) = queue_big_pass(&athena, now);
        land(
            &athena,
            &[("crates/x/src/big.rs", function("big", 3))],
            "j2",
            now,
            0,
        );

        let error = athena
            .go(
                job.as_str(),
                athena_data::records::AcceptedBy::Flag,
                &crate::Quiet,
            )
            .unwrap_err();
        let retired = error
            .downcast_ref::<StructuralRetired>()
            .unwrap_or_else(|| panic!("not a retirement: {error:#}"));
        assert_eq!(retired.job, job);
        assert!(retired.reason.contains("crates/x/src/big.rs"));
        assert!(retired.reason.contains("no longer over any limit"));
        assert!(
            error
                .to_string()
                .starts_with(&format!("job {job} retired:"))
        );

        let head = athena.head().unwrap();
        let records = Records::current(&athena.git, &head).unwrap();
        let closed = records.jobs.get(job.as_str()).unwrap();
        assert_eq!(closed.state(), JobState::Closed(OutcomeState::Dropped));
        let outcome = closed.outcome.as_ref().unwrap();
        assert!(
            outcome
                .reason
                .starts_with("closed: retired by code health: "),
            "{}",
            outcome.reason
        );
        assert!(closed.invocations.is_empty(), "the reader never ran");
        assert!(closed.readings.is_empty());
        assert_eq!(
            retired_reason(closed).as_deref(),
            Some(retired.reason.as_str())
        );
        assert!(open_structural_passes(&records).is_empty());
        assert_eq!(
            landings(&athena.git, &head).unwrap().len(),
            2,
            "the retirement is no landing"
        );
        // A later check queues nothing: the file is under its limits.
        assert!(athena.code_health_check(now).unwrap().structural.is_empty());

        let second = athena
            .go(
                job.as_str(),
                athena_data::records::AcceptedBy::Flag,
                &crate::Quiet,
            )
            .unwrap_err();
        assert!(
            second.to_string().contains("already closed (dropped)"),
            "{second:#}"
        );
    }

    #[test]
    fn go_does_not_retire_a_pass_whose_file_is_still_over() {
        let (_dir, _state, athena) = set_up();
        let now = crate::now();
        let (job, _old) = queue_big_pass(&athena, now);
        // The athena of this module has no capability: the read that follows is declined or fails, but it
        // is not a retirement and the job stays open.
        let result = athena.go(
            job.as_str(),
            athena_data::records::AcceptedBy::Flag,
            &crate::Quiet,
        );
        if let Err(error) = &result {
            assert!(
                error.downcast_ref::<StructuralRetired>().is_none(),
                "{error:#}"
            );
        }
        let records = Records::current(&athena.git, &athena.head().unwrap()).unwrap();
        assert!(!matches!(
            records.jobs.get(job.as_str()).unwrap().state(),
            JobState::Closed(OutcomeState::Dropped)
        ));
    }

    #[test]
    fn retired_reason_matches_only_a_pass_retired_by_code_health() {
        let (_dir, _state, athena) = set_up();
        let now = crate::now();
        let (job, _old) = queue_big_pass(&athena, now);
        let load = || Records::current(&athena.git, &athena.head().unwrap()).unwrap();
        assert_eq!(retired_reason(load().jobs.get(job.as_str()).unwrap()), None);
        // A person who closes the pass says why in their own words: not a retirement by code health.
        athena
            .close(job.as_str(), "not wanted", &crate::Quiet)
            .unwrap();
        let records = load();
        let closed = records.jobs.get(job.as_str()).unwrap();
        assert_eq!(closed.state(), JobState::Closed(OutcomeState::Dropped));
        assert_eq!(retired_reason(closed), None);
        // A request that is no structural pass, closed with the same words, is not one either.
        let (other, _) = athena.queue("Fix the build").unwrap();
        athena
            .close(
                other.as_str(),
                &format!("{RETIRED_WHY}the file is fine"),
                &crate::Quiet,
            )
            .unwrap();
        let records = load();
        assert_eq!(
            retired_reason(records.jobs.get(other.as_str()).unwrap()),
            None
        );
    }

    #[test]
    fn reading_rs_functions_stay_under_the_function_limit() {
        let measure = measure_source(include_str!("reading.rs")).unwrap();
        assert!(
            measure.longest_fn <= MAX_FN_LINES,
            "{} is {} lines, over the limit of {MAX_FN_LINES}",
            measure.longest_fn_name,
            measure.longest_fn
        );
    }

    #[test]
    fn structural_pass_for_a_long_function_and_a_busy_file() {
        let (_dir, _state, athena) = set_up();
        let now = crate::now();
        land(
            &athena,
            &[("crates/x/src/long.rs", function("sprawl", 200))],
            "j1",
            now,
            0,
        );
        let busy = filler(1501);
        for n in 0..5 {
            land(
                &athena,
                &[(
                    "crates/x/src/busy.rs",
                    format!("{busy}const N: u32 = {n};\n"),
                )],
                &format!("b{n}"),
                now,
                1,
            );
        }
        let report = athena.code_health_check(now).unwrap();
        let paths: Vec<&str> = report.structural.iter().map(|(p, _)| p.as_str()).collect();
        assert_eq!(paths, ["crates/x/src/busy.rs", "crates/x/src/long.rs"]);
        let requests = structural_requests(&athena);
        assert!(
            requests
                .iter()
                .any(|t| t.contains("function sprawl is 202 lines"))
        );
        assert!(
            requests
                .iter()
                .any(|t| t.contains("5 landings in the last 7 days"))
        );
    }

    #[test]
    fn the_first_landing_sets_the_baseline_and_queues_no_review() {
        let (dir, _state, athena) = set_up();
        let now = crate::now();
        land(
            &athena,
            &[("crates/x/src/ok.rs", function("ok", 1))],
            "j1",
            now,
            0,
        );
        let report = athena.code_health_check(now).unwrap();
        assert!(report.first_baseline);
        assert!(report.review.is_none());
        let records = Records::current(&athena.git, &athena.head().unwrap()).unwrap();
        assert_eq!(records.code_health_baselines.len(), 1);
        assert_eq!(records.code_health_baselines[0].landings, 1);
        assert!(!records.code_health_baselines[0].review_queued);
        assert!(open_requests(&athena).is_empty());

        // The baseline is a record in git: a fresh state directory over the same repository finds it, so
        // the next check neither sets another baseline nor queues a review.
        let fresh_state = tempfile::tempdir().unwrap();
        let fresh = athena_over(dir.path(), fresh_state.path());
        let reloaded = Records::current(&fresh.git, &fresh.head().unwrap()).unwrap();
        assert_eq!(
            reloaded.code_health_baselines,
            records.code_health_baselines
        );
        let again = fresh.code_health_check(now).unwrap();
        assert!(!again.first_baseline);
        assert!(again.review.is_none());
        let after = Records::current(&fresh.git, &fresh.head().unwrap()).unwrap();
        assert_eq!(after.code_health_baselines.len(), 1);
    }

    /// Lands `count` small changes, named from `first`.
    fn land_many(athena: &Athena, first: usize, count: usize, now: Timestamp) {
        for n in first..first + count {
            land(
                athena,
                &[("crates/x/src/ok.rs", function("ok", n))],
                &format!("j{n}"),
                now,
                0,
            );
        }
    }

    #[test]
    fn design_review_cadence_queues_on_the_tenth_landing_after_the_baseline_not_the_ninth() {
        let (_dir, _state, athena) = set_up();
        let now = crate::now();
        land_many(&athena, 1, 1, now);
        assert!(athena.code_health_check(now).unwrap().first_baseline);
        land_many(&athena, 2, 9, now);
        let ninth = athena.code_health_check(now).unwrap();
        assert!(ninth.review.is_none(), "nine landings after the baseline");
        assert!(open_requests(&athena).is_empty());

        land_many(&athena, 11, 1, now);
        let tenth = athena.code_health_check(later(now, 60)).unwrap();
        let job = tenth.review.expect("the tenth landing queues the review");
        let records = Records::current(&athena.git, &athena.head().unwrap()).unwrap();
        let queued = records.jobs.get(job.as_str()).unwrap();
        assert_eq!(queued.priority(), crate::plan::Priority::High);
        assert_eq!(queued.state(), JobState::Queued);
        // A new baseline counts from here: the next check queues nothing.
        let latest = CodeHealthBaseline::latest(&records.code_health_baselines).unwrap();
        assert_eq!(latest.landings, 11);
        assert!(latest.review_queued);
        let rerun = athena.code_health_check(later(now, 120)).unwrap();
        assert!(rerun.review.is_none());
        assert_eq!(open_requests(&athena).len(), 1);
    }

    #[test]
    fn design_review_text_names_what_to_review_and_what_to_produce() {
        let (_dir, _state, athena) = set_up();
        let now = crate::now();
        land(
            &athena,
            &[("crates/x/src/big.rs", big_file())],
            "j1",
            now,
            0,
        );
        let (rejected, _) = athena
            .queue("Rework crates/x/src/big.rs for speed")
            .unwrap();
        close_job(&athena, &rejected, OutcomeState::Rejected, now);
        assert!(athena.code_health_check(now).unwrap().first_baseline);
        land_many(&athena, 2, 10, now);
        let report = athena.code_health_check(later(now, 60)).unwrap();
        let review = report.review.expect("a review is queued");
        let records = Records::current(&athena.git, &athena.head().unwrap()).unwrap();
        let text = records.jobs[review.as_str()]
            .request
            .as_ref()
            .unwrap()
            .text
            .clone();
        for phrase in [
            "Priority: high",
            "self-contained",
            "code-health table",
            "LONGEST FN",
            "crates/x/src/big.rs",
            "files most changed since the last review",
            "crates/x/src/ok.rs: 10",
            "files most broken since the last review",
            "open structural-pass requests",
            "Structural pass: crates/x/src/big.rs",
            "recent rejections and planning stops",
            rejected.as_str(),
            "short design note with proposed changes",
            "design-only job",
        ] {
            assert!(text.contains(phrase), "missing {phrase:?} in:\n{text}");
        }
    }
}
