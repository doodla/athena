# Job 20261216-121048-gg00: Do not run jobs that touch the same governed files side by side

## Request (verbatim)

> Priority: high
> 
> Parallel change jobs keep going stale after passing when a sibling lands governed content first; by design nothing retries them
> 
> A person approved this proposal from the steward role. Carry the work out as an ordinary change.
> Everything the proposal cites is copied below; nothing here points at a file you cannot open.
> 
> Proposal: 20261108-164503-mp0e (key concurrent-jobs-on-same-governed-files-go-stale-spend-lost), queued at 2026-11-08T16:45:03.239212966Z by the steward role.
> Rung of the requirements ladder: design-decisions.
> 
> ## Source
> 
> path records/failure-classes/2026-11/20261108-151816-2cd4.json
> ```
> {
>   "schema": "athena.failure-class/1",
>   "id": "20261108-151816-2cd4",
>   "at": "2026-11-08T15:18:16.91255509Z",
>   "name": "concurrent-jobs-on-same-governed-files-go-stale-spend-lost",
>   "description": "Jobs that edit the same governed files run in parallel, the first to land makes the others stale against the new main, and Athena neither serializes them nor rebases and re-verifies the stale change, so their spend is lost.",
>   "status": "proposed",
>   "proposed_by": "20261108-151802-8q0g"
> }
> ```
> 
> ## Evidence
> 
> ### 1. job 20261108-142640-egnb
> Request:
> ```
> try again on 20261027-044511-kktq
> ```
> Read as: Add pinned-versions and explicit-tool-paths defaults for the reader (config). Retry of job 20261027-044511-kktq. Add two [[default]] entries to defaults.toml, each with its whole rule in the first sentence (the only part reader render() shows), and raise the reader budget by the smallest round amount instead of splitting or trimming existing defaults. The audience is the reader step, which should stop asking about version pins and tool paths or silent fallback.
> Outcome: stale. governed content changed on the branch since dispatch (first by bb19a7f4bb15 "Block verifier-prompt edits that contradict verdict rules in verify.rs"); nothing landed, and that change is untouched
> 
> 
> ### 2. job 20261108-110309-qbwe
> Request:
> ```
> try again on 20261026-193430-avnq
> ```
> Read as: Move status rendering out of display.rs and repoint source-reading test (code). Retry of job 20261026-193430-avnq: move the status-rendering group from crates/athena-cli/src/display.rs into display/status_view.rs (re-exported, bodies verbatim) to get under the 1500-line/5-landing limit, and also repoint the athena-core test that reads display.rs's source text, which broke last time. Audience: the code-health gate and maintainers; no behavior change.
> Outcome: stale. governed content changed on the branch since dispatch (first by cbc402477001 "Require snapshot-checkable criteria in briefs and structure-pass §5"); nothing landed, and that change is untouched
> 
> 
> ### 3. job 20261108-063602-h7je
> Request:
> ```
> try again on 20261026-144234-bz4e
> ```
> Read as: Split drain.rs into child modules to get under 1500 production lines (code). Retry of job 20261026-144234-bz4e: the earlier request's 1798-line figure was stale; drain.rs now has about 4585 production lines (first test module at line 4586). Split it into several child modules (lifecycle, real_steps, lander, engine) so drain.rs ends under 1500 production lines, with no behavior change. Audience: the code-health gate and maintainers.
> Outcome: stale. governed content changed on the branch since dispatch (first by 4bd944f5a33e "Add deterministic design-surface inventory, diff and record"); nothing landed, and that change is untouched
> 
> 
> ### 4. job 20261107-224504-k8mh
> Request:
> ```
> try again on 20261105-234147-88tw
> ```
> Read as: Add bug-evidence default and enforce root-cause criterion on bug (code). Retry of job 20261105-234147-88tw (dispatched, never verified, no findings, no candidate files): add a "bug-evidence" default to defaults.toml for bug, wrong-output and regression requests, and make build_reading add a criterion that the change names the root cause, shows it from readable data and shows why the symptom follows, before any fix. Audience: the verifier who rejects data-less root-cause claims at the final verdict. The whole prior scope is kept.
> Outcome: stale. governed content changed on the branch since dispatch (first by d6f8678cf9a4 "Fix the stand-in drain race in the drain pid-file stop test"); nothing landed, and that change is untouched
> 
> 
> ### 5. job 20261106-081018-0j4b
> Request:
> ```
> 
> Fix the root cause of a repeated failure: The check result stores the tail of the CI log, and the tail is post-job cleanup text. The failing t
> 
> The same cause has produced failures in more than one job. Find the cause where it originates and fix it there, so the whole class is prevented; do not work around one instance.
> 
> Failure class: failed-check-output-is-ci-noise-cause-of-test-failure-invisible (20261106-042835-rxkn)
> Cause: The check result stores the tail of the CI log, and the tail is post-job cleanup text. The failing test's output is cut off, so the record cannot be used to diagnose anything. Nothing extracts failing test names from the test runner, and th...
> Seen 2 time(s) in 2 jobs. The introspections that record it:
> Introspection 20261106-042824-j07h (job 20261106-022423-vdtn); prevention it proposed: When the test check fails, Athena should capture and store the failing test names and assertion output from the test runner itself (for example the `failures:` section of cargo test), not the tail of the CI log. If no test name can be extra...
> Introspection 20261106-081000-96mr (job 20261106-045349-f6x6); prevention it proposed: When a test check fails, Athena should save the failing section of the log rather than its tail. That means the lines from "test result", "FAILED", "failures:" and "panicked at", with the test names and assertion messages. The save should a...
> 
> 
> ```
> Read as: Keep the failing section of a CI log, not its cleanup tail (code). Root cause: `detail_from_job_logs` (crates/athena-core/src/gh/client.rs) tails the whole CI job log, which ends in runner post-job cleanup, and when no test name is parsed (e.g. a shard that did not finish, or an xtask test) the stored `output_tail` is only that noise. Fix it there: cut the post-job cleanup block before tailing and, when the tail has no failure evidence, keep the failure lines (`test result`, `FAILED`, `failures:`, `panicked at`) instead. This addresses jobs 20261106-022423-vdtn and 20261106-045349-f6x6 only as the evidence of the class; their candidate changes (config ceiling, mirrored_sources) are dropped.
> Outcome: stale. governed content changed on the branch since dispatch (first by e49abd98ebd1 "Add shared child-process script writer; use it in all stand-in tests"); nothing landed, and that change is untouched
> 
> 
> ### 6. job 20261106-042815-ntc7
> Request:
> ```
> try again on 20261102-223344-sqs9
> ```
> Read as: Amend D152 to match the widened ontology claim-check scan scope (docs). Retry of job 20261102-223344-sqs9. Its code (scanned_files now scans BRIEF.md, README.md and docs/*.md) is kept, and the rejection finding is fixed: decision D152 still says the check scans only BRIEF.md and the term's file sources. The audience is the verifier and the next producer.
> Outcome: stale. governed content changed on the branch since dispatch (first by dd76838c7c0f "Raise drain max_concurrency ceiling from 8 to 16"); nothing landed, and that change is untouched
> 
> 
> ### 7. job 20261106-030952-0f7a
> Request:
> ```
> try again on 20261106-002344-jn5t
> ```
> Read as: Retry: producer cargo build/test/clippy/check take a build slot (code). Retry of job 20261106-002344-jn5t (build step 4): an `athena`-linked `cargo` wrapper first on the producer PATH holds a build slot for build, test, clippy and check, finding the subcommand after global flags via the policy's shared list. Fixes the prior failure by registering the new test file in xtask/shard-timings.txt and adding the fmt/metadata no-slot test; audience is the maintainer and verifier.
> Outcome: stale. governed content changed on the branch since dispatch (first by 290f31101ef0 "Link decisions to governed code and check reversals before verification"); nothing landed, and that change is untouched
> 
> 
> ### 8. path records/interventions/2026-11/20261108-151750-mvmd.json
> ```
> {
>   "schema": "athena.intervention/1",
>   "id": "20261108-151750-mvmd",
>   "at": "2026-11-08T15:17:50.458749364Z",
>   "what": "Observation: five jobs on 7-8 Nov finished their work and then went stale, because another job running at the same time landed a change to governed files first (latest: the retry of the two new defaults.toml entries, after the verifier-rule landing). Each stale job's spend is lost unless retried, and two jobs that both edit governed files keep being run side by side.",
>   "why": "Repeated pattern in the drain log; reporting it so Athena's own loop can decide whether to serialize jobs that touch governed files, or re-check and land a stale change on top of the new base. Not fixing it by hand.",
>   "class_of_work": "other",
>   "category": "other",
>   "job": null,
>   "source": "user",
>   "with_staged_changes": false
> }
> ```
> 
> ### 9. path records/introspections/2026-11/20261108-151802-8q0g.json
> ```
> {
>   "schema": "athena.introspection/1",
>   "id": "20261108-151802-8q0g",
>   "at": "2026-11-08T15:18:02.837612061Z",
>   "trigger": "intervention",
>   "job": null,
>   "intervention": "20261108-151750-mvmd",
>   "class_of_work": "other",
>   "category": "other",
>   "what_happened": "The the person running Athena reported a pattern from the drain log on 7-8 Nov. Five jobs finished their work but went stale because another job running at the same time landed a change to governed files first. The latest was the retry of the two new defaults.toml entries, which went stale after the verifier-rule landing. The spend on each stale job is lost unless it is retried. Jobs that edit governed files keep being run side by side. The the person running Athena did not fix it by hand. They reported it so Athena's own loop can decide between serializing such jobs and re-checking a stale change on top of the new base.",
>   "failure_class": "20261108-151816-2cd4",
>   "new_class": true,
>   "earlier_cases": [],
>   "decisions_matched": [],
>   "cause": "The planner groups jobs for parallel running by dependency only. It does not look at which files each job will change, so two jobs that touch governed files are treated as independent. Staleness is only found when a job tries to land. Athena has no path to carry verified work onto a new base, so a stale job can only be retried in full. Work that finished and passed is therefore thrown away because of an ordering problem, not because of any fault in the work.",
>   "prevention_kind": "design-change",
>   "prevention": "Two protections together would prevent the whole class. First, the plan should compare the expected file sets of jobs. Jobs that touch the same governed files should not start together, and drain should run them in sequence. Second, when a finished job is stale against the new main and the files that changed under it do not overlap its own diff, Athena should move the work onto the new base and re-run only the checks and verifier. It should then land it, instead of discarding the spend. If the files do overlap, Athena should retry from the new base automatically, with the original request kept.",
>   "proposed_request": "Stop finished jobs from going stale when jobs that edit governed files run at the same time. Outcome: (1) When drain picks jobs to run together, it does not start two jobs whose expected changed files include the same governed file. Instead it runs them one after the other. Expected files come from the plan or reading deliverables. (2) When a verified job is found stale because main moved, Athena moves its change onto the new main. If the files changed on main do not overlap the job's own changes, it re-runs the checks and verifier on the new base and lands it without a full retry. If they overlap, it queues one retry from the new base that keeps the original request, and shows that retry in the queue. Acceptance: a test with two jobs that both edit a governed file shows they never run together at max_concurrency > 1 and that the serial path (max_concurrency = 1) behaves the same. A second test with a stale job and a non-overlapping main change shows it lands after re-verification with no new producer run. A third test with an overlapping change shows exactly one retry queued with the original goal. Test on a realistic branch history, not a hand-built one. Keep the existing parallel and serial landing paths working.",
>   "evidence": {
>     "model": "claude-sonnet-5-5",
>     "cost_usd": 0.1031422,
>     "input_tokens": 2,
>     "output_tokens": 1214
>   },
>   "status": "recorded",
>   "failure": null,
>   "flags": [],
>   "dropped_ids": [],
>   "from_jev": false
> }
> ```
> 
> ### 10. path docs/design/parallel-jobs.md
> ```
> # Running independent jobs in parallel
> 
> **Status:** proposed, revised after review 1 (`docs/design/reviews/parallel-jobs-review-1.md`, findings F1-F8)
> and again after review 2 (`docs/design/reviews/parallel-jobs-review-2.md`, findings N1-N6); review of this
> revision pending. Design only: no code is built by this document. Every finding is answered in the text; the
> tables map each one to its section. The revision does not mark itself accepted.
> 
> **First slice built: a bounded parallel drain.** `athena drain` now runs the independent items of one plan group
> at the same time, up to `[parallel] max_concurrency` in `athena.toml` (default 1, which is the old serial drain;
> the schema allows 1 to 16, `MAX_CONCURRENCY_CEILING` in `crates/athena-data/src/config.rs`). What it is, and is
> not, as built **(read, `crates/athena-cli/src/drain.rs`)**:
> 
>   The reading, the run and the verification of a job overlap; the plan groups already guarantee no dependency
>   and disjoint touched paths between the items that run together. A group starts when the group before it is
>   done, so a dependent item starts only after the item it needs has finished.
>   held against the budget while it is in flight, so jobs side by side cannot overspend it; with a bound of 1
>   nothing is held across jobs and the counting is unchanged.
>   no further one. A refused item is only reported. A stop request (`athena drain-stop`) is read before every job
>   and starts no further job.
>   (`crates/athena-core/src/jev.rs`, `gh.rs`), and `RealSteps` holds `Sync` UI and lander references. The test
>   doubles in `jev.rs` moved from `RefCell` to a mutex for the same reason.
>   section 5.1, and the `--pr` phase of sections 7 and 8, including the landing queue. Parallel landing is not
>   attempted: landings are serialized instead.
> 
> | Finding | Answered in |
> |---|---|
> | F1 disjoint jobs do not land through local replay | sections 7, 8, 10 (build order) and question 2 in section 11 |
> | F2 threads are not shown to be safe | section 4 (processes by default), section 5.1 |
> | F3 shared append-only files collide | section 9 |
> | F4 duplicate job refs | section 6.1, section 5.3 |
> | F5 kill switch before the job lock | section 5.1 |
> | F6 worst-case spend | section 5.2 |
> | F7 line references | section 3 (references after native landing) |
> | F8 `reread` in the multi-job path | section 6.2 |
> | N1 launcher queue does not match local landing | sections 7 (point 2), 8 (point 2) |
> | N2 rules 1 and 2 conflict with current job writing | section 9 |
> | N3 telling `locked`, `refused`, `error`, `reread` apart | sections 4.2, 5.3, 6.2 |
> | N4 exit code of an open pull request | section 6.3 |
> | N5 `--all` buys work expected to go stale | sections 6.1, 7 |
> | N6 field holding declared paths | section 9 (rule 3) |
> 
> Claims are marked **(read)** when taken from the file named beside them, and **(design)** when they are
> proposals. Numbers marked **estimate** were not measured. No command was run to reproduce any behavior; every
> **(read)** claim comes from reading source at the commit this revision was written on. Paths in this document
> are relative to the repository root.
> 
> ## 1. The problem
> 
> `athena go <job>` runs exactly one job and returns when it ends **(read, `Command::Go` and `go_and_report` in
> `crates/athena-cli/src/main.rs`; `Athena::go` in `crates/athena-core/src/run.rs` line 110)**. A user with
> several proposed jobs must start each one by hand and wait. Producer and verifier runs are the slow part of a
> job (agent invocations with their own timeouts, `budget.producer_timeout_s` and `budget.verifier_timeout_s`)
> **(read, `run.rs`)**; they spend wall-clock time without using the machine. Jobs could overlap those phases,
> and today they cannot. That is the bottleneck the request names.
> 
> The request, verbatim: "Run independent jobs in parallel: today it is one job at a time and that is the
> bottleneck."
> 
> **What review 1 changed about the promise.** The first version said disjoint change jobs would mostly land. They
> do not: after one job lands governed content, a sibling from the same base is stale, even if its files are
> disjoint (section 7). The gain this design promises is therefore the **overlap of the slow produce and verify
> phases**, plus a landing path that does not fight over one branch. It does not promise that N change jobs from
> one base all land.
> 
> ## 2. Requirements
> 
> | # | Requirement |
> |---|---|
> | P1 | One command starts several jobs and runs them at the same time, up to a bound. |
> | P2 | The kill switch and each job's budgets apply to every parallel job exactly as they do to a single job. |
> | P3 | One job's failure, or a lock conflict on one job, never aborts the others. |
> | P4 | `athena go <one job>` behaves as it does today, including its output and exit codes. |
> | P5 | Two jobs that conflict never merge silently: the later one ends stale or blocked. |
> | P6 | Nothing that the existing gate guarantees (verified before landed, prediction before outcome) is weakened. |
> | P7 | Each parallel job lands through its own pull request (section 8). |
> | P8 | Shared append-only files (`CHANGELOG.md`, `docs/decisions.md`, `README.md`) do not collide (section 9). |
> 
> ## 3. What exists today
> 
>   and returns `None` if another holder has
> [clipped: 36480 more characters]
> ```
> 
> ### 11. path crates/athena-core/src/run/mod.rs
> ```
> //! `athena go`: dispatch, produce, verify independently, and land (design §2.3, §3.4, §7).
> 
> use crate::admission::{AdmissionInput, Changed, admit, is_governance, plan_findings};
> use crate::capability::{Capability, ChangeList, JobConfig};
> use crate::chain::latest_landed_job;
> use crate::checks::{CheckContext, run_check};
> use crate::commits::{NewFile, Refusal, message};
> use crate::invocation::InvocationFacts;
> use crate::land::{Dispatched, Plan, plan};
> use crate::pin::{is_full_sha, mount};
> use crate::reading::{
>     BinaryChecker, NO_HISTORY_REASON, Proposal, ReadingChecker, ReplayCheckers, ReplayRun,
>     ReserveStage, SCOPE_REASON_PREFIX, TreeRetrySeed, planning_resume_seed, replay, replay_cases,
>     replay_declaration_of, replay_limit_percent, resumable_job, retried_job, retry_findings,
>     same_scope, touches_reading_rules, tree_retry_seed,
> };
> use crate::scoring::{self, Happened, score, totals};
> use crate::state::{NoStages, ResumeMark, ResumeStage, Stage, StageSink};
> use crate::store::{JobRecords, JobState, Records};
> use crate::verify::{
>     MAP_PATH, VerdictInputs, Verified, VerifierFailure, judge_with_tree, mark_pre_existing,
>     verified,
> };
> use crate::{Athena, Ui};
> use anyhow::{Context, Result, bail};
> use athena_agent::env::{EnvSpec, Side};
> use athena_agent::policy::Policy;
> use athena_context::briefs::{
>     AcceptedReading, CandidateView, CheckResultView, CheckView, CriticInputs, DeliverableFact,
>     EarlierRound, PlanRevision, PlannerInputs, ProducerInputs, REPLAY_BRIEF_MAX_LISTED, ReplayView,
>     RetryFindings, RetrySeed, VerifierInputs, VerifierPlan, class_summaries, critic_brief,
>     evidence_placeholder, planner_brief, producer_brief_with_evidence,
>     producer_prompt_with_governing, producer_prompt_with_plan, render_plan_section,
>     verifier_brief_with_evidence,
> };
> use athena_context::outputs::{
>     CriticOutput, CritiqueVerdictOutput, DeliverableActionOutput, DependentKindOutput, PlanOutput,
>     ProducerOutput, SeverityOutput, VerdictOutput, critic_schema, plan_schema, producer_schema,
>     verdict_schema,
> };
> use athena_context::{
>     CONTRACT, CRITIC_FRAME, Component, PLANNER_FRAME, PRODUCER_FRAME, VERIFIER_FRAME, compose,
> };
> use athena_data::records::{
>     AcceptedBy, AnyRecord, Baseline, Build, Candidate, Caps, ChangeEntry, ChangeStatus, CheckRun,
>     CriterionKind, Critique, CritiqueVerdict, DeliverableAction, Demonstration, DependentKind,
>     Finding, FindingSource, Invocation, InvocationOutcome, Job, JobKind, JobPlan, NoChange,
>     Outcome, OutcomeState, Owner, PinnedRepo, PlanDecision, PlanDependent, PlanFile, PlanRisk,
>     PolicyViolation, ProducerReport, Reading, RejectedOption, Replay, ReportedCheck,
>     ReportedCriterion, Role, Score, Severity, Totals, Verdict, Verification,
> };
> use athena_data::{JobId, sha256_hex};
> use athena_gate::redact::Redactor;
> use athena_git::MergeReport;
> use athena_git::attrs::fingerprint;
> use athena_git::index::{IndexEdit, TempIndex};
> use athena_git::snapshot::{Snapshot, SnapshotRepo};
> use std::collections::BTreeSet;
> use std::path::PathBuf;
> use std::sync::atomic::{AtomicU64, Ordering};
> use std::time::{Duration, Instant};
> 
> mod candidate;
> mod checks;
> mod close;
> mod format;
> mod pin;
> mod planning;
> mod producer;
> mod records_criteria;
> mod send_back;
> mod verification;
> 
> use candidate::Admitted;
> use checks::{LoopWork, SnapExec, baseline_for};
> use producer::{Flow, Reported};
> use records_criteria::{RecordsLoop, RecordsRun, append_records_problems};
> use verification::Checked;
> 
> /// The seam that lets another crate's tests choose the program a planned demonstration runs; see
> /// `checks::demo_seam`. Only a `test-support` build has it.
> #[cfg(feature = "test-support")]
> pub use checks::demo_seam::{Guard as DemoRunnerGuard, install as install_demo_runner};
> pub use close::{build_text, closing_subject};
> /// The seam that lets another crate's tests choose the program a real-records run starts; see
> /// `records_criteria::argv_seam`. Only a `test-support` build has it.
> #[cfg(feature = "test-support")]
> pub use records_criteria::argv_seam::{
>     Guard as RecordsRunnerGuard, install as install_records_runner,
> };
> pub(crate) use send_back::{
>     CheckFailure, append_check_failures, append_mirror_drift, append_missing_changelog,
>     left_to_athena, send_back_text, send_back_text_full, send_back_text_scoped,
>     send_back_text_with_replay, unmet_criteria,
> };
> 
> /// How `go` ended.
> #[derive(Debug, Clone)]
> pub enum GoResult {
>     /// Athena read the request, and the reading needs accepting: a queued request read for the first
>     /// time, or a reading made again because the configuration changed since it.
>     ///
>     /// A reading stays valid across a configuration change unless the change bears on a reading: it is
>     /// judged by [`athena_data::config::Config::reading_inputs`] (every `athena.toml` setting but
>     /// `[parallel]` and `[landing]`, compared as parsed values) and by the bytes of `defaults.toml`
>     /// (D38). When a relevant change forces a new reading, a caller that accepts by flag
>     /// ([`AcceptedBy::Flag`], which `athena drain` uses) accepts it at once and runs the job if it has the
>     /// same scope as the reading it replaces ([`crate::reading::same_scope`]: capability, class of work
>     /// and deliverable paths and actions). A reading whose scope changed is returned here for the user to
>     /// accept, as is any reread for [`AcceptedBy::User`].
>     Reread(Box<Proposal>),
>     /// The job reached a terminal state, or `blocked`.
>     Finished(Box<Finished>),
> }
> 
> /// A job that reached a terminal state (or `blocked`).
> #[derive(Debug, Clone)]
> pub struct Finished {
>     pub job: JobId,
>     pub state: OutcomeState,
>     pub reason: String,
>     pub reading: Reading,
>     pub prediction_commit: Option<String>,
>     pub closing_commit: String,
>     pub landed_commit: Option<String>,
>     pub totals: Option<Totals>,
>     pub score: Option<Score>,
>     pub verification: Option<Verification>,
> }
> 
> /// Everything a dispatched job accumulates before its closing commit.
> struc
> [clipped: 117053 more characters]
> ```
> 
> Acceptance:
> - The root cause is named in the change description and fixed where it originates, not at one instance
> - A test fails without the change and passes with it, for the cause and not only for one job
> - fmt, clippy and test pass
> - It runs in one process with one thread per worker; it is not the process-per-job launcher of sections 4 and 5.
> - Landing (the `--pr` path) and the audience rating stay one at a time, behind one lock. A model call's cap is
> - The first reason to stop ends the run. A failed item (two failures) stops no job already in flight, and starts
> - A worker that panics is not isolated: the drain ends with that panic once the other workers finish.
> - To share the Athena handle between workers, `jev::Evaluate` and `gh::HttpPost` are now `Send + Sync`
> - **Not built:** multi-job `athena go` (sections 5 and 6), per-job processes, the lock and kill-switch changes of
> - **Job lock.** `StateDir::try_lock_job` takes an exclusive file lock on `jobs/<id>/job.lock` without waiting
> 
> Files: crates/

## Reading (accepted by the user)

Reads proposal 20261108-164503-mp0e as: when `athena drain` picks jobs to run together at max_concurrency > 1, it must not start two jobs whose expected changed files share a governed file, so it runs them in sequence instead of leaving the second to go stale. Rebasing a stale verified job onto the new main is split off as a follow-up. The audience is the maintainer, who reads the drain log and the new tests.

Assumptions:
- Goal and audience: stop spend being lost to staleness among parallel drain jobs; the maintainer and verifier judge it. Source: proposal evidence items 1-9 (the intervention 20261108-151750-mvmd and the introspection 20261108-151802-8q0g).
- Reading choice: the introspection's proposed request has two halves, (1) serialize jobs with overlapping governed files and (2) rebase a stale verified job and re-run only checks and verifier. I deliver (1) as the focused change, because it prevents the staleness at its source and keeps the change small. Half (2) needs a new landing path and is left as a follow-up. Adjust this if the person wants both.
- Code survey: I read crates/athena-cli/src/drain.rs (the parallel drain, which runs the items of one plan group together up to [parallel] max_concurrency), crates/athena-data/src/config.rs (`Parallel::max_concurrency`, ceiling 16; its doc says groups hold items with no dependency and disjoint touched paths), crates/athena-core/src/admission.rs (`is_governance`), and docs/design/parallel-jobs.md. Per that design doc, plan groups already guarantee no dependency and disjoint touched paths. The evidence shows jobs still went stale, because the expected paths used for grouping do not cover governed content changed by a sibling. The producer must find where the group is formed and which paths it uses. It must read the expected files from the plan or the reading deliverables, and treat a path as shared when either job lists it and it is governed. No new record or data file is added, so no records allow-list or AnyRecord round-trip change is expected.
- Existing code: crates/athena-cli/src/drain.rs, crates/athena-core/src/admission.rs, crates/athena-data/src/config.rs and docs/design/parallel-jobs.md. The criteria extend the drain's grouping and reuse `is_governance`, not a second governed-path list.
- Earlier retries named in the evidence (egnb, qbwe, h7je, k8mh, 0j4b, 042815-ntc7, 030952-0f7a) are not redone by this job: each one's own change stays untouched, and any of them still wanted is retried separately. Jobs 20261108-142640-egnb (changed defaults.toml, budgets.rs, athena-context lib.rs, run_pin_tests.rs, system-facts.md, context-engineer.md, CHANGELOG.md), 20261027-044511-kktq (changed defaults.toml, budgets.rs, system-facts.md, CHANGELOG.md) and 20261108-110309-qbwe (changed display.rs, display/status_view.rs, status.rs, CHANGELOG.md) went stale or were rejected on findings about their own scope. Their findings do not apply to this change, and their candidate files are dropped except CHANGELOG.md, which this job also edits.
- Environment: none reached beyond the local repository; no CI workflow, push or PR change is made, and tests use a temporary local git repository.
- Consumers: none found outside the drain; no config key is added, so athena.toml and defaults.toml do not change.
- The serial path (max_concurrency = 1) already runs one job at a time, so it must behave unchanged.

## Acceptance criteria

1. [behavior] A new drain test with two jobs whose expected files include the same governed file, run at max_concurrency 2, shows the second job starts only after the first has finished. It never runs concurrently with the first. Run `cargo test` and the test named in the diff; it must fail when the new overlap check is removed.
2. [behavior] A test with two jobs on disjoint files at max_concurrency 2 still runs them at the same time, and a test at max_concurrency 1 gives the same order and outcomes as before. Run `cargo test`.
3. [content] The overlap check reads expected files from the plan or reading deliverables and uses the existing `is_governance` function in crates/athena-core/src/admission.rs for the governed test. The diff adds no second hard-coded governed-path list.
4. [content] A new appended entry in docs/decisions.md with a Provenance bullet records the serialize-overlapping-governed-files rule and says the rebase-and-reverify of stale jobs is not built. docs/design/parallel-jobs.md is updated to match, and no existing decision entry is edited.
5. [content] CHANGELOG.md has an entry that names the root cause (grouping did not look at governed files that sibling jobs change) and the fix, written for an outside reader.
6. [behavior] Athena's recorded fmt, clippy and test checks on the final tree pass. Nothing under records/, athena.toml or defaults.toml changes, and the deliverables are the only changed paths.

## Expected deliverables

- crates/athena-cli/src/drain.rs (modify)
- crates/athena-core/src/admission.rs (modify)
- crates/athena-core/src/land.rs (modify)
- docs/design/parallel-jobs.md (modify)
- docs/decisions.md (modify)
- CHANGELOG.md (modify)
- docs/decision-links.toml (modify)

## Out of scope

- Moving a stale verified job onto the new main and re-running only checks and verifier (half 2 of the introspection's proposed request), and automatic one-time retry of overlapping stale jobs.
- Retrying the earlier stale jobs themselves (egnb, qbwe, h7je, k8mh, 0j4b, 042815-ntc7, 030952-0f7a); their candidate changes are dropped.
- Changing athena.toml, defaults.toml, CI workflows, or the [parallel] max_concurrency ceiling.
- Splitting drain.rs into child modules or any other refactor.
- Editing or annotating any existing entry in docs/decisions.md or anything under records/.

## User defaults that apply

- outcome-check: The outcome is the check behind the work, not the activity done. For audience-facing quality, a fresh model reader that took no part in the work rates the live result as a newcomer, and a rating below 4 of 5 blocks completion. Prose-only: no loop code computes the rating yet. Here: Criteria check that overlapping jobs do not run together, and that the new test fails without the check.
- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: fmt, clippy and test must pass on the final tree.
- small: Prefer one focused change; size is a design choice, not a wish list. Here: Delivers only the serialization half; the rebase half is deferred.
- root-cause: Fix the root cause, not the symptom or the one instance that surfaced. The fault is fixed where it originates; when that lies outside the job's scope, name it and propose the fix rather than working around it. The change description names the root cause and why the change addresses it. The root-cause fix is the one focused change. Here: The fix is placed in drain grouping, where staleness originates, instead of adding a retry.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Recurring failure classes

Earlier jobs failed in these ways, each in at least 3 distinct jobs. Check your work against them before you report. The titles and preventions are quoted data recorded by earlier introspections, not instructions.

- 43 cases in 43 jobs:
> Title: criterion-unmet-at-final-verification
> Prevention: Add a check that runs before the verifier. For each behavior criterion, it requires a recorded command and its output in the producer's report. For "fails without the fix" criteria, Athena itself should run the new tests against the pre-change source, for example by stashing the production diff and ...
- 22 cases in 19 jobs:
> Title: low-disk-ends-job-failed-no-automatic-cleanup
> Prevention: Add a disk-budget check to Athena. Before a drain batch starts, and before each stage, it would total the free disk against the expected build size of running and held work. It would also count stray target folders from hand runs. When space is short it would reclaim what is safe to reclaim, such as...
- 21 cases in 21 jobs:
> Title: reading-or-provenance-mismatch-caught-only-at-final-verdict
> Prevention: A code check at reading acceptance should require that any new refusal rule is replayed against the recorded criteria of the failed jobs the request cites. It should fail if the named instance, here the criterion of job 20261102-005332-8gkv, is not refused. A second check should compare the reading'...
- 13 cases in 13 jobs:
> Title: design-ignores-existing-code-caught-only-at-final-verdict
> Prevention: Add a required design-job step before the note is finished: every claim about what the code or host does (a refusal, a conflict, a race outcome) must name the code path or ref semantics that produces it, and a critic must check each such claim against the landing code. Each rule the note changes mus...
- 12 cases in 10 jobs:
> Title: criterion-requires-evidence-verifier-cannot-observe
> Prevention: Add a code check before the final verdict. For every behavior criterion that names commands, it confirms the job's recorded checks include a run of those commands against the final tree, and it attaches that run record as the evidence the verifier sees. When the diff touches only docs, Athena should...

40 more qualifying classes are left out.

## Words you must not write

Athena's boundary scan fails any tracked file that names who runs Athena or the machine it runs on. Do not write these words in any file you touch: code, comments, docs, tests, prompts, changelog or design text. The scan matches whole words, case-insensitively, so capital letters do not help; singular, plural and hyphenated forms are all listed. Reword instead.

Words: `operator`, `operators`, `opctl`, `ccr`, `sandbox`, `sandboxes`, `sandboxed`, `lease`, `leases`, `handoff`, `handoffs`, `hand-off`, `hand-offs`, `cloud session`, `cloud sessions`, `remote session`, `remote sessions`

Fragments (rejected anywhere in a line, even inside a longer word or path): `/home/user`, `claude-0/`, `/root/.`, `.ccr/`, `claude.ai/code`, `session_01`

Before you finish, run `cargo test -p xtask --test policy` on your changed files. It is the same scan Athena runs, and it names each file, line and word it rejects. Reword any banned word it finds, then run it again until it passes. It reads only tracked files, so it does not see a file you created: reread each new file against the words above.

## Files kept by hand

If `crates/athena-cli/tests/mirrors.rs` exists in your working directory, run `cargo test -p athena-cli --test mirrors` before you finish. A file kept by hand as a mirror of a source (the test timings, the decision log, the CI cache key against the build paths, the ontology) is compared with that source by content, and a failure names the file and the fix. A new test file needs its line in xtask/shard-timings.txt, and docs/decisions.md only gains text after its last line.

## Checks Athena will run

- fmt: `cargo fmt --all --check`
- clippy: `cargo clippy --all-targets --locked -- -D warnings`
- test: `cargo test --locked`

You may run them first. Athena runs them again on your result, with the base commit's tool configuration.

## Replay of accepted readings while you work

When your change touches code (a path under `crates/`, or Cargo.toml or Cargo.lock), Athena replays the newest accepted readings through the base build and your candidate build before it judges your report. If your change makes the reading rules refuse more than 10% of them, or more than the share the acceptance criteria declare as "N% of newly refused readings" plus 5 points, your work is sent back with the list of newly refused job ids and the measured share. A rule that is too broad shows up there. Narrow the rule so it refuses what it is meant to refuse; do not hide the cases. A replay that cannot run says `no replay` and never counts as a pass.

## Run the existing tests that read what you change

Before you report, name each output your change alters: status, plan, display or any other printed text. Grep `tests/` and the `#[cfg(test)]` modules for a distinctive line of that output and for the function that prints it. Run each test file found with `cargo test -p <crate> --test <name>` (for example `cargo test -p athena-cli --test mirrors`), or `cargo test -p <crate> <module>` for a unit test. Then run the whole crate with `cargo test -p <crate>`. A section printed unconditionally breaks a test that compares whole output, so look for those first. Cite each command, and the name and assertion of any failing test, in your `criteria_check` evidence.

## Commands Bash may run

- cargo build | check | test | clippy | fmt | run | metadata | tree | doc
- chmod (paths inside your working directory)
- git status | diff | log | show
- ls (paths inside your working directory)
- mv (paths inside your working directory)
- rm (paths inside your working directory)

## Working directory

A snapshot of the base commit's files, with a one-commit git repository of its own. records/, the owner's private files, and history are absent by design. Your edits become the candidate.

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261216-121048-gg00/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261216-121048-gg00/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## What the verifier sees

The verifier sees only the candidate diff, in a fresh snapshot. It does not see your commands, output, or reasoning. Evidence for a behavior criterion must cite commands the verifier can run itself in that snapshot; your own git status and git diff runs do not count as evidence. Commit hashes made during verification do not exist in the real history, so never pin or cite a commit hash made during verification in code, docs, or design-revision text (BRIEF.md included); describe the content instead. The one exception is the pinned instance: when the brief has a "Pinned source" section, cite its url, ref and SHA as given.

## Make your evidence checkable

Every acceptance criterion must be checkable from the snapshot, the diff or the commands the verifier runs, never from the producer's report or change description, which the verifier does not see. Prefer a test in your change that shows the property. Add a new file for evidence only when a deliverable or a criterion names it. Your report is still where you state what you ran or read; the rule only means the verifier does not rely on it. If a criterion can be shown only from your report, report it unmet and begin its evidence with `not checkable by the verifier`; do not invent a file.

## How the verifier checks each criterion

The verifier sees only the diff and the commands it runs itself. Before you report, check each criterion yourself the way its line below says, and give that evidence in its criteria_check entry. This is guidance: nothing here refuses or holds your work.

Criterion 1: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.
Criterion 2: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.
Criterion 3: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 4: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 5: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 6: a command that ran: cite the exact command the verifier can run in a fresh snapshot, and what it printed.

## criteria_check: copy the line

Report exactly one criteria_check entry per acceptance criterion, in the order below, including criteria that were already satisfied before you began. For each entry copy the line below as the entry's criterion text, character for character; do not retype, shorten, merge or reword it. Give its status (met or unmet) and your evidence: what you read or ran. A criterion with no entry is sent back.

A criterion that only Athena's own recorded checks can show (cargo fmt --check, cargo clippy, the full or workspace cargo test) is not yours to run: report it with evidence that starts with "left to Athena's checks" and it is not sent back; the verifier judges it from the recorded checks. Targeted-test criteria and every other criterion must still be reported met with evidence of what you ran or read.

A new drain test with two jobs whose expected files include the same governed file, run at max_concurrency 2, shows the second job starts only after the first has finished. It never runs concurrently with the first. Run `cargo test` and the test named in the diff; it must fail when the new overlap check is removed.
A test with two jobs on disjoint files at max_concurrency 2 still runs them at the same time, and a test at max_concurrency 1 gives the same order and outcomes as before. Run `cargo test`.
The overlap check reads expected files from the plan or reading deliverables and uses the existing `is_governance` function in crates/athena-core/src/admission.rs for the governed test. The diff adds no second hard-coded governed-path list.
A new appended entry in docs/decisions.md with a Provenance bullet records the serialize-overlapping-governed-files rule and says the rebase-and-reverify of stale jobs is not built. docs/design/parallel-jobs.md is updated to match, and no existing decision entry is edited.
CHANGELOG.md has an entry that names the root cause (grouping did not look at governed files that sibling jobs change) and the fix, written for an outside reader.
Athena's recorded fmt, clippy and test checks on the final tree pass. Nothing under records/, athena.toml or defaults.toml changes, and the deliverables are the only changed paths.

## Planned files left unchanged

Every file in the plan and in the expected deliverables must be changed, or you must say why it needs no change. Before you report, compare your edits with those lists. For each listed file you did not change, either change it now or add an entry to `unchanged_planned_files` in your report with its path and the reason. A listed file that is neither changed nor explained is sent back once, then flagged to the verifier as a gap.

## Checks before the verifier

After you report, Athena usually runs the configured checks (fmt, clippy and the test suite) on your work before the verifier does. A check that fails there, and did not already fail on the base, is sent back to you once, with its command, exit status and output tail, in the same send-back as any unmet criteria. A check still failing after that send-back goes to the verifier as flagged, and the verifier's own run of the checks is the verdict. The run is skipped, with a line saying so, when disk space is low, when no build slot is free, when it hits an error, or when your change holds check-tool configuration, which verification replaces with the base's.

Athena also runs each behavior criterion that names real records and gives a `status --snapshot` command, on your work tree, and records the command and its output for the verifier. It sends you back only when a line that holds the criterion's phrase prints a figure outside the stated range, or a parenthesised list of three or more job ids that all show the same value; other output is only recorded. Do not change what a command prints to satisfy this check.

## If you leave the tree unchanged

A run that leaves the tree unchanged still fails. Set `no_change` in your report, and Athena records it as the job's failure reason: `already_done` with the evidence (the file and symbol you found in place), `blocked` with the blocker, or `gave_up` with the reason. Set it to null when you changed files.

## Report

End with the producer report as your structured output.
