//! Admission: what a candidate may change (design §7.3, D38, D44).
//!
//! The core refuses a change if any of the following hold:
//!
//! - a path is under `records/`, or is marked `athena-exclude` or `athena-readonly` under the base's rules;
//! - a submodule or gitlink appears;
//! - a file exceeds the size limit;
//! - an added line contains an email address outside the allow-list, or gitleaks finds a secret;
//! - the candidate would change how any path is classified;
//! - a changed `athena.toml` or `defaults.toml` does not parse (rule `configuration`), so an unknown field
//!   fails here with a repairable finding instead of at landing. When the candidate changes
//!   `crates/athena-data/`, the file is left to the test in the candidate's own `athena-data`
//!   (`tests/repo_config.rs`), which runs where the candidate is built; candidate code is never built
//!   here, so a job may add a section and its schema field together. Otherwise the running Athena's
//!   schema is the parent's schema and parses the file directly (`athena_gate::defers_to_schema_test`
//!   decides, for admission and the landing gate alike);
//! - a governance file changed without the accepted reading listing it as a deliverable and naming it in
//!   an acceptance criterion. For a `Cargo.toml`, only its `[lints]` and `[workspace.lints]` tables are
//!   governance content.

use crate::reading::replay_declaration_of;
use anyhow::Result;
use athena_agent::policy::{Decision, Policy, evaluate};
use athena_data::config::PersonalData;
use athena_data::records::{
    ChangeStatus, CriterionKind, DeliverableAction, Demonstration, Finding, FindingSource, JobPlan,
    PlanDependent, PlanRisk, PolicyViolation, Reading, Severity,
};
use athena_data::{Config, DefaultsModel, JobId};
use athena_gate::content::disallowed_emails;
use athena_gate::{CONFIG_PATH, DEFAULTS_PATH, defers_to_schema_test};
use athena_git::Git;
use athena_git::attrs::{PathClass, classification_changes, classify};
use std::collections::BTreeSet;

/// Root files that govern how Athena works in this repository.
const ROOT_GOVERNANCE: [&str; 4] = [
    "athena.toml",
    "defaults.toml",
    "setup.sh",
    "rust-toolchain.toml",
];

/// File names that configure the check tools, wherever they appear.
const TOOL_CONFIG_NAMES: [&str; 4] = [
    "rustfmt.toml",
    ".rustfmt.toml",
    "clippy.toml",
    ".clippy.toml",
];

fn file_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// Whether `path` configures a check tool (cargo, rustfmt, clippy).
pub fn is_tool_config(path: &str) -> bool {
    TOOL_CONFIG_NAMES.contains(&file_name(path))
        || path.ends_with(".cargo/config.toml")
        || path.ends_with(".cargo/config")
}

/// Whether `path` is a governance file (whole-file); `Cargo.toml` lints tables are handled separately.
pub fn is_governance(path: &str) -> bool {
    ROOT_GOVERNANCE.contains(&path)
        || file_name(path) == ".gitattributes"
        || (path.starts_with(".github/workflows/") && !path.ends_with('/'))
        || is_tool_config(path)
}

/// Whether `path` is a Cargo manifest.
pub fn is_manifest(path: &str) -> bool {
    file_name(path) == "Cargo.toml"
}

/// The `[lints]` and `[workspace.lints]` tables of a manifest, normalized for comparison.
pub fn lints_tables(manifest: &str) -> Option<String> {
    let doc: toml_edit::DocumentMut = manifest.parse().ok()?;
    let lints = doc.get("lints").map(|i| i.to_string()).unwrap_or_default();
    let workspace = doc
        .get("workspace")
        .and_then(|w| w.get("lints"))
        .map(|i| i.to_string())
        .unwrap_or_default();
    Some(format!("{lints}\n--\n{workspace}"))
}

/// One changed path of the candidate, with what admission needs to know.
#[derive(Debug, Clone)]
pub struct Changed {
    pub path: String,
    pub status: ChangeStatus,
    pub mode: String,
    pub size: u64,
}

/// Everything admission reads.
#[derive(Debug)]
pub struct AdmissionInput<'a> {
    pub git: &'a Git,
    /// The base commit P (its rules judge).
    pub base: &'a str,
    /// The candidate commit C, already built.
    pub candidate: &'a str,
    pub changes: &'a [Changed],
    pub reading: &'a Reading,
    pub max_file_bytes: u64,
    pub personal_data: &'a PersonalData,
    /// The base's configuration, whose `[secrets]` judges the candidate.
    pub config: &'a athena_data::Config,
}

fn violation(rule: &str, path: Option<&str>, detail: String) -> PolicyViolation {
    PolicyViolation {
        rule: rule.into(),
        path: path.map(str::to_string),
        detail,
    }
}

/// Whether the reading lists `path` as a deliverable and names it in an acceptance criterion.
///
/// This is the one definition of a listed governance change. Admission applies it to the paths a candidate
/// changed, and reading acceptance (`reading::check_governance_coverage`) applies it to the paths a request's
/// outcome needs, so the same omission is refused at reading time and not only after the producer has finished.
pub fn governance_change_is_listed(reading: &Reading, path: &str) -> bool {
    let listed = reading.deliverables.iter().any(|d| d.path == path);
    let named = reading
        .acceptance_criteria
        .iter()
        .any(|c| c.text.contains(path) || c.text.contains(file_name(path)));
    listed && named
}

fn athena_finding(
    severity: Severity,
    location: String,
    summary: String,
    evidence: String,
) -> Finding {
    Finding {
        severity,
        summary,
        evidence,
        location: Some(location),
        source: FindingSource::Athena,
    }
}

/// Athena's own checks on a job plan (`docs/design/job-planning.md` section 3), which cost no model call:
///
/// - every acceptance criterion has exactly one demonstration;
/// - a demonstration of a behavior criterion names what fails without the behavior and cites a command the
///   verifier's grant allows (`verifier` is that grant as a policy; its root must exist);
/// - a demonstration of a behavior criterion names its test seam (the entry point, the fake or fixture and
///   its injection, and whether the seam exists or which step adds it); the critic checks that it exists,
///   Athena only checks that it is named;
/// - a file to modify or delete exists in the base, and a file to create does not;
/// - a governance file must be listed by the reading and named in a criterion (`governance_change_is_listed`);
///   that is a major finding otherwise;
/// - any other path outside the reading's deliverables is a minor finding;
/// - the plan has a `dependents` section: a major finding when it is empty, when an entry has a blank name or
///   dependent, or when an entry has neither a test nor a reason it is unaffected (a blank string is absent).
///   Admission checks the section's shape; the search that finds the dependents is the planner's, and the
///   critic checks the list against its own search.
///
/// - every planned path is a plain relative file path: not empty, not absolute, no `..`, no trailing `/`, and
///   not a directory in the base (`is_directory` says whether a path is one); a major finding otherwise.
/// - every open question begins `User:` or `Host:` (only a user decision or a host fact stays open), does
///   not say the code answers it, and does not ask whether existing tests break or what a named function
///   does on its failure or retry path, even with the prefix; a major finding otherwise (see
///   `open_questions_findings`).
/// - no risk and no dependent's test or reason defers the search for callers and tests to the producer
///   ("producer to check existing tests"); a major finding at `risks` or `dependents, dependent N` otherwise
///   (see `risks_findings`).
/// - a reading or plan that adds a rule matching text or refusing an input (the reading declares a share above
///   0% of newly refused readings, or the plan names `refusal_corpus`) needs a demonstration that names a real
///   input (a job id or a shipped file path with a directory) with the rule firing on it, and a concrete
///   enforcement point that is not left unwired; a major finding at `real input` or `enforcement point`
///   otherwise (see `rule_findings`).
///
/// A major finding sends the plan back to the planner without a critic call.
pub fn plan_findings(
    plan: &JobPlan,
    reading: &Reading,
    verifier: &Policy,
    is_directory: &dyn Fn(&str) -> bool,
) -> Vec<Finding> {
    let mut findings = Vec::new();
    let count = reading.acceptance_criteria.len();
    for (i, criterion) in reading.acceptance_criteria.iter().enumerate() {
        let number = (i + 1) as u32;
        let demos: Vec<&Demonstration> = plan
            .demonstrations
            .iter()
            .filter(|d| d.criterion == number)
            .collect();
        let location = format!("demonstrations, criterion {number}");
        if demos.len() != 1 {
            findings.push(athena_finding(
                Severity::Major,
                location.clone(),
                format!(
                    "Criterion {number} has {} demonstrations; it needs exactly one",
                    demos.len()
                ),
                format!("Criterion {number} is: {}", criterion.text),
            ));
        }
        if criterion.kind != CriterionKind::Behavior {
            continue;
        }
        for d in demos {
            if d.fails_without
                .as_deref()
                .is_none_or(|f| f.trim().is_empty())
            {
                findings.push(athena_finding(
                    Severity::Major,
                    location.clone(),
                    format!("The demonstration of behavior criterion {number} does not say what fails without the behavior"),
                    "A demonstration of a behavior criterion must set fails_without, so that it would fail if the behavior were missing.".into(),
                ));
            }
            if d.seam.as_deref().is_none_or(|s| s.trim().is_empty()) {
                findings.push(athena_finding(
                    Severity::Major,
                    location.clone(),
                    format!("The demonstration of behavior criterion {number} does not name its test seam"),
                    "A demonstration of a behavior criterion must set seam: the production entry point it calls, the fake or fixture it uses and how that is injected, and either `exists` (read in the code) or the plan step that adds it.".into(),
                ));
            }
            if let Decision::Deny(why) = evaluate(
                verifier,
                "Bash",
                &serde_json::json!({ "command": d.command }),
                None,
            ) {
                findings.push(athena_finding(
                    Severity::Major,
                    location.clone(),
                    format!(
                        "The demonstration of behavior criterion {number} cites a command the verifier may not run: `{}`",
                        d.command.trim()
                    ),
                    why,
                ));
            }
        }
    }
    for d in plan
        .demonstrations
        .iter()
        .filter(|d| d.criterion == 0 || d.criterion as usize > count)
    {
        findings.push(athena_finding(
            Severity::Major,
            format!("demonstrations, criterion {}", d.criterion),
            format!(
                "A demonstration names criterion {}, but the reading has {count} criteria",
                d.criterion
            ),
            format!("Its command is `{}`.", d.command.trim()),
        ));
    }
    for f in &plan.files {
        let location = format!("files, {}", f.path);
        if let Some(problem) = path_problem(&f.path, is_directory) {
            findings.push(athena_finding(
                Severity::Major,
                location,
                format!("The plan lists {:?}, which {problem}", f.path),
                "List each file by its plain relative path, such as `src/lib.rs`; never a directory.".into(),
            ));
            continue;
        }
        match f.action {
            DeliverableAction::Create if f.exists => findings.push(athena_finding(
                Severity::Major,
                location.clone(),
                format!(
                    "The plan creates {}, which already exists in the base",
                    f.path
                ),
                "Plan a modification, or choose another path.".into(),
            )),
            DeliverableAction::Modify | DeliverableAction::Delete if !f.exists => {
                findings.push(athena_finding(
                    Severity::Major,
                    location.clone(),
                    format!(
                        "The plan changes {}, which does not exist in the base",
                        f.path
                    ),
                    "Plan to create it, or name the file that exists.".into(),
                ))
            }
            _ => {}
        }
        if is_governance(&f.path) {
            if !governance_change_is_listed(reading, &f.path) {
                findings.push(athena_finding(
                    Severity::Major,
                    location,
                    format!(
                        "{} is a governance file and the accepted reading does not both list it as a deliverable and name it in a criterion",
                        f.path
                    ),
                    "Admission would refuse the change; leave the file out of the plan.".into(),
                ));
            }
        } else if !reading.deliverables.iter().any(|d| d.path == f.path) {
            findings.push(athena_finding(
                Severity::Minor,
                location,
                format!("{} is not among the reading's deliverables", f.path),
                "A change outside the listed deliverables widens the scope.".into(),
            ));
        }
    }
    findings.extend(dependents_findings(&plan.dependents));
    findings.extend(open_questions_findings(&plan.open_questions));
    findings.extend(risks_findings(&plan.risks));
    findings.extend(dependents_deferral_findings(&plan.dependents));
    findings.extend(rule_findings(plan, reading));
    findings
}

/// Words that say a rule's condition held on an input.
const FIRING_WORDS: [&str; 13] = [
    "fires", "fired", "firing", "refused", "refuses", "rejected", "rejects", "matches", "matched",
    "caught", "catches", "denied", "denies",
];

/// Phrases that say where a rule is called from.
const WIRING_PHRASES: [&[&str]; 10] = [
    &["enforce"],
    &["enforced"],
    &["enforces"],
    &["called", "from"],
    &["called", "by"],
    &["called", "in"],
    &["wired", "into"],
    &["wired", "in"],
    &["wires"],
    &["runs", "in"],
];

/// Phrases that say a rule is left without a caller.
const UNWIRED_PHRASES: [&[&str]; 9] = [
    &["left", "unwired"],
    &["leave", "it", "unwired"],
    &["leave", "the", "rule", "unwired"],
    &["leaves", "it", "unwired"],
    &["leaves", "the", "rule", "unwired"],
    &["remains", "unwired"],
    &["wired", "later"],
    &["wired", "in", "a", "later"],
    &["wired", "in", "a", "follow", "up"],
];

/// Lowercase words of `text`, split on anything that is not a letter, a digit or `_`.
fn word_list(text: &str) -> Vec<String> {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric() && c != '_')
        .filter(|w| !w.is_empty())
        .map(str::to_string)
        .collect()
}

fn has_word_phrase(words: &[String], phrase: &[&str]) -> bool {
    words
        .windows(phrase.len())
        .any(|w| w.iter().zip(phrase).all(|(a, b)| a == b))
}

/// A whitespace-split token of `text` with quotes, brackets and sentence punctuation trimmed from its edges
/// and a `:line` suffix removed.
fn trimmed_tokens(text: &str) -> impl Iterator<Item = &str> {
    text.split_whitespace().map(|token| {
        let token = token
            .trim_matches(|c: char| "`'\"()[]{},;:*<>".contains(c))
            .trim_end_matches('.');
        match token.rsplit_once(':') {
            Some((head, tail)) if !tail.is_empty() && tail.bytes().all(|b| b.is_ascii_digit()) => {
                head
            }
            _ => token,
        }
    })
}

/// Whether `text` names a real input: a job id (a past request or incident) or a shipped data file given by a
/// path with a directory (`.md`, `.txt`, `.json` or `.toml`). Bare file names and `.rs` paths do not count.
fn names_real_input(text: &str) -> bool {
    trimmed_tokens(text).any(|token| {
        if JobId::parse(token).is_ok_and(|id| id.is_request()) {
            return true;
        }
        let path = token.strip_prefix("./").unwrap_or(token);
        !path.contains("://")
            && path.contains('/')
            && [".md", ".txt", ".json", ".toml"]
                .iter()
                .any(|ext| path.ends_with(ext))
    })
}

fn has_firing_word(text: &str) -> bool {
    word_list(text)
        .iter()
        .any(|w| FIRING_WORDS.contains(&w.as_str()))
}

/// Whether one unit of plan text names a code token and says what wires or enforces the rule.
fn names_enforcement_point(unit: &str) -> bool {
    let has_code_token =
        trimmed_tokens(unit).any(|t| t.ends_with(".rs") || t.contains("::") || t.contains("()"));
    let words = word_list(unit);
    has_code_token
        && WIRING_PHRASES
            .iter()
            .any(|phrase| has_word_phrase(&words, phrase))
}

/// Whether one unit of plan text says the rule is left without a caller. A phrase with `not`, `never`, `no`
/// or `cannot` among the three words before it ("must not be left unwired") promises the opposite.
fn leaves_unwired(unit: &str) -> bool {
    let words = word_list(unit);
    UNWIRED_PHRASES.iter().any(|phrase| {
        words.windows(phrase.len()).enumerate().any(|(at, window)| {
            window.iter().zip(*phrase).all(|(a, b)| a == b)
                && !words[at.saturating_sub(3)..at]
                    .iter()
                    .any(|w| matches!(w.as_str(), "not" | "never" | "no" | "cannot"))
        })
    })
}

/// The matching and refusal rule check. Root cause it addresses: a plan for a new rule that matches text or
/// refuses an input was never required to run the draft rule on the real inputs it must catch, nor to say
/// where the rule is enforced, so such plans reached the critic with the rule shown only on invented fixtures
/// or never wired, and planning failed round after round on the same gap.
///
/// The rule applies when the reading declares a share above 0% of newly refused readings
/// (`replay_declaration_of`, which the reader brief requires of every reading that adds or tightens a refusal
/// rule) or when the plan's approach, a decision, a step or a file names `refusal_corpus` (which the planner
/// brief requires of a plan that adds a refusal or matching rule). A demonstration's `command` is not read
/// for the second signal. When it applies, two major findings can follow, at most one each:
///
/// - location `real input`: no demonstration holds, in its `method`, `observes`, `seam` or `fails_without`
///   (never its `command`), both a real input (`names_real_input`: a job id, or a shipped `.md`, `.txt`,
///   `.json` or `.toml` file given by a path with a directory) and a firing word (`FIRING_WORDS`);
/// - location `enforcement point`: no unit of the approach, a step or a decision names a code token and a
///   wiring phrase, or a unit says the rule is left unwired.
///
/// What the rule cannot see: whether the named input really fires the rule, and whether the named code
/// really calls it; it checks that the plan says so, and the critic still judges what passes. A rule added
/// by a reading that declares no share and a plan that never names `refusal_corpus` is not seen.
///
/// The rule refuses more plans: expected 5% of newly refused plans (the reading's estimate, not a
/// measurement). The higher refusal rate is intended, because those plans cost critic rounds on a rule that
/// was never run on a real input.
fn rule_findings(plan: &JobPlan, reading: &Reading) -> Vec<Finding> {
    let declared = replay_declaration_of(reading)
        .share
        .is_some_and(|share| share > 0);
    let mut units = vec![plan.approach.as_str()];
    units.extend(plan.steps.iter().map(String::as_str));
    for d in &plan.decisions {
        units.push(&d.choice);
        units.push(&d.reason);
    }
    let names_corpus = units
        .iter()
        .copied()
        .chain(
            plan.files
                .iter()
                .flat_map(|f| [f.path.as_str(), f.purpose.as_str()]),
        )
        .any(|text| text.to_lowercase().contains("refusal_corpus"));
    if !declared && !names_corpus {
        return Vec::new();
    }
    let mut findings = Vec::new();
    let shown = plan.demonstrations.iter().any(|d| {
        let text = [
            Some(d.method.as_str()),
            Some(d.observes.as_str()),
            d.seam.as_deref(),
            d.fails_without.as_deref(),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" ");
        names_real_input(&text) && has_firing_word(&text)
    });
    if !shown {
        findings.push(athena_finding(
            Severity::Major,
            "real input".into(),
            "The reading or plan adds a rule that matches text or refuses an input, but no demonstration names a real input from the incident (a job id or a shipped file path with a directory) and shows the rule firing on it".into(),
            "Name at least one real input in a demonstration's method, observes, seam or fails_without: a job id (a past request or incident, or the request an audience proposal was rebuilt from) or a shipped file by its path, such as `crates/athena-context/prompts/verifier.md`. Say that the rule fires, refuses or matches it. A command, a bare file name and a made-up fixture do not count.".into(),
        ));
    }
    if units.iter().any(|u| leaves_unwired(u)) || !units.iter().any(|u| names_enforcement_point(u))
    {
        findings.push(athena_finding(
            Severity::Major,
            "enforcement point".into(),
            "The reading or plan adds a rule that matches text or refuses an input, but the plan names no concrete enforcement point (or leaves the rule unwired)".into(),
            "In the approach, a step or a decision, name the function or file that enforces the rule and what calls it, in one sentence, such as `enforced in admission.rs plan_findings, called from run/planning.rs`. Do not leave the rule unwired.".into(),
        ));
    }
    findings
}

/// The risks rule. Root cause it addresses: planning was not required to settle caller and test impact, and
/// a risk (or a dependent) could say "producer to check", so a plan passed the gate with the existing callers
/// and tests of a changed path still unfound. The producer then met them as failures (job
/// 20261025-055626-er96: the risk "Existing go tests would call real gh" was left to the producer, and the
/// lifecycle tests that assert no warning were missed). `open_questions_findings` never read the risks, and
/// the planner brief told the planner to list callers in prose only.
///
/// A risk whose `risk` or `mitigation` defers the discovery of callers, readers or tests to the producer
/// (see `defers_to_producer`) is a major finding at location `risks`, one per risk, numbered from 1. A risk
/// whose mitigation states a found answer with file and line, a risk that names a command the producer runs,
/// and an empty list add no finding. The plan returns to the planner without a critic call.
///
/// What the rule cannot see: it refuses written deferrals only. An omission with no deferral written (job
/// 20261026-193430-avnq: a move broke an `include_str!` read of `display.rs` that no one searched for) is
/// covered only by the planner brief line that requires the search, which is prose. Known misses of the
/// wording check: the passive ("callers to be checked by the producer"), an adverb between the auxiliary and
/// the verb ("producer to carefully check"), and the singular `test` as the only impact word. The critic
/// still reviews what passes.
///
/// The rule refuses more plans: expected 5% of newly refused plans (the reading's estimate, not a
/// measurement). The higher refusal rate is intended, because those plans cost critic rounds on impact the
/// planner can find by searching.
fn risks_findings(risks: &[PlanRisk]) -> Vec<Finding> {
    let mut findings = Vec::new();
    for (i, r) in risks.iter().enumerate() {
        let number = i + 1;
        if defers_to_producer(&r.risk) || defers_to_producer(&r.mitigation) {
            findings.push(athena_finding(
                Severity::Major,
                "risks".into(),
                format!(
                    "Risk {number} defers its impact to the producer: {}",
                    r.risk.trim()
                ),
                DEFERRAL_DETAIL.into(),
            ));
        }
    }
    findings
}

/// The same refusal for the dependents section, so a deferral cannot move from `risks` into a dependent's
/// `test` or `reason`. One major finding per offending entry at `dependents, dependent N`.
fn dependents_deferral_findings(dependents: &[PlanDependent]) -> Vec<Finding> {
    let mut findings = Vec::new();
    for (i, d) in dependents.iter().enumerate() {
        let number = i + 1;
        let deferring = [d.test.as_deref(), d.reason.as_deref()]
            .into_iter()
            .flatten()
            .find(|text| defers_to_producer(text));
        if let Some(text) = deferring {
            findings.push(athena_finding(
                Severity::Major,
                format!("dependents, dependent {number}"),
                format!(
                    "Dependent {number} ({}) defers its impact to the producer: {}",
                    d.name.trim(),
                    text.trim()
                ),
                DEFERRAL_DETAIL.into(),
            ));
        }
    }
    findings
}

const DEFERRAL_DETAIL: &str = "Search the tests and the other crates yourself for the callers of the changed path, for `include_str!` or fs reads of any file it moves, and for output assertions. State the answer with file and line, and list the callers and tests in `dependents`. Do not leave the search to the producer.";

/// Words that name the thing a producer would be asked to find.
fn is_impact_word(word: &str) -> bool {
    const WORDS: [&str; 13] = [
        "caller",
        "callers",
        "reader",
        "readers",
        "tests",
        "existing",
        "crates",
        "impact",
        "dependent",
        "dependents",
        "usage",
        "usages",
        "references",
    ];
    WORDS.contains(&word) || word.contains("include_str")
}

/// Words that show a sentence is about running a check, not about finding callers.
fn is_procedural_word(word: &str) -> bool {
    const WORDS: [&str; 9] = [
        "cargo", "pass", "passes", "passing", "green", "fmt", "clippy", "succeed", "succeeds",
    ];
    WORDS.contains(&word)
}

/// True when `text` hands the discovery of callers, readers or tests to the producer.
///
/// The text is normalized to words: lowercase, `*` and backticks removed, edge punctuation trimmed, and a
/// trailing `'s` or `’s` stripped (`producer's` reads as `producer`). Two forms match:
///
/// - the word `producer`, zero or more auxiliaries (to, should, will, must, needs, has, also, then, can, may),
///   a discovery verb (check, verify, search, find, grep, determine, their `-s` forms, look(s) for), and
///   within the next eight words an impact word and no procedural word (cargo, pass, fmt, clippy and so on);
/// - the phrase `left to the producer`, `leave to the producer` or `leave it to the producer` in a text that
///   also holds an impact word.
///
/// `read`, `confirm`, `review` and `inspect` are not discovery verbs here. The check is a declaration scan,
/// not proof; a misspelled or passive deferral gets past it.
fn defers_to_producer(text: &str) -> bool {
    const AUXILIARIES: [&str; 10] = [
        "to", "should", "will", "must", "needs", "has", "also", "then", "can", "may",
    ];
    const VERBS: [&str; 12] = [
        "check",
        "checks",
        "verify",
        "verifies",
        "search",
        "searches",
        "find",
        "finds",
        "grep",
        "greps",
        "determine",
        "determines",
    ];
    let lowered = text.to_lowercase().replace(['*', '`'], "");
    let words: Vec<String> = lowered
        .split_whitespace()
        .map(|w| {
            let w = w.trim_matches(|c: char| !c.is_alphanumeric() && c != '_');
            let w = w
                .strip_suffix("'s")
                .or_else(|| w.strip_suffix("’s"))
                .unwrap_or(w);
            w.to_string()
        })
        .filter(|w| !w.is_empty())
        .collect();
    let has_impact = words.iter().any(|w| is_impact_word(w));
    for (at, word) in words.iter().enumerate() {
        if word != "producer" {
            continue;
        }
        let mut next = at + 1;
        while words
            .get(next)
            .is_some_and(|w| AUXILIARIES.contains(&w.as_str()))
        {
            next += 1;
        }
        let Some(verb) = words.get(next).map(String::as_str) else {
            continue;
        };
        let start = if VERBS.contains(&verb) {
            next + 1
        } else if matches!(verb, "look" | "looks")
            && words.get(next + 1).is_some_and(|w| w == "for")
        {
            next + 2
        } else {
            continue;
        };
        let window = &words[start.min(words.len())..(start + 8).min(words.len())];
        if window.iter().any(|w| is_impact_word(w)) && !window.iter().any(|w| is_procedural_word(w))
        {
            return true;
        }
    }
    if has_impact {
        const PHRASES: [&[&str]; 3] = [
            &["left", "to", "the", "producer"],
            &["leave", "to", "the", "producer"],
            &["leave", "it", "to", "the", "producer"],
        ];
        for phrase in PHRASES {
            if words.windows(phrase.len()).any(|w| w == phrase) {
                return true;
            }
        }
    }
    false
}

/// The open-questions rule. Root cause it addresses: `plan_findings` let code-answerable open questions
/// through to the critic (for example whether the `[parallel] max_concurrency` path reaches landing, or what
/// old job records look like on the landing branch), so critic rounds went to questions that reading the code
/// settles, and the planner brief did not require the planner to settle them by reading code.
///
/// Only a question the code cannot show may stay open: a decision for the user or a fact about the host. The
/// planner declares which with a prefix, `User:` or `Host:` (leading whitespace, `*`, `_` and backticks and
/// letter case are ignored). A question without the prefix is a major finding, and so is a prefixed question
/// that itself says the code answers it. A prefixed question may cite a path: a scope question about a file
/// is legitimate. The prefix is a declaration, not proof; the critic still reviews what passes. Whether a
/// planner listed every caller and mode that reaches a changed function cannot be checked without the
/// repository, so the completeness of that search stays prose in the planner brief, backed by the dependents
/// shape check; a deferral of it to the producer is refused by `risks_findings` and
/// `dependents_deferral_findings`.
///
/// Three rules, at most one finding per question, tried in this order:
///
/// 1. no `User:` or `Host:` prefix: no addressee;
/// 2. a prefixed question that says the code answers it (`says_code_answers`);
/// 3. a prefixed question that asks whether existing tests break, or what a backticked named function does
///    on its failure or retry path (`asks_about_existing_behavior`). Both are found by searching the tests
///    and the function, so the prefix does not make them a decision or a host fact.
///
/// The third rule strips the prefix first and checks its exemptions on the question body only: a body whose
/// first word is should, shall or would; a body with acceptable, allowed, prefer(s) or wish; `user` followed
/// by want or expect; or a host-environment word (toolchain, platform, machine, os, host). Known misses, left
/// to the planner brief and the critic: a breakage question phrased "should existing tests ...", one that
/// names a platform or toolchain, a rewording that avoids "test", a function named without backticks, and
/// "does the suite still pass?". Whether a claim about a function is true is not checked here.
///
/// The rule refuses more plans: expected 5% of newly refused plans for the first two rules (the reading's
/// estimate, not a measurement) and about 3% for the third (also an estimate). The higher refusal rate is
/// intended, because those plans spent critic rounds on questions code could answer.
fn open_questions_findings(questions: &[String]) -> Vec<Finding> {
    let mut findings = Vec::new();
    for (i, question) in questions.iter().enumerate() {
        let number = i + 1;
        if !has_addressee(question) {
            findings.push(athena_finding(
                Severity::Major,
                "open questions".into(),
                format!("Open question {number} has no addressee: {question}"),
                "Settle the question by reading the code, and put the answer in the plan with file and line. Only a question the code cannot show stays open: a decision for the user or a fact about the host. Begin such a question with `User:` or `Host:`.".into(),
            ));
        } else if says_code_answers(question) {
            findings.push(athena_finding(
                Severity::Major,
                "open questions".into(),
                format!(
                    "Open question {number} is addressed to the user or host but says the code answers it: {question}"
                ),
                "Read the code, settle the question and put the answer in the plan with file and line; keep it open only if the code cannot show the answer.".into(),
            ));
        } else if asks_about_existing_behavior(question) {
            findings.push(athena_finding(
                Severity::Major,
                "open questions".into(),
                format!(
                    "Open question {number} asks whether existing tests break or what a named function does on its failure or retry path, which can be settled by searching the code: {question}"
                ),
                "Search the tests and the function, and put the answer in the plan with file and line (callers in dependents, breakage in files and steps). Keep a question open only if it is a decision for the user or a fact about the host.".into(),
            ));
        }
    }
    findings
}

/// True when a prefixed open question asks something a search settles: whether existing tests break, or what a
/// backticked named function does on its failure or retry path. The prefix is stripped before any check, so
/// the host-environment exemption applies to the body only. See `open_questions_findings` for the
/// exemptions and the known misses.
fn asks_about_existing_behavior(question: &str) -> bool {
    let lowered = question.to_lowercase();
    let edge = |c: char| c.is_whitespace() || matches!(c, '*' | '_' | '`');
    let trimmed = lowered.trim_start_matches(edge);
    let body = trimmed
        .strip_prefix("user:")
        .or_else(|| trimmed.strip_prefix("host:"))
        .unwrap_or(trimmed)
        .trim_start_matches(edge);
    let words: Vec<&str> = body
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();

    // Exemptions: forms that mark a decision for the user, or a fact about the host environment.
    if matches!(words.first(), Some(&("should" | "shall" | "would"))) {
        return false;
    }
    if words.iter().any(|w| {
        matches!(
            *w,
            "acceptable"
                | "allowed"
                | "prefer"
                | "prefers"
                | "wish"
                | "toolchain"
                | "platform"
                | "machine"
                | "os"
                | "host"
        )
    }) {
        return false;
    }
    if words.windows(2).any(|w| {
        w[0] == "user" && matches!(w[1], "want" | "wants" | "expect" | "expects" | "prefer")
    }) {
        return false;
    }

    let tests_break = words.windows(2).any(|w| {
        (matches!(w[0], "existing" | "other") && matches!(w[1], "test" | "tests"))
            || (w[0] == "tests" && w[1] == "outside")
    }) && words.iter().any(|w| {
        matches!(
            *w,
            "break"
                | "breaks"
                | "broken"
                | "breakage"
                | "fail"
                | "fails"
                | "failing"
                | "failure"
                | "failures"
                | "regress"
                | "regresses"
                | "regression"
        )
    });
    if tests_break {
        return true;
    }

    let segments: Vec<&str> = body.split('`').collect();
    let names_function = segments.iter().enumerate().any(|(i, span)| {
        let name = span.strip_suffix("()").unwrap_or(span);
        i % 2 == 1
            && i + 1 < segments.len()
            && !name.is_empty()
            && name
                .chars()
                .all(|c| c.is_alphanumeric() || matches!(c, '_' | ':'))
    });
    names_function
        && ["what does", "what happens", "how does"]
            .iter()
            .any(|p| body.contains(p))
        && [
            "failure path",
            "retry path",
            "on failure",
            "on retry",
            "on error",
            "when it fails",
            "if it fails",
        ]
        .iter()
        .any(|p| body.contains(p))
}

/// True when the question begins with `User:` or `Host:`, ignoring leading whitespace, `*`, `_` and
/// backticks, and letter case. `Username:` and `Users:` do not match.
fn has_addressee(question: &str) -> bool {
    let lowered = question
        .trim_start_matches(|c: char| c.is_whitespace() || matches!(c, '*' | '_' | '`'))
        .to_lowercase();
    lowered.starts_with("user:") || lowered.starts_with("host:")
}

/// True when the question's own text says that reading the code answers it.
fn says_code_answers(question: &str) -> bool {
    const PHRASES: [&str; 8] = [
        "by reading",
        "reading the code",
        "reading code",
        "read the code",
        "check the code",
        "checking the code",
        "in the code",
        "does the code",
    ];
    let lowered = question.to_lowercase();
    PHRASES.iter().any(|p| lowered.contains(p))
}

/// The dependents rule: a plan lists who relies on what it changes, and every entry names what changes, names
/// the dependent and has a test or a reason it is unaffected. A blank string counts as absent.
fn dependents_findings(dependents: &[PlanDependent]) -> Vec<Finding> {
    let blank = |s: &str| s.trim().is_empty();
    let present = |s: &Option<String>| s.as_deref().is_some_and(|s| !blank(s));
    if dependents.is_empty() {
        return vec![athena_finding(
            Severity::Major,
            "dependents".into(),
            "The plan has no dependents section".into(),
            "A plan must list, for each behavior, record, config key, check name or host setting it changes, the code, rules and host settings that read or rely on it, found by searching the repository and docs/system-facts.md, each with a test or a reason it is unaffected.".into(),
        )];
    }
    let mut findings = Vec::new();
    for (i, d) in dependents.iter().enumerate() {
        let number = i + 1;
        let location = format!("dependents, dependent {number}");
        if blank(&d.name) || blank(&d.dependent) {
            let missing = if blank(&d.name) { "name" } else { "dependent" };
            findings.push(athena_finding(
                Severity::Major,
                location,
                format!("Dependent {number} has a blank {missing}"),
                format!(
                    "Each entry names what the plan changes (`name`) and what relies on it (`dependent`). This entry: name {:?}, dependent {:?}.",
                    d.name.trim(),
                    d.dependent.trim()
                ),
            ));
        } else if !present(&d.test) && !present(&d.reason) {
            findings.push(athena_finding(
                Severity::Major,
                location,
                format!(
                    "Dependent {number} ({}) has neither a test nor a reason it is unaffected",
                    d.name.trim()
                ),
                format!(
                    "Set `test` to the test that covers {} after the change, or `reason` to why it is unaffected.",
                    d.dependent.trim()
                ),
            ));
        }
    }
    findings
}

/// The search hits (repository-relative or absolute paths) that no dependents entry names. A path is named
/// when an entry's `name`, `dependent`, `test` or `reason` contains the path or its file name. A planner
/// searches the repository for what it changes; this tells which hits its dependents section leaves out.
/// Production does not run the search: a replay test does, for the CI-reuse breakage.
pub fn dependents_unnamed(dependents: &[PlanDependent], hit_paths: &[String]) -> Vec<String> {
    hit_paths
        .iter()
        .filter(|path| {
            let file = file_name(path);
            !dependents.iter().any(|d| {
                [
                    Some(&d.name),
                    Some(&d.dependent),
                    d.test.as_ref(),
                    d.reason.as_ref(),
                ]
                .into_iter()
                .flatten()
                .any(|text| text.contains(path.as_str()) || text.contains(file))
            })
        })
        .cloned()
        .collect()
}

/// Why `path` cannot be a planned file, or `None` if it is a plain relative file path. The shape checks need
/// no filesystem; `is_directory` is asked only for a path of a good shape.
fn path_problem(path: &str, is_directory: &dyn Fn(&str) -> bool) -> Option<&'static str> {
    if path.trim().is_empty() {
        Some("is empty")
    } else if path.starts_with('/')
        || path.starts_with('\\')
        || path.as_bytes().get(1) == Some(&b':')
    {
        Some("is an absolute path")
    } else if path.split(['/', '\\']).any(|part| part == "..") {
        Some("contains `..`")
    } else if path.ends_with('/') {
        Some("ends in `/`, so it names a directory")
    } else if is_directory(path) {
        Some("is a directory in the base")
    } else {
        None
    }
}

/// The core's admission rules. Returns every violation found.
pub fn admit(input: &AdmissionInput<'_>) -> Result<Vec<PolicyViolation>> {
    let mut violations = admit_without_secrets(input)?;
    // Secrets: the candidate is scanned now, so a secret fails the job here instead of at landing.
    for finding in athena_gate::secrets::check_commit(
        input.git,
        input.config,
        Some(input.base),
        input.candidate,
    )? {
        violations.push(violation(
            "secret",
            finding.path.as_deref(),
            finding.detail.clone(),
        ));
    }
    Ok(violations)
}

/// Whether the candidate owes a `CHANGELOG.md` edit it has not made: the reading lists the file and carries the
/// `changelog` default ([`crate::reading::changelog_unproduced`]), and the base treats `CHANGELOG.md` as an
/// ordinary governed file. A repository that marks it `athena-readonly` or `athena-exclude` already refuses any
/// edit with `owner-maintained` or `owner-private`, so requiring the edit too would make every change job
/// unadmittable there.
///
/// Root cause of the failure class this closes: the `changelog` default was a rule the producer must remember,
/// and no code compared the diff's file list with the reading's deliverables, so a candidate that skipped the
/// changelog was caught only at the final verdict (jobs 20261108-183842-fsaz and 20261028-000831-rkv5). The
/// admission rule and the producer loop both call this function, so a producer is sent back for the file
/// before admission would refuse it. `base` must be a commit of the repository `git` points at.
pub(crate) fn changelog_required(
    git: &Git,
    base: &str,
    reading: &Reading,
    changed: &[String],
) -> Result<bool> {
    if !crate::reading::changelog_unproduced(reading, changed.iter().map(String::as_str)) {
        return Ok(false);
    }
    let path = "CHANGELOG.md".to_string();
    let classes = classify(git, base, std::slice::from_ref(&path))?;
    Ok(classes.get(&path).copied().unwrap_or(PathClass::Governed) == PathClass::Governed)
}

/// Every admission rule except the secret scan, which needs the pinned gitleaks binary.
fn admit_without_secrets(input: &AdmissionInput<'_>) -> Result<Vec<PolicyViolation>> {
    let git = input.git;
    let mut violations = Vec::new();
    let paths: Vec<String> = input.changes.iter().map(|c| c.path.clone()).collect();
    let classes = classify(git, input.base, &paths)?;
    for change in input.changes {
        let path = change.path.as_str();
        match classes.get(path).copied().unwrap_or(PathClass::Governed) {
            PathClass::Records => violations.push(violation(
                "records",
                Some(path),
                format!("{path} is under records/, which only Athena writes"),
            )),
            PathClass::Excluded => violations.push(violation(
                "owner-private",
                Some(path),
                format!("{path} is private to the repository owner"),
            )),
            PathClass::Readonly => violations.push(violation(
                "owner-maintained",
                Some(path),
                format!("{path} is the owner's own document; no job may change it"),
            )),
            PathClass::Governed => {}
        }
        if change.mode == "160000" {
            violations.push(violation(
                "gitlink",
                Some(path),
                format!("{path} is a submodule or gitlink"),
            ));
        }
        if change.size > input.max_file_bytes {
            violations.push(violation(
                "size",
                Some(path),
                format!(
                    "{path} is {} bytes, over the limit of {}",
                    change.size, input.max_file_bytes
                ),
            ));
        }
    }

    // Added lines with private email addresses.
    let mut flagged = BTreeSet::new();
    for (path, line) in git.added_lines(input.base, input.candidate)? {
        if !disallowed_emails(&line, input.personal_data).is_empty() && flagged.insert(path.clone())
        {
            violations.push(violation(
                "personal-data",
                Some(&path),
                format!("{path} adds an email address outside the allow-list"),
            ));
        }
    }

    // Classification stability: no path may change class between the base's rules and the candidate's.
    let mut all: BTreeSet<String> = git
        .ls_tree(input.base)?
        .into_iter()
        .map(|e| e.path)
        .collect();
    all.extend(git.ls_tree(input.candidate)?.into_iter().map(|e| e.path));
    let all: Vec<String> = all.into_iter().collect();
    let moved = classification_changes(git, input.base, input.candidate, &all)?;
    if !moved.is_empty() {
        violations.push(violation(
            "classification",
            moved.first().map(String::as_str),
            format!("the candidate changes how {} path(s) are classified (athena-* declarations), starting with {}", moved.len(), moved[0]),
        ));
    }

    // Configuration: a changed athena.toml or defaults.toml must parse, so an unknown field fails the job
    // here with a finding the producer can repair, instead of at landing. When the candidate changes
    // `crates/athena-data/`, the running Athena's compiled schema is the wrong judge (a job adding a
    // section and its field together would always be refused) and candidate code is never built here:
    // the test in the candidate's own `athena-data` (`tests/repo_config.rs`) judges the file where the
    // candidate is built. The same rule, `defers_to_schema_test`, decides this at landing.
    let schema_changed = defers_to_schema_test(
        input
            .changes
            .iter()
            .map(|c| (c.path.as_str(), c.status == ChangeStatus::Deleted)),
    );
    for change in input.changes {
        let path = change.path.as_str();
        if change.status == ChangeStatus::Deleted || ![CONFIG_PATH, DEFAULTS_PATH].contains(&path) {
            continue;
        }
        let Some(bytes) = git.show_file(input.candidate, path)? else {
            continue;
        };
        let text = String::from_utf8_lossy(&bytes);
        let mut budget_problem = None;
        let problem = if schema_changed {
            None
        } else if path == CONFIG_PATH {
            match Config::parse(&text) {
                // A file that parses must also leave the job budget able to cover every stage's caps, or
                // each job started under it would stop for budget before any code is written.
                Ok(config) => {
                    budget_problem = config.check_budget().err().map(|e| e.to_string());
                    None
                }
                Err(e) => Some(e.to_string()),
            }
        } else {
            DefaultsModel::parse(&text).err().map(|e| e.to_string())
        };
        if let Some(problem) = problem {
            violations.push(violation(
                "configuration",
                Some(path),
                format!("{path} does not parse: {problem}. Repair it: remove or correct the offending field so the file parses"),
            ));
        }
        if let Some(problem) = budget_problem {
            violations.push(violation(
                "configuration",
                Some(path),
                format!("{path} job_usd is below the configured stage caps: {problem}"),
            ));
        }
    }

    // Governance files.
    for change in input.changes {
        let path = change.path.as_str();
        let governance = if is_manifest(path) {
            let before = git
                .show_file(input.base, path)?
                .map(|b| String::from_utf8_lossy(&b).into_owned());
            let after = git
                .show_file(input.candidate, path)?
                .map(|b| String::from_utf8_lossy(&b).into_owned());
            let lints = |text: &Option<String>| {
                text.as_deref()
                    .and_then(lints_tables)
                    .unwrap_or_else(|| "\n--\n".into())
            };
            lints(&before) != lints(&after)
        } else {
            is_governance(path)
        };
        if governance && !governance_change_is_listed(input.reading, path) {
            violations.push(violation(
                "governance",
                Some(path),
                format!(
                    "{path} is a governance file{}; a job may change it only when the accepted reading lists it as a deliverable and names it in an acceptance criterion",
                    if is_manifest(path) { " (its [lints] tables)" } else { "" }
                ),
            ));
        }
    }

    // The changelog deliverable. Root cause: the `changelog` default was a rule the producer must remember, and
    // no code compared the diff's file list with the reading's deliverables, so a skipped changelog was caught
    // only at the final verdict. This is the first code that holds the reading and the change list together.
    if changelog_required(git, input.base, input.reading, &paths)? {
        violations.push(violation(
            "changelog",
            Some("CHANGELOG.md"),
            "CHANGELOG.md is a deliverable of this change reading (the changelog default applies) but the candidate does not change it; add the entry".into(),
        ));
    }
    Ok(violations)
}

#[cfg(test)]
mod tests {
    use super::*;
    use athena_data::JobId;
    use athena_data::records::{
        Criterion, CriterionKind, Deliverable, DeliverableAction, DependentKind, Forecast,
        Forecasts, Quantiles,
    };

    /// Athena's findings on a plan that lists only `path` (to create), where `dirs` are directories in the base.
    fn findings_for_path(path: &str, dirs: &[&str]) -> Vec<Finding> {
        use athena_data::records::{PlanFile, Role};
        let plan = JobPlan {
            job: JobId::parse("20261012-084936-n1p0").unwrap(),
            round: 1,
            at: jiff::Timestamp::UNIX_EPOCH,
            invocation_seq: 2,
            approach: "Approach.".into(),
            decisions: vec![],
            files: vec![PlanFile {
                path: path.into(),
                action: DeliverableAction::Create,
                purpose: "Purpose.".into(),
                governance: false,
                exists: false,
            }],
            steps: vec![],
            risks: vec![],
            dependents: vec![],
            demonstrations: vec![],
            open_questions: vec![],
            producer_section_sha256: "0".repeat(64),
            resumed_from: None,
        };
        let verifier = Policy {
            role: Role::Verifier,
            root: std::path::PathBuf::from("."),
            commands: Default::default(),
            writes: false,
            evidence: None,
        };
        plan_findings(&plan, &reading(), &verifier, &|p| dirs.contains(&p))
            .into_iter()
            .filter(|f| f.location.as_deref() == Some(&format!("files, {path}")))
            .collect()
    }

    #[test]
    fn a_planned_path_that_is_not_a_plain_relative_file_is_a_major_finding() {
        let dirs = ["docs", "src/deep"];
        for path in [
            "docs/",
            "docs",
            "src/deep",
            "",
            "   ",
            "/etc/passwd",
            "C:/x.txt",
            "../x.rs",
            "a/../b.rs",
            "a\\..\\b.rs",
            "src/",
        ] {
            let found = findings_for_path(path, &dirs);
            assert_eq!(found.len(), 1, "{path:?}: {found:?}");
            assert_eq!(found[0].severity, Severity::Major, "{path:?}");
            assert_eq!(found[0].source, FindingSource::Athena, "{path:?}");
        }
        // A plain file path is not a major finding (it is only outside the deliverables).
        for path in ["src/new.rs", "a..b.rs", "docs/new.md"] {
            let found = findings_for_path(path, &dirs);
            assert!(
                found.iter().all(|f| f.severity == Severity::Minor),
                "{path:?}: {found:?}"
            );
        }
    }

    const BASE_CONFIG: &str = include_str!("../../../athena.toml");
    const BASE_DEFAULTS: &str = include_str!("../../../defaults.toml");

    fn reading() -> Reading {
        let forecast = Forecast {
            p_reading_accepted: 0.8,
            p_verification_passes: 0.7,
            p_user_intervenes: 0.1,
            cost_usd: Quantiles::new(0.2, 0.5, 1.5).unwrap(),
            wall_time_s: Quantiles::new(100.0, 300.0, 900.0).unwrap(),
        };
        Reading {
            job: JobId::parse("20261012-084936-n1p0").unwrap(),
            n: 1,
            at: jiff::Timestamp::UNIX_EPOCH,
            invocation_seq: 1,
            base_commit: "a".repeat(40),
            config_sha256: "b".repeat(64),
            defaults_sha256: "c".repeat(64),
            defaults_version: 1,
            title: "Edit configuration".into(),
            summary: "Edit configuration.".into(),
            class_of_work: "feature".into(),
            capability: Some("change".into()),
            decline_reason: None,
            producer_model: "producer".into(),
            verifier_model: "verifier".into(),
            defaults_applied: vec![],
            assumptions: vec![],
            question: None,
            acceptance_criteria: vec![Criterion {
                text: "athena.toml and defaults.toml change".into(),
                kind: CriterionKind::Content,
            }],
            deliverables: ["athena.toml", "defaults.toml"]
                .map(|path| Deliverable {
                    path: path.into(),
                    action: DeliverableAction::Modify,
                    p: 0.9,
                })
                .into(),
            out_of_scope: vec![],
            forecasts: Forecasts {
                reader: forecast.clone(),
                reference: forecast,
            },
            departures: None,
            urgent_reason: None,
            hard_reason: None,
            producer_effort: None,
        }
    }

    /// Athena's findings about the seam of criterion 1's demonstration, where criterion 1 has `kind` and its
    /// demonstration has `seam`. The demonstration always has a fails_without and an allowed command, so only
    /// the seam rule can fire.
    fn seam_findings(kind: CriterionKind, seam: Option<&str>) -> Vec<Finding> {
        use athena_data::records::Role;
        let mut r = reading();
        r.acceptance_criteria = vec![Criterion {
            text: "planning refuses a plan with no seam".into(),
            kind,
        }];
        let plan = JobPlan {
            job: JobId::parse("20261012-084936-n1p0").unwrap(),
            round: 1,
            at: jiff::Timestamp::UNIX_EPOCH,
            invocation_seq: 2,
            approach: "Approach.".into(),
            decisions: vec![],
            files: vec![],
            steps: vec![],
            risks: vec![],
            dependents: vec![complete_dependent()],
            demonstrations: vec![Demonstration {
                criterion: 1,
                method: "test".into(),
                command: "cargo test".into(),
                observes: "the test passes".into(),
                fails_without: Some("the test fails".into()),
                seam: seam.map(str::to_string),
            }],
            open_questions: vec![],
            producer_section_sha256: "0".repeat(64),
            resumed_from: None,
        };
        let verifier = Policy {
            role: Role::Verifier,
            root: std::path::PathBuf::from("."),
            commands: [("cargo".to_string(), vec!["test".to_string()])].into(),
            writes: false,
            evidence: None,
        };
        plan_findings(&plan, &r, &verifier, &|_| false)
    }

    fn dependent(
        name: &str,
        dependent: &str,
        test: Option<&str>,
        reason: Option<&str>,
    ) -> PlanDependent {
        PlanDependent {
            name: name.into(),
            dependent: dependent.into(),
            kind: DependentKind::Code,
            test: test.map(str::to_string),
            reason: reason.map(str::to_string),
        }
    }

    fn complete_dependent() -> PlanDependent {
        dependent(
            "the planner's output",
            "run/planning.rs plan_record",
            Some("cargo test -p athena-core planning"),
            None,
        )
    }

    /// Athena's findings on a plan whose only variable part is `dependents`. Its reading has one content
    /// criterion and its demonstration needs no seam, so only the dependents rule can fire.
    fn dependents_findings_for(dependents: Vec<PlanDependent>) -> Vec<Finding> {
        plan_findings_for(dependents, vec![])
    }

    /// Athena's findings at 'open questions' on a plan whose dependents are complete and whose only variable
    /// part is `open_questions`.
    fn open_question_findings_for(questions: Vec<&str>) -> Vec<Finding> {
        plan_findings_for(
            vec![complete_dependent()],
            questions.into_iter().map(str::to_string).collect(),
        )
        .into_iter()
        .filter(|f| f.location.as_deref() == Some("open questions"))
        .collect()
    }

    /// Athena's findings at 'risks' on a plan whose dependents are complete and whose only variable part is
    /// the list of `(risk, mitigation)` pairs.
    fn risk_findings_for(risks: Vec<(&str, &str)>) -> Vec<Finding> {
        let risks = risks
            .into_iter()
            .map(|(risk, mitigation)| PlanRisk {
                risk: risk.into(),
                mitigation: mitigation.into(),
            })
            .collect();
        plan_findings_with(vec![complete_dependent()], vec![], risks)
            .into_iter()
            .filter(|f| f.location.as_deref() == Some("risks"))
            .collect()
    }

    /// Athena's findings at 'dependents, dependent N' for one dependent that is the only variable part.
    fn dependent_findings_for(entry: PlanDependent) -> Vec<Finding> {
        plan_findings_with(vec![entry], vec![], vec![])
            .into_iter()
            .filter(|f| {
                f.location
                    .as_deref()
                    .is_some_and(|l| l.starts_with("dependents, dependent"))
            })
            .collect()
    }

    fn plan_findings_for(
        dependents: Vec<PlanDependent>,
        open_questions: Vec<String>,
    ) -> Vec<Finding> {
        plan_findings_with(dependents, open_questions, vec![])
    }

    fn plan_findings_with(
        dependents: Vec<PlanDependent>,
        open_questions: Vec<String>,
        risks: Vec<PlanRisk>,
    ) -> Vec<Finding> {
        use athena_data::records::Role;
        let mut r = reading();
        r.acceptance_criteria = vec![Criterion {
            text: "the plan lists its dependents".into(),
            kind: CriterionKind::Content,
        }];
        let plan = JobPlan {
            job: JobId::parse("20261012-084936-n1p0").unwrap(),
            round: 1,
            at: jiff::Timestamp::UNIX_EPOCH,
            invocation_seq: 2,
            approach: "Approach.".into(),
            decisions: vec![],
            files: vec![],
            steps: vec![],
            risks,
            dependents,
            demonstrations: vec![Demonstration {
                criterion: 1,
                method: "read".into(),
                command: "cargo test".into(),
                observes: "it lists them".into(),
                fails_without: None,
                seam: None,
            }],
            open_questions,
            producer_section_sha256: "0".repeat(64),
            resumed_from: None,
        };
        let verifier = Policy {
            role: Role::Verifier,
            root: std::path::PathBuf::from("."),
            commands: Default::default(),
            writes: false,
            evidence: None,
        };
        plan_findings(&plan, &r, &verifier, &|_| false)
    }

    const DECLARED: &str = "the check refuses a plan; expected 5% of newly refused readings";
    const GOOD_STEP: &str = "enforced in admission.rs plan_findings, called from planning.rs";
    const GOOD_OBSERVES: &str = "crates/athena-context/prompts/verifier.md:3 and job 20261025-055626-er96 are refused by the check";

    /// Athena's findings at `real input` and `enforcement point` on a plan with one content criterion
    /// (`criterion`), one demonstration (`observes`, `command`) and the given `approach` and `steps`. Its
    /// dependents are complete, so only the rule check can fire there.
    fn rule_plan_findings(
        criterion: &str,
        approach: &str,
        observes: &str,
        command: &str,
        steps: &[&str],
    ) -> Vec<Finding> {
        use athena_data::records::Role;
        let mut r = reading();
        r.acceptance_criteria = vec![Criterion {
            text: criterion.into(),
            kind: CriterionKind::Content,
        }];
        let plan = JobPlan {
            job: JobId::parse("20261012-084936-n1p0").unwrap(),
            round: 1,
            at: jiff::Timestamp::UNIX_EPOCH,
            invocation_seq: 2,
            approach: approach.into(),
            decisions: vec![],
            files: vec![],
            steps: steps.iter().map(|s| s.to_string()).collect(),
            risks: vec![],
            dependents: vec![complete_dependent()],
            demonstrations: vec![Demonstration {
                criterion: 1,
                method: "read".into(),
                command: command.into(),
                observes: observes.into(),
                fails_without: None,
                seam: None,
            }],
            open_questions: vec![],
            producer_section_sha256: "0".repeat(64),
            resumed_from: None,
        };
        let verifier = Policy {
            role: Role::Verifier,
            root: std::path::PathBuf::from("."),
            commands: Default::default(),
            writes: false,
            evidence: None,
        };
        plan_findings(&plan, &r, &verifier, &|_| false)
            .into_iter()
            .filter(|f| {
                matches!(
                    f.location.as_deref(),
                    Some("real input" | "enforcement point")
                )
            })
            .collect()
    }

    fn assert_one_major_at(found: &[Finding], location: &str, why: &str) {
        assert_eq!(found.len(), 1, "{why}: {found:?}");
        assert_eq!(found[0].severity, Severity::Major, "{why}");
        assert_eq!(found[0].source, FindingSource::Athena, "{why}");
        assert_eq!(found[0].location.as_deref(), Some(location), "{why}");
    }

    #[test]
    fn a_rule_plan_with_no_real_input_demonstration_is_a_major_finding() {
        let found = rule_plan_findings(
            DECLARED,
            "Approach.",
            "the check is read",
            "cargo test",
            &[GOOD_STEP],
        );
        assert_one_major_at(&found, "real input", "no real input");
        assert!(found[0].summary.contains("real input"), "{found:?}");
    }

    #[test]
    fn a_rule_plan_with_a_real_input_firing_and_an_enforcement_point_has_no_finding() {
        let found = rule_plan_findings(
            DECLARED,
            "Approach.",
            GOOD_OBSERVES,
            "cargo test",
            &[GOOD_STEP],
        );
        assert!(found.is_empty(), "{found:?}");
        // A shipped path alone, with `:line` and `./` forms, and a job id alone, each with a firing word.
        for observes in [
            "./crates/athena-context/prompts/verifier.md is rejected",
            "the rule fired on job 20261025-055626-er96.",
            "(docs/design/job-planning.md:12) matches the rule",
        ] {
            let found =
                rule_plan_findings(DECLARED, "Approach.", observes, "cargo test", &[GOOD_STEP]);
            assert!(found.is_empty(), "{observes}: {found:?}");
        }
    }

    #[test]
    fn a_synthetic_or_generic_input_is_not_a_real_input() {
        for observes in [
            "a seeded athena.toml with an ssh remote is refused",
            "the output matches CHANGELOG.md",
            "the incident proposal is refused",
            "a seeded src/lib.rs is refused",
            "https://example.com/x.md is refused",
        ] {
            let found =
                rule_plan_findings(DECLARED, "Approach.", observes, "cargo test", &[GOOD_STEP]);
            assert_one_major_at(&found, "real input", observes);
        }
    }

    #[test]
    fn a_real_input_needs_a_firing_word_in_the_same_demonstration_and_not_only_in_the_command() {
        for (observes, command) in [
            (
                "crates/athena-context/prompts/verifier.md is read",
                "cargo test",
            ),
            ("the rule fires", "cargo test"),
            (
                "it is refused",
                "cargo test -p athena-core crates/athena-context/prompts/verifier.md",
            ),
            (
                "the check is read",
                "cargo test 20261025-055626-er96 refused",
            ),
        ] {
            let found = rule_plan_findings(DECLARED, "Approach.", observes, command, &[GOOD_STEP]);
            assert_one_major_at(&found, "real input", observes);
        }
    }

    #[test]
    fn a_rule_plan_without_a_concrete_enforcement_point_or_with_the_rule_unwired_is_a_major_finding()
     {
        for steps in [
            vec!["Add the rule."],
            vec!["Edit admission.rs to add the rule."],
            vec!["It is enforced somewhere."],
            vec![
                GOOD_STEP,
                "The rule is left unwired in admission.rs, called from nowhere.",
            ],
            vec![
                GOOD_STEP,
                "Wired in a later job: admission.rs gets the call.",
            ],
        ] {
            let found =
                rule_plan_findings(DECLARED, "Approach.", GOOD_OBSERVES, "cargo test", &steps);
            assert_one_major_at(&found, "enforcement point", &format!("{steps:?}"));
            assert!(found[0].summary.contains("enforcement point"), "{found:?}");
        }
        for steps in [
            vec![GOOD_STEP, "The rule must not be left unwired."],
            vec![GOOD_STEP, "The rule must never be left unwired."],
            vec![GOOD_STEP, "The helper has no caller outside admission.rs"],
        ] {
            let found =
                rule_plan_findings(DECLARED, "Approach.", GOOD_OBSERVES, "cargo test", &steps);
            assert!(found.is_empty(), "{steps:?}: {found:?}");
        }
        // The approach is a unit too.
        let found = rule_plan_findings(
            DECLARED,
            "The rule is enforced in plan_findings() and called from planning.rs.",
            GOOD_OBSERVES,
            "cargo test",
            &[],
        );
        assert!(found.is_empty(), "{found:?}");
    }

    #[test]
    fn the_rule_applies_only_to_a_declared_share_above_zero_or_a_plan_that_names_the_corpus() {
        // No finding: no rule is added.
        for criterion in [
            "status lists each rule with its refusal count",
            "planning refuses a plan with no seam",
            "the check refuses a plan; expected 0% of newly refused readings",
            "the check refuses a plan; expected 2.5% of newly refused readings",
        ] {
            let found = rule_plan_findings(
                criterion,
                "Approach.",
                "the check is read",
                "cargo test",
                &[],
            );
            assert!(found.is_empty(), "{criterion}: {found:?}");
        }
        // A declaration, wrapped over two lines, applies the rule.
        let found = rule_plan_findings(
            "planning refuses a plan with no seam; expected 5%\n of newly refused readings",
            "Approach.",
            "the check is read",
            "cargo test",
            &[],
        );
        assert_eq!(found.len(), 2, "{found:?}");
        // The plan naming the corpus applies it, in the approach, a step, or a file.
        let found = rule_plan_findings(
            "planning refuses a plan with no seam",
            "Add cases to refusal_corpus.",
            "the check is read",
            "cargo test",
            &[],
        );
        assert_eq!(found.len(), 2, "{found:?}");
        let found = rule_plan_findings(
            "planning refuses a plan with no seam",
            "Approach.",
            "the check is read",
            "cargo test --test refusal_corpus",
            &[],
        );
        assert!(found.is_empty(), "the command alone: {found:?}");
    }

    #[test]
    fn a_decision_or_file_that_names_the_corpus_applies_the_rule() {
        use athena_data::records::PlanFile;
        let mut r = reading();
        r.acceptance_criteria = vec![Criterion {
            text: "the check works".into(),
            kind: CriterionKind::Content,
        }];
        let mut plan = JobPlan {
            job: JobId::parse("20261012-084936-n1p0").unwrap(),
            round: 1,
            at: jiff::Timestamp::UNIX_EPOCH,
            invocation_seq: 2,
            approach: "Approach.".into(),
            decisions: vec![],
            files: vec![],
            steps: vec![],
            risks: vec![],
            dependents: vec![complete_dependent()],
            demonstrations: vec![Demonstration {
                criterion: 1,
                method: "read".into(),
                command: "cargo test".into(),
                observes: "it works".into(),
                fails_without: None,
                seam: None,
            }],
            open_questions: vec![],
            producer_section_sha256: "0".repeat(64),
            resumed_from: None,
        };
        let verifier = Policy {
            role: athena_data::records::Role::Verifier,
            root: std::path::PathBuf::from("."),
            commands: Default::default(),
            writes: false,
            evidence: None,
        };
        let rule_count = |plan: &JobPlan| {
            plan_findings(plan, &r, &verifier, &|_| false)
                .iter()
                .filter(|f| {
                    matches!(
                        f.location.as_deref(),
                        Some("real input" | "enforcement point")
                    )
                })
                .count()
        };
        assert_eq!(rule_count(&plan), 0);
        plan.decisions.push(athena_data::records::PlanDecision {
            choice: "Map each form to a refusal_corpus case.".into(),
            reason: "Required.".into(),
            rejected: vec![],
        });
        assert_eq!(rule_count(&plan), 2);
        plan.decisions.clear();
        plan.files.push(PlanFile {
            path: "crates/athena-core/tests/refusal_corpus.rs".into(),
            action: DeliverableAction::Modify,
            purpose: "Add cases.".into(),
            governance: false,
            exists: true,
        });
        assert_eq!(rule_count(&plan), 2);
    }

    #[test]
    fn an_unaddressed_open_question_is_a_major_finding_naming_it() {
        // The first two are the failure class's own wording: no path and no code-reading phrase.
        for question in [
            "Does the [parallel] max_concurrency path reach landing?",
            "What do old job records look like on the landing branch?",
            "Is the answer found by reading code?",
            "Does `crates/athena-cli/src/main.rs` pass max_concurrency into landing?",
            "landing.rs:120 handles a conflict how?",
            "Username: should this be refused?",
            "Users: which of them?",
        ] {
            let found = open_question_findings_for(vec![question]);
            assert_eq!(found.len(), 1, "{question}: {found:?}");
            assert_eq!(found[0].severity, Severity::Major);
            assert_eq!(found[0].source, FindingSource::Athena);
            assert_eq!(found[0].location.as_deref(), Some("open questions"));
            assert!(found[0].summary.contains(question), "{found:?}");
            assert!(found[0].summary.contains("no addressee"), "{found:?}");
        }
        // Each bad question gets its own finding, numbered from 1.
        let two = open_question_findings_for(vec!["User: fine?", "bad?", "also bad?"]);
        assert_eq!(two.len(), 2, "{two:?}");
        assert!(two[0].summary.contains("Open question 2"), "{two:?}");
        assert!(two[1].summary.contains("Open question 3"), "{two:?}");
    }

    #[test]
    fn a_user_or_host_question_with_a_code_reading_phrase_is_refused() {
        for question in [
            "User: is this found by reading the code?",
            "Host: can we check the code for the answer?",
            "user: is it set in the code?",
            "User: does the code pass max_concurrency to landing?",
        ] {
            let found = open_question_findings_for(vec![question]);
            assert_eq!(found.len(), 1, "{question}: {found:?}");
            assert_eq!(found[0].severity, Severity::Major);
            assert_eq!(found[0].location.as_deref(), Some("open questions"));
            assert!(found[0].summary.contains(question), "{found:?}");
            assert!(found[0].summary.contains("says the code answers it"));
        }
    }

    #[test]
    fn a_user_or_host_question_about_existing_tests_or_a_retry_path_is_refused() {
        for question in [
            "User: do any existing tests break when the prompt grows?",
            "Host: which other tests fail if the budget line changes?",
            "**Host:** which other tests fail if the budget line changes?",
            "**User:** Does the existing test suite break?",
            "user: what does `land` do on the retry path?",
            "User: what happens on failure in `run_job`?",
            "User: do tests outside the deliverables fail?",
            "User: do existing tests that expect the old wording break?",
            "User: may existing tests fail after this?",
        ] {
            let found = open_question_findings_for(vec![question]);
            assert_eq!(found.len(), 1, "{question}: {found:?}");
            assert_eq!(found[0].severity, Severity::Major);
            assert_eq!(found[0].source, FindingSource::Athena);
            assert_eq!(found[0].location.as_deref(), Some("open questions"));
            assert!(found[0].summary.contains(question), "{found:?}");
            assert!(
                found[0].summary.contains("settled by searching the code"),
                "{found:?}"
            );
        }
    }

    #[test]
    fn a_decision_or_host_fact_that_mentions_tests_or_failure_is_not_refused() {
        for question in [
            "User: Should the CHANGELOG entry go under Added or Changed?",
            "User: which failing test should block landing?",
            "User: should any test that fails on Windows be marked ignored?",
            "Host: does any test fail on the production host's older toolchain?",
            "Host: do existing tests fail on the production host's older toolchain?",
            "User: does it matter whether the CLI exits 1 or 2 on error?",
            "User: should other tests that fail be skipped?",
            "User: is it acceptable if existing tests break?",
            "User: what does the user expect `athena land` to print on failure?",
            "User: may the change edit tests in `crates/athena-cli/tests/job_plan.rs`?",
        ] {
            let found = open_question_findings_for(vec![question]);
            assert!(found.is_empty(), "{question}: {found:?}");
        }
    }

    #[test]
    fn an_unprefixed_question_about_existing_tests_keeps_only_the_no_addressee_finding() {
        let found = open_question_findings_for(vec!["Do existing tests break?"]);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].summary.contains("no addressee"), "{found:?}");
    }

    #[test]
    fn a_user_or_host_question_and_an_empty_list_are_not_refused() {
        for question in [
            "User: Should the CHANGELOG entry go under Added or Changed?",
            "  user: does the user want edits to `crates/athena-core/tests/refusal_corpus.rs`, outside the deliverables?",
            "Host: Is the production host disk large enough?",
            "**User:** Should we publish on docs.rs?",
            "`Host:` is the toolchain pinned?",
        ] {
            let found = open_question_findings_for(vec![question]);
            assert!(found.is_empty(), "{question}: {found:?}");
        }
        assert!(open_question_findings_for(vec![]).is_empty());
        // A plan with no open questions gets the same findings as before the rule.
        assert_eq!(
            plan_findings_for(vec![complete_dependent()], vec![]).len(),
            dependents_findings_for(vec![complete_dependent()]).len()
        );
        assert!(dependents_findings_for(vec![complete_dependent()]).is_empty());
    }

    #[test]
    fn a_risk_that_defers_to_the_producer_is_a_major_finding_naming_it() {
        // The first pair is job 20261025-055626-er96's own risk and mitigation.
        for (risk, mitigation) in [
            (
                "Existing go tests would call real gh",
                "producer to check existing go tests",
            ),
            ("Callers may break", "the producer should check the callers"),
            (
                "Readers",
                "the producer will verify other crates that read it",
            ),
            ("Tests", "producer should also search the tests"),
            ("Moved file", "producer to look for include_str! readers"),
            ("Callers", "producer checks existing callers"),
            ("Readers", "producer's to verify the readers"),
            (
                "Warnings",
                "left to the producer: which tests assert no warning",
            ),
            // The deferral is in the risk text; the mitigation states a settled answer.
            (
                "Producer to check existing callers of the moved file",
                "lifecycle.rs:2627 asserts no warning",
            ),
        ] {
            let found = risk_findings_for(vec![(risk, mitigation)]);
            assert_eq!(found.len(), 1, "{risk} / {mitigation}: {found:?}");
            assert_eq!(found[0].severity, Severity::Major);
            assert_eq!(found[0].source, FindingSource::Athena);
            assert_eq!(found[0].location.as_deref(), Some("risks"));
            assert!(found[0].summary.contains(risk), "{found:?}");
            assert!(
                found[0]
                    .summary
                    .contains("defers its impact to the producer"),
                "{found:?}"
            );
        }
        // Each deferring risk gets its own finding, numbered from 1.
        let two = risk_findings_for(vec![
            ("Fine", "lifecycle.rs:2627 asserts no warning"),
            ("Tests", "producer to check existing tests"),
        ]);
        assert_eq!(two.len(), 1, "{two:?}");
        assert!(two[0].summary.contains("Risk 2"), "{two:?}");
    }

    #[test]
    fn a_dependent_that_defers_to_the_producer_is_a_major_finding_naming_it() {
        for entry in [
            dependent(
                "the output",
                "status.rs",
                Some("a test"),
                Some("producer to check for include_str! readers"),
            ),
            dependent(
                "the output",
                "status.rs",
                Some("producer to check existing tests"),
                None,
            ),
        ] {
            let found = dependent_findings_for(entry.clone());
            assert_eq!(found.len(), 1, "{entry:?}: {found:?}");
            assert_eq!(found[0].severity, Severity::Major);
            assert_eq!(found[0].source, FindingSource::Athena);
            assert_eq!(
                found[0].location.as_deref(),
                Some("dependents, dependent 1")
            );
            assert!(found[0].summary.contains("the output"), "{found:?}");
            assert!(
                found[0]
                    .summary
                    .contains("defers its impact to the producer"),
                "{found:?}"
            );
        }
    }

    #[test]
    fn a_settled_risk_and_an_empty_risks_list_add_no_finding() {
        for mitigation in [
            "lifecycle.rs:2627 asserts no warning; GhEarly skips quietly",
            "The producer runs cargo test -p athena-core --lib admission after the edit",
            "the producer should check that cargo fmt --check passes",
            "the producer will verify with cargo test -p athena-cli --test budgets",
            "the producer must read the computed figure from the budgets test failure message",
            "the producer must confirm cargo fmt --check passes",
            "the producer should verify the existing tests pass",
            "updating the budget line is left to the producer",
        ] {
            let found = risk_findings_for(vec![("A risk", mitigation)]);
            assert!(found.is_empty(), "{mitigation}: {found:?}");
        }
        // An empty list adds no finding at all: the whole result is the dependents shape result.
        assert!(risk_findings_for(vec![]).is_empty());
        assert!(plan_findings_with(vec![complete_dependent()], vec![], vec![]).is_empty());
    }

    #[test]
    fn a_dependent_that_states_a_found_answer_adds_no_finding() {
        let entry = dependent(
            "the moved file",
            "status.rs",
            None,
            Some(
                "status.rs:410 reads display.rs via include_str!; test status_reads_display updated in step 4",
            ),
        );
        let found = dependent_findings_for(entry);
        assert!(found.is_empty(), "{found:?}");
    }

    #[test]
    fn a_plan_with_no_dependents_is_a_major_finding_naming_the_missing_section() {
        let found = dependents_findings_for(vec![]);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].severity, Severity::Major);
        assert_eq!(found[0].source, FindingSource::Athena);
        assert_eq!(found[0].location.as_deref(), Some("dependents"));
        assert!(
            found[0].summary.contains("no dependents section"),
            "{found:?}"
        );
    }

    #[test]
    fn a_dependent_with_a_blank_name_or_neither_test_nor_reason_is_a_major_finding_naming_it() {
        // A blank name (or dependent) names the entry by position.
        for blank in [
            dependent("", "run/planning.rs", Some("a test"), None),
            dependent("  \n", "run/planning.rs", None, Some("unaffected")),
            dependent("the output", "", Some("a test"), None),
        ] {
            let found = dependents_findings_for(vec![complete_dependent(), blank]);
            assert_eq!(found.len(), 1, "{found:?}");
            assert_eq!(found[0].severity, Severity::Major);
            assert_eq!(found[0].source, FindingSource::Athena);
            assert_eq!(
                found[0].location.as_deref(),
                Some("dependents, dependent 2")
            );
            assert!(found[0].summary.contains("Dependent 2"), "{found:?}");
            assert!(found[0].summary.contains("blank"), "{found:?}");
        }
        // Neither a test nor a reason (blank strings count as absent) names the entry by its `name`.
        for (test, reason) in [
            (None, None),
            (Some(""), None),
            (None, Some("   ")),
            (Some(" "), Some("\n")),
        ] {
            let lacking = dependent("exit code of a check", "verify.rs judge", test, reason);
            let found = dependents_findings_for(vec![lacking]);
            assert_eq!(found.len(), 1, "{test:?} {reason:?}: {found:?}");
            assert_eq!(found[0].severity, Severity::Major);
            assert_eq!(
                found[0].location.as_deref(),
                Some("dependents, dependent 1")
            );
            assert!(
                found[0].summary.contains("exit code of a check"),
                "{found:?}"
            );
            assert!(found[0].summary.contains("neither a test nor a reason"));
        }
        // Every bad entry gets its own finding.
        let two = dependents_findings_for(vec![
            dependent("a", "x", None, None),
            dependent("b", "y", None, None),
        ]);
        assert_eq!(two.len(), 2, "{two:?}");
    }

    #[test]
    fn a_complete_dependents_section_adds_no_finding() {
        for entry in [
            dependent("the output", "plan_record", Some("a test"), None),
            dependent("the output", "plan_record", None, Some("it never reads it")),
            dependent(
                "the output",
                "plan_record",
                Some("a test"),
                Some("and a reason"),
            ),
            dependent("the output", "plan_record", Some(""), Some("only a reason")),
        ] {
            let found = dependents_findings_for(vec![entry.clone()]);
            assert!(found.is_empty(), "{entry:?}: {found:?}");
        }
    }

    /// Every `.rs` file under `dir` (repository-relative to the workspace) whose text contains `needle`.
    fn source_hits(dir: &std::path::Path, needle: &str, out: &mut Vec<String>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                source_hits(&path, needle, out);
            } else if path.extension().is_some_and(|e| e == "rs")
                && std::fs::read_to_string(&path).is_ok_and(|t| t.contains(needle))
            {
                let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .parent()
                    .and_then(|p| p.parent())
                    .unwrap();
                let relative = path.strip_prefix(root).unwrap();
                out.push(relative.to_string_lossy().replace('\\', "/"));
            }
        }
    }

    /// The CI-reuse breakage: a change made to how a check's exit code is recorded broke the rule in
    /// `verify.rs` that counts a passing check reused from CI (no exit code, marked `reused`) as a command
    /// that ran. A search of the sources for the changed behavior turns that rule up, and a dependents
    /// section that does not name it is incomplete.
    #[test]
    fn ci_reuse_replay_the_seen_commands_filter_turns_up_in_a_search_and_must_be_named() {
        // The needle is built so that this file does not match it by its own text.
        let needle = ["exit", "code"].join("_");
        let mut hits = Vec::new();
        source_hits(
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
            &needle,
            &mut hits,
        );
        hits.sort();
        let verify = "crates/athena-core/src/verify.rs".to_string();
        assert!(
            hits.contains(&verify),
            "the search missed verify.rs: {hits:?}"
        );
        // The rule is still there to be found.
        let source = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/verify.rs"),
        )
        .unwrap();
        let filter = format!("c.reused && c.{needle}.is_none()");
        assert!(
            source.contains(&filter),
            "verify.rs no longer holds {filter}"
        );

        // A section that names the other code and the `reused` record, but not the seen-commands rule.
        let incomplete = vec![
            dependent(
                &needle,
                "crates/athena-core/src/checks.rs records the code",
                Some("cargo test -p athena-core checks"),
                None,
            ),
            dependent(
                "reused",
                "the CheckRun record",
                None,
                Some("only the field's meaning is read"),
            ),
        ];
        assert!(
            dependents_findings_for(incomplete.clone()).is_empty(),
            "the section is well formed; only the search shows it is incomplete"
        );
        let unnamed = dependents_unnamed(&incomplete, &hits);
        assert!(
            unnamed.contains(&verify),
            "the requirement is unmet unless verify.rs is named: {unnamed:?}"
        );

        // A section that names the rule is complete as to verify.rs.
        let mut complete = incomplete;
        complete.push(dependent(
            &needle,
            "crates/athena-core/src/verify.rs judge: the seen-commands filter counts a reused passing check",
            Some("cargo test -p athena-core verify"),
            None,
        ));
        assert!(!dependents_unnamed(&complete, &hits).contains(&verify));
        // Naming only the file's name also counts.
        let by_file = vec![dependent("x", "verify.rs", Some("t"), None)];
        assert!(!dependents_unnamed(&by_file, &hits).contains(&verify));
        // With no dependents every hit is unnamed.
        assert_eq!(dependents_unnamed(&[], &hits), hits);
    }

    #[test]
    fn a_behavior_demonstration_without_a_named_seam_is_a_major_finding() {
        for seam in [None, Some(""), Some("   \n")] {
            let found = seam_findings(CriterionKind::Behavior, seam);
            assert_eq!(found.len(), 1, "{seam:?}: {found:?}");
            let f = &found[0];
            assert_eq!(f.severity, Severity::Major, "{seam:?}");
            assert_eq!(f.source, FindingSource::Athena, "{seam:?}");
            assert_eq!(
                f.location.as_deref(),
                Some("demonstrations, criterion 1"),
                "{seam:?}"
            );
            assert!(f.summary.contains("criterion 1"), "{}", f.summary);
            assert!(f.summary.contains("seam"), "{}", f.summary);
        }
    }

    #[test]
    fn a_behavior_demonstration_with_a_named_seam_and_a_content_one_without_are_accepted() {
        let seam = Some("run_planned with a scripted planner; exists");
        assert!(seam_findings(CriterionKind::Behavior, seam).is_empty());
        // A content criterion has no seam to name, so none is demanded.
        assert!(seam_findings(CriterionKind::Content, None).is_empty());
    }

    #[test]
    fn a_workflow_change_must_be_listed_and_named() {
        let path = ".github/workflows/ci.yml";
        assert!(is_governance(path));
        let mut r = reading();
        assert!(!governance_change_is_listed(&r, path));
        r.deliverables.push(Deliverable {
            path: path.into(),
            action: DeliverableAction::Modify,
            p: 0.9,
        });
        assert!(!governance_change_is_listed(&r, path), "listed but unnamed");
        r.acceptance_criteria.push(Criterion {
            text: format!("{path} runs the new check"),
            kind: CriterionKind::Content,
        });
        assert!(governance_change_is_listed(&r, path));
        let mut named_only = reading();
        named_only.acceptance_criteria.push(Criterion {
            text: format!("{path} runs the new check"),
            kind: CriterionKind::Content,
        });
        assert!(
            !governance_change_is_listed(&named_only, path),
            "named but unlisted"
        );
    }

    /// Commits the base files, then a candidate with `files` written over them; returns the violations of
    /// the rules admission applies to content, which do not need gitleaks.
    fn admit_files(files: &[(&str, &str)]) -> Vec<PolicyViolation> {
        admit_files_with(&reading(), &[], files)
    }

    /// Like [`admit_files`], for a given `reading`, with `base_extra` files also committed in the base. A
    /// candidate file the base does not hold has the status added.
    fn admit_files_with(
        reading: &Reading,
        base_extra: &[(&str, &str)],
        files: &[(&str, &str)],
    ) -> Vec<PolicyViolation> {
        let dir = tempfile::tempdir().unwrap();
        let git = Git::isolated(dir.path());
        git.run(["init", "-q", "-b", "main"]).unwrap();
        std::fs::write(dir.path().join("athena.toml"), BASE_CONFIG).unwrap();
        std::fs::write(dir.path().join("defaults.toml"), BASE_DEFAULTS).unwrap();
        std::fs::write(dir.path().join("a.txt"), "a\n").unwrap();
        std::fs::create_dir_all(dir.path().join("crates/athena-data/src")).unwrap();
        std::fs::write(dir.path().join(SCHEMA_FILE), "// schema\n").unwrap();
        for (path, text) in base_extra {
            std::fs::write(dir.path().join(path), text).unwrap();
        }
        git.run(["add", "-A"]).unwrap();
        git.run(["commit", "-q", "-m", "base"]).unwrap();
        let base = git.head().unwrap().unwrap();
        let mut changes = Vec::new();
        for (path, text) in files {
            let file = dir.path().join(path);
            let status = if file.exists() {
                ChangeStatus::Modified
            } else {
                ChangeStatus::Added
            };
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, text).unwrap();
            changes.push(Changed {
                path: path.to_string(),
                status,
                mode: "100644".into(),
                size: text.len() as u64,
            });
        }
        git.run(["add", "-A"]).unwrap();
        git.run(["commit", "-q", "-m", "candidate"]).unwrap();
        let candidate = git.head().unwrap().unwrap();
        let config = athena_data::Config::parse(BASE_CONFIG).unwrap();
        admit_without_secrets(&AdmissionInput {
            git: &git,
            base: &base,
            candidate: &candidate,
            changes: &changes,
            reading,
            max_file_bytes: 1 << 20,
            personal_data: &config.personal_data,
            config: &config,
        })
        .unwrap()
    }

    /// A change reading carrying the changelog default, built the way both failed jobs' readings were.
    fn changelog_reading(files: &[&str]) -> Reading {
        let mut r = reading();
        r.deliverables = files
            .iter()
            .map(|path| Deliverable {
                path: (*path).into(),
                action: DeliverableAction::Modify,
                p: 0.9,
            })
            .collect();
        crate::reading::ensure_changelog(&mut r);
        r
    }

    fn changelog_violations(found: Vec<PolicyViolation>) -> Vec<PolicyViolation> {
        found
            .into_iter()
            .filter(|v| v.rule == "changelog")
            .collect()
    }

    #[test]
    fn a_docs_only_candidate_for_a_reading_with_the_changelog_default_is_refused() {
        let r = changelog_reading(&["docs/a.md"]);
        let found = changelog_violations(admit_files_with(&r, &[], &[("docs/a.md", "text\n")]));
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].path.as_deref(), Some("CHANGELOG.md"));
        assert!(found[0].detail.contains("CHANGELOG.md"), "{found:?}");
    }

    #[test]
    fn a_candidate_that_also_changes_the_changelog_is_admitted() {
        let r = changelog_reading(&["docs/a.md"]);
        let base = [("CHANGELOG.md", "# Changelog\n")];
        let found = admit_files_with(
            &r,
            &base,
            &[
                ("docs/a.md", "text\n"),
                ("CHANGELOG.md", "# Changelog\n- x\n"),
            ],
        );
        assert!(changelog_violations(found).is_empty());
    }

    #[test]
    fn a_study_reading_or_a_reading_without_the_default_needs_no_changelog() {
        let mut study = changelog_reading(&["docs/a.md"]);
        study.capability = Some("study".into());
        let found = admit_files_with(&study, &[], &[("docs/a.md", "text\n")]);
        assert!(changelog_violations(found).is_empty());

        let mut plain = changelog_reading(&["docs/a.md"]);
        plain.defaults_applied.clear();
        let found = admit_files_with(&plain, &[], &[("docs/a.md", "text\n")]);
        assert!(changelog_violations(found).is_empty());
    }

    #[test]
    fn a_changelog_the_owner_keeps_is_not_demanded() {
        let r = changelog_reading(&["docs/a.md"]);
        let base = [
            (".gitattributes", "/CHANGELOG.md athena-readonly\n"),
            ("CHANGELOG.md", "# Changelog\n"),
        ];
        let found = admit_files_with(&r, &base, &[("docs/a.md", "text\n")]);
        assert!(changelog_violations(found).is_empty());
    }

    #[test]
    fn the_changelog_is_demanded_even_when_the_reading_leaves_it_out_of_scope() {
        let mut r = changelog_reading(&["docs/a.md"]);
        r.out_of_scope = vec!["the changelog".into()];
        let found = admit_files_with(&r, &[], &[("docs/a.md", "text\n")]);
        assert_eq!(changelog_violations(found).len(), 1);
    }

    #[test]
    fn a_changelog_added_where_the_base_has_none_satisfies_the_rule() {
        let r = changelog_reading(&["docs/a.md"]);
        let found = admit_files_with(
            &r,
            &[],
            &[("docs/a.md", "text\n"), ("CHANGELOG.md", "# Changelog\n")],
        );
        assert!(changelog_violations(found).is_empty());
    }

    #[test]
    fn a_docs_only_design_reading_built_by_ensure_changelog_is_refused_before_verification() {
        // The path both failed jobs took: a design job, class docs, whose reader never listed the changelog.
        let mut r = reading();
        r.class_of_work = "docs".into();
        r.deliverables = vec![Deliverable {
            path: "docs/design/x.md".into(),
            action: DeliverableAction::Modify,
            p: 0.9,
        }];
        assert!(r.deliverables.iter().all(|d| d.path != "CHANGELOG.md"));
        crate::reading::ensure_changelog(&mut r);
        assert!(r.deliverables.iter().any(|d| d.path == "CHANGELOG.md"));
        assert!(r.defaults_applied.iter().any(|d| d.id == "changelog"));
        let found = changelog_violations(admit_files_with(
            &r,
            &[],
            &[("docs/design/x.md", "design\n")],
        ));
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].detail.contains("CHANGELOG.md"));
    }

    const SCHEMA_FILE: &str = "crates/athena-data/src/config.rs";

    #[test]
    fn a_new_section_and_its_schema_change_together_are_admitted_without_a_build() {
        // A section no schema knows (`[parallel]` was this example until the schema gained it).
        let text = format!("{BASE_CONFIG}\n[telemetry]\nsample_rate = 2\n");
        // The running Athena's schema is the wrong judge: it reproduces the refusal jobs
        // 20261016-071202-q0xy and 20261016-185517-qcrz met.
        let old = Config::parse(&text).unwrap_err().to_string();
        assert!(old.contains("unknown field `telemetry`"), "{old}");
        // The test repository has no Cargo.toml or lock file, so any attempt to build the candidate's
        // schema would fail and show up as a violation: none is the proof that nothing was built.
        let found = configuration(admit_files(&[
            ("athena.toml", &text),
            (SCHEMA_FILE, "// adds [telemetry]\n"),
        ]));
        assert!(found.is_empty(), "{found:?}");
    }

    #[test]
    fn an_unknown_section_without_a_schema_change_is_still_refused() {
        let text = format!("{BASE_CONFIG}\n[bogus]\nfield = 1\n");
        let found = configuration(admit_files(&[("athena.toml", &text)]));
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(
            found[0].detail.contains("unknown field `bogus`"),
            "{found:?}"
        );
    }

    #[test]
    fn plan_admission_and_the_gate_agree_on_when_the_schema_judges_a_config_edit() {
        let text = format!("{BASE_CONFIG}\n[telemetry]\nsample_rate = 2\n");
        let cases: [(&str, &[(&str, &str)]); 2] = [
            ("config alone", &[("athena.toml", &text)]),
            (
                "config with the schema",
                &[("athena.toml", &text), (SCHEMA_FILE, "// adds it\n")],
            ),
        ];
        for (what, files) in cases {
            let changed: Vec<(&str, bool)> = files.iter().map(|(p, _)| (*p, false)).collect();
            // The plan rule flags the change exactly when admission parses the file itself and refuses it.
            let planned = crate::plan::schema_reference_problem(
                &changed
                    .iter()
                    .map(|(p, d)| (p.to_string(), *d))
                    .collect::<Vec<_>>(),
            );
            let admitted = configuration(admit_files(files));
            assert_eq!(
                planned.is_some(),
                !admitted.is_empty(),
                "{what}: {planned:?}"
            );
            // The gate's own deferral is the opposite of both.
            assert_eq!(
                defers_to_schema_test(changed.iter().copied()),
                planned.is_none(),
                "{what}"
            );
        }
        // And the plan message names the schema file to change.
        let problem =
            crate::plan::schema_reference_problem(&[("athena.toml".to_string(), false)]).unwrap();
        assert!(problem.contains(SCHEMA_FILE), "{problem}");
    }

    fn configuration(violations: Vec<PolicyViolation>) -> Vec<PolicyViolation> {
        violations
            .into_iter()
            .filter(|v| v.rule == "configuration")
            .collect()
    }

    #[test]
    fn an_unknown_field_in_athena_toml_is_a_configuration_violation() {
        let text = format!("{BASE_CONFIG}\n[bogus]\nfield = 1\n");
        let found = configuration(admit_files(&[("athena.toml", &text)]));
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].path.as_deref(), Some("athena.toml"));
        assert!(found[0].detail.contains("does not parse"), "{found:?}");
        assert!(found[0].detail.contains("bogus"), "{found:?}");
        assert!(found[0].detail.contains("Repair it"), "{found:?}");
    }

    #[test]
    fn a_job_usd_below_the_stage_caps_is_a_configuration_violation() {
        let text = BASE_CONFIG.replace("job_usd = 50.00", "job_usd = 46.00");
        assert_ne!(text, BASE_CONFIG, "athena.toml sets job_usd = 50.00");
        let found = configuration(admit_files(&[("athena.toml", &text)]));
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].path.as_deref(), Some("athena.toml"));
        let detail = &found[0].detail;
        assert!(detail.contains("[budget] job_usd"), "{detail}");
        assert!(detail.contains("$1.00 short"), "{detail}");
        assert!(detail.contains("raise job_usd or lower a cap"), "{detail}");
        assert!(!detail.contains("does not parse"), "{detail}");
        // The shipped budget, and the same file edited, are not refused.
        let edited = format!("# edited\n{BASE_CONFIG}");
        assert!(configuration(admit_files(&[("athena.toml", &edited)])).is_empty());
    }

    #[test]
    fn an_unknown_field_in_defaults_toml_is_a_configuration_violation() {
        let text = format!("bogus_field = 1\n{BASE_DEFAULTS}");
        let found = configuration(admit_files(&[("defaults.toml", &text)]));
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].path.as_deref(), Some("defaults.toml"));
        assert!(found[0].detail.contains("does not parse"), "{found:?}");
    }

    #[test]
    fn parsing_configuration_and_untouched_configuration_add_no_violation() {
        let config = format!("# edited\n{BASE_CONFIG}");
        let defaults = format!("# edited\n{BASE_DEFAULTS}");
        let parsing = admit_files(&[("athena.toml", &config), ("defaults.toml", &defaults)]);
        assert!(configuration(parsing).is_empty());
        let untouched = admit_files(&[("a.txt", "b\n")]);
        assert!(configuration(untouched).is_empty());
    }

    #[test]
    fn governance_files_are_recognized() {
        for path in [
            "athena.toml",
            "defaults.toml",
            ".gitattributes",
            "crates/x/.gitattributes",
            ".github/workflows/ci.yml",
            "setup.sh",
            "rust-toolchain.toml",
            ".cargo/config.toml",
            "crates/x/.cargo/config",
            "rustfmt.toml",
            ".rustfmt.toml",
            "clippy.toml",
            "sub/.clippy.toml",
        ] {
            assert!(is_governance(path), "{path}");
        }
        for path in [
            "README.md",
            "crates/x/Cargo.toml",
            "docs/athena.toml",
            "src/setup.sh",
        ] {
            assert!(!is_governance(path), "{path}");
        }
    }

    #[test]
    fn lints_tables_are_compared_alone() {
        let a = "[package]\nname = \"a\"\n\n[lints]\nworkspace = true\n";
        let b = "[package]\nname = \"a\"\nversion = \"2\"\n\n[lints]\nworkspace = true\n";
        let c = "[package]\nname = \"a\"\n\n[lints.rust]\nunsafe_code = \"allow\"\n";
        assert_eq!(lints_tables(a), lints_tables(b));
        assert_ne!(lints_tables(a), lints_tables(c));
    }
}
