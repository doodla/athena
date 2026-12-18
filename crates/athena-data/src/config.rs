//! `athena.toml`: the repository's configuration for Athena.
//!
//! A job always reads its configuration from its base commit (D38), so this module only parses text; it
//! never reads files. [`Config::validate`] enforces the rules that must hold before any job runs, such as
//! "nothing verifies its own work" (the verifier model lies outside the producer set, M9).

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The parsed configuration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub athena: AthenaSection,
    pub models: Models,
    pub budget: Budget,
    pub agents: Agents,
    pub capabilities: BTreeMap<String, CapabilityConfig>,
    pub classes: Classes,
    pub forecast: Forecast,
    pub secrets: Secrets,
    pub tools: Tools,
    pub history: History,
    pub records: RecordsConfig,
    pub personal_data: PersonalData,
    /// Pull-request landing. Absent from `athena.toml` means every setting is off.
    #[serde(default)]
    pub landing: Landing,
    /// How many jobs one drain may run at once. Absent from `athena.toml` means one at a time.
    #[serde(default)]
    pub parallel: Parallel,
    /// Job planning (`docs/design/job-planning.md`). Absent means off. It is left out of the serialized form
    /// when absent and reset in [`Config::reading_inputs`], so it never changes a reading's config digest.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub job_plan: Option<JobPlanConfig>,
    /// Free-disk floor (`[disk]`). Absent means [`DEFAULT_MIN_FREE_GB`]. Like `job_plan`, it is left out of the
    /// serialized form when absent and reset in [`Config::reading_inputs`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disk: Option<DiskConfig>,
    /// Async drain settings (`[drain]`, `docs/design/async-drain.md` section 11). Absent means every value in
    /// [`PipelineConfig::default`], which keeps today's one-job-at-a-time drain. Left out of the serialized form
    /// when absent and reset in [`Config::reading_inputs`]. Read through [`Config::pipeline`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drain: Option<DrainConfig>,
    /// How many items `athena plan` keeps at each top priority (`[priority_caps]`). Absent means
    /// [`DEFAULT_URGENT_CAP`] and [`DEFAULT_HIGH_CAP`]. Left out of the serialized form when absent and reset in
    /// [`Config::reading_inputs`], so it never changes a reading's config digest. Read through
    /// [`Config::priority_caps`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub priority_caps: Option<PriorityCaps>,
}

/// The most items a plan keeps at urgent unless `[priority_caps] urgent` says otherwise.
pub const DEFAULT_URGENT_CAP: u32 = 3;
/// The most items a plan keeps at high unless `[priority_caps] high` says otherwise.
pub const DEFAULT_HIGH_CAP: u32 = 10;

/// `[priority_caps]`: how many queued items a plan treats as urgent and as high. Items over a cap are demoted
/// one tier, in memory, when the plan is built; no record is rewritten and a person's own priority record is
/// never demoted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PriorityCaps {
    /// The most items kept at urgent. The default is [`DEFAULT_URGENT_CAP`].
    #[serde(default = "PriorityCaps::default_urgent")]
    pub urgent: u32,
    /// The most items kept at high. The default is [`DEFAULT_HIGH_CAP`].
    #[serde(default = "PriorityCaps::default_high")]
    pub high: u32,
}

impl PriorityCaps {
    fn default_urgent() -> u32 {
        DEFAULT_URGENT_CAP
    }
    fn default_high() -> u32 {
        DEFAULT_HIGH_CAP
    }
}

impl Default for PriorityCaps {
    fn default() -> Self {
        PriorityCaps {
            urgent: DEFAULT_URGENT_CAP,
            high: DEFAULT_HIGH_CAP,
        }
    }
}

/// The highest value `[drain.pipeline] max_check_slots` may take. A bound chosen here, not given by the design.
pub const MAX_CHECK_SLOTS_CEILING: u32 = 8;

/// `[drain]`: settings for the async drain (`docs/design/async-drain.md` section 11).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DrainConfig {
    /// `[drain.pipeline]`. Absent means [`PipelineConfig::default`].
    #[serde(default)]
    pub pipeline: PipelineConfig,
}

/// `[drain.pipeline]`: how far the drain overlaps jobs (`docs/design/async-drain.md` section 11). The defaults
/// are today's behavior. `max_check_slots`, `build_wait_s` and `build_age_promote_s` are enforced by the
/// build-slot queue around local checks, and `slot_max_gb` by the slots' warm target directories
/// (`docs/design/agent-and-build-slots.md` sections 4, 5.3 and 8); the other
/// values are read by later build jobs (section 12 of the drain design).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PipelineConfig {
    /// Producers running at once, from 1 to [`MAX_CONCURRENCY_CEILING`]. Default 1, which keeps today's behavior.
    #[serde(default = "PipelineConfig::default_one")]
    pub max_in_flight: u32,
    /// Build slots: local checks (and later other cargo commands) running at once, from 1 to
    /// [`MAX_CHECK_SLOTS_CEILING`]. Default 1.
    #[serde(default = "PipelineConfig::default_one")]
    pub max_check_slots: u32,
    /// Seconds a request waits for a build slot before a check's job is held; at least 1. Default 1800, the
    /// same as `check_timeout_s`.
    #[serde(default = "PipelineConfig::default_build_wait_s")]
    pub build_wait_s: u64,
    /// Seconds a request waits before it moves up one priority class; at least 1. Default 600.
    #[serde(default = "PipelineConfig::default_build_age_promote_s")]
    pub build_age_promote_s: u64,
    /// Gigabytes (10^9 bytes) a build slot's warm target directory may hold after a command; a directory over
    /// it is deleted and built cold on its next use. At least 1. Default 8, above the design's estimate of 5
    /// to 6 GB per slot (`docs/design/agent-and-build-slots.md` section 5.3), which no measurement backs yet.
    #[serde(default = "PipelineConfig::default_slot_max_gb")]
    pub slot_max_gb: u64,
    /// Jobs read and planned ahead of the one starting; at least 1. Default 1.
    #[serde(default = "PipelineConfig::default_one")]
    pub read_ahead: u32,
    /// Gigabytes kept free beyond the per-job budget (design section 5). Default 10.
    #[serde(default = "PipelineConfig::default_reserve_disk_gb")]
    pub reserve_disk_gb: u64,
    /// Conflict returns to the producer before a thrash stop; at least 1. Default 2.
    #[serde(default = "PipelineConfig::default_max_conflict_returns")]
    pub max_conflict_returns: u32,
}

impl PipelineConfig {
    fn default_one() -> u32 {
        1
    }
    fn default_reserve_disk_gb() -> u64 {
        10
    }
    fn default_build_wait_s() -> u64 {
        1800
    }
    fn default_build_age_promote_s() -> u64 {
        600
    }
    fn default_slot_max_gb() -> u64 {
        8
    }
    fn default_max_conflict_returns() -> u32 {
        2
    }
}

impl Default for PipelineConfig {
    fn default() -> Self {
        PipelineConfig {
            max_in_flight: 1,
            max_check_slots: 1,
            build_wait_s: 1800,
            build_age_promote_s: 600,
            slot_max_gb: 8,
            read_ahead: 1,
            reserve_disk_gb: 10,
            max_conflict_returns: 2,
        }
    }
}

/// The free disk space, in gigabytes, below which a job is held at dispatch.
pub const DEFAULT_MIN_FREE_GB: u64 = 10;

/// `[disk]`: the minimum free disk space Athena wants before it starts a job or runs its checks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DiskConfig {
    /// Gigabytes (10^9 bytes) that must be free. The default is [`DEFAULT_MIN_FREE_GB`].
    #[serde(default = "DiskConfig::default_min_free_gb")]
    pub min_free_gb: u64,
}

impl DiskConfig {
    fn default_min_free_gb() -> u64 {
        DEFAULT_MIN_FREE_GB
    }
}

/// Which jobs `[job_plan]` plans when planning is enabled.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PlanMode {
    /// Every change job is planned. The default, so a section that only says `enabled = true` is unchanged.
    #[default]
    All,
    /// Only a job that counts as hard is planned (job-planning.md section 9, D143). A hard job adds or changes
    /// a rule that can refuse or hold work, or changes landing, the history check, records, the run pipeline
    /// or the drain; the reader is given that definition in the `hard_reason` field of its output. A reading
    /// with a Behavior criterion that asks for a failing run without the fix also counts, even when judged
    /// easy, so the demonstration reaches the verifier; the run code decides that, not this setting.
    Hard,
}

/// `[job_plan]`: the planner and critic that run before the producer.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JobPlanConfig {
    /// Whether jobs are planned at all; false is a full off switch whatever `mode` says. The default is false.
    #[serde(default)]
    pub enabled: bool,
    /// Which jobs are planned when `enabled` is true: `"all"` (the default) or `"hard"`.
    #[serde(default)]
    pub mode: PlanMode,
    /// The most plan-and-critique rounds before a job stops in planning, at least 1.
    #[serde(default = "JobPlanConfig::default_max_rounds")]
    pub max_rounds: u32,
    /// The cap on one planner call, in dollars.
    #[serde(default = "JobPlanConfig::default_usd")]
    pub planner_usd: f64,
    /// The cap on one critic call, in dollars.
    #[serde(default = "JobPlanConfig::default_usd")]
    pub critic_usd: f64,
    #[serde(default = "JobPlanConfig::default_timeout_s")]
    pub planner_timeout_s: u64,
    #[serde(default = "JobPlanConfig::default_timeout_s")]
    pub critic_timeout_s: u64,
}

impl JobPlanConfig {
    /// Whether a job is planned: planning is enabled and, in `hard` mode, the job counts as hard. The caller
    /// passes true for a reading marked hard and for one whose Behavior criteria ask for a failing run
    /// without the fix.
    pub fn plans(&self, hard: bool) -> bool {
        self.enabled && (self.mode == PlanMode::All || hard)
    }

    fn default_max_rounds() -> u32 {
        3
    }
    fn default_usd() -> f64 {
        0.75
    }
    fn default_timeout_s() -> u64 {
        600
    }
}

impl Default for JobPlanConfig {
    fn default() -> Self {
        JobPlanConfig {
            enabled: false,
            mode: PlanMode::All,
            max_rounds: Self::default_max_rounds(),
            planner_usd: Self::default_usd(),
            critic_usd: Self::default_usd(),
            planner_timeout_s: Self::default_timeout_s(),
            critic_timeout_s: Self::default_timeout_s(),
        }
    }
}

/// The most jobs `[parallel] max_concurrency` may allow at once. A drain runs a model and a build per job, so
/// the ceiling keeps one setting from starting an unbounded number of them.
pub const MAX_CONCURRENCY_CEILING: u32 = 16;

/// `[parallel]`: how `athena drain` runs the independent items of one plan group.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Parallel {
    /// The most jobs a drain runs at the same time, from 1 to [`MAX_CONCURRENCY_CEILING`]. The default, 1, is
    /// the serial drain: one job at a time, in plan order. Only items of one plan group (no dependency, disjoint
    /// touched paths) ever run side by side. Jobs run side by side, but only one at a time holds a build folder
    /// (the build-folder slot, `docs/design/agent-and-build-slots.md` section 11): a second job reads and plans,
    /// then waits for the folder before its producer builds. This count bounds jobs, not builds, and the slot
    /// count of 1 has no setting.
    #[serde(default = "Parallel::default_max_concurrency")]
    pub max_concurrency: u32,
}

impl Parallel {
    fn default_max_concurrency() -> u32 {
        1
    }
}

impl Default for Parallel {
    fn default() -> Self {
        Parallel {
            max_concurrency: Self::default_max_concurrency(),
        }
    }
}

/// `[landing]`: how `athena land --pr` treats the merge.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Landing {
    /// When true, Athena asks the host to merge a pull request over the REST API once its checks are green.
    /// When false (the default), it stops at an open, green pull request and the merge is made elsewhere.
    #[serde(default)]
    pub merge_via_rest: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AthenaSection {
    pub schema: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Models {
    pub reader: String,
    pub producer_default: String,
    /// The models a job may produce with, ordered weakest first. The planner revision setting ranks models
    /// by position in this list: a `planner_revision_model` that sits earlier than the planner's current
    /// model is ignored.
    pub producer_allowed: Vec<String>,
    pub verifier: String,
    /// The effort level each role runs at (`--effort`), one of [`EFFORT_LEVELS`].
    #[serde(default = "default_effort")]
    pub reader_effort: String,
    #[serde(default = "default_effort")]
    pub producer_effort: String,
    #[serde(default = "default_effort")]
    pub verifier_effort: String,
    /// The producer model a reading that judges its job hard gets. Absent means the default model stays.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hard_producer_model: Option<String>,
    /// The producer effort for a hard job. Absent means the producer effort stays.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hard_producer_effort: Option<String>,
    /// The planner model on a revision call (a call after a critic revise or a mechanical plan-rule
    /// revision). Used only when set, a member of `producer_allowed`, and not earlier in that list (weakest
    /// first) than the planner's current model. Independent of `hard_producer_model`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub planner_revision_model: Option<String>,
    /// The planner effort on a revision call. Used only when set and not weaker than the planner's current
    /// effort, by position in [`EFFORT_LEVELS`]. Independent of `hard_producer_effort`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub planner_revision_effort: Option<String>,
    #[serde(default)]
    pub names: BTreeMap<String, String>,
}

/// The effort levels Claude Code's `--effort` flag accepts, weakest first.
pub const EFFORT_LEVELS: [&str; 5] = ["low", "medium", "high", "xhigh", "max"];

fn default_effort() -> String {
    "medium".into()
}

impl Models {
    /// The producer model and effort for a job: the configured default, or the hard setting when the
    /// reading judged the job hard.
    pub fn producer_setting(&self, model: &str, hard: bool) -> (String, String) {
        if !hard {
            return (model.to_string(), self.producer_effort.clone());
        }
        (
            self.hard_producer_model
                .clone()
                .unwrap_or_else(|| model.to_string()),
            self.hard_producer_effort
                .clone()
                .unwrap_or_else(|| self.producer_effort.clone()),
        )
    }

    /// The planner model and effort for a revision call, given the planner's current setting. Each part
    /// uses its `planner_revision_*` key only when the key is set and not weaker than the current value:
    /// effort by position in [`EFFORT_LEVELS`], model by position in `producer_allowed` (weakest first). A
    /// part that would lower the value, or that cannot be ranked, keeps the current value on its own. It
    /// reads neither `hard_producer_*` nor [`Self::producer_setting`].
    pub fn planner_revision_setting(&self, model: &str, effort: &str) -> (String, String) {
        let effort_rank = |e: &str| EFFORT_LEVELS.iter().position(|l| *l == e);
        let model_rank = |m: &str| self.producer_allowed.iter().position(|a| a == m);
        let new_model = match (&self.planner_revision_model, model_rank(model)) {
            (Some(key), Some(current)) if model_rank(key).is_some_and(|r| r >= current) => {
                key.clone()
            }
            _ => model.to_string(),
        };
        let new_effort = match (&self.planner_revision_effort, effort_rank(effort)) {
            (Some(key), Some(current)) if effort_rank(key).is_some_and(|r| r >= current) => {
                key.clone()
            }
            _ => effort.to_string(),
        };
        (new_model, new_effort)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Budget {
    pub reader_usd: f64,
    pub producer_usd: f64,
    pub verifier_usd: f64,
    pub job_usd: f64,
    pub max_readings: u32,
    pub reader_timeout_s: u64,
    pub producer_timeout_s: u64,
    pub verifier_timeout_s: u64,
    pub check_timeout_s: u64,
    /// The longest, in seconds, the checks stage waits for the CI run of the candidate before it runs the
    /// checks locally. The run is read once every 20 seconds, so 1500 is 76 reads; 0 is one read and no wait.
    #[serde(default = "default_ci_wait_s")]
    pub ci_wait_s: u64,
}

/// The CI wait bound when `[budget]` does not set `ci_wait_s`.
pub const DEFAULT_CI_WAIT_S: u64 = 1500;

fn default_ci_wait_s() -> u64 {
    DEFAULT_CI_WAIT_S
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Agents {
    pub claude_version: String,
    pub env_pass: Vec<String>,
    #[serde(default)]
    pub env_pass_if_set: Vec<String>,
    pub bash_default_timeout_ms: u64,
    pub bash_max_timeout_ms: u64,
    pub host_baseline_tokens: u64,
}

/// One capability's configuration, such as `[capabilities.change]`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CapabilityConfig {
    /// Program → allowed first arguments for the producer's Bash ("*" allows any).
    pub producer_commands: BTreeMap<String, Vec<String>>,
    /// Program → allowed first arguments for the verifier's Bash.
    pub verifier_commands: BTreeMap<String, Vec<String>>,
    /// Environment for agents and checks; values may use `{job_dir}`, `{side}` and `{athena_home}`.
    #[serde(default)]
    pub env: BTreeMap<String, String>,
    #[serde(default)]
    pub checks: Vec<CheckConfig>,
    /// For a capability that studies a repository: the URL the core pins before dispatch.
    #[serde(default)]
    pub repo_url: Option<String>,
    /// For a capability that studies a repository: the branch, tag, or commit of `repo_url` to pin.
    #[serde(default)]
    pub repo_ref: Option<String>,
}

/// A deterministic check the core runs on the candidate.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CheckConfig {
    pub name: String,
    pub run: Vec<String>,
    #[serde(default)]
    pub kind: CheckKind,
    /// Path patterns that let the check be skipped. When set and every changed path matches at least one
    /// pattern, the check does not run and the run records a note. Absent means the check always runs.
    /// A pattern ending in `/` matches every path under that directory; a pattern starting with `*.`
    /// matches any path ending in the rest (`*.json` matches `a.json` and `x/y/a.json`); any other
    /// pattern matches exactly one path.
    #[serde(default)]
    pub skip_when_only: Option<Vec<String>>,
}

/// What a check's success means.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckKind {
    /// Success is exit status 0.
    #[default]
    Command,
    /// Success is exit status 0 and at least one test ran (M12).
    Test,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Classes {
    pub list: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Forecast {
    pub reference: ReferencePriors,
}

/// The reference forecaster's priors, used until history accumulates.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReferencePriors {
    pub p_reading_accepted: f64,
    pub p_verification_passes: f64,
    pub p_user_intervenes: f64,
    pub pseudo_count: f64,
    pub cost_usd: QuantilePrior,
    pub wall_time_s: QuantilePrior,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QuantilePrior {
    pub p10: f64,
    pub p50: f64,
    pub p90: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Secrets {
    #[serde(default)]
    pub allowlist: Vec<SecretAllow>,
}

/// One reviewed gitleaks allow-list entry.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SecretAllow {
    pub description: String,
    #[serde(default)]
    pub paths: Vec<String>,
    #[serde(default)]
    pub regexes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tools {
    pub gitleaks: ToolPin,
    /// The compiler cache, when the repository pins one. Absent means setup installs none.
    #[serde(default)]
    pub sccache: Option<CratePin>,
}

/// A tool built by `cargo install --locked` at one pinned version; there are no archive digests to keep.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CratePin {
    pub version: String,
}

/// A pinned tool: its version and the SHA-256 of its release archive per platform.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ToolPin {
    pub version: String,
    pub sha256: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct History {
    #[serde(default)]
    pub exempt: Vec<String>,
    /// The id of the job whose landing is the records-history cutover (`docs/design/records-history.md`
    /// §4 and §10, D111). `C0` is the host commit of that job's landing record on `athena/records`. Unset
    /// means no cutover: the history check judges every commit by the old rules.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cutover_job: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecordsConfig {
    pub max_file_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PersonalData {
    pub email_allow: Vec<String>,
}

impl PersonalData {
    /// Whether an email address may appear in committed content.
    ///
    /// An entry ending in `@` allows that local part, one starting with `@` allows that exact domain, and
    /// one starting with `.` allows every domain ending in that suffix.
    pub fn allows(&self, email: &str) -> bool {
        let email = email.to_ascii_lowercase();
        self.email_allow.iter().any(|entry| {
            let entry = entry.to_ascii_lowercase();
            if entry.ends_with('@') {
                email.starts_with(&entry)
            } else if entry.starts_with('@') || entry.starts_with('.') {
                email.ends_with(&entry)
            } else {
                email == entry
            }
        })
    }
}

/// Why a configuration cannot be used.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ConfigError {
    #[error("athena.toml does not parse: {0}")]
    Parse(String),
    #[error("athena.toml schema {0} is not supported; this Athena reads schema 1")]
    Schema(u32),
    #[error(
        "the verifier model {0} is also allowed to produce; nothing may verify its own work (remove it from producer_allowed)"
    )]
    VerifierCanProduce(String),
    #[error("the default producer {0} is not in producer_allowed")]
    DefaultProducerNotAllowed(String),
    #[error("the class list must include \"other\"")]
    NoOtherClass,
    #[error("budget {0} must be positive")]
    Budget(&'static str),
    #[error("reference forecast: {0}")]
    Reference(&'static str),
    #[error(
        "[history] exempt entry {0:?} is not a full commit id; an exemption names exactly one commit, by all 40 (or, in a SHA-256 repository, 64) hexadecimal characters"
    )]
    Exempt(String),
    #[error("[parallel] max_concurrency {0} must be from 1 to {MAX_CONCURRENCY_CEILING}")]
    Parallel(u32),
    #[error("[job_plan] {0} must be positive")]
    JobPlan(&'static str),
    #[error("[drain.pipeline] {0} is out of range (see docs/design/async-drain.md section 11)")]
    DrainPipeline(&'static str),
    #[error("[priority_caps] {0} must be at least 1")]
    PriorityCaps(&'static str),
    #[error("[models] {0} = {1:?} is not an effort level (one of low, medium, high, xhigh, max)")]
    Effort(&'static str, String),
    #[error("[models] hard_producer_model {0} is not in producer_allowed")]
    HardProducerNotAllowed(String),
    #[error("[models] planner_revision_model {0} is not in producer_allowed")]
    PlannerRevisionNotAllowed(String),
    #[error(
        "[models] roles name no {0} model; every athena.toml Athena loads must name at least one Opus, one Sonnet and one Haiku model among reader, producer_default, producer_allowed, verifier and hard_producer_model (OLY-B-SET-02)"
    )]
    ModelFamily(&'static str),
    #[error(
        "[budget] job_usd ${job_usd:.2} is ${short:.2} short of the ${required:.2} the configured caps need (the reader, every planning round, the producer and the verifier); raise job_usd or lower a cap"
    )]
    BudgetBelowReserve {
        job_usd: f64,
        required: f64,
        short: f64,
    },
}

/// The model families the configured roles must cover (OLY-B-SET-02), as lowercase name fragments.
pub const MODEL_FAMILIES: [&str; 3] = ["opus", "sonnet", "haiku"];

/// How far below an exact sum a budget may fall and still count as covering it, so that f64 rounding does not
/// refuse a budget set to exactly the required amount.
const BUDGET_TOLERANCE_USD: f64 = 1e-9;

impl Config {
    /// Parses and validates `athena.toml` text.
    pub fn parse(text: &str) -> Result<Self, ConfigError> {
        let config: Config = toml::from_str(text).map_err(|e| ConfigError::Parse(e.to_string()))?;
        config.validate()?;
        Ok(config)
    }

    /// The configuration that bears on a reading, as canonical text: every setting except `[parallel]`
    /// (how many jobs a drain runs at once), `[landing]` (how a pull request is merged) and `[job_plan]`
    /// (not yet read by any stage, and absent from the text so old digests hold). The planner revision
    /// keys (`planner_revision_model`, `planner_revision_effort`) are cleared too: they change only a
    /// planner call, never what the reader sees or what a job may do. None changes
    /// what the reader sees or what a job may do, so a change to them leaves a reading valid (D38). The text
    /// does not depend on how the file is laid out, only on the parsed values, so comments, spacing and key
    /// order do not count either.
    pub fn reading_inputs(&self) -> String {
        let mut relevant = self.clone();
        relevant.parallel = Parallel::default();
        relevant.landing = Landing::default();
        relevant.job_plan = None;
        relevant.disk = None;
        relevant.drain = None;
        relevant.priority_caps = None;
        relevant.models.planner_revision_model = None;
        relevant.models.planner_revision_effort = None;
        serde_json::to_string(&relevant).expect("a parsed configuration serializes")
    }

    pub fn validate(&self) -> Result<(), ConfigError> {
        if self.athena.schema != 1 {
            return Err(ConfigError::Schema(self.athena.schema));
        }
        if self.models.producer_allowed.contains(&self.models.verifier) {
            return Err(ConfigError::VerifierCanProduce(
                self.models.verifier.clone(),
            ));
        }
        if !self
            .models
            .producer_allowed
            .contains(&self.models.producer_default)
        {
            return Err(ConfigError::DefaultProducerNotAllowed(
                self.models.producer_default.clone(),
            ));
        }
        let m = &self.models;
        for (name, value) in [
            ("reader_effort", Some(&m.reader_effort)),
            ("producer_effort", Some(&m.producer_effort)),
            ("verifier_effort", Some(&m.verifier_effort)),
            ("hard_producer_effort", m.hard_producer_effort.as_ref()),
            (
                "planner_revision_effort",
                m.planner_revision_effort.as_ref(),
            ),
        ] {
            if let Some(v) = value
                && !EFFORT_LEVELS.contains(&v.as_str())
            {
                return Err(ConfigError::Effort(name, v.clone()));
            }
        }
        if let Some(hard) = &m.hard_producer_model
            && !m.producer_allowed.contains(hard)
        {
            return Err(ConfigError::HardProducerNotAllowed(hard.clone()));
        }
        // OLY-B-SET-02: work uses Opus, Sonnet and Haiku. The rule holds for every athena.toml Athena loads:
        // the configured roles must name a model of each family. The match is a case-insensitive substring of
        // the model name, so a version bump passes. `names` is display text only and is not read here.
        let roles: Vec<String> = [&m.reader, &m.producer_default, &m.verifier]
            .into_iter()
            .chain(m.producer_allowed.iter())
            .chain(m.hard_producer_model.iter())
            .map(|name| name.to_lowercase())
            .collect();
        for family in MODEL_FAMILIES {
            if !roles.iter().any(|name| name.contains(family)) {
                return Err(ConfigError::ModelFamily(family));
            }
        }
        // Checked after the family rule so a config with a family problem still reports it first.
        if let Some(model) = &m.planner_revision_model
            && !m.producer_allowed.contains(model)
        {
            return Err(ConfigError::PlannerRevisionNotAllowed(model.clone()));
        }
        if !self.classes.list.iter().any(|c| c == "other") {
            return Err(ConfigError::NoOtherClass);
        }
        let b = &self.budget;
        for (name, value) in [
            ("reader_usd", b.reader_usd),
            ("producer_usd", b.producer_usd),
            ("verifier_usd", b.verifier_usd),
            ("job_usd", b.job_usd),
        ] {
            if !(value.is_finite() && value > 0.0) {
                return Err(ConfigError::Budget(name));
            }
        }
        if b.max_readings == 0 {
            return Err(ConfigError::Budget("max_readings"));
        }
        let r = &self.forecast.reference;
        for p in [
            r.p_reading_accepted,
            r.p_verification_passes,
            r.p_user_intervenes,
        ] {
            if !(0.0..=1.0).contains(&p) {
                return Err(ConfigError::Reference("probabilities must lie in [0, 1]"));
            }
        }
        for q in [r.cost_usd, r.wall_time_s] {
            if !(q.p10 > 0.0 && q.p10 <= q.p50 && q.p50 <= q.p90) {
                return Err(ConfigError::Reference(
                    "quantiles must satisfy 0 < p10 <= p50 <= p90",
                ));
            }
        }
        if r.pseudo_count <= 0.0 {
            return Err(ConfigError::Reference("pseudo_count must be positive"));
        }
        // A short entry would match any commit whose id begins with it, later ones included
        // (acceptance verification 2, N1).
        for entry in &self.history.exempt {
            let hex = entry
                .chars()
                .all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c));
            if !(hex && (entry.len() == 40 || entry.len() == 64)) {
                return Err(ConfigError::Exempt(entry.clone()));
            }
        }
        if !(1..=MAX_CONCURRENCY_CEILING).contains(&self.parallel.max_concurrency) {
            return Err(ConfigError::Parallel(self.parallel.max_concurrency));
        }
        if let Some(plan) = &self.job_plan {
            if plan.max_rounds == 0 {
                return Err(ConfigError::JobPlan("max_rounds"));
            }
            for (name, value) in [
                ("planner_usd", plan.planner_usd),
                ("critic_usd", plan.critic_usd),
            ] {
                if !(value.is_finite() && value > 0.0) {
                    return Err(ConfigError::JobPlan(name));
                }
            }
            if plan.planner_timeout_s == 0 {
                return Err(ConfigError::JobPlan("planner_timeout_s"));
            }
            if plan.critic_timeout_s == 0 {
                return Err(ConfigError::JobPlan("critic_timeout_s"));
            }
        }
        let p = self.pipeline();
        if !(1..=MAX_CONCURRENCY_CEILING).contains(&p.max_in_flight) {
            return Err(ConfigError::DrainPipeline("max_in_flight"));
        }
        if !(1..=MAX_CHECK_SLOTS_CEILING).contains(&p.max_check_slots) {
            return Err(ConfigError::DrainPipeline("max_check_slots"));
        }
        if p.build_wait_s == 0 {
            return Err(ConfigError::DrainPipeline("build_wait_s"));
        }
        if p.build_age_promote_s == 0 {
            return Err(ConfigError::DrainPipeline("build_age_promote_s"));
        }
        if p.slot_max_gb == 0 {
            return Err(ConfigError::DrainPipeline("slot_max_gb"));
        }
        if p.read_ahead == 0 {
            return Err(ConfigError::DrainPipeline("read_ahead"));
        }
        if p.max_conflict_returns == 0 {
            return Err(ConfigError::DrainPipeline("max_conflict_returns"));
        }
        let caps = self.priority_caps();
        if caps.urgent == 0 {
            return Err(ConfigError::PriorityCaps("urgent"));
        }
        if caps.high == 0 {
            return Err(ConfigError::PriorityCaps("high"));
        }
        Ok(())
    }

    /// The `[priority_caps]` settings, or the defaults (3 urgent, 10 high) when the table is absent.
    pub fn priority_caps(&self) -> PriorityCaps {
        self.priority_caps.unwrap_or_default()
    }

    /// The `[drain.pipeline]` settings, or [`PipelineConfig::default`] when `[drain]` is absent
    /// (`docs/design/async-drain.md` section 11).
    pub fn pipeline(&self) -> PipelineConfig {
        self.drain
            .as_ref()
            .map_or_else(PipelineConfig::default, |d| d.pipeline)
    }

    /// The display name for a model, for Co-Authored-By trailers.
    pub fn model_name<'a>(&'a self, model: &'a str) -> &'a str {
        self.models
            .names
            .get(model)
            .map(String::as_str)
            .unwrap_or(model)
    }

    /// The minimum free disk space, in gigabytes: `[disk] min_free_gb`, or [`DEFAULT_MIN_FREE_GB`] when absent.
    pub fn min_free_gb(&self) -> u64 {
        self.disk.map_or(DEFAULT_MIN_FREE_GB, |d| d.min_free_gb)
    }

    pub fn capability(&self, id: &str) -> Option<&CapabilityConfig> {
        self.capabilities.get(id)
    }

    /// The effort a role runs at by default. Roles with no setting of their own (the steward, the auditor)
    /// run as the verifier does.
    pub fn effort_for(&self, role: crate::records::Role) -> &str {
        use crate::records::Role;
        match role {
            Role::Reader => &self.models.reader_effort,
            Role::Producer => &self.models.producer_effort,
            _ => &self.models.verifier_effort,
        }
    }

    pub fn is_class(&self, class: &str) -> bool {
        self.classes.list.iter().any(|c| c == class)
    }

    /// The cost of `rounds` planning rounds, a planner call and a critic call each, at their caps; zero when
    /// `[job_plan]` is absent. This and the three methods below are the one place the stage caps are summed:
    /// the runtime reserve (`athena_core::reading::budget_reserve`) and [`Config::check_budget`] both use
    /// them, so a changed cap changes both with no other edit. Used by the dispatch reserve (every round of a
    /// planned job) and by each planner round (this round and the ones after it).
    pub fn planning_usd(&self, rounds: u32) -> f64 {
        self.job_plan
            .map_or(0.0, |p| f64::from(rounds) * (p.planner_usd + p.critic_usd))
    }

    /// The pipeline roles that run for a job under this config: the reader, producer and verifier always, and
    /// the planner and critic only when `[job_plan]` is present and `enabled` is true (any mode).
    pub fn enabled_roles(&self) -> Vec<String> {
        let mut roles = vec!["reader".to_string()];
        if self.job_plan.is_some_and(|p| p.enabled) {
            roles.push("planner".into());
            roles.push("critic".into());
        }
        roles.push("producer".into());
        roles.push("verifier".into());
        roles
    }

    /// The cap on one critic call, zero when `[job_plan]` is absent. Added by the reserve before each critic
    /// round, on top of the rounds after it.
    pub fn critic_usd(&self) -> f64 {
        self.job_plan.map_or(0.0, |p| p.critic_usd)
    }

    /// What the producer and the verifier may spend: the part of a job that always runs once planning is over.
    /// It is the whole reserve of the run stage, and the last term of every other stage's reserve.
    pub fn run_usd(&self) -> f64 {
        self.budget.producer_usd + self.budget.verifier_usd
    }

    /// What a job needs from the start: the reader, every planning round when `[job_plan]` is enabled (the
    /// reading's `hard` flag is not known yet, so planning is counted; over-reserving is the safe side), the
    /// producer and the verifier. It is the reserve at admission: `ask`, a queued read, a read made again with
    /// its earlier spend, and `retry`.
    pub fn budget_required(&self) -> f64 {
        let rounds = match self.job_plan {
            Some(p) if p.enabled => p.max_rounds,
            _ => 0,
        };
        self.budget.reader_usd + self.planning_usd(rounds) + self.run_usd()
    }

    /// Refuses a `[budget] job_usd` below [`Config::budget_required`], so no job is started on a budget that
    /// cannot cover planning plus the producer and verifier caps. Kept apart from [`Config::parse`] because a
    /// past commit's file must stay readable (history walks parse every commit's `athena.toml`); it is called
    /// where a change to `athena.toml` is admitted.
    pub fn check_budget(&self) -> Result<(), ConfigError> {
        let required = self.budget_required();
        let job_usd = self.budget.job_usd;
        if job_usd + BUDGET_TOLERANCE_USD < required {
            return Err(ConfigError::BudgetBelowReserve {
                job_usd,
                required,
                short: required - job_usd,
            });
        }
        Ok(())
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// The repository's own `athena.toml`, which every Athena build must be able to read.
    pub(crate) const REPO_CONFIG: &str = include_str!("../../../athena.toml");

    /// `athena.toml` without its `[job_plan]` table, wherever it sits: the lines from the header to the next
    /// table header. For tests that append their own `[job_plan]` or need job planning absent.
    fn unplanned(text: &str) -> String {
        let mut skipping = false;
        text.split_inclusive('\n')
            .filter(|line| {
                let head = line.trim_start();
                if head.starts_with('[') {
                    skipping = head.trim_end() == "[job_plan]";
                }
                !skipping
            })
            .collect()
    }

    /// `text` with the nine cost, count and wait caps set to the values the design first gave them. The live
    /// `athena.toml` loosens them so that durations and costs can be observed and tuned later; tests that assert
    /// the design's numbers or their arithmetic read the file through this, so tuning the caps again does not
    /// break them. A line is rewritten by its key; every other line is left as it was. The live caps are
    /// checked on their own in `the_repository_caps_are_loosened_and_cover_their_reserve`.
    fn design_caps(text: &str) -> String {
        const DESIGN: [(&str, &str); 9] = [
            ("reader_usd", "2.00"),
            ("producer_usd", "10.00"),
            ("verifier_usd", "5.00"),
            ("job_usd", "50.00"),
            ("max_readings", "5"),
            ("ci_wait_s", "1500"),
            ("planner_usd", "3.00"),
            ("critic_usd", "3.00"),
            ("max_rounds", "5"),
        ];
        let mut out = String::new();
        for line in text.lines() {
            match DESIGN
                .iter()
                .find(|(key, _)| line.starts_with(&format!("{key} = ")))
            {
                Some((key, value)) => out.push_str(&format!("{key} = {value}\n")),
                None => {
                    out.push_str(line);
                    out.push('\n');
                }
            }
        }
        out
    }

    /// The live file with the design's caps.
    fn design_repo() -> String {
        design_caps(REPO_CONFIG)
    }

    #[test]
    fn the_repository_caps_are_loosened_and_cover_their_reserve() {
        // The live file, unpinned: the caps are at least the design's (loosened so durations and costs can be
        // observed), the hung-test guard is kept, and the job cap covers the reserve of one job.
        let config = Config::parse(REPO_CONFIG).unwrap();
        let b = &config.budget;
        let plan = config.job_plan.as_ref().unwrap();
        assert!(b.reader_usd >= 2.0 && b.producer_usd >= 10.0 && b.verifier_usd >= 5.0);
        assert!(plan.planner_usd >= 3.0 && plan.critic_usd >= 3.0);
        assert!(plan.max_rounds >= 5 && b.max_readings >= 5);
        assert!(b.ci_wait_s >= 1500);
        assert_eq!(b.check_timeout_s, 14400);
        assert!(
            b.job_usd >= config.budget_required(),
            "job_usd ${:.2} is below the reserve ${:.2}",
            b.job_usd,
            config.budget_required()
        );
        assert!(config.check_budget().is_ok());
    }

    #[test]
    fn the_repository_config_plans_hard_jobs_only_with_the_designs_caps() {
        let plan = Config::parse(&design_repo()).unwrap().job_plan.unwrap();
        assert!(plan.enabled);
        assert_eq!(plan.mode, PlanMode::Hard);
        assert!(plan.plans(true));
        assert!(!plan.plans(false));
        assert_eq!(plan.planner_usd, 3.0);
        assert_eq!(plan.critic_usd, 3.0);
        assert_eq!(plan.planner_timeout_s, 86400);
        assert_eq!(plan.critic_timeout_s, 86400);
        assert_eq!(plan.max_rounds, 5);
        let stripped = unplanned(REPO_CONFIG);
        assert!(!stripped.contains("[job_plan]"));
        assert!(Config::parse(&stripped).unwrap().job_plan.is_none());
    }

    #[test]
    fn the_repository_budget_covers_two_reading_and_two_planning_rounds() {
        let config = Config::parse(&design_repo()).unwrap();
        let b = &config.budget;
        let plan = config.job_plan.as_ref().unwrap();
        assert_eq!(b.job_usd, 50.0);
        let need = 2.0 * b.reader_usd
            + 2.0 * (plan.planner_usd + plan.critic_usd)
            + b.producer_usd
            + b.verifier_usd;
        assert!(
            need <= b.job_usd,
            "two reading and two planning rounds need ${need:.2} but job_usd is ${:.2}",
            b.job_usd
        );
    }

    #[test]
    fn the_repository_budget_caps_cover_their_sum() {
        let config = Config::parse(&design_repo()).unwrap();
        let b = &config.budget;
        let plan = config.job_plan.as_ref().unwrap();
        assert_eq!(
            (b.reader_usd, b.producer_usd, b.verifier_usd, b.job_usd),
            (2.0, 10.0, 5.0, 50.0)
        );
        assert_eq!((b.producer_timeout_s, b.verifier_timeout_s), (86400, 86400));
        assert_eq!((b.reader_timeout_s, b.check_timeout_s), (86400, 14400));
        assert_eq!(
            (plan.planner_usd, plan.critic_usd, plan.max_rounds),
            (3.0, 3.0, 5)
        );
        assert_eq!(
            (plan.planner_timeout_s, plan.critic_timeout_s),
            (86400, 86400)
        );
        let sum = b.reader_usd
            + f64::from(plan.max_rounds) * (plan.planner_usd + plan.critic_usd)
            + b.producer_usd
            + b.verifier_usd;
        assert!((sum - 47.0).abs() < 1e-9, "the caps sum to ${sum:.2}");
        assert!((config.budget_required() - sum).abs() < 1e-9);
        assert!(b.job_usd >= config.budget_required());
        assert!(config.check_budget().is_ok());
    }

    #[test]
    fn planning_and_run_caps_move_by_exactly_the_cap() {
        // The shipped caps: reader 2.00, planner and critic 3.00, five rounds, producer 10.00, verifier 5.00.
        // For each cap raised by 1.00 (and `max_rounds` by 1), how much `planning_usd(2)`, `critic_usd()`,
        // `run_usd()` and `budget_required()` rise: written out by hand, not taken from the methods.
        let base = Config::parse(&design_repo()).unwrap();
        let sums = |c: &Config| {
            [
                c.planning_usd(2),
                c.critic_usd(),
                c.run_usd(),
                c.budget_required(),
            ]
        };
        assert_eq!(sums(&base), [12.0, 3.0, 15.0, 47.0]);
        /// A cap, how to raise it by one step, and how much each of the four sums rises.
        type Row = (&'static str, fn(&mut Config), [f64; 4]);
        let rows: [Row; 6] = [
            (
                "reader_usd",
                |c| c.budget.reader_usd += 1.0,
                [0.0, 0.0, 0.0, 1.0],
            ),
            (
                "planner_usd",
                |c| c.job_plan.as_mut().unwrap().planner_usd += 1.0,
                [2.0, 0.0, 0.0, 5.0],
            ),
            (
                "critic_usd",
                |c| c.job_plan.as_mut().unwrap().critic_usd += 1.0,
                [2.0, 1.0, 0.0, 5.0],
            ),
            (
                "producer_usd",
                |c| c.budget.producer_usd += 1.0,
                [0.0, 0.0, 1.0, 1.0],
            ),
            (
                "verifier_usd",
                |c| c.budget.verifier_usd += 1.0,
                [0.0, 0.0, 1.0, 1.0],
            ),
            (
                "max_rounds",
                |c| c.job_plan.as_mut().unwrap().max_rounds += 1,
                [0.0, 0.0, 0.0, 6.0],
            ),
        ];
        let before = sums(&base);
        for (name, bump, rises) in rows {
            let mut changed = base.clone();
            bump(&mut changed);
            for (i, after) in sums(&changed).into_iter().enumerate() {
                assert!(
                    (after - before[i] - rises[i]).abs() < 1e-9,
                    "{name}: sum {i} moved from {} to {after}, not by {}",
                    before[i],
                    rises[i]
                );
            }
        }
    }

    fn with_job_usd(text: &str, job_usd: &str) -> String {
        let changed = text.replace("job_usd = 50.00", &format!("job_usd = {job_usd}"));
        assert_ne!(changed, text, "athena.toml sets job_usd = 50.00");
        changed
    }

    #[test]
    fn job_usd_below_the_reserve_is_refused_by_the_budget_check() {
        // (a) One cent under the reader, five planning rounds, the producer and the verifier.
        let design = design_repo();
        let short = Config::parse(&with_job_usd(&design, "46.99")).unwrap();
        assert_eq!(short.budget_required(), 47.0);
        let error = short.check_budget().unwrap_err();
        assert!(matches!(error, ConfigError::BudgetBelowReserve { .. }));
        let text = error.to_string();
        for part in ["[budget] job_usd", "$46.99", "$0.01 short", "$47.00"] {
            assert!(text.contains(part), "{part:?} missing from: {text}");
        }
        // (b) Exactly the reserve, and (c) the shipped value, are accepted.
        let exact = Config::parse(&with_job_usd(&design, "47.00")).unwrap();
        assert!(exact.check_budget().is_ok());
        assert!(Config::parse(&design).unwrap().check_budget().is_ok());
        assert!(Config::parse(REPO_CONFIG).unwrap().check_budget().is_ok());
        // (d) Parsing stays structural, so a past commit's file with a short budget still reads.
        assert!(Config::parse(&with_job_usd(&design, "8.00")).is_ok());
        // (e) Without planning the reserve is the reader, the producer and the verifier.
        let unplanned_text = unplanned(&design);
        let below = Config::parse(&with_job_usd(&unplanned_text, "16.99")).unwrap();
        assert!(below.check_budget().is_err());
        let at = Config::parse(&with_job_usd(&unplanned_text, "17.00")).unwrap();
        assert!(at.check_budget().is_ok());
        // (f) A changed cap moves the threshold with no other change: one more round adds one planner and
        // one critic call.
        let mut more = exact.clone();
        more.job_plan.as_mut().unwrap().max_rounds += 1;
        assert_eq!(more.budget_required(), 53.0);
        assert!(more.check_budget().is_err());
        more.budget.job_usd = 53.0;
        assert!(more.check_budget().is_ok());
    }

    #[test]
    fn rounds_count_only_when_planning_is_enabled() {
        let mut config = Config::parse(&with_job_usd(&design_repo(), "47.00")).unwrap();
        config.job_plan.as_mut().unwrap().enabled = false;
        // A [job_plan] table that is switched off adds no planning to the requirement.
        assert_eq!(config.budget_required(), 17.0);
        assert_eq!(config.planning_usd(2), 12.0);
        assert_eq!(config.critic_usd(), 3.0);
    }

    #[test]
    fn the_repository_config_names_an_effort_per_role_and_a_hard_producer_setting() {
        let m = Config::parse(REPO_CONFIG).unwrap().models;
        assert!(EFFORT_LEVELS.contains(&m.reader_effort.as_str()));
        assert!(EFFORT_LEVELS.contains(&m.producer_effort.as_str()));
        assert!(EFFORT_LEVELS.contains(&m.verifier_effort.as_str()));
        assert!(m.hard_producer_model.is_some());
        assert!(m.hard_producer_effort.is_some());
    }

    #[test]
    fn an_unknown_effort_value_is_rejected_and_a_known_one_is_accepted() {
        for key in [
            "reader_effort",
            "producer_effort",
            "verifier_effort",
            "hard_producer_effort",
            "planner_revision_effort",
        ] {
            let line = format!("{key} = ");
            let start = REPO_CONFIG.find(&line).expect("athena.toml sets the key");
            let end = start + REPO_CONFIG[start..].find('\n').unwrap();
            let bad = format!(
                "{}{key} = \"turbo\"{}",
                &REPO_CONFIG[..start],
                &REPO_CONFIG[end..]
            );
            match Config::parse(&bad) {
                Err(ConfigError::Effort(name, value)) => {
                    assert_eq!((name, value.as_str()), (key, "turbo"));
                }
                other => panic!("{key}: expected an effort error, got {other:?}"),
            }
        }
    }

    #[test]
    fn a_config_without_effort_keys_still_parses_with_the_default_effort() {
        let stripped: String = REPO_CONFIG
            .split_inclusive('\n')
            .filter(|l| !l.contains("_effort") && !l.starts_with("hard_producer_model"))
            .collect();
        let m = Config::parse(&stripped).unwrap().models;
        assert_eq!(m.producer_effort, "medium");
        assert_eq!(m.hard_producer_model, None);
    }

    #[test]
    fn producer_setting_escalates_only_a_hard_job() {
        let m = Config::parse(REPO_CONFIG).unwrap().models;
        let default = m.producer_default.clone();
        let (model, effort) = m.producer_setting(&default, false);
        assert_eq!(
            (model, effort),
            (default.clone(), m.producer_effort.clone())
        );
        let (model, effort) = m.producer_setting(&default, true);
        assert_eq!(Some(&model), m.hard_producer_model.as_ref());
        assert_eq!(Some(&effort), m.hard_producer_effort.as_ref());
        assert_ne!(effort, m.producer_effort);
    }

    /// The repository config without the planner revision key lines.
    fn without_revision_keys(text: &str) -> String {
        text.split_inclusive('\n')
            .filter(|l| !l.starts_with("planner_revision_"))
            .collect()
    }

    #[test]
    fn planner_revision_keys_are_optional_and_load_from_the_repository_config() {
        let set = Config::parse(REPO_CONFIG).unwrap().models;
        assert!(set.planner_revision_model.is_some());
        assert!(set.planner_revision_effort.is_some());
        let stripped = without_revision_keys(REPO_CONFIG);
        assert_ne!(stripped, REPO_CONFIG);
        let bare = Config::parse(&stripped).unwrap().models;
        assert_eq!(bare.planner_revision_model, None);
        assert_eq!(bare.planner_revision_effort, None);
        // With the keys unset a revision call keeps the current setting.
        assert_eq!(
            bare.planner_revision_setting("claude-haiku-5-5", "high"),
            ("claude-haiku-5-5".to_string(), "high".to_string())
        );
    }

    #[test]
    fn planner_revision_model_outside_producer_allowed_is_refused() {
        let stripped = without_revision_keys(REPO_CONFIG);
        let with = |model: &str| {
            stripped.replacen(
                "[models]\n",
                &format!("[models]\nplanner_revision_model = \"{model}\"\n"),
                1,
            )
        };
        let verifier = Config::parse(REPO_CONFIG).unwrap().models.verifier;
        for bad in [verifier.as_str(), "claude-unknown-9"] {
            assert_eq!(
                Config::parse(&with(bad)).unwrap_err(),
                ConfigError::PlannerRevisionNotAllowed(bad.to_string())
            );
        }
        assert!(Config::parse(&with("claude-haiku-5-5")).is_ok());
    }

    #[test]
    fn planner_revision_setting_uses_a_key_only_when_it_is_not_weaker() {
        let mut m = Config::parse(REPO_CONFIG).unwrap().models;
        let (haiku, sonnet) = ("claude-haiku-5-5", "claude-sonnet-5-5");
        let pair =
            |m: &Models, model: &str, effort: &str| m.planner_revision_setting(model, effort);
        let s = |a: &str, b: &str| (a.to_string(), b.to_string());
        m.planner_revision_model = Some(sonnet.into());
        m.planner_revision_effort = Some("xhigh".into());
        // Stronger on both parts.
        assert_eq!(pair(&m, haiku, "high"), s(sonnet, "xhigh"));
        // Equal on the model, stronger on the effort.
        assert_eq!(pair(&m, sonnet, "high"), s(sonnet, "xhigh"));
        // Equal on both.
        assert_eq!(pair(&m, sonnet, "xhigh"), s(sonnet, "xhigh"));
        // Weaker effort key: only the effort part falls back.
        assert_eq!(pair(&m, haiku, "max"), s(sonnet, "max"));
        // Weaker model key: only the model part falls back.
        m.planner_revision_model = Some(haiku.into());
        assert_eq!(pair(&m, sonnet, "high"), s(sonnet, "xhigh"));
        assert_eq!(pair(&m, haiku, "high"), s(haiku, "xhigh"));
        // Unset keys leave the setting alone.
        m.planner_revision_model = None;
        m.planner_revision_effort = None;
        assert_eq!(pair(&m, sonnet, "medium"), s(sonnet, "medium"));
        // An effort key weaker than the current effort is ignored.
        m.planner_revision_effort = Some("medium".into());
        assert_eq!(pair(&m, sonnet, "high"), s(sonnet, "high"));
        // A model or effort that cannot be ranked keeps the current value.
        m.planner_revision_model = Some(sonnet.into());
        assert_eq!(
            pair(&m, "claude-opus-5-5", "turbo"),
            s("claude-opus-5-5", "turbo")
        );
        // The ranking is the list order: reversed, haiku counts as the stronger model.
        m.producer_allowed = vec![sonnet.into(), haiku.into()];
        assert_eq!(pair(&m, haiku, "high").0, haiku);
        assert_eq!(pair(&m, sonnet, "high").0, sonnet);
        m.planner_revision_model = Some(haiku.into());
        assert_eq!(pair(&m, sonnet, "high").0, haiku);
    }

    #[test]
    fn planner_revision_setting_ignores_the_hard_producer_setting() {
        let mut m = Config::parse(REPO_CONFIG).unwrap().models;
        let before = m.planner_revision_setting("claude-haiku-5-5", "high");
        m.hard_producer_model = Some("claude-haiku-5-5".into());
        m.hard_producer_effort = Some("low".into());
        assert_eq!(
            m.planner_revision_setting("claude-haiku-5-5", "high"),
            before
        );
        m.hard_producer_model = None;
        m.hard_producer_effort = None;
        assert_eq!(
            m.planner_revision_setting("claude-haiku-5-5", "high"),
            before
        );
    }

    #[test]
    fn planner_revision_keys_leave_the_reading_digest_alone() {
        let with = Config::parse(REPO_CONFIG).unwrap();
        let without = Config::parse(&without_revision_keys(REPO_CONFIG)).unwrap();
        assert_ne!(with.models, without.models);
        assert_eq!(with.reading_inputs(), without.reading_inputs());
        assert_eq!(digest(&with), digest(&without));
    }

    #[test]
    fn planner_revision_ranking_relies_on_haiku_listed_before_sonnet() {
        let allowed = Config::parse(REPO_CONFIG).unwrap().models.producer_allowed;
        let at = |fragment: &str| allowed.iter().position(|m| m.contains(fragment)).unwrap();
        assert!(at("haiku") < at("sonnet"));
    }

    #[test]
    fn repository_config_parses_and_validates() {
        // The rules, not the values: a job may change the values through a listed governance change.
        let config = Config::parse(REPO_CONFIG).expect("athena.toml is valid");
        assert!(
            !config
                .models
                .producer_allowed
                .contains(&config.models.verifier)
        );
        assert!(config.capability("change").is_some());
        assert!(config.is_class("other"));
    }

    #[test]
    fn reading_inputs_ignore_parallel_and_landing_but_not_other_settings() {
        let base = Config::parse(REPO_CONFIG).unwrap();
        let mut other = base.clone();
        other.parallel.max_concurrency = if base.parallel.max_concurrency == 1 {
            2
        } else {
            1
        };
        other.landing.merge_via_rest = !base.landing.merge_via_rest;
        assert_eq!(base.reading_inputs(), other.reading_inputs());
        let mut changed = base.clone();
        changed.budget.job_usd += 1.0;
        assert_ne!(base.reading_inputs(), changed.reading_inputs());
    }

    fn digest(config: &Config) -> String {
        crate::sha256_hex(config.reading_inputs().as_bytes())
    }

    #[test]
    fn enabled_roles_follow_the_job_plan_enabled_value() {
        let unplanned_text = unplanned(REPO_CONFIG);
        let absent = Config::parse(&unplanned_text).unwrap();
        assert_eq!(absent.enabled_roles(), ["reader", "producer", "verifier"]);
        let off =
            Config::parse(&format!("{unplanned_text}\n[job_plan]\nenabled = false\n")).unwrap();
        assert_eq!(off.enabled_roles(), ["reader", "producer", "verifier"]);
        let on = Config::parse(&format!("{unplanned_text}\n[job_plan]\nenabled = true\n")).unwrap();
        assert_eq!(
            on.enabled_roles(),
            ["reader", "planner", "critic", "producer", "verifier"]
        );
    }

    #[test]
    fn reading_inputs_digest_is_unchanged_by_the_job_plan_section() {
        let unplanned = unplanned(REPO_CONFIG);
        let base = Config::parse(&unplanned).unwrap();
        assert!(base.job_plan.is_none());
        let text = format!("{unplanned}\n[job_plan]\nenabled = true\n");
        let on = Config::parse(&text).unwrap();
        assert!(on.job_plan.as_ref().is_some_and(|j| j.enabled));
        // A reading records this digest, so adding the section must not move it. Compared with the same
        // config without the section, not a pinned value, so a real config change does not break the test.
        assert_eq!(digest(&on), digest(&base));
        assert_eq!(on.reading_inputs(), base.reading_inputs());
    }

    #[test]
    fn min_free_disk_defaults_to_ten_gigabytes_and_parses_when_set() {
        let base = Config::parse(REPO_CONFIG).unwrap();
        assert!(base.disk.is_none());
        assert_eq!(base.min_free_gb(), 10);
        let set = Config::parse(&format!("{REPO_CONFIG}\n[disk]\nmin_free_gb = 3\n")).unwrap();
        assert_eq!(set.min_free_gb(), 3);
        let empty = Config::parse(&format!("{REPO_CONFIG}\n[disk]\n")).unwrap();
        assert_eq!(empty.min_free_gb(), 10);
        // A reading records this digest; the section must not move it.
        assert_eq!(set.reading_inputs(), base.reading_inputs());
        assert_eq!(digest(&set), digest(&base));
    }

    #[test]
    fn priority_caps_are_three_and_ten_and_leave_reading_inputs_alone() {
        let set = Config::parse(REPO_CONFIG).unwrap();
        let caps = set.priority_caps.expect("athena.toml sets [priority_caps]");
        assert_eq!((caps.urgent, caps.high), (3, 10));
        assert_eq!(set.priority_caps(), caps);
        // Without the table the defaults are the same, and the reading digest is the same either way.
        let start = REPO_CONFIG.find("[priority_caps]").unwrap();
        let rest = &REPO_CONFIG[start..];
        let end = rest[1..].find("\n[").map_or(rest.len(), |i| i + 1);
        let stripped = format!("{}{}", &REPO_CONFIG[..start], &rest[end..]);
        let bare = Config::parse(&stripped).unwrap();
        assert!(bare.priority_caps.is_none());
        assert_eq!(bare.priority_caps(), PriorityCaps::default());
        assert_eq!(bare.priority_caps().urgent, 3);
        assert_eq!(bare.priority_caps().high, 10);
        assert_eq!(set.reading_inputs(), bare.reading_inputs());
        assert_eq!(digest(&set), digest(&bare));
        // One key may be left out; a zero cap is refused.
        let one = Config::parse(&format!("{stripped}\n[priority_caps]\nurgent = 1\n")).unwrap();
        assert_eq!(
            (one.priority_caps().urgent, one.priority_caps().high),
            (1, 10)
        );
        for bad in ["urgent = 0", "high = 0"] {
            let text = format!("{stripped}\n[priority_caps]\n{bad}\n");
            assert!(matches!(
                Config::parse(&text),
                Err(ConfigError::PriorityCaps(_))
            ));
        }
    }

    #[test]
    fn drain_pipeline_defaults_keep_todays_behavior() {
        let base = Config::parse(REPO_CONFIG).unwrap();
        assert!(base.drain.is_none());
        let p = base.pipeline();
        assert_eq!(
            (
                p.max_in_flight,
                p.max_check_slots,
                p.read_ahead,
                p.reserve_disk_gb,
                p.max_conflict_returns,
                p.build_wait_s,
                p.build_age_promote_s,
                p.slot_max_gb
            ),
            (1, 1, 1, 10, 2, 1800, 600, 8)
        );
        let explicit = "\n[drain.pipeline]\nmax_in_flight = 1\nmax_check_slots = 1\nread_ahead = 1\n\
                        reserve_disk_gb = 10\nmax_conflict_returns = 2\nbuild_wait_s = 1800\n\
                        build_age_promote_s = 600\nslot_max_gb = 8\n";
        let parsed = Config::parse(&format!("{REPO_CONFIG}{explicit}")).unwrap();
        assert_eq!(parsed.pipeline(), base.pipeline());
        let empty = Config::parse(&format!("{REPO_CONFIG}\n[drain.pipeline]\n")).unwrap();
        assert_eq!(empty.pipeline(), base.pipeline());
    }

    #[test]
    fn the_repository_config_resolves_max_in_flight_to_one() {
        assert_eq!(
            Config::parse(REPO_CONFIG).unwrap().pipeline().max_in_flight,
            1
        );
    }

    #[test]
    fn bad_drain_pipeline_settings_are_refused_naming_the_key() {
        let too_many = format!("max_in_flight = {}", MAX_CONCURRENCY_CEILING + 1);
        let too_many_slots = format!("max_check_slots = {}", MAX_CHECK_SLOTS_CEILING + 1);
        for (line, key) in [
            ("max_in_flight = 0", "max_in_flight"),
            (too_many.as_str(), "max_in_flight"),
            ("max_check_slots = 0", "max_check_slots"),
            (too_many_slots.as_str(), "max_check_slots"),
            ("read_ahead = 0", "read_ahead"),
            ("max_conflict_returns = 0", "max_conflict_returns"),
            ("build_wait_s = 0", "build_wait_s"),
            ("build_age_promote_s = 0", "build_age_promote_s"),
            ("slot_max_gb = 0", "slot_max_gb"),
            ("surprise = 1", "surprise"),
        ] {
            let text = format!("{REPO_CONFIG}\n[drain.pipeline]\n{line}\n");
            let error = Config::parse(&text).expect_err(line).to_string();
            assert!(error.contains(key), "{line}: {error}");
        }
    }

    #[test]
    fn reading_inputs_ignore_a_non_default_drain_pipeline() {
        let base = Config::parse(REPO_CONFIG).unwrap();
        let text = format!(
            "{REPO_CONFIG}\n[drain.pipeline]\nmax_in_flight = 3\nmax_check_slots = 2\nread_ahead = 4\n\
             reserve_disk_gb = 20\nmax_conflict_returns = 5\nbuild_wait_s = 60\nbuild_age_promote_s = 30\nslot_max_gb = 3\n"
        );
        let set = Config::parse(&text).unwrap();
        assert_eq!(set.pipeline().max_in_flight, 3);
        assert_eq!(
            (
                set.pipeline().build_wait_s,
                set.pipeline().build_age_promote_s,
                set.pipeline().slot_max_gb
            ),
            (60, 30, 3)
        );
        assert_eq!(set.reading_inputs(), base.reading_inputs());
        assert_eq!(digest(&set), digest(&base));
    }

    #[test]
    fn job_plan_defaults_are_off_and_bounded() {
        let text = format!("{}\n[job_plan]\n", unplanned(REPO_CONFIG));
        let config = Config::parse(&text).unwrap();
        let plan = config.job_plan.unwrap();
        assert!(!plan.enabled);
        assert_eq!(plan.max_rounds, 3);
        assert_eq!(plan.planner_usd, 0.75);
        assert_eq!(plan.critic_usd, 0.75);
        assert_eq!(plan.planner_timeout_s, 600);
        assert_eq!(plan.critic_timeout_s, 600);
    }

    #[test]
    fn the_plan_mode_decides_which_jobs_are_planned_and_enabled_false_is_a_full_off_switch() {
        let parse = |lines: &str| {
            let text = format!("{}\n[job_plan]\n{lines}\n", unplanned(REPO_CONFIG));
            Config::parse(&text).unwrap().job_plan.unwrap()
        };
        // `all` is the default: a section that only enables planning plans every job.
        let all = parse("enabled = true");
        assert_eq!(all.mode, PlanMode::All);
        assert!(all.plans(false) && all.plans(true));
        let hard = parse("enabled = true\nmode = \"hard\"");
        assert!(hard.plans(true) && !hard.plans(false));
        // Off wins over any mode, for a hard job too.
        for mode in ["all", "hard"] {
            let off = parse(&format!("enabled = false\nmode = \"{mode}\""));
            assert!(!off.plans(true) && !off.plans(false), "{mode}");
        }
    }

    #[test]
    fn an_unknown_plan_mode_is_refused() {
        let text = format!(
            "{}\n[job_plan]\nenabled = true\nmode = \"sometimes\"\n",
            unplanned(REPO_CONFIG)
        );
        let error = Config::parse(&text).unwrap_err().to_string();
        assert!(error.contains("sometimes"), "{error}");
    }

    #[test]
    fn bad_job_plan_settings_are_refused_naming_the_field() {
        for (line, field) in [
            ("max_rounds = 0", "max_rounds"),
            ("planner_usd = 0.0", "planner_usd"),
            ("critic_usd = -1.0", "critic_usd"),
            ("planner_timeout_s = 0", "planner_timeout_s"),
            ("critic_timeout_s = 0", "critic_timeout_s"),
            ("surprise = true", "surprise"),
        ] {
            let text = format!(
                "{}\n[job_plan]\nenabled = true\n{line}\n",
                unplanned(REPO_CONFIG)
            );
            let error = Config::parse(&text).expect_err(line).to_string();
            assert!(error.contains(field), "{line}: {error}");
        }
    }

    #[test]
    fn verifier_that_can_produce_is_rejected() {
        // M9 (blocks): a configuration letting one model produce and verify is rejected.
        let mut config = Config::parse(REPO_CONFIG).unwrap();
        let verifier = config.models.verifier.clone();
        config.models.producer_allowed.push(verifier);
        assert!(matches!(
            config.validate(),
            Err(ConfigError::VerifierCanProduce(_))
        ));
    }

    /// REPO_CONFIG with each `(from, to)` replaced once; panics if a pattern misses, so a test cannot pass
    /// because its edit did nothing.
    fn edited(edits: &[(&str, &str)]) -> String {
        let mut text = REPO_CONFIG.to_string();
        for (from, to) in edits {
            assert!(
                text.contains(from),
                "athena.toml no longer contains {from:?}"
            );
            text = text.replacen(from, to, 1);
        }
        assert_ne!(text, REPO_CONFIG, "the edit changed nothing");
        text
    }

    fn family_refused(text: &str, family: &str) {
        let error = Config::parse(text).expect_err("a config missing a family is refused");
        assert!(
            matches!(&error, ConfigError::ModelFamily(f) if *f == family),
            "{error:?}"
        );
        let message = error.to_string();
        assert!(message.contains(family), "{message}");
        assert!(message.contains("every athena.toml"), "{message}");
    }

    #[test]
    fn roles_without_haiku_are_refused() {
        let text = edited(&[(
            r#"producer_allowed = ["claude-haiku-5-5", "claude-sonnet-5-5"]"#,
            r#"producer_allowed = ["claude-sonnet-5-5"]"#,
        )]);
        family_refused(&text, "haiku");
    }

    #[test]
    fn roles_without_sonnet_are_refused() {
        let text = edited(&[
            (
                "reader = \"claude-sonnet-5-5\"",
                "reader = \"claude-haiku-5-5\"",
            ),
            (
                "producer_default = \"claude-sonnet-5-5\"",
                "producer_default = \"claude-haiku-5-5\"",
            ),
            (
                r#"producer_allowed = ["claude-haiku-5-5", "claude-sonnet-5-5"]"#,
                r#"producer_allowed = ["claude-haiku-5-5"]"#,
            ),
            (
                "hard_producer_model = \"claude-sonnet-5-5\"",
                "hard_producer_model = \"claude-haiku-5-5\"",
            ),
        ]);
        family_refused(&text, "sonnet");
    }

    #[test]
    fn roles_without_opus_are_refused() {
        // The verifier moves outside producer_allowed, so VerifierCanProduce cannot fire first.
        let text = edited(&[(
            "verifier = \"claude-opus-5-5\"",
            "verifier = \"claude-other-5-5\"",
        )]);
        family_refused(&text, "opus");
    }

    #[test]
    fn roles_with_all_three_families_load_and_case_does_not_matter() {
        assert!(Config::parse(REPO_CONFIG).is_ok());
        let upper = edited(&[(
            "verifier = \"claude-opus-5-5\"",
            "verifier = \"Claude-Opus-6-0\"",
        )]);
        assert!(Config::parse(&upper).is_ok());
    }

    #[test]
    fn the_display_names_table_does_not_satisfy_the_family_check() {
        // `[models.names]` still lists all three families; the check reads the roles only.
        let text = edited(&[(
            "verifier = \"claude-opus-5-5\"",
            "verifier = \"claude-other-5-5\"",
        )]);
        assert!(text.contains("\"claude-opus-5-5\" = \"Claude Opus 5.5\""));
        family_refused(&text, "opus");
    }

    #[test]
    fn default_configuration_loads() {
        // M9 (allows): the default configuration, whose verifier is outside the producer set, loads.
        assert!(Config::parse(REPO_CONFIG).is_ok());
    }

    #[test]
    fn the_repository_config_sets_the_ci_wait_bound_at_least_to_the_default() {
        let config = Config::parse(REPO_CONFIG).unwrap();
        assert!(config.budget.ci_wait_s >= DEFAULT_CI_WAIT_S);
        assert!(REPO_CONFIG.contains(&format!("\nci_wait_s = {}\n", config.budget.ci_wait_s)));
    }

    #[test]
    fn a_budget_without_ci_wait_s_loads_with_the_default_and_a_set_value_is_kept() {
        let design = design_repo();
        let without = design.replacen("ci_wait_s = 1500\n", "", 1);
        assert!(!without.contains("ci_wait_s"));
        let config = Config::parse(&without).unwrap();
        assert_eq!(config.budget.ci_wait_s, DEFAULT_CI_WAIT_S);
        assert_eq!(DEFAULT_CI_WAIT_S, 1500);
        let other = design.replacen("ci_wait_s = 1500", "ci_wait_s = 60", 1);
        assert_eq!(Config::parse(&other).unwrap().budget.ci_wait_s, 60);
    }

    #[test]
    fn skip_when_only_is_set_on_fmt_and_clippy_only() {
        // M31 (allows): the repository skips fmt and clippy for prose; the test check never skips.
        let config = Config::parse(REPO_CONFIG).unwrap();
        let change = config.capability("change").unwrap();
        let skip = |name: &str| {
            change
                .checks
                .iter()
                .find(|c| c.name == name)
                .unwrap()
                .skip_when_only
                .clone()
        };
        let prose = Some(vec!["docs/".to_string(), "*.md".to_string()]);
        assert_eq!(skip("fmt"), prose);
        assert_eq!(skip("clippy"), prose);
        assert_eq!(skip("test"), None);
    }

    #[test]
    fn skip_when_only_is_optional_and_parsed_when_present() {
        // M31 (blocks nothing): a key on a check that has none is parsed into its patterns.
        let text = REPO_CONFIG.replacen(
            "[[capabilities.change.checks]]\nname = \"test\"\n",
            "[[capabilities.change.checks]]\nname = \"test\"\nskip_when_only = [\"docs/\", \"*.json\"]\n",
            1,
        );
        let config = Config::parse(&text).unwrap();
        let test = config
            .capability("change")
            .unwrap()
            .checks
            .iter()
            .find(|c| c.name == "test")
            .unwrap();
        assert_eq!(
            test.skip_when_only,
            Some(vec!["docs/".to_string(), "*.json".to_string()])
        );
    }

    #[test]
    fn sccache_pin_is_optional_and_holds_only_a_version() {
        const PIN: &str = "[tools.sccache]\nversion = \"0.10.0\"\n";
        // athena.toml pins none (D84), so no sccache is configured.
        assert!(!REPO_CONFIG.contains("[tools.sccache]"));
        assert_eq!(Config::parse(REPO_CONFIG).unwrap().tools.sccache, None);
        // The table is still accepted, and the version is read.
        let text = format!("{REPO_CONFIG}\n{PIN}");
        assert_eq!(
            Config::parse(&text).unwrap().tools.sccache,
            Some(CratePin {
                version: "0.10.0".into()
            })
        );
        // A digest table is not part of the pin.
        let text = format!("{REPO_CONFIG}\n{PIN}sha256 = {{}}\n");
        assert!(matches!(Config::parse(&text), Err(ConfigError::Parse(_))));
    }

    #[test]
    fn neither_env_wires_a_compiler_cache() {
        let config = Config::parse(REPO_CONFIG).unwrap();
        for id in ["change", "study"] {
            let env = &config.capabilities[id].env;
            for key in ["RUSTC_WRAPPER", "SCCACHE_DIR", "CARGO_INCREMENTAL"] {
                assert!(!env.contains_key(key), "{id} sets {key}");
            }
            assert_eq!(env["CARGO_TARGET_DIR"], "{job_dir}/target/{side}");
            assert_eq!(env["CARGO_TERM_COLOR"], "never");
        }
    }

    #[test]
    fn rest_merge_is_off_unless_the_config_turns_it_on() {
        // The default is tested on a config with no landing table: everything before it in athena.toml.
        let (stripped, _) = REPO_CONFIG
            .split_once("[landing]")
            .expect("athena.toml has a landing table");
        assert!(!stripped.contains("merge_via_rest"));
        assert!(!Config::parse(stripped).unwrap().landing.merge_via_rest);
        let on = format!("{stripped}\n[landing]\nmerge_via_rest = true\n");
        assert!(Config::parse(&on).unwrap().landing.merge_via_rest);
        let empty = format!("{stripped}\n[landing]\n");
        assert!(!Config::parse(&empty).unwrap().landing.merge_via_rest);
        // This repository turns the merge on.
        assert!(Config::parse(REPO_CONFIG).unwrap().landing.merge_via_rest);
    }

    #[test]
    fn unknown_keys_are_rejected() {
        let text = format!("{REPO_CONFIG}\n[surprise]\nkey = 1\n");
        assert!(matches!(Config::parse(&text), Err(ConfigError::Parse(_))));
        let text = REPO_CONFIG.replacen("[parallel]\n", "[parallel]\nsurprise = 1\n", 1);
        assert!(matches!(Config::parse(&text), Err(ConfigError::Parse(_))));
    }

    #[test]
    fn the_real_athena_toml_parses_with_its_parallel_section() {
        // The schema field and the athena.toml section must agree: this reads the file the repository ships.
        assert!(
            REPO_CONFIG.contains("\n[parallel]\n"),
            "athena.toml has a [parallel] section"
        );
        let config = Config::parse(REPO_CONFIG).expect("athena.toml parses under Config");
        assert!((1..=MAX_CONCURRENCY_CEILING).contains(&config.parallel.max_concurrency));
    }

    #[test]
    fn without_a_parallel_section_the_drain_is_serial() {
        let (stripped, _) = REPO_CONFIG
            .split_once("[parallel]")
            .expect("athena.toml has a parallel table");
        let config = Config::parse(stripped).expect("a config without [parallel] parses");
        assert_eq!(config.parallel.max_concurrency, 1);
        let empty = format!("{stripped}\n[parallel]\n");
        assert_eq!(Config::parse(&empty).unwrap().parallel.max_concurrency, 1);
    }

    #[test]
    fn max_concurrency_must_lie_between_one_and_the_ceiling() {
        let (stripped, _) = REPO_CONFIG.split_once("[parallel]").unwrap();
        let with =
            |n: u32| Config::parse(&format!("{stripped}\n[parallel]\nmax_concurrency = {n}\n"));
        assert_eq!(
            with(MAX_CONCURRENCY_CEILING)
                .unwrap()
                .parallel
                .max_concurrency,
            MAX_CONCURRENCY_CEILING
        );
        assert_eq!(MAX_CONCURRENCY_CEILING, 16);
        assert_eq!(with(16).unwrap().parallel.max_concurrency, 16);
        let refused = with(17).unwrap_err().to_string();
        assert!(refused.contains("1 to 16"), "{refused}");
        assert!(matches!(with(0), Err(ConfigError::Parallel(0))));
        assert!(matches!(
            with(MAX_CONCURRENCY_CEILING + 1),
            Err(ConfigError::Parallel(_))
        ));
    }

    #[test]
    fn email_allow_list_matches_by_kind() {
        let config = Config::parse(REPO_CONFIG).unwrap();
        let allow =
            |local: &str, domain: &str| config.personal_data.allows(&format!("{local}@{domain}"));
        assert!(allow("noreply", "anthropic.com"));
        assert!(allow("someone", "example.org"));
        assert!(allow("snapshot", "noreply.invalid"));
        assert!(!allow("someone", "sub.example.org"));
        assert!(!allow("jane", "corp.com"));
        assert!(!allow("noreply.jane", "corp.com"));
    }

    #[test]
    fn test_checks_are_marked() {
        let config = Config::parse(REPO_CONFIG).unwrap();
        let checks = &config.capability("change").unwrap().checks;
        assert!(
            checks
                .iter()
                .any(|c| c.name == "test" && c.kind == CheckKind::Test)
        );
        assert!(
            checks
                .iter()
                .any(|c| c.name == "fmt" && c.kind == CheckKind::Command)
        );
    }

    #[test]
    fn cutover_job_is_optional_and_the_repo_config_names_the_cutover_job() {
        let config = Config::parse(REPO_CONFIG).unwrap();
        assert_eq!(
            config.history.cutover_job.as_deref(),
            Some("20261025-001232-vesh")
        );
        let without = REPO_CONFIG
            .lines()
            .filter(|l| !l.starts_with("cutover_job = "))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(without.len() < REPO_CONFIG.len(), "the line was removed");
        assert_eq!(Config::parse(&without).unwrap().history.cutover_job, None);
    }

    #[test]
    fn history_exemptions_must_be_full_commit_ids() {
        // N1 of acceptance verification 2: an exemption names one commit, in full, never a prefix.
        let with = |entries: &str| {
            let text = REPO_CONFIG
                .lines()
                .map(|l| {
                    if l.starts_with("exempt = ") {
                        format!("exempt = [{entries}]")
                    } else {
                        l.to_string()
                    }
                })
                .collect::<Vec<_>>()
                .join("\n");
            Config::parse(&text)
        };
        for bad in [
            "\"0\"",
            "\"49c6ac1\"",
            "\"\"",
            "\"49C6AC1524677B8091081115FB5D410ED6D2B2EA\"",
            "\"49c6ac1524677b8091081115fb5d410ed6d2b2eaz\"",
        ] {
            assert!(
                matches!(with(bad), Err(ConfigError::Exempt(_))),
                "{bad} must be refused"
            );
        }
        assert!(with("\"49c6ac1524677b8091081115fb5d410ed6d2b2ea\"").is_ok());
        assert!(
            with(&format!("\"{}\"", "ab".repeat(32))).is_ok(),
            "SHA-256 ids"
        );
        assert!(with("").is_ok(), "no exemptions at all");
    }
}
