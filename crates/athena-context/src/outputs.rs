//! The structured outputs of the three roles (design Appendix B).
//!
//! Each output is a Rust type. Its JSON Schema is generated from the type at run time, hardened (every
//! property required, no additional properties), and narrowed with the job's closed lists (classes,
//! capabilities, producer models). Claude Code validates the agent's output against it (`--json-schema`),
//! and Athena parses the result into the type again, with unknown fields denied.

use schemars::JsonSchema;
use schemars::generate::SchemaSettings;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// B.1: the reader's reading.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReadingOutput {
    /// Imperative, at most 72 characters.
    pub title: String,
    /// One to three sentences: how the request was read.
    pub summary: String,
    pub class_of_work: String,
    /// A capability id from the catalog, or null with a decline reason.
    pub capability: Option<String>,
    pub decline_reason: Option<String>,
    pub producer_model: String,
    pub defaults_applied: Vec<DefaultAppliedOutput>,
    pub assumptions: Vec<String>,
    /// One question, only when the defaults do not settle an ambiguity; the reading still stands.
    pub question: Option<String>,
    pub acceptance_criteria: Vec<CriterionOutput>,
    pub deliverables: Vec<DeliverableOutput>,
    pub out_of_scope: Vec<String>,
    pub forecast: ForecastOutput,
    /// Null unless the request is urgent. Mark it urgent, with a reason, only when doing it makes Athena
    /// faster or cuts wasted time: failed or rejected attempts, planning stops, timeouts, redo-work retries,
    /// thrash, duplicated checks. A reason is required for urgent, never a bare flag: one sentence naming which of these it
    /// cuts. An ordinary request, or one that only asks for a feature, a fix or a tidy-up, is null.
    pub urgent_reason: Option<String>,
    /// Null unless the job is hard: it adds or changes a rule that can refuse or hold work (a check, a gate, a
    /// guard, a limit), or it changes landing, the history check, records, the run pipeline (how a job is read,
    /// planned, produced, verified or closed) or the drain, or the gate that judges other jobs, so a mistake is
    /// costly or hard to see. A hard job gets a stronger producer setting, and a planner and critic when
    /// `[job_plan] mode` is `hard`. A reason is required, never a bare flag: one sentence naming which of these
    /// it touches. An ordinary job is null.
    #[serde(default)]
    pub hard_reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DefaultAppliedOutput {
    pub id: String,
    pub how: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CriterionKindOutput {
    Content,
    Behavior,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CriterionOutput {
    pub text: String,
    pub kind: CriterionKindOutput,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum DeliverableActionOutput {
    Create,
    Modify,
    Delete,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DeliverableOutput {
    /// Repository-relative path.
    pub path: String,
    pub action: DeliverableActionOutput,
    /// The probability that this path changes.
    #[schemars(range(min = 0.0, max = 1.0))]
    pub p: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct QuantilesOutput {
    #[schemars(range(min = 0.0))]
    pub p10: f64,
    #[schemars(range(min = 0.0))]
    pub p50: f64,
    #[schemars(range(min = 0.0))]
    pub p90: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ForecastOutput {
    #[schemars(range(min = 0.0, max = 1.0))]
    pub p_reading_accepted: f64,
    #[schemars(range(min = 0.0, max = 1.0))]
    pub p_verification_passes: f64,
    #[schemars(range(min = 0.0, max = 1.0))]
    pub p_user_intervenes: f64,
    /// Producer plus verifier, in US dollars.
    pub cost_usd: QuantilesOutput,
    /// From dispatch to the final verdict, in seconds.
    pub wall_time_s: QuantilesOutput,
    /// The request-specific reason for any departure from the reference forecast.
    pub departures: Option<String>,
}

/// B.2: the producer's report.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ProducerOutput {
    /// What changed and why, for the user.
    pub summary: String,
    pub files: Vec<String>,
    /// Only the checks you actually ran.
    pub checks_run: Vec<CheckRunOutput>,
    /// One entry per accepted acceptance criterion: your own check of your work against it.
    pub criteria_check: Vec<CriterionCheckOutput>,
    pub open_issues: Vec<String>,
    /// Errors you noticed in your own work.
    pub mistakes: Vec<String>,
    /// Facts about the repository you had to discover.
    pub learnings: Vec<String>,
    /// Context or tools you wished you had.
    pub desires: Vec<String>,
    /// Every file the plan or the brief's expected deliverables list that you left unchanged, each with
    /// the reason. A listed file you did not change and did not explain here is sent back once, then
    /// flagged to the verifier. Use an empty list when every listed file changed.
    #[serde(default)]
    pub unchanged_planned_files: Vec<UnchangedFileOutput>,
    /// Set only when you leave the tree unchanged: already_done with the evidence you found, blocked
    /// with the blocker, or gave_up with the reason. Null when you changed files.
    #[serde(default)]
    pub no_change: Option<NoChangeOutput>,
    /// Revisions you made to the reading, which is a draft: each file you changed that the reading does not
    /// list, or other change to its scope or criteria, with a reason and your evidence. A revision with no
    /// reason counts for nothing. Use an empty list when you revised nothing.
    #[serde(default)]
    pub revisions: Vec<RevisionOutput>,
}

/// One revision the producer made to the reading.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RevisionOutput {
    /// What changed in the reading: the scope, a file list, a criterion or a check.
    pub what: String,
    /// Why it changed. A revision with no reason counts for nothing.
    pub reason: String,
    /// What you saw that shows the reading was wrong.
    pub evidence: String,
    /// The changed files outside the reading's deliverables that this revision covers. A path ending in `/`
    /// covers the directory. Empty for a revision that names no file.
    pub paths: Vec<String>,
}

/// Why the producer left the tree unchanged.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum NoChangeKindOutput {
    /// The work is already in the tree.
    AlreadyDone,
    /// Something outside the producer's reach stopped the work.
    Blocked,
    /// The producer abandoned the work.
    GaveUp,
}

impl NoChangeKindOutput {
    pub fn as_str(self) -> &'static str {
        match self {
            NoChangeKindOutput::AlreadyDone => "already_done",
            NoChangeKindOutput::Blocked => "blocked",
            NoChangeKindOutput::GaveUp => "gave_up",
        }
    }
}

/// The producer's account of an empty change.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NoChangeOutput {
    pub kind: NoChangeKindOutput,
    /// The evidence (file and symbol found in place), the blocker, or the reason for giving up.
    pub detail: String,
}

/// A planned or expected file the producer left unchanged, with the reason, so a reader can tell a
/// deliberate omission from a forgotten file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UnchangedFileOutput {
    /// The file's path, as the plan or the expected deliverables list it.
    pub path: String,
    /// Why the file needed no change.
    pub reason: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum CheckResultOutput {
    Pass,
    Fail,
    NotRun,
}

impl CheckResultOutput {
    pub fn as_str(self) -> &'static str {
        match self {
            CheckResultOutput::Pass => "pass",
            CheckResultOutput::Fail => "fail",
            CheckResultOutput::NotRun => "not-run",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CheckRunOutput {
    pub command: String,
    pub result: CheckResultOutput,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum CriterionStatusOutput {
    Met,
    Unmet,
}

impl CriterionStatusOutput {
    pub fn as_str(self) -> &'static str {
        match self {
            CriterionStatusOutput::Met => "met",
            CriterionStatusOutput::Unmet => "unmet",
        }
    }
}

/// The producer's self-check against one acceptance criterion.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CriterionCheckOutput {
    /// The criterion's text: copy the line from the brief's criteria_check section.
    pub criterion: String,
    pub status: CriterionStatusOutput,
    /// What you read or ran to decide the status. For a criterion only Athena's recorded checks (fmt,
    /// clippy, the full test suite) can show, start it with "left to Athena's checks".
    pub evidence: String,
}

/// B.3: the verifier's verdict.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct VerdictOutput {
    pub verdict: VerdictValue,
    /// One entry per acceptance criterion, in the order given.
    pub criteria: Vec<CriterionVerdictOutput>,
    pub findings: Vec<FindingOutput>,
    /// True only when the accepted reading misread the request; Athena rates that major. False otherwise:
    /// other remarks about the reading go in findings.
    pub request_misread: bool,
    /// How the reading misread the request; null when `request_misread` is false.
    pub request_misread_reason: Option<String>,
    /// One paragraph for the user.
    pub summary: String,
}

/// The stored text for a misread: the agent's explanation trimmed, or a fixed phrase when it gave none.
pub fn misread_explanation(reason: Option<&str>) -> String {
    match reason.map(str::trim) {
        Some(text) if !text.is_empty() => text.to_string(),
        _ => "no explanation given".to_string(),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum VerdictValue {
    Pass,
    Fail,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CriterionVerdictOutput {
    pub criterion: String,
    pub met: bool,
    pub evidence: String,
    /// The commands that exercised it, exactly as run; required for behavior criteria.
    pub commands: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SeverityOutput {
    Blocker,
    Major,
    Minor,
    Nit,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FindingOutput {
    pub severity: SeverityOutput,
    pub summary: String,
    pub evidence: String,
    pub location: Option<String>,
}

/// The steward's report: the work items it found. Athena validates every one before it queues anything.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StewardOutput {
    /// Empty when there is nothing to report.
    pub items: Vec<StewardItemOutput>,
}

/// What a steward's work item is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum StewardKindOutput {
    /// A source the steward could not read; `source` names it.
    BlindSpot,
    /// A failure that repeats; the evidence cites the jobs.
    RepeatedFailure,
    /// A change on a rung the steward may not change itself.
    Proposal,
}

/// A rung of the requirements ladder, highest first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum RungOutput {
    OwnerGoals,
    BriefRequirements,
    DesignDecisions,
    DefaultsConventions,
    Implementation,
}

/// What a reference points at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum RefKindOutput {
    Job,
    Path,
    Commit,
}

/// A pointer to where data lives: a job id, a path in the workspace, or a commit id. Never the data.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StewardRefOutput {
    pub kind: RefKindOutput,
    pub value: String,
}

/// One work item.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StewardItemOutput {
    pub kind: StewardKindOutput,
    /// Stable for the same finding, so it is not queued twice. Ignored for a blind spot, whose key is made
    /// from its source.
    pub key: String,
    /// One line.
    pub title: String,
    pub rung: RungOutput,
    /// Where the finding came from. For a blind spot, the name of the source that could not be read.
    pub source: StewardRefOutput,
    /// Required unless the item is a blind spot.
    pub evidence: Vec<StewardRefOutput>,
    /// What to ask Athena to do, when the rung is at or below your limit.
    pub request: Option<String>,
    /// The owner's brief. Write it only when the fix needs an environment change or a token or credential
    /// Athena lacks, and put what the owner must do in if_yes; null for every other item, whatever its rung.
    #[serde(default)]
    pub brief: Option<StewardBriefOutput>,
}

/// The five short plain-language fields that let the owner act on an environment or token need. Each is one line.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StewardBriefOutput {
    /// One yes/no line.
    pub question: String,
    /// What happens if the owner says yes.
    pub if_yes: String,
    /// What happens if the owner says no.
    pub if_no: String,
    /// What saying yes costs.
    pub cost: String,
    /// Yes or no, with a one-line reason.
    pub recommendation: String,
}

/// The audience's report: one rating and the findings behind it. Athena validates both before it records them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AudienceOutput {
    /// 1 (the reader could not use it) to 5 (the reader got what they came for).
    pub rating: u8,
    /// Empty only when there is nothing to say.
    pub findings: Vec<AudienceFindingOutput>,
}

/// One finding.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AudienceFindingOutput {
    /// One or two sentences.
    pub text: String,
    /// The evidence: a quoted passage, or the heading where it was found.
    pub source: String,
}

/// The auditor's report: whether the outcome serves the goals, and the findings behind that. Athena validates
/// both before it records them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AuditorOutput {
    /// One or two sentences: whether the outcome serves BRIEF.md and the owner's goals.
    pub summary: String,
    /// Empty only when there is nothing to say.
    pub findings: Vec<AuditorFindingOutput>,
}

/// One finding.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AuditorFindingOutput {
    /// One or two sentences.
    pub text: String,
    /// The evidence: a file and line, a command's output, or a quoted passage.
    pub evidence: String,
}

/// The planner's plan (job planning, `docs/design/job-planning.md` section 3). Athena sets whether a file is
/// governance and whether it exists; the planner does not.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PlanOutput {
    /// How the change will be made, in a few sentences.
    pub approach: String,
    pub decisions: Vec<PlanDecisionOutput>,
    pub files: Vec<PlanFileOutput>,
    /// In the order the producer should do them.
    pub steps: Vec<String>,
    pub risks: Vec<PlanRiskOutput>,
    /// Required: who else relies on what the plan changes. One entry per code, rule or host setting that
    /// reads or relies on a changed behavior, record, config key, check name or host setting, found by
    /// searching the repository and `docs/system-facts.md`, each with a test or a reason it is unaffected.
    /// Athena refuses a plan whose list is empty or whose entry has neither; a plan that omits the key is
    /// read as an empty list and refused with a finding, so the planner can revise it.
    #[serde(default)]
    pub dependents: Vec<PlanDependentOutput>,
    /// Exactly one per acceptance criterion.
    pub demonstrations: Vec<DemonstrationOutput>,
    pub open_questions: Vec<String>,
}

// What kind of thing relies on a changed behavior: code that reads or calls it; a rule (a decision, a
// verdict rule, an admission check or a gate check); or a host setting (a workflow, a config key, a budget).
// The variants carry no doc comments so that the schema stays a plain string enum.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum DependentKindOutput {
    Code,
    Rule,
    HostSetting,
}

/// Something that reads or relies on what the plan changes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PlanDependentOutput {
    /// What the plan changes: a behavior, record, config key, check name or host setting.
    pub name: String,
    /// The code, rule or host setting that reads or relies on it, with its path.
    pub dependent: String,
    pub kind: DependentKindOutput,
    /// The test that covers the dependent after the change; give this or a reason.
    pub test: Option<String>,
    /// Why the dependent is unaffected; give this or a test.
    pub reason: Option<String>,
}

/// One design choice.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PlanDecisionOutput {
    pub choice: String,
    pub reason: String,
    pub rejected: Vec<RejectedOptionOutput>,
}

/// An option weighed and turned down.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RejectedOptionOutput {
    pub option: String,
    pub why: String,
}

/// A file the plan touches.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PlanFileOutput {
    /// Repository-relative path.
    pub path: String,
    pub action: DeliverableActionOutput,
    pub purpose: String,
}

/// A risk and what limits it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PlanRiskOutput {
    pub risk: String,
    pub mitigation: String,
}

/// How one acceptance criterion will be shown to hold.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DemonstrationOutput {
    /// The criterion's number in the brief, from 1.
    #[schemars(range(min = 1))]
    pub criterion: u32,
    pub method: String,
    /// The command or test that shows it, a command the verifier may run.
    pub command: String,
    /// What running it observes.
    pub observes: String,
    /// What would fail if the behavior were missing; required for a behavior criterion.
    pub fails_without: Option<String>,
    /// The test seam the demonstration drives; required for a behavior criterion. Name the production entry
    /// point it calls, the fake or fixture it uses and how that is injected, and either "exists" (you read the
    /// code) or the plan step that adds it.
    pub seam: Option<String>,
}

/// The critic's verdict on a plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CritiqueVerdictOutput {
    Accept,
    Revise,
    Reject,
}

/// The critic's review of one plan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CriticOutput {
    pub verdict: CritiqueVerdictOutput,
    pub findings: Vec<CriticFindingOutput>,
    /// True only when the accepted reading misread the request; also add a major finding for it. False
    /// otherwise: other remarks about the reading go in findings.
    pub request_misread: bool,
    /// How the reading misread the request; null when `request_misread` is false.
    pub request_misread_reason: Option<String>,
    /// One paragraph.
    pub summary: String,
}

/// One finding on a plan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CriticFindingOutput {
    pub severity: SeverityOutput,
    pub summary: String,
    /// A part of the plan or a file and line in the snapshot.
    pub location: String,
    pub evidence: String,
    /// What the planner should change.
    pub fix: String,
}

/// The closed lists that narrow the reader's schema.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ReaderChoices {
    pub classes: Vec<String>,
    pub capabilities: Vec<String>,
    pub producer_models: Vec<String>,
}

/// The JSON Schema of `T`, inlined and hardened.
pub fn schema_of<T: JsonSchema>() -> Value {
    let settings = SchemaSettings::draft2020_12().with(|s| {
        s.inline_subschemas = true;
        s.meta_schema = None;
    });
    let mut value = settings
        .into_generator()
        .into_root_schema_for::<T>()
        .to_value();
    harden(&mut value);
    value
}

/// Requires every property and forbids additional ones, at every level of a schema. Drops `format`
/// annotations (such as `double`), which some validators reject as unknown.
fn harden(schema: &mut Value) {
    let Value::Object(map) = schema else { return };
    map.remove("format");
    if let Some(Value::Object(props)) = map.get_mut("properties") {
        props.values_mut().for_each(harden);
        let keys: Vec<Value> = props.keys().cloned().map(Value::String).collect();
        map.insert("required".into(), Value::Array(keys));
        map.insert("additionalProperties".into(), Value::Bool(false));
    }
    for key in ["items", "anyOf", "oneOf", "allOf", "prefixItems"] {
        match map.get_mut(key) {
            Some(Value::Array(list)) => list.iter_mut().for_each(harden),
            Some(child @ Value::Object(_)) => harden(child),
            _ => {}
        }
    }
}

/// The reader's schema, narrowed to the job's closed lists.
pub fn reading_schema(choices: &ReaderChoices) -> Value {
    let mut schema = schema_of::<ReadingOutput>();
    let props = schema["properties"]
        .as_object_mut()
        .expect("the reading schema has properties");
    props.insert(
        "class_of_work".into(),
        json!({ "type": "string", "enum": choices.classes }),
    );
    let mut capabilities: Vec<Value> = choices
        .capabilities
        .iter()
        .cloned()
        .map(Value::String)
        .collect();
    capabilities.push(Value::Null);
    props.insert("capability".into(), json!({ "enum": capabilities }));
    props.insert(
        "producer_model".into(),
        json!({ "type": "string", "enum": choices.producer_models }),
    );
    schema
}

/// The producer's schema.
pub fn producer_schema() -> Value {
    schema_of::<ProducerOutput>()
}

/// The verifier's schema.
pub fn verdict_schema() -> Value {
    schema_of::<VerdictOutput>()
}

/// The steward's schema.
pub fn steward_schema() -> Value {
    schema_of::<StewardOutput>()
}

/// The audience's schema.
pub fn audience_schema() -> Value {
    schema_of::<AudienceOutput>()
}

/// The auditor's schema.
pub fn auditor_schema() -> Value {
    schema_of::<AuditorOutput>()
}

/// The planner's schema.
pub fn plan_schema() -> Value {
    schema_of::<PlanOutput>()
}

/// The critic's schema.
pub fn critic_schema() -> Value {
    schema_of::<CriticOutput>()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every object schema that lists properties, with the path to it.
    fn object_schemas<'a>(schema: &'a Value, path: &str, found: &mut Vec<(String, &'a Value)>) {
        if let Some(props) = schema.get("properties").and_then(Value::as_object) {
            found.push((path.to_string(), schema));
            for (name, child) in props {
                object_schemas(child, &format!("{path}.{name}"), found);
            }
        }
        if let Some(items) = schema.get("items") {
            object_schemas(items, &format!("{path}[]"), found);
        }
    }

    fn sample_plan() -> Value {
        json!({
            "approach": "a", "steps": ["s"], "open_questions": [],
            "decisions": [{ "choice": "c", "reason": "r",
                "rejected": [{ "option": "o", "why": "w" }] }],
            "files": [{ "path": "p", "action": "modify", "purpose": "x" }],
            "risks": [{ "risk": "r", "mitigation": "m" }],
            "dependents": [{ "name": "n", "dependent": "d", "kind": "code",
                "test": "t", "reason": null }],
            "demonstrations": [{ "criterion": 1, "method": "m", "command": "c",
                "observes": "o", "fails_without": null, "seam": null }]
        })
    }

    fn sample_critique() -> Value {
        json!({
            "verdict": "revise", "request_misread": false, "request_misread_reason": null,
            "summary": "s",
            "findings": [{ "severity": "major", "summary": "s", "location": "l",
                "evidence": "e", "fix": "f" }]
        })
    }

    fn sample_reading_output(urgent_reason: Value) -> Value {
        json!({
            "title": "t", "summary": "s", "class_of_work": "docs", "capability": "change",
            "decline_reason": null, "producer_model": "m", "defaults_applied": [],
            "assumptions": [], "question": null, "urgent_reason": urgent_reason,
            "acceptance_criteria": [{ "text": "c", "kind": "content" }],
            "deliverables": [{ "path": "a", "action": "modify", "p": 0.5 }],
            "out_of_scope": [],
            "forecast": {
                "p_reading_accepted": 0.8, "p_verification_passes": 0.8, "p_user_intervenes": 0.1,
                "cost_usd": { "p10": 0.1, "p50": 0.2, "p90": 0.3 },
                "wall_time_s": { "p10": 1.0, "p50": 2.0, "p90": 3.0 },
                "departures": null
            }
        })
    }

    #[test]
    fn the_reading_output_parses_an_urgent_reason_and_null_and_the_schema_states_the_rule() {
        let urgent = sample_reading_output(json!("cuts redo-work retries"));
        let parsed: ReadingOutput = serde_json::from_value(urgent).unwrap();
        assert_eq!(
            parsed.urgent_reason.as_deref(),
            Some("cuts redo-work retries")
        );
        let ordinary: ReadingOutput =
            serde_json::from_value(sample_reading_output(Value::Null)).unwrap();
        assert_eq!(ordinary.urgent_reason, None);

        // The reader sees the rule as the field's description in its schema (reader.md is at its budget).
        let schema = reading_schema(&ReaderChoices::default());
        assert_eq!(
            schema["required"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|k| *k == "urgent_reason")
                .count(),
            1
        );
        let rule = schema["properties"]["urgent_reason"]["description"]
            .as_str()
            .expect("the urgent_reason field carries the rule");
        for term in [
            "faster",
            "wasted time",
            "failed or rejected attempts",
            "planning stops",
            "timeouts",
            "redo-work retries",
            "thrash",
            "duplicated checks",
            "reason is required",
        ] {
            assert!(rule.contains(term), "the rule lacks {term:?}: {rule}");
        }
    }

    #[test]
    fn the_plan_and_critic_schemas_forbid_extra_properties_at_every_level() {
        for (schema, nested) in [
            // top, decisions, rejected, files, risks, dependents, demonstrations: 7 objects
            (plan_schema(), 6),
            (critic_schema(), 1), // top, findings: 2 objects
        ] {
            let mut found = Vec::new();
            object_schemas(&schema, "$", &mut found);
            assert_eq!(found.len(), nested + 1, "{found:?}");
            for (path, object) in found {
                assert_eq!(object["additionalProperties"], json!(false), "{path}");
                let required = object["required"].as_array().unwrap().len();
                assert_eq!(required, object["properties"].as_object().unwrap().len());
            }
            assert!(schema.to_string().find("$ref").is_none());
        }
    }

    #[test]
    fn the_plan_and_critic_outputs_reject_an_extra_property_at_the_top_and_in_a_nested_item() {
        let plan = sample_plan();
        assert!(serde_json::from_value::<PlanOutput>(plan.clone()).is_ok());
        let mut top = plan.clone();
        top["extra"] = json!(1);
        assert!(serde_json::from_value::<PlanOutput>(top).is_err());
        for (list, item) in [
            ("decisions", 0),
            ("files", 0),
            ("risks", 0),
            ("dependents", 0),
            ("demonstrations", 0),
        ] {
            let mut nested = plan.clone();
            nested[list][item]["extra"] = json!(1);
            assert!(
                serde_json::from_value::<PlanOutput>(nested).is_err(),
                "{list}"
            );
        }
        let mut deep = plan;
        deep["decisions"][0]["rejected"][0]["extra"] = json!(1);
        assert!(serde_json::from_value::<PlanOutput>(deep).is_err());

        let critique = sample_critique();
        assert!(serde_json::from_value::<CriticOutput>(critique.clone()).is_ok());
        let mut top = critique.clone();
        top["extra"] = json!(1);
        assert!(serde_json::from_value::<CriticOutput>(top).is_err());
        let mut nested = critique;
        nested["findings"][0]["extra"] = json!(1);
        assert!(serde_json::from_value::<CriticOutput>(nested).is_err());
    }

    #[test]
    fn the_plan_schema_requires_dependents_and_a_plan_without_the_key_reads_as_empty() {
        let schema = plan_schema();
        let item = &schema["properties"]["dependents"]["items"];
        assert_eq!(item["additionalProperties"], json!(false));
        let required: Vec<&str> = schema["required"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(Value::as_str)
            .collect();
        assert!(required.contains(&"dependents"), "{required:?}");
        let fields: Vec<&str> = item["properties"]
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        for field in ["name", "dependent", "kind", "test", "reason"] {
            assert!(fields.contains(&field), "{field} missing from {fields:?}");
        }
        assert_eq!(
            item["properties"]["kind"]["enum"],
            json!(["code", "rule", "host_setting"])
        );

        let parsed: PlanOutput = serde_json::from_value(sample_plan()).unwrap();
        assert_eq!(parsed.dependents.len(), 1);
        assert_eq!(parsed.dependents[0].kind, DependentKindOutput::Code);
        let mut bare = sample_plan();
        bare.as_object_mut().unwrap().remove("dependents");
        let parsed: PlanOutput = serde_json::from_value(bare).unwrap();
        assert!(parsed.dependents.is_empty());
    }

    #[test]
    fn the_critic_verdict_is_exactly_accept_revise_or_reject() {
        let schema = critic_schema();
        assert_eq!(
            schema["properties"]["verdict"]["enum"],
            json!(["accept", "revise", "reject"])
        );
        for word in ["accept", "revise", "reject"] {
            let mut critique = sample_critique();
            critique["verdict"] = json!(word);
            assert!(
                serde_json::from_value::<CriticOutput>(critique).is_ok(),
                "{word}"
            );
        }
        for word in ["pass", "fail", "Accept", "approve", ""] {
            let mut critique = sample_critique();
            critique["verdict"] = json!(word);
            assert!(
                serde_json::from_value::<CriticOutput>(critique).is_err(),
                "{word}"
            );
        }
    }

    #[test]
    fn the_request_misread_is_a_required_boolean_with_an_optional_reason_in_both_schemas() {
        for schema in [critic_schema(), verdict_schema()] {
            assert_eq!(schema["properties"]["request_misread"]["type"], "boolean");
            assert!(schema["properties"]["request_misread_reason"].is_object());
            assert!(
                schema["properties"]
                    .get("request_reading_mismatch")
                    .is_none()
            );
            let required = schema["required"].as_array().unwrap();
            for key in ["request_misread", "request_misread_reason"] {
                assert!(required.contains(&json!(key)), "{key} in {required:?}");
            }
            assert!(!required.contains(&json!("request_reading_mismatch")));
        }
    }

    #[test]
    fn an_output_with_the_old_request_reading_mismatch_key_or_without_request_misread_is_refused() {
        let critique = sample_critique();
        assert!(serde_json::from_value::<CriticOutput>(critique.clone()).is_ok());
        let mut old = critique.clone();
        old["request_reading_mismatch"] = json!("None for the plan.");
        assert!(serde_json::from_value::<CriticOutput>(old).is_err());
        let mut missing = critique.clone();
        missing.as_object_mut().unwrap().remove("request_misread");
        assert!(serde_json::from_value::<CriticOutput>(missing).is_err());

        let verdict = json!({
            "verdict": "pass", "criteria": [], "findings": [], "summary": "s",
            "request_misread": false, "request_misread_reason": null
        });
        assert!(serde_json::from_value::<VerdictOutput>(verdict.clone()).is_ok());
        let mut old = verdict.clone();
        old["request_reading_mismatch"] = json!("None for this change.");
        assert!(serde_json::from_value::<VerdictOutput>(old).is_err());
        let mut missing = verdict;
        missing.as_object_mut().unwrap().remove("request_misread");
        assert!(serde_json::from_value::<VerdictOutput>(missing).is_err());
    }

    #[test]
    fn the_request_misread_explanation_is_the_trimmed_reason_or_a_fixed_phrase() {
        assert_eq!(
            misread_explanation(Some("  reads it as a refactor ")),
            "reads it as a refactor"
        );
        assert_eq!(misread_explanation(Some("  ")), "no explanation given");
        assert_eq!(misread_explanation(None), "no explanation given");
    }

    #[test]
    fn the_auditor_schema_requires_a_summary_and_findings_with_evidence() {
        let schema = auditor_schema();
        let required = |v: &Value| {
            let mut names: Vec<String> = v["required"]
                .as_array()
                .unwrap()
                .iter()
                .map(|n| n.as_str().unwrap().to_string())
                .collect();
            names.sort();
            names
        };
        assert_eq!(required(&schema), ["findings", "summary"]);
        assert_eq!(
            required(&schema["properties"]["findings"]["items"]),
            ["evidence", "text"]
        );
    }

    #[test]
    fn the_audience_schema_requires_a_rating_and_findings_with_sources() {
        let schema = audience_schema();
        let required = |v: &Value| {
            let mut names: Vec<String> = v["required"]
                .as_array()
                .unwrap()
                .iter()
                .map(|n| n.as_str().unwrap().to_string())
                .collect();
            names.sort();
            names
        };
        assert_eq!(required(&schema), ["findings", "rating"]);
        assert_eq!(
            required(&schema["properties"]["findings"]["items"]),
            ["source", "text"]
        );
    }

    fn choices() -> ReaderChoices {
        ReaderChoices {
            classes: vec!["docs".into(), "other".into()],
            capabilities: vec!["change".into()],
            producer_models: vec!["claude-haiku-5-5".into()],
        }
    }

    #[test]
    fn schemas_require_every_field_and_forbid_others() {
        let schema = reading_schema(&choices());
        assert_eq!(schema["additionalProperties"], json!(false));
        let required = schema["required"].as_array().unwrap();
        assert!(
            required.contains(&json!("question")),
            "optional fields are required, and nullable"
        );
        let forecast = &schema["properties"]["forecast"];
        assert_eq!(forecast["additionalProperties"], json!(false));
        assert!(
            schema.to_string().find("$ref").is_none(),
            "subschemas are inlined"
        );
    }

    #[test]
    fn the_reading_schema_is_narrowed_to_the_closed_lists() {
        let schema = reading_schema(&choices());
        assert_eq!(
            schema["properties"]["class_of_work"]["enum"],
            json!(["docs", "other"])
        );
        assert_eq!(
            schema["properties"]["capability"]["enum"],
            json!(["change", null])
        );
    }

    #[test]
    fn outputs_round_trip() {
        let verdict = VerdictOutput {
            verdict: VerdictValue::Pass,
            criteria: vec![CriterionVerdictOutput {
                criterion: "x".into(),
                met: true,
                evidence: "read it".into(),
                commands: vec![],
            }],
            findings: vec![],
            request_misread: false,
            request_misread_reason: None,
            summary: "fine".into(),
        };
        let text = serde_json::to_string(&verdict).unwrap();
        assert_eq!(
            serde_json::from_str::<VerdictOutput>(&text).unwrap(),
            verdict
        );
        assert!(
            verdict_schema()["properties"]["verdict"]["enum"]
                .as_array()
                .is_some()
        );
        assert!(producer_schema()["properties"]["checks_run"].is_object());
        assert!(producer_schema()["properties"]["criteria_check"].is_object());
        assert!(
            producer_schema()["required"]
                .as_array()
                .unwrap()
                .iter()
                .any(|f| f == "criteria_check")
        );
    }

    #[test]
    fn the_steward_schema_says_a_brief_is_for_an_environment_or_token_need_not_a_rung() {
        // Prose-only: the description is what the model reads; code routes by the brief's presence.
        let schema = steward_schema();
        let brief = &schema["properties"]["items"]["items"]["properties"]["brief"];
        let text = brief.to_string();
        for word in ["environment", "token", "credential", "if_yes"] {
            assert!(text.contains(word), "{word} in {text}");
        }
        assert!(!text.contains("above your limit"));
        assert!(!schema.to_string().contains("above your limit"));
    }

    #[test]
    fn the_steward_schema_requires_every_field_of_an_item() {
        let schema = steward_schema();
        assert_eq!(schema["required"], json!(["items"]));
        let item = &schema["properties"]["items"]["items"];
        assert_eq!(item["additionalProperties"], json!(false));
        let required = item["required"].as_array().unwrap();
        for field in [
            "kind", "key", "title", "rung", "source", "evidence", "request", "brief",
        ] {
            assert!(required.contains(&json!(field)), "{field}");
        }
        assert!(schema.to_string().find("$ref").is_none());
        let output: StewardOutput = serde_json::from_value(json!({ "items": [{
            "kind": "repeated-failure", "key": "k", "title": "t", "rung": "defaults-conventions",
            "source": { "kind": "path", "value": "records/jobs" },
            "evidence": [{ "kind": "job", "value": "20261010-153012-k7q2" }],
            "request": null
        }] }))
        .unwrap();
        assert_eq!(output.items[0].kind, StewardKindOutput::RepeatedFailure);
        assert_eq!(output.items[0].rung, RungOutput::DefaultsConventions);
    }

    fn producer_json(extra: Value) -> Value {
        let mut base = json!({
            "summary": "s", "files": [], "checks_run": [], "criteria_check": [],
            "open_issues": [], "mistakes": [], "learnings": [], "desires": []
        });
        if let (Some(base), Value::Object(extra)) = (base.as_object_mut(), extra) {
            base.extend(extra);
        }
        base
    }

    #[test]
    fn the_producer_schema_asks_every_run_for_a_nullable_no_change_outcome() {
        let schema = producer_schema();
        assert!(
            schema["required"]
                .as_array()
                .unwrap()
                .iter()
                .any(|f| f == "no_change")
        );
        let object = &schema["properties"]["no_change"];
        assert!(object.get("properties").is_some(), "{object}");
        assert!(
            object["type"]
                .as_array()
                .is_some_and(|t| t.contains(&json!("null"))),
            "nullable: {object}"
        );
        assert_eq!(object["additionalProperties"], json!(false));
        let required = object["required"].as_array().unwrap();
        assert!(required.contains(&json!("kind")) && required.contains(&json!("detail")));
        let kind = object["properties"]["kind"].to_string();
        for word in ["already_done", "blocked", "gave_up"] {
            assert!(kind.contains(word), "{word} in {kind}");
        }
    }

    #[test]
    fn the_producer_schema_asks_for_revisions() {
        let schema = producer_schema();
        assert!(
            schema["required"]
                .as_array()
                .unwrap()
                .iter()
                .any(|f| f == "revisions")
        );
        let items = schema.to_string();
        for field in ["what", "reason", "evidence", "paths"] {
            assert!(items.contains(&format!("\"{field}\"")), "{field}");
        }
        let parsed: ProducerOutput = serde_json::from_value(producer_json(json!({
            "revisions": [{"what": "w", "reason": "r", "evidence": "e", "paths": ["a.rs"]}]
        })))
        .unwrap();
        assert_eq!(parsed.revisions.len(), 1);
        let none: ProducerOutput = serde_json::from_value(producer_json(json!({}))).unwrap();
        assert!(none.revisions.is_empty());
    }

    #[test]
    fn a_producer_output_parses_with_and_without_a_no_change_outcome() {
        let without: ProducerOutput = serde_json::from_value(producer_json(json!({}))).unwrap();
        assert_eq!(without.no_change, None);
        let null: ProducerOutput =
            serde_json::from_value(producer_json(json!({ "no_change": null }))).unwrap();
        assert_eq!(null.no_change, None);
        for kind in [
            NoChangeKindOutput::AlreadyDone,
            NoChangeKindOutput::Blocked,
            NoChangeKindOutput::GaveUp,
        ] {
            let with: ProducerOutput = serde_json::from_value(producer_json(
                json!({ "no_change": { "kind": kind.as_str(), "detail": "d" } }),
            ))
            .unwrap();
            assert_eq!(
                with.no_change,
                Some(NoChangeOutput {
                    kind,
                    detail: "d".into()
                })
            );
        }
        assert!(
            serde_json::from_value::<ProducerOutput>(producer_json(
                json!({ "no_change": { "kind": "lost", "detail": "d" } })
            ))
            .is_err()
        );
    }
}
