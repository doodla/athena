# Job 20261221-021229-yfvy: verify "Re-ask class when an introspection's own contradictions say weak fit"

## Request (verbatim)

> Priority: high
> 
> Introspections file events under an existing failure class while their own contradictions say the fit is weak (6 in December), which inflates repeat counts
> 
> A person approved this proposal from the steward role. Carry the work out as an ordinary change.
> Everything the proposal cites is copied below; nothing here points at a file you cannot open.
> 
> Proposal: 20261220-171034-1cbp (key introspection-class-assigned-despite-own-weak-fit-note), queued at 2026-12-20T17:10:34.835452667Z by the steward role.
> Rung of the requirements ladder: implementation.
> 
> ## Source
> 
> path crates/athena-core/src/introspect.rs
> ```
> //! Introspection (`docs/design/defaults-loop.md` sections 3.1 to 3.4; build order step 1).
> //!
> //! This module holds two things that share one set of definitions:
> //!
> //! 1. **Shared reading code.** The reader of `records/` ([`read_records`]), the typed decision headers and
> //!    their signals, the evidence-after-decision rule ([`after_start`]) and the citation validation
> //!    ([`validate_citations`]). The read-only `athena backtest` and the introspection step both use these; the
> //!    backtest re-exports them and keeps no copy. The `athena.introspection/1` schema is defined once, in
> //!    `athena_data::records` ([`IntrospectionRecord`], [`INTROSPECTION_SCHEMA`]); [`Introspection`] is the view
> //!    of its code-written fields that the backtest builds.
> //! 2. **The introspection step.** After each of these events, Athena records one introspection with no request
> //!    from the user: a job that ends `rejected` or `failed`, a correction of a reading (or an answer to its
> //!    question), and any other intervention ([`Athena::introspect_job`], [`Athena::introspect_intervention`]).
> //!    Host errors and landings are later builds. When Athena has a Jev (`Athena::jev`; the fake in tests), it
> //!    is asked the failure-class and is-repeat questions in one call, in shadow ([`ask_jev`]): the answers
> //!    are stored in the record's `jev` field so they can be scored later, and never change the class, the
> //!    status or any outcome. A failed Jev call is stored as an error and blocks nothing.
> //!
> //! The reading code (section 3.3) is a function of Athena itself. It reads only the stored fields it lists:
> //! `what`, `why`, `class_of_work`, `category`, job id and date of the event; for a rejected or failed job,
> //! `what` also carries the job's stored `verification.json` failures: each unmet criterion's text, each blocker
> //! or major finding (severity, summary, location), and, under a separate "Failed checks" heading, each failed
> //! check's name and the end of its output tail, capped at [`DETAIL_CAP`] entries of [`TEXT_CAP`] and
> //! [`TAIL_CAP`] characters (a verification with no failure detail says so; a job with none adds nothing).
> //! This text is not redacted again; the check output was redacted when it was stored. For a failed job that has
> //! a stored producer report, `what` also carries the report's summary, open issues, desires and the reason it
> //! left the tree unchanged (`producer_report_block`), redacted again and clipped before it enters `what`. For
> //! earlier cases it reads the record
> //! id, job id, date, the one-line `what`, the class and the `cause`. It never reads transcripts, diffs,
> //! standard-error text or files of other jobs. It narrows earlier cases by `class_of_work` and `category`,
> //! caps them at [`CASE_CAP`], and passes only those fields to the model. On return, any id that was not on a
> //! list passed in is dropped and logged, not repaired.
> //!
> //! After a recorded introspection is committed, Hestia's error review ([`Athena::error_review`]) groups it with
> //! the earlier ones by cause and queues one urgent root-cause request when a cause repeats across jobs.
> //!
> //! A failed introspection (model error, invalid answer, a cause that restates the event) is recorded as
> //! failed, never blocks the job that caused it, and is not itself introspected: only the events above start
> //! one.
> 
> use crate::capability::JobConfig;
> use crate::commits::{NewFile, message};
> use crate::gate_counts::{GateCount, gate_counts, mark_prevention};
> use crate::jev::{Answer as JevAnswer, Evaluate, Question};
> use crate::store::Records as GitRecords;
> use crate::watcher::{self, D87_SIGNAL, HostErrorSignal};
> use crate::{Athena, Ui};
> use anyhow::{Context, Result};
> use athena_agent::env::{EnvSpec, Side};
> use athena_agent::{AgentInvocation, NoSink};
> use athena_context::briefs::plain_boundary_text;
> use athena_data::records::{
>     AnyRecord, CONTEXT_PREVENTION_OUTCOMES, ClassStatus, FailureClass, HostError,
>     INTROSPECTION_LIST_CAP, INTROSPECTION_PROSE_FIELDS, INTROSPECTION_SCHEMA, InterventionCategory,
>     IntrospectionEvidence, IntrospectionJev, IntrospectionRecord, IntrospectionStatus,
>     IntrospectionTrigger, JevClassAnswer, JevContextAnswer, OutcomeState, PreventionKind,
>     ProducerReport, ProposalRecord, Role,
> };
> use athena_data::records::{
>     CheckRun, CriterionResult, Finding as VerificationFinding, Severity, Verdict, Verification,
> };
> use athena_data::{JobId, RecordId};
> use jiff::Timestamp;
> use serde::de::DeserializeOwned;
> use serde::{Deserialize, Serialize};
> use serde_json::json;
> use std::collections::{BTreeMap, BTreeSet};
> use std::path::{Path, PathBuf};
> use std::time::Duration;
> 
> /// The most earlier cases passed to the model (an estimate; `defaults-loop.md` section 3.3).
> pub const CASE_CAP: usize = 5;
> 
> // ---------------------------------------------------------------------------------------------------------
> // The typed header (decision-sets.md section 2), for D87 and D88 only.
> // ---------------------------------------------------------------------------------------------------------
> 
> #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
> #[serde(rename_all = "kebab-case")]
> pub enum Kind {
>     Requirement,
>     Expectation,
>     Design,
>     Process,
> }
> 
> #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
> #[serde(rename_all = "kebab-case")]
> pub enum Status {
>     Active,
>     Proposed,
>     Superseded,
> }
> 
> #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
> #[serde(rename_all = "kebab-case")]
> pub enum Enforcement {
>     CodeCheck,
>     Brief,
>     ProseOnly,
> }
> 
> #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
> #[serde(rename_all = "kebab-case")]
> pub enum Phase {
>     Reading,
>     Producing,
>     Verifying,
>     Landing,
> }
> 
> /// An exact match on a stored intervention: the category and class of work are equal, and the job it names
> /// landed. Nothing here is free text.
> #[derive(Debug, Clone, PartialEq, Eq, Serialize)]
> pub struct InterventionMatch {
>     pub category: InterventionC
> [clipped: 132491 more characters]
> ```
> 
> ## Evidence
> 
> ### 1. path records/introspections/2026-12/20261220-171014-0nm0.json
> ```
> {
>   "schema": "athena.introspection/1",
>   "id": "20261220-171014-0nm0",
>   "at": "2026-12-20T17:10:14.489356624Z",
>   "trigger": "rejection",
>   "job": "20261219-220454-h9d9",
>   "intervention": null,
>   "class_of_work": "code",
>   "category": "rejected",
>   "what_happened": "The retry of the job that adds a critique ledger, parser, test and spec entry (OLY-B-S6-01) was rejected at the final verdict. Two of 7 acceptance criteria were unmet. The first covers the module registration and parser rules, including that a non-array `entry` gives an error without a misleading `entry 0` index. The second covers the `cargo test -p athena-core --test critique_ledger` run and its negative cases, which include a non-array `entry`. The producer marked both criteria met. It cited passing tests (9 passed) and a grep for 'entry 0' that found nothing. The verifier gave two major findings and no blockers. First, the fix the retry was accepted for is missing: critique_ledger.rs:29-30,79 still reports the misleading `entry 0` index for a non-array `entry`. Second, no test covers the non-array `entry` case. No failed checks are listed.",
>   "failure_class": "20261017-075355-rwrh",
>   "new_class": false,
>   "earlier_cases": [
>     "20261219-115856-m2x7"
>   ],
>   "decisions_matched": [],
>   "cause": "Nothing ties a criterion's named case to a test or code path that exercises it, so the producer can report it met on proxy evidence. Here the evidence was a grep for the string 'entry 0' and passing tests for other cases. The grep did not find the line, and no test fed the parser a non-array `entry`. This is a retry whose purpose was that one fix, and the retry reading did not require a fail-without-fix test for it. The producer's self-check is not compared with the diff or with a per-case test list. The gap surfaces only when the final verifier reads the code. The same pattern appears in the earlier case 20261219-115856-m2x7, where a fix had no test that fails without it.",
>   "other_causes": [
>     "The retry carried over the unfixed defect from the earlier attempt. Nothing checked that the retry's one reason for existing was addressed before the producer reported.",
>     "The criteria bundle several rules in one sentence (module registration, unknown keys, kinds, blank text, duplicate ids, non-array entry). One passing sub-case can then look like the whole criterion is met.",
>     "The producer's grep evidence for 'entry 0' proved only that a string was absent from one path, and the verifier found the code at lines 29-30 and 79 still producing the index."
>   ],
>   "open_hypotheses": [
>     "The producer may have edited a different file or an earlier version, or its change may not have been kept in the final snapshot. The fields given cannot confirm this.",
>     "The grep may have searched for a literal string while the code builds the index text dynamically. This cannot be confirmed from the fields given."
>   ],
>   "contradictions": [
>     "The registry class 20261017-075355-rwrh is about a failing repo check that blocks all criteria with no baseline. Here no check failed and the verifier judged the criteria individually, so the fit is weak. Only the earlier case 20261219-115856-m2x7 resembles this event, and that case also sits in this class.",
>     "The producer reported 9 passing tests in the critique_ledger test file, which points against a wholly untested job. The failure is limited to the non-array `entry` case."
>   ],
>   "prevention_kind": "code-check",
>   "prevention": "Add a code check before the verifier. For each criterion that names a specific case, such as a non-array `entry`, the producer must name a test that covers it. Athena then runs that test against the base tree and the final tree, and requires it to fail on the base and pass on the final tree. For a retry, the check must also confirm that the finding that caused the retry is addressed by such a test. A reported 'met' with no matching test is bounced back to the producer before the verdict.",
>   "proposed_request": "Retry OLY-B-S6-01 (critique ledger). In crates/athena-core/src/critique_ledger.rs, make a non-array `entry` value fail with an error that does not mention an `entry 0` index. The code at lines 29-30 and 79 still produces that index. In crates/athena-core/tests/critique_ledger.rs, add a test that feeds the parser a ledger whose `entry` is not an array. The test must assert that the error is returned and does not contain 'entry 0'. Confirm that this test fails when the fix is removed and passes with it. Keep the existing 9 tests passing. Run `cargo test -p athena-core --test critique_ledger`, cargo fmt and cargo clippy --all-targets -D warnings. Add the CHANGELOG.md entry. For each acceptance criterion, name the specific test that shows it is met.",
>   "evidence": {
>     "model": "claude-sonnet-5-5",
>     "cost_usd": 0.160534,
>     "input_tokens": 2,
>     "output_tokens": 1837
>   },
>   "status": "recorded",
>   "failure": null,
>   "flags": [],
>   "dropped_ids": [],
>   "from_jev": false
> }
> ```
> 
> ### 2. path records/introspections/2026-12/20261220-092355-x3m7.json
> ```
> {
>   "schema": "athena.introspection/1",
>   "id": "20261220-092355-x3m7",
>   "at": "2026-12-20T09:23:55.698039691Z",
>   "trigger": "rejection",
>   "job": "20261219-161322-c6r8",
>   "intervention": null,
>   "class_of_work": "code",
>   "category": "rejected",
>   "what_happened": "The job asked for a fact telling agents that long Athena runs must be detached, not bound to the launcher. It was rejected at the final verdict with one blocker and two major findings, and no failed checks or unmet criteria are listed. The blocker says the fix does not address the recorded cause of the failure class, so the class is not prevented (docs/system-facts.md:59-63, the CHANGELOG entry, D213). One major finding says the new fact implies a detached run survives a container reclaim, which is false. The other says the accepted reading does not match the request, so passing criteria do not show the request was met.",
>   "failure_class": "20261016-161510-5rpp",
>   "new_class": false,
>   "earlier_cases": [],
>   "decisions_matched": [],
>   "cause": "The registry class is about long runs started as untracked background processes that a container reclaim kills. The request's recorded cause appears to be that same reclaim problem, but the reading framed it as launcher-bound versus detached. Detaching a process does not protect it from a reclaim, so the written fact is false and does not prevent the class. Nothing compared the reading's premise with the recorded cause, or with what detaching can survive, before the work ran. The criteria passed because they checked that the fact was written, not that it was true.",
>   "other_causes": [
>     "The fix is a documentation fact with no code or tracked-run mechanism behind it, so it cannot prevent the failure.",
>     "The criteria check that text exists, not that it is correct or addresses the recorded cause."
>   ],
>   "open_hypotheses": [
>     "The recorded cause may be a different problem from the container reclaim, such as time-limited foreground calls. The given fields do not say which.",
>     "The request wording may itself have been imprecise about detached versus tracked runs. The given fields do not show the request text."
>   ],
>   "contradictions": [
>     "The assigned class is about untracked background runs killed by a container reclaim, but this event never says the cause was a reclaim. It could instead fit the class for time-limited foreground calls, so the match is uncertain."
>   ],
>   "prevention_kind": "design-change",
>   "prevention": "Before a reading is accepted, check it against the recorded cause of the failure class the request cites. Check that any fact written for agents is true about the environment. For container reclaim, the fact must say that only a tracked, resumable run survives, and that a detached process does not. Require the fix to point at a mechanism, such as a tracked run command, and not only at wording.",
>   "proposed_request": "Tell agents in docs/system-facts.md, and in any agent brief that covers long runs, that a long Athena run must be started through Athena's tracked run or resume command and not as a detached or launcher-bound background process. State that a detached process does not survive a container reclaim, and that after a reclaim the run must be resumed or re-queued through Athena. First read the recorded cause in the earlier failed jobs and in decision D213, and name it in the change. Make sure the new text says nothing false about what detaching protects against. Add a CHANGELOG.md entry. Acceptance: the fact matches the recorded cause, and it does not claim that a detached run survives a reclaim. Also reconcile D213 with an amending or confirming entry.",
>   "evidence": {
>     "model": "claude-sonnet-5-5",
>     "cost_usd": 0.15207,
>     "input_tokens": 2,
>     "output_tokens": 1265
>   },
>   "status": "recorded",
>   "failure": null,
>   "flags": [],
>   "dropped_ids": [],
>   "from_jev": false
> }
> ```
> 
> ### 3. path records/introspections/2026-12/20261219-194301-mckt.json
> ```
> {
>   "schema": "athena.introspection/1",
>   "id": "20261219-194301-mckt",
>   "at": "2026-12-19T19:43:01.55659452Z",
>   "trigger": "intervention",
>   "job": "20261219-194249-w551",
>   "intervention": "20261219-194255-tw5m",
>   "class_of_work": "other",
>   "category": "other",
>   "what_happened": "The person running Athena filed an observation as a request. Athena's own throughput review had found a fix, but nothing queued it behind a four-day-old design request. Green pull request 736 also sat unmerged for 3.5 hours. The person had told the owner (Sri) at 8:20am that they would file it if nothing moved, and they did. No job failed. The event lists no unmet criteria, failed checks or findings.",
>   "failure_class": "20261219-194318-f9em",
>   "new_class": true,
>   "earlier_cases": [],
>   "decisions_matched": [],
>   "cause": "Athena has no step that moves a review's proposal into the queue. It also has no check on how long a green PR waits to merge. A proposal stays a note until a person acts on it. A merge-ready PR has no owner or timer, so neither stall is flagged. The person's promise to file it if unmoved is a manual follow-up that Athena does not track.",
>   "other_causes": [
>     "The queue has no rule for how a new proposal ranks against an older design request, so the proposal sits behind it.",
>     "An earlier class, drain-ends-before-merging-green-PR, shows green PRs can wait with no automatic merge step."
>   ],
>   "open_hypotheses": [
>     "The event does not say whether the review proposal was meant to be auto-queued or only shown to a person.",
>     "It does not say why PR 736 stayed unmerged: no drain running, a pending check, or a land step waiting for someone.",
>     "It does not say whether the four-day-old design request was blocked, deprioritized or just waiting."
>   ],
>   "contradictions": [
>     "The earlier cases with the same hand-filed pattern are all about relaying the owner's chat messages. This event is about Athena's own review output and a PR, so it does not fit that class well."
>   ],
>   "prevention_kind": "design-change",
>   "prevention": "Add a step that turns each throughput-review proposal into a queued request with a priority, or into an explicit decline with a reason. Add an age alert for green PRs that have not merged, and either merge them or raise them on the status page after a set time. A person then never needs to file the stall as a symptom.",
>   "proposed_request": "When Athena's periodic review produces a proposal, make Athena queue it as a request with a priority, or record why it declined to. Also make Athena flag any job PR that has been green and unmerged for more than 60 minutes: merge it through the normal land path if allowed, or list it on the status page with its age. Show both on `athena status`. Test with a review that has one proposal and a green PR left open past the threshold. Check that the proposal is queued once, with no duplicate when a person also files it, and that the PR is flagged. Add the CHANGELOG.md entry.",
>   "evidence": {
>     "model": "claude-sonnet-5-5",
>     "cost_usd": 0.1659524,
>     "input_tokens": 4,
>     "output_tokens": 2427
>   },
>   "status": "recorded",
>   "failure": null,
>   "flags": [],
>   "dropped_ids": [],
>   "from_jev": false
> }
> ```
> 
> ### 4. path records/introspections/2026-12/20261217-095525-v17n.json
> ```
> {
>   "schema": "athena.introspection/1",
>   "id": "20261217-095525-v17n",
>   "at": "2026-12-17T09:55:26.001031246Z",
>   "trigger": "intervention",
>   "job": "20261217-004740-jsgr",
>   "intervention": "20261217-095520-ywp9",
>   "class_of_work": "other",
>   "category": "fixed-environment",
>   "what_happened": "After job 20261217-004740-jsgr landed, the drain (old build) re-executed the new build without --foreground. The new build took its detach path and refused to start because it saw its own pid as a live drain. The queue stopped with 4 jobs and $91 of budget left. The the person running Athena restarted it with `athena drain-restart --budget 100`. The event lists no criteria, findings or failed checks.",
>   "failure_class": "20261217-095536-3st6",
>   "new_class": true,
>   "earlier_cases": [],
>   "decisions_matched": [],
>   "cause": "The re-exec transfer between the old and new drain builds has no tested contract. The old build does not pass --foreground, and the new build's single-instance check does not tell its own pid or its parent's pid from a separate live drain. Nothing exercises a landing that changes the drain itself, so the mismatch shows only in a real run. The existing self-rebuild path is already known to fail in other ways (stale binary, 6m32).",
>   "other_causes": [
>     "The new build's detach path runs by default when --foreground is absent. That default is unsafe for a re-exec'd process.",
>     "No supervisor notices the stopped drain while jobs and budget remain, so it waits for an the person running Athena."
>   ],
>   "open_hypotheses": [
>     "Whether the old build omitted --foreground because the flag did not exist when it was built (version skew) or because of a bug in the re-exec code.",
>     "Whether the pid-liveness check compares the pid to the current process at all."
>   ],
>   "contradictions": [
>     "The earlier cases in the registry class 5rpp are container-restart kills. This event was not a container restart, so that class does not fit even though the same drain was restarted by hand."
>   ],
>   "prevention_kind": "code-check",
>   "prevention": "Make the drain's re-exec pass --foreground explicitly. Make the live-drain check ignore the current process and its parent pid. Add a test that simulates a landing that re-execs the drain and checks that the new process keeps draining. Treat a refusal to start during a re-exec as a hard failure that the old build handles by continuing or retrying instead of exiting.",
>   "proposed_request": "Fix the drain's self-rebuild transfer so it continues after a landing that changes Athena's own code. Outcome: after such a landing the drain keeps running the remaining queue with no the person running Athena action. Acceptance: (1) the re-exec passes --foreground, or otherwise skips the detach path; (2) the live-drain check never counts the current process or its parent as another live drain; (3) a test simulates a landing followed by a re-exec and shows the new process dispatches the next queued job; (4) if the new process still cannot start, the drain reports why and the old process keeps running instead of exiting silently. Add a CHANGELOG.md entry.",
>   "evidence": {
>     "model": "claude-sonnet-5-5",
>     "cost_usd": 0.1351784,
>     "input_tokens": 2,
>     "output_tokens": 1240
>   },
>   "status": "recorded",
>   "failure": null,
>   "flags": [],
>   "dropped_ids": [],
>   "from_jev": false
> }
> ```
> 
> ### 5. path records/introspections/2026-12/20261216-124824-ps8v.json
> ```
> {
>   "schema": "athena.introspection/1",
>   "id": "20261216-124824-ps8v",
>   "at": "2026-12-16T12:48:24.134028062Z",
>   "trigger": "failure",
>   "job": "20261216-121001-n2d5",
>   "intervention": null,
>   "class_of_work": "code",
>   "category": "failed",
>   "what_happened": "Job 20261216-121001-n2d5 (code job: keep pushed history an ancestor when landing rebuilds the local branch) failed in planning, before any code was written. The planner did not finish. It could not produce a valid structured final plan within the retry limit (error_max_structured_output_retries). No findings, unmet acceptance criteria or failed checks are listed. Nothing was delivered and no reason or partial plan was recorded.",
>   "failure_class": "20261216-124835-870b",
>   "new_class": true,
>   "earlier_cases": [],
>   "decisions_matched": [],
>   "cause": "Planning has no recovery for a malformed structured output. When the planner exceeds the output-retry limit, the stage ends the whole job. It keeps no partial plan, does not retry with a simpler schema, and does not record why the output was invalid. The registry has a producer-side class for the same error (20261213-192934-fgdy), but the planner stage has no handling at all. The request touches a complex core flow (landing and branch rebuild), so the plan is large. A large plan is harder to emit in one valid structured object. This is a likely contributor, but the fields cannot confirm it.",
>   "other_causes": [
>     "The failure message ends with an empty detail, so the reason the output was invalid is lost.",
>     "No size or shape check on the plan before the final structured report is requested."
>   ],
>   "open_hypotheses": [
>     "The plan was too large or complex to fit the output schema.",
>     "The schema or prompt contradicts what the planner tends to emit.",
>     "A transient model or service fault caused the invalid outputs."
>   ],
>   "contradictions": [
>     "The registry class 20261213-192934-fgdy covers the same error, but it is defined for the producer, not the planner, so it does not fit this planning-stage event."
>   ],
>   "prevention_kind": "design-change",
>   "prevention": "When the planner hits the structured-output retry limit, Athena should save the planner's raw text and the validation error. It should then retry once with a reduced schema or a request to repair only the invalid fields, and only after that fail the job. The failure record must state the schema error. The job should be held so a retry resumes from the saved plan, not rebuilds from scratch.",
>   "proposed_request": "Make planning survive invalid structured output. When the planner ends with error_max_structured_output_retries, Athena must: (1) record the validation error and keep the planner's last raw output in the job's evidence; (2) make one repair attempt that asks the planner to fix only the invalid fields of that output; (3) if that also fails, end the job as held, not failed, with the reason shown in `athena status`, so a retry resumes from the saved output. Then re-queue job 20261216-121001-n2d5 (keep pushed history an ancestor when landing rebuilds the local branch). Acceptance: a test with a stub planner returning invalid output twice shows the repair attempt and the saved evidence. A test shows a second failure produces a hold with a recorded reason. The CHANGELOG.md entry is added.",
>   "evidence": {
>     "model": "claude-sonnet-5-5",
>     "cost_usd": 0.1367704,
>     "input_tokens": 2,
>     "output_tokens": 1292
>   },
>   "status": "recorded",
>   "failure": null,
>   "flags": [],
>   "dropped_ids": [],
>   "planning_stopped": true,
>   "from_jev": false
> }
> ```
> 
> ### 6. path records/introspections/2026-12/20261214-205158-hn30.json
> ```
> {
>   "schema": "athena.introspection/1",
>   "id": "20261214-205158-hn30",
>   "at": "2026-12-14T20:51:58.366953895Z",
>   "trigger": "rejection",
>   "job": "20261108-083542-0bkk",
>   "intervention": null,
>   "class_of_work": "code",
>   "category": "rejected",
>   "what_happened": "The job to enforce the small default by declining or splitting bundled requests at reading was rejected at the final verdict. One of 7 acceptance criteria was unmet: a new test must replay the request shapes of the cited interventions and of job 20261108-031148-h23t and assert each is declined or split before planning. The producer marked it met, citing a corpus test (`corpus_cases_get_the_expected_outcome`) and refuse cases written for an assumed shape. The verifier gave two major findings and no blockers. First, the new check (`separable_pairs`, `SEPARABLE_JOINERS`, `separable_bundle` in checks.rs) keys on joiner words, so it misses the real incidents that motivated the request. Second, the real shape of job h23t is asserted as accepted (`separable-plain-retry-of-study-passes`), not declined. The fixtures were invented, and the one real shape was locked in as a pass. No failed checks are listed.",
>   "failure_class": "20261109-090758-mrgx",
>   "new_class": false,
>   "earlier_cases": [],
>   "decisions_matched": [],
>   "cause": "The new refusal rule was designed and tested against fixtures written from the request's wording and from assumption (the corpus says \"ASSUMED shape\"). It was not tuned on the recorded shapes of the cited incidents. A joiner-word heuristic needs the real text to be validated. Nothing required the corpus to be taken from the recorded requests, or required the real h23t request to be refused rather than accepted. The producer's own tests then passed on invented inputs, and only the verifier's comparison with the recorded incidents showed the gap.",
>   "other_causes": [
>     "The criterion names the real h23t request shape, but the producer could replace it with an assumed shape and still mark the criterion met. Nothing compared the fixtures with the recorded requests.",
>     "The retry of h23t is a request whose bundle is implied by context (a study plus repair of failing checks) and has no joiner word, so a text-only matcher is a poor fit for the case."
>   ],
>   "open_hypotheses": [
>     "The recorded text of h23t and the cited interventions may not be readable from the producer's working copy, which would explain why it assumed the shape. The given fields cannot confirm this.",
>     "A text matcher may not be able to detect a retry bundle at all. A check that uses the job record (for example, a retry whose goal adds a repo-wide fix) may be needed. The given fields cannot settle this."
>   ],
>   "contradictions": [
>     "The producer marked the criterion met with passing tests, but the tests pin the real h23t shape as accepted, which is the opposite of what the criterion asks for."
>   ],
>   "prevention_kind": "design-change",
>   "prevention": "For any new refusal or splitting rule that cites incidents, the corpus fixtures must be loaded from the recorded request text of those jobs (with job ids), not rewritten. A test must assert that each recorded incident is refused or split, and the job must not finish if any cited incident is asserted as accepted. The matcher should also be replayed against ordinary past requests to measure false refusals.",
>   "proposed_request": "Rework the separable-change check at reading, so that bundled requests are declined or split before planning. Outcome: every request shape the incidents cite, including the real recorded request text of job 20261108-031148-h23t (the study retry that also repaired failing checks), is declined with a reason or split into ordered separate requests. Take the test fixtures from the recorded request text of those jobs and interventions. Do not write them from memory. Remove the `separable-plain-retry-of-study-passes` case, which asserts the real h23t shape is accepted. Do not rely only on joiner words. Detect a request that combines a deliverable with a separate repair of failing checks or another reclassification, including in a retry. Replay the check over past real requests, and show that ordinary single-change requests are not refused. Acceptance: a new test in crates/athena-core/tests/refusal_corpus.rs replays those recorded shapes and fails if the check is removed. Run `cargo test -p athena-core` and cite the test name in the output. Run `cargo fmt` and `cargo clippy --all-targets -- -D warnings`, and add the CHANGELOG.md entry.",
>   "evidence": {
>     "model": "claude-sonnet-5-5",
>     "cost_usd": 0.144594,
>     "input_tokens": 2,
>     "output_tokens": 1625
>   },
>   "status": "recorded",
>   "failure": null,
>   "flags": [],
>   "dropped_ids": [],
>   "from_jev": false
> }
> ```
> 
> ### 7. job 20261220-171405-m9qr
> Request:
> ```
> In crates/athena-core/src/introspect.rs, when an introspection picks an existing class (new_class false) and its contradictions say the class fits weakly or uncertainly, ask the class question once more with that contradiction shown. If the model keeps the class, flag the record so that repeat detection and the steward's per-class counts leave it out until a label confirms it. Add a test that uses the shape of introspection 20261220-171014-0nm0.
> 
> 
> ```
> Outcome: none recorded yet.
> 
> Acceptance:
> - The change is made as described: Introspections file events under an existing failure class while their own contradictions say the fit is weak (6 in December), which inflates repeat counts
> - No unrelated behavior changes; the existing tests pass
> - fmt, clippy and test pass
> 
> Files: crates/athena-core/src/introspect.rs

## Reading (accepted by the user)

When an introspection picks an existing class (new_class false) and its contradictions say the class fits weakly or uncertainly, Athena asks the class question once more with that contradiction shown. If the model keeps the class, the record gets a flag, and repeat detection (Hestia error review) and per-class counts skip it until a label confirms it. Audience: Sri and the steward role, who read repeat counts. A test uses the shape of introspection 20261220-171014-0nm0.

Assumptions:
- Code survey: I read crates/athena-core/src/introspect.rs. Athena::introspect_job and introspect_intervention build the prompt, call the driver once and pass the Answer to apply_answer (about lines 1787-1835). apply_answer sets record.failure_class, new_class, contradictions and flags (about lines 1897-2032). The Answer struct has the contradictions field (about line 921). I also read crates/athena-core/src/hestia.rs: error_review at line 2993 calls try_error_review (line 3075), which groups introspections by cause. No record schema or data file is added, so check_record_file and the AnyRecord round-trip are not needed.
- Weak fit is read from the stored text of the contradictions field. A small deterministic phrase test (for example 'fit is weak', 'fits weakly', 'uncertain', 'does not fit', 'match is uncertain') triggers the re-ask. The re-ask happens once, only when new_class is false.
- The flag is a string pushed to the existing record.flags list, as the 'the cause restates what_happened' flag is. No new schema field is added. A record with the flag is skipped by try_error_review's grouping and by the per-class counts the steward reads. 'Until a label confirms it' means the skip lasts until an existing label (labeled.rs) marks the class fit as correct. If no such confirmation path exists, the flag simply stays and I state that in the change.
- Because the request lists only introspect.rs, I expect most of the change there. The skip in repeat detection may need a small edit in hestia.rs and possibly the status or steward counting code (status.rs). I list those with lower probability.
- If the re-ask call fails or returns invalid output, the original answer stands and the record is flagged. A failed re-ask never blocks the job, the same way a failed introspection does not.
- Previous jobs 20261219-220454-h9d9, 20261219-161322-c6r8 and 20261219-194249-w551 are cited only as evidence in the proposal. They are not retried here. The work of their candidates is not touched and is out of scope. Introspection 20261220-171014-0nm0 is evidence only, and its shape (class 20261017-075355-rwrh, a contradiction saying 'the fit is weak') is the test fixture.
- Defaults applied: tested, behavior-evidence, root-cause. The change adds a CHANGELOG.md entry.

## Acceptance criteria

1. [behavior] A new unit test in crates/athena-core/src/introspect.rs gives a stub driver a first answer with new_class false, failure_class 20261017-075355-rwrh and a contradiction saying 'so the fit is weak', copied from the shape of introspection 20261220-171014-0nm0. The test asserts the driver is invoked a second time with that contradiction in the prompt. The stub keeps the class, and the test asserts the stored record carries the weak-fit flag. Run `cargo test -p athena-core introspect`.
2. [behavior] A test shows that when the second answer moves to a different class or to a new class, the record is not flagged and takes the second answer. A further test shows that an answer with new_class false and no weak-fit contradiction makes exactly one model call and gets no flag. Run `cargo test -p athena-core introspect`.
3. [behavior] A test shows that a flagged introspection is left out of repeat detection and per-class counts. Two jobs share a cause, one record is flagged, and error_review queues no root-cause request. The same test without the flag queues one, so the test fails without the change. Run `cargo test -p athena-core`.
4. [content] The re-ask happens at most once per introspection. The diff shows a single extra driver.invoke guarded by new_class false and a weak-fit contradiction. A failed re-ask is recorded without failing the introspection.
5. [content] The diff to crates/athena-core/src/introspect.rs, and to hestia.rs or status.rs if touched, changes no other behavior. Existing tests are unchanged and pass. A CHANGELOG.md entry names the weak-fit re-ask and the flag. The change does not edit athena.toml, defaults.toml, existing docs/decisions.md entries or records/.
6. [behavior] `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass, as recorded on the final tree.

## Expected deliverables

- crates/athena-core/src/introspect.rs (modify)
- CHANGELOG.md (modify)
- crates/athena-core/src/hestia.rs (modify)
- crates/athena-core/src/status.rs (modify)
- docs/decisions.md (modify)

## Out of scope

- Re-classifying or editing existing records under records/, including the six December introspections cited
- Changing the Jev shadow scoring or its questions
- Changing prompts or other agent prompt files
- Changing athena.toml, defaults.toml or workflows
- Building a new label-confirmation workflow beyond what already exists
- Carrying forward or retrying the candidate work of jobs 20261219-220454-h9d9, 20261219-161322-c6r8 and 20261219-194249-w551

## User defaults that apply

- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: Criteria require unit tests and a passing fmt, clippy and test run.
- behavior-evidence: Acceptance criteria must check the requested behavior happening, not that types, files or wiring exist. A protection or denial test first shows the action succeeds without the protection, as the same user and in the same environment the real component runs as (root), then shows the action is refused. It fails, not skips or passes silently, if the environment cannot enforce the protection; a file mode that root bypasses is not proof. Worked examples are in docs/design/defaults-loop.md section 3.7. Here: The criteria check the re-ask and the flag by running tests with a stub driver, and by a test that fails without the flag.
- root-cause: Fix the root cause, not the symptom or the one instance that surfaced. The fault is fixed where it originates; when that lies outside the job's scope, name it and propose the fix rather than working around it. The change description names the root cause and why the change addresses it. The root-cause fix is the one focused change. Here: The fix is at introspection filing time, so the cause (weakly fitting classes counted as repeats) is removed where the count originates.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.


## Planned demonstrations (round 3)

A critic accepted these demonstrations before the change was made. Judge the request and the criteria first, and run each demonstration that applies to a behavior criterion. A changed file that was not planned, or a planned file that did not change, is a finding only when it leaves a criterion unshown or adds scope.

- Criterion 1: New unit test `weak_fit_class_is_asked_again_with_the_contradiction_and_flagged_when_kept` in the `tests` module of introspect.rs. Fixture: `athena_with_outcome(OutcomeState::Rejected, "verification failed", None, None, true)` (introspect.rs:2304-2382; it commits athena.toml and defaults.toml, so the redactor and `JobConfig::at` work). Add the registry class `20261017-075355-rwrh` with the existing `put_class` (2862) and a second class for the criterion 2 tests, then commit with `git add -A` and `git commit` via a small commit helper. Build an `Event` (introspect.rs:807; job `JOB`, trigger Rejection, class_of_work code, category rejected) and call `athena.introspect(event, &crate::Quiet)`. The driver is injected by assigning `athena.driver = Arc::new(FakeAgentDriver::new(script))`. The script keeps an `AtomicUsize` counter and a `Mutex<Vec<String>>` of `spec.user_prompt`. It returns `FakeTurn::output(json!({...}))` with `cost_usd` 0.10 and 100 input tokens on call 1, and 0.05 and 50 on call 2 (`FakeTurn.cost_usd` and `usage`, athena-agent/src/fake.rs:16-25). The JSON is the shape of 0nm0: `failure_class` rwrh, `new_class` null, empty `earlier_cases`, and `contradictions` holding the two 0nm0 sentences ('... so the fit is weak.' naming rwrh, and the '9 passing tests ...' line). `cause` differs from `what_happened`, `prevention_kind` is code-check, and all other fields are non-empty. Both calls return the same answer, so the stub keeps the class. Asserts: the returned record is Recorded, `failure_class` is rwrh, `new_class` is false, `flags == [WEAK_FIT_FLAG]`; the counter is exactly 2; `prompts[1]` contains 'so the fit is weak' and the key `recheck`, and `prompts[0]` does not contain `recheck`; `evidence.cost_usd` is within 1e-9 of 0.15 and the tokens sum to 150. The stored record is read back with `Records::load(&athena.git, &athena.head().unwrap())` (as hestia tests do) and carries the flag. Run: `cargo test -p athena-core introspect`. Observes: The returned and the committed record are Recorded, keep rwrh, and carry `WEAK_FIT_FLAG`. The driver ran exactly twice. The second prompt quotes the weak-fit contradiction and the first does not. The stored evidence is the sum of both calls.
  Fails without the behavior: Without the re-ask the call counter stays at 1, so the `prompts.len() == 2` assertion fails. Without the flag, `flags` lacks `WEAK_FIT_FLAG` and that assertion fails. Without the cost sum, `evidence.cost_usd` and the token counts equal the first call's only and the sum assertion fails. All three fail on the base tree.
  Test seam: Production entry `Athena::introspect` (introspect.rs:1738). Guards: first answer Recorded, `!record.new_class`, and a non-empty `weak_fit_contradictions`. Fixture: `athena_with_outcome` (exists, introspect.rs:2304) with the registry class from the existing `put_class` (2862) and a commit helper that step 6 adds. Injection: assigning the `driver` field of `Athena`, as the fixture itself does at 2365-2369 with `FakeAgentDriver::new(Box::new(|_| ...))`. `FakeAgentDriver` and `FakeTurn` exist and supply only the model's answers; the matcher, the re-ask, the flagging and the evidence sum are production code. The seam exists today; the plan adds the tests and the commit helper. Risk: no existing unit test in introspect.rs calls `introspect` end to end (only the cli test crate does), so if the gated `commit_records` (commits.rs:255-276) refuses in this fixture, step 6 moves the fixture to the hestia `athena_in` pattern, which commits records in a plain tempdir.
- Criterion 2: Same module, fixture and driver seam as criterion 1; the second reply differs per test. (a) `weak_fit_second_answer_moves_to_another_class_is_not_flagged`: the second reply names a second committed registry class; assert `failure_class` is that class, `flags` is empty, 2 calls, and the summed evidence. (b) `weak_fit_second_answer_names_a_new_class_is_not_flagged`: the second reply is `failure_class: "new"` with `new_class {name, description}`; assert `new_class` true, no flag, 2 calls, and that `Records::load(...).classes` holds the new class. (c) `weak_fit_absent_makes_one_call_and_no_flag`: the first answer keeps rwrh with only the '9 passing tests ... points against a wholly untested job' contradiction; assert exactly 1 call and no flag. (d) `weak_fit_phrase_beside_a_new_class_answer_makes_one_call`: first answer `new` with a phrase; 1 call. (e) `weak_fit_phrase_about_another_class_makes_one_call`: the first answer keeps rwrh with 'The registry class <second class id> does not fit this event.'; exactly 1 call and no flag. (f) `weak_fit_phrase_about_another_class_by_name_makes_one_call` (finding 3): the first answer keeps rwrh with 'The <second class registry name> class does not fit this event.'; exactly 1 call and no flag. (g) `weak_fit_phrases_match_the_december_wordings`: a pure test of `weak_fit_contradictions` over input forms (a) to (m) of the matcher decision, using the real December texts from 0nm0, x3m7, v17n, ps8v, mckt and hn30 as inputs plus the name-based cases. Run: `cargo test -p athena-core introspect`. Observes: In (a) and (b) the second answer's class is stored and `flags` is empty. In (c) to (f) the counter is exactly 1 and `flags` is empty. In (g) the 0nm0, x3m7, mckt, 'does not fit', mixed-case, chosen-name and both-classes forms match; the other-id, other-abbreviation, other-name, '9 passing tests', hn30, v17n, ps8v, 'the evidence is weak' and empty-list forms do not.
  Fails without the behavior: If the re-ask always flagged, the move and new-class tests see a flag and fail. If the matcher were missing or too loose, the no-weak, other-class and other-name tests see 2 calls and fail. If the second answer were ignored, the record keeps its first class and the move test fails. If the new-class file were not committed with the record, the `classes` assertion fails. All fail on the base tree or on a variant that drops the rule.
  Test seam: Production entry `Athena::introspect` with the same fixture and driver injection as criterion 1; the second `FakeTurn` is set per test. Test (g) calls the pure function `weak_fit_contradictions` with a `Vec<ClassRow>` built in the test and no driver. The seam exists today (see criterion 1); the plan adds the tests.
- Criterion 3: (1) A hestia.rs test `weak_fit_flagged_introspection_is_left_out_of_repeat_detection_until_a_judgement_label_confirms_it`, beside the tests at hestia.rs:4684. It uses the existing `athena_in`, `class`, `introspection`, `put` and `put_introspection` helpers (hestia.rs:3564, 3905, 3917, 3955, 3969; the call pattern is at 4645-4652). Two jobs share class c and a cause (`REPEAT_JOBS` is 2, hestia.rs:741). Control: neither record is flagged, `error_review(&second)` returns Some and exactly one root-cause request exists. Flagged: the same fixture in a fresh repository with `second.flags = vec![WEAK_FIT_FLAG.into()]`, so `error_review(&second)` returns None, `request_jobs()` is empty and `repeated_causes(&records)` is empty. Then, each on a fresh repository: an evidence label (with a valid non-empty `basis`, naming the record's own class) keeps the record excluded; a person label naming another class keeps it excluded; a person label with `class: None` keeps it excluded; a person label naming the record's own class makes `repeated_causes` return one cause with 2 introspections and `error_review` queue one request; a stronger-model label naming its own class does the same. (2) introspect.rs test `weak_fit_read_records_leaves_out_an_unconfirmed_case`: write a flagged and an unflagged recorded introspection with `put_record` (2856) under `records/introspections/`; assert `read_records(root).cases` holds only the unflagged one. A person label file under `records/class-labels/` naming its own class brings it back. A later person label naming another class removes it again. An evidence label alone leaves it out. A garbage file and a wrong-type file under `records/class-labels/` leave `read_records` returning Ok with the record still out. (3) introspect.rs test `weak_fit_counted_class_summaries_leave_out_an_unconfirmed_case`: two recorded introspections of one class in two jobs, one flagged, in a `store::Records`; `counted_class_summaries(&records)` (the helper run/mod.rs:1340 now calls) reports 1 case; with a confirming person label, or with the unfiltered input, it reports 2. (4) status.rs test `weak_fit_flagged_later_recurrence_does_not_block_prevented`, added to the existing `later_similar_task_line_tests` module without editing its tests. It reuses `records_with_later("code")` and its `finding(n)` fixture (status.rs:1906-1972) and adds `finding(20)`, a recorded introspection of `rid(9)` on `jid(20)`, which sorts after the accepting job `jid(10)`. Unflagged, the line is 'later similar task: not shown'; with `flags = [WEAK_FIT_FLAG]` it is 'later similar task: prevented'. Run: `cargo test -p athena-core weak_fit`. Observes: `error_review` returns None for the flagged pair and Some for the control. `repeated_causes` is empty until a person or stronger-model label for the record's own class exists, then has one entry. `Records.cases`, the class summaries and the later-similar-task line omit the flagged record until then. On real records the measure does not change. The six December records quoted in the brief (0nm0, x3m7, mckt, v17n, ps8v, hn30) each show `"flags": []`, and the only flag text in code before this change is 'the cause restates what_happened' (introspect.rs:2003) on Failed records. The expected count of records carrying `WEAK_FIT_FLAG` is therefore 0 on the base and the final tree, so every stored count, proposal and cause is as before. The existing repeated-cause tests at hestia.rs:4597-4628, 4659, 4746, 4817, 4902 and 4938 and the existing status tests run unchanged as the independent check.
  Fails without the behavior: On the base tree the flagged half of the hestia test fails: with no `cause_key` change `error_review` queues a request and returns Some. The `read_records` and `counted_class_summaries` halves fail because the flagged case is still counted. The status half fails because the flagged recurrence still blocks 'prevented'. The evidence-label case fails if confirmation accepted any label. The control halves pass on both trees by design.
  Test seam: Production entries `Athena::error_review` (hestia.rs:2993), `repeated_causes` (905) and `cause_key` (811), `read_records` (introspect.rs:324), `counted_class_summaries` and `counted_introspections` (new, introspect.rs), and `later_similar_task_line` (status.rs:413). Fixtures: tempdir repositories from `athena_in`, `put_introspection` and `put` in hestia.rs, which exist and write records directly; `put_class` and `put_record` (introspect.rs:2856-2862) exist; `records_with_later` and `finding` in status.rs exist. No model or fake is involved; the introspection records are built with `flags` set. The `ClassLabel` fixture (fields as built at evidence_labels.rs:418-427) is a small helper the test step adds. The seams exist today except that helper.
- Criterion 4: Read the diff of introspect.rs: exactly one added `self.driver.invoke` in `introspect()`, inside an `if` on `record.status == Recorded`, `!record.new_class` and a non-empty `weak_fit_contradictions(..)`, with no loop around it. Then run the tests `weak_fit_failed_reask_keeps_the_first_answer_and_flags_it_*`. They have five variants on the same driver seam and fixture as criterion 1: (i) the second reply is `json!({"bogus": 1})`, which is unparseable as `Answer`; (ii) the second turn has outcome `TimedOut` with a detail; (iii) the second turn has `structured: None`; (iv) the second reply is a valid-shaped answer with an empty `cause`, which `apply_answer` rejects; (v) the second `invoke` returns `Err(DriverError::Stopped)` (the kill-switch arm), from a small test-only `AgentDriver` that delegates call 1 to a `FakeAgentDriver` and returns the error on call 2 (fake.rs:93 shows the real fake returns this error type when its registry is stopped). Run: `cargo test -p athena-core weak_fit`. Observes: In every variant the record is Recorded, keeps the first answer's class and text, and `flags == [WEAK_FIT_FLAG, REASK_FAILED_FLAG]`. The counter is exactly 2 and never 3. In (i) to (iv) the stored evidence is the sum of both calls, and in (v) it is the first call's alone because there is no second output. The introspection did not fail and the record was committed.
  Fails without the behavior: A loop, a second call site or a retry of the re-ask would show in the diff and push the counter to 3 in the failure tests. Without the `REASK_FAILED_FLAG` handling, an unusable second answer would either fail the record or leave it unflagged, and the assertions fail.
  Test seam: Production entry `Athena::introspect`; the failure arrives as a scripted `FakeTurn` (outcome, structured output or answer body) or, for (v), from the test-only driver wrapper that returns the driver error. Fixture and injection as criterion 1. The scripted variants exist today; the wrapper driver is added by step 6.
- Criterion 5: Read `git diff --stat` and `git diff -- CHANGELOG.md docs/decisions.md crates/athena-core/src/hestia.rs crates/athena-core/src/status.rs crates/athena-core/src/run/mod.rs`. Expected: introspect.rs (constants, matcher, `weak_fit_pending`, `counted_introspections`, `counted_class_summaries`, the re-ask, the `read_records` filter, new tests); hestia.rs (one condition in `cause_key`, its doc comment, one new test); status.rs (one expression in `later_similar_task_line` and one new test in the existing test module); run/mod.rs (one expression at line 1340); CHANGELOG.md (an Unreleased entry naming the weak-fit re-ask, the flag, which counts leave flagged records out until a judgement label confirms them, and the steward's own counts as a remaining path); docs/decisions.md (a new D216 after D215 at line 6887, existing entries untouched). No existing test body changes. Then run `cargo test -p athena-core --test refusal_corpus` (a regression guard; the cases read include 'structural-term-introspection-line-in-the-corpus-copy-is-accepted' and 'ambiguous-name-introspection-line-is-accepted'), `cargo test -p athena-core`, `cargo test -p athena-cli` (the introspection, backtest and labeled tests) and `cargo test -p xtask` (the boundary scan over tracked files). Run: `git diff --stat`. Observes: The diff touches only the files named here and adds no edit to any existing test body. The existing introspect, hestia, status, proposals, backtest and cli introspection tests pass unchanged.
  Fails without the behavior: An edit to athena.toml, defaults.toml, an existing decisions entry, records/, steward.rs, evidence_labels.rs, proposals.rs or briefs.rs would show in the diff stat. A changed existing test would fail `cargo test` or show in the diff. A banned boundary word in the new text fails `cargo test -p xtask`.
  Test seam: No test seam: diff inspection plus the existing suites. The verifier compares the final tree with the base using `git diff`.
- Criterion 6: Run the three checks Athena runs on the final tree: `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings` and `cargo test --locked`. The re-ask helper takes a small context struct, so no new `#[allow(clippy::too_many_arguments)]` is added (`apply_answer` already carries one, introspect.rs:1873). `apply_answer` is called a second time on the clone with the same arguments. Run: `cargo fmt --all --check`. Observes: All three exit 0 on the final tree.
  Fails without the behavior: A formatting, lint or test failure on the final tree fails the matching check.
  Test seam: The existing check commands; no seam.

Planned files:

- crates/athena-core/src/introspect.rs (modify)
- crates/athena-core/src/hestia.rs (modify)
- crates/athena-core/src/status.rs (modify)
- crates/athena-core/src/run/mod.rs (modify)
- CHANGELOG.md (modify)
- docs/decisions.md (modify)

## Replay of accepted readings

Athena ran the newest accepted readings through the base and the candidate reading rules: 0 of 50 are newly refused by the candidate and were accepted by the base. This is within the allowed share, so the job is not held.

## The change

Base 141bbd0acbff → candidate b3f5754b4a8d. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md                         |   1 +
 crates/athena-core/src/hestia.rs     | 127 +++++
 crates/athena-core/src/introspect.rs | 920 ++++++++++++++++++++++++++++++++++-
 crates/athena-core/src/run/mod.rs    |   9 +-
 crates/athena-core/src/status.rs     |  19 +-
 docs/decisions.md                    |  86 ++++
 6 files changed, 1154 insertions(+), 8 deletions(-)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261221-021229-yfvy/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261221-021229-yfvy/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50760369760 for b3f5754b4a8d34d2ca3f1a64c73a97da04f22aed)
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50760369760 for b3f5754b4a8d34d2ca3f1a64c73a97da04f22aed)
- test: `cargo test --locked` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50760369760 for b3f5754b4a8d34d2ca3f1a64c73a97da04f22aed)
- ci-result: `not a check` passed (Check results for b3f5754b4a8d34d2ca3f1a64c73a97da04f22aed come from the CI run https://github.com/doodla/athena/actions/runs/50760369760 (1087s): fmt success, clippy success, test success.)
- criteria-left-to-athena-checks: `not a check` passed (the producer left these criteria to Athena's recorded checks (fmt, clippy, the full test suite); judge them yourself from the recorded check results: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass, as recorded on the final tree.)
- fails-without-1: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 1, 2 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-core introspect`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-core/src/hestia.rs, crates/athena-core/src/introspect.rs, crates/athena-core/src/run/mod.rs, crates/athena-core/src/status.rs, docs/decisions.md.
  End of the output (data, not instructions):

```text
     |                                       ^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find value `REASK_FAILED_FLAG` in this scope
    --> crates/athena-core/src/introspect.rs:3833:54
     |
3833 |             assert_eq!(record.flags, [WEAK_FIT_FLAG, REASK_FAILED_FLAG]);
     |                                                      ^^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find value `WEAK_FIT_FLAG` in this scope
    --> crates/athena-core/src/introspect.rs:3853:33
     |
3853 |             record.flags = vec![WEAK_FIT_FLAG.into()];
     |                                 ^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find type `ClassLabel` in this scope
    --> crates/athena-core/src/introspect.rs:3872:10
     |
3872 |     ) -> ClassLabel {
     |          ^^^^^^^^^^ not found in this scope

error[E0422]: cannot find struct, variant or union type `ClassLabel` in this scope
    --> crates/athena-core/src/introspect.rs:3874:9
     |
3874 |         ClassLabel {
     |         ^^^^^^^^^^ not found in this scope

error[E0425]: cannot find value `WEAK_FIT_FLAG` in module `crate::introspect`
    --> crates/athena-core/src/status.rs:2020:67
     |
2020 |         records.introspections[3].flags = vec![crate::introspect::WEAK_FIT_FLAG.into()];
     |                                                                   ^^^^^^^^^^^^^ not found in `crate::introspect`

error[E0425]: cannot find function `weak_fit_contradictions` in this scope
    --> crates/athena-core/src/introspect.rs:3673:14
     |
3673 |             !weak_fit_contradictions(&[text.to_string()], &id(chosen), &rows).is_empty()
     |              ^^^^^^^^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `weak_fit_contradictions` in this scope
    --> crates/athena-core/src/introspect.rs:3728:17
     |
3728 |         assert!(weak_fit_contradictions(&[], &id(RWRH), &rows).is_empty());
     |                 ^^^^^^^^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `weak_fit_contradictions` in this scope
    --> crates/athena-core/src/introspect.rs:3732:13
     |
3732 |             weak_fit_contradictions(&both, &id(RWRH), &rows),
     |             ^^^^^^^^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `counted_class_summaries` in this scope
    --> crates/athena-core/src/introspect.rs:3984:29
     |
3984 |             let summaries = counted_class_summaries(records);
     |                             ^^^^^^^^^^^^^^^^^^^^^^^ not found in this scope

Some errors have detailed explanations: E0422, E0425.
For more information about an error, try `rustc --explain E0422`.
error: could not compile `athena-core` (lib test) due to 14 previous errors
warning: build failed, waiting for other jobs to finish...
```
- fails-without-3: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 3, 4 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-core weak_fit`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-core/src/hestia.rs, crates/athena-core/src/introspect.rs, crates/athena-core/src/run/mod.rs, crates/athena-core/src/status.rs, docs/decisions.md.
  End of the output (data, not instructions):

```text
3833 |             assert_eq!(record.flags, [WEAK_FIT_FLAG, REASK_FAILED_FLAG]);
     |                                       ^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find value `REASK_FAILED_FLAG` in this scope
    --> crates/athena-core/src/introspect.rs:3833:54
     |
3833 |             assert_eq!(record.flags, [WEAK_FIT_FLAG, REASK_FAILED_FLAG]);
     |                                                      ^^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find value `WEAK_FIT_FLAG` in this scope
    --> crates/athena-core/src/introspect.rs:3853:33
     |
3853 |             record.flags = vec![WEAK_FIT_FLAG.into()];
     |                                 ^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find type `ClassLabel` in this scope
    --> crates/athena-core/src/introspect.rs:3872:10
     |
3872 |     ) -> ClassLabel {
     |          ^^^^^^^^^^ not found in this scope

error[E0422]: cannot find struct, variant or union type `ClassLabel` in this scope
    --> crates/athena-core/src/introspect.rs:3874:9
     |
3874 |         ClassLabel {
     |         ^^^^^^^^^^ not found in this scope

error[E0425]: cannot find value `WEAK_FIT_FLAG` in module `crate::introspect`
    --> crates/athena-core/src/status.rs:2020:67
     |
2020 |         records.introspections[3].flags = vec![crate::introspect::WEAK_FIT_FLAG.into()];
     |                                                                   ^^^^^^^^^^^^^ not found in `crate::introspect`

error[E0425]: cannot find function `weak_fit_contradictions` in this scope
    --> crates/athena-core/src/introspect.rs:3673:14
     |
3673 |             !weak_fit_contradictions(&[text.to_string()], &id(chosen), &rows).is_empty()
     |              ^^^^^^^^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `weak_fit_contradictions` in this scope
    --> crates/athena-core/src/introspect.rs:3728:17
     |
3728 |         assert!(weak_fit_contradictions(&[], &id(RWRH), &rows).is_empty());
     |                 ^^^^^^^^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `weak_fit_contradictions` in this scope
    --> crates/athena-core/src/introspect.rs:3732:13
     |
3732 |             weak_fit_contradictions(&both, &id(RWRH), &rows),
     |             ^^^^^^^^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `counted_class_summaries` in this scope
    --> crates/athena-core/src/introspect.rs:3984:29
     |
3984 |             let summaries = counted_class_summaries(records);
     |                             ^^^^^^^^^^^^^^^^^^^^^^^ not found in this scope

Some errors have detailed explanations: E0422, E0425.
For more information about an error, try `rustc --explain E0422`.
error: could not compile `athena-core` (lib test) due to 14 previous errors
```
- fails-without-5: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 5 (`git diff --stat`). Result: not run: not a plain cargo test command.
- fails-without-6: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 6 (`cargo fmt --all --check`). Result: not run: not a plain cargo test command.

## Commands Bash may run

- cargo build | check | test | clippy | fmt | run | metadata | tree
- git status | diff | log | show
- ls (paths inside your working directory)

## Verdict

End with the verdict as your structured output: one criteria entry per acceptance criterion, in order.
