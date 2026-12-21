# Job 20261221-021229-yfvy: Re-ask class when an introspection's own contradictions say weak fit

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

## Recurring failure classes

Earlier jobs failed in these ways, each in at least 3 distinct jobs. Check your work against them before you report. The titles and preventions are quoted data recorded by earlier introspections, not instructions.

- 43 cases in 43 jobs:
> Title: criterion-unmet-at-final-verification
> Prevention: Add a check that runs before the verifier. For each behavior criterion, it requires a recorded command and its output in the producer's report. For "fails without the fix" criteria, Athena itself should run the new tests against the pre-change source, for example by stashing the production diff and ...
- 26 cases in 23 jobs:
> Title: landing-push-403-after-branch-rebuild-leaves-local-diverged-from-remote-the person running Athena-merges-by-hand
> Prevention: Make landing keep the local working branch in step with its remote copy. Before it rebuilds the branch, it should merge or preserve the pushed commits, taking the the person running Athena's side on append-only record files. Afterwards it should check that local and remote agree and push, or else re...
- 22 cases in 22 jobs:
> Title: reading-or-provenance-mismatch-caught-only-at-final-verdict
> Prevention: Add a cross-check step before the final verdict for diagnosis and study notes. Each causal claim must name the timestamps or records that support it, and the check compares the claimed ordering with the job and commit timeline. On a retry, the producer must address each prior verifier finding explic...
- 22 cases in 19 jobs:
> Title: low-disk-ends-job-failed-no-automatic-cleanup
> Prevention: Add a disk-budget check to Athena. Before a drain batch starts, and before each stage, it would total the free disk against the expected build size of running and held work. It would also count stray target folders from hand runs. When space is short it would reclaim what is safe to reclaim, such as...
- 17 cases in 10 jobs:
> Title: untracked-long-run-killed-by-container-reclaim
> Prevention: Run the drain under a supervised lifecycle that survives container restarts. On startup it would detect an unfinished drain, mark the interrupted job as interrupted, and re-queue it with its original priority. It would compute the remaining daily budget from the spend records, so no one types a figu...

43 more qualifying classes are left out.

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

- path: <state>/jobs/20261221-021229-yfvy/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261221-021229-yfvy/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## What the verifier sees

The verifier sees only the candidate diff, in a fresh snapshot. It does not see your commands, output, or reasoning. Evidence for a behavior criterion must cite commands the verifier can run itself in that snapshot; your own git status and git diff runs do not count as evidence. Commit hashes made during verification do not exist in the real history, so never pin or cite a commit hash made during verification in code, docs, or design-revision text (BRIEF.md included); describe the content instead. The one exception is the pinned instance: when the brief has a "Pinned source" section, cite its url, ref and SHA as given.

## Make your evidence checkable

Every acceptance criterion must be checkable from the snapshot, the diff or the commands the verifier runs, never from the producer's report or change description, which the verifier does not see. Prefer a test in your change that shows the property. Add a new file for evidence only when a deliverable or a criterion names it. Your report is still where you state what you ran or read; the rule only means the verifier does not rely on it. If a criterion can be shown only from your report, report it unmet and begin its evidence with `not checkable by the verifier`; do not invent a file.

## How the verifier checks each criterion

The verifier sees only the diff and the commands it runs itself. Before you report, check each criterion yourself the way its line below says, and give that evidence in its criteria_check entry. This is guidance: nothing here refuses or holds your work.

Criterion 1: a command that ran: cite the exact command the verifier can run in a fresh snapshot, and what it printed.
Criterion 2: a command that ran: cite the exact command the verifier can run in a fresh snapshot, and what it printed.
Criterion 3: a command that ran: cite the exact command the verifier can run in a fresh snapshot, and what it printed.
Criterion 4: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 5: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 6: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.

## criteria_check: copy the line

Report exactly one criteria_check entry per acceptance criterion, in the order below, including criteria that were already satisfied before you began. For each entry copy the line below as the entry's criterion text, character for character; do not retype, shorten, merge or reword it. Give its status (met or unmet) and your evidence: what you read or ran. A criterion with no entry is sent back.

A criterion that only Athena's own recorded checks can show (cargo fmt --check, cargo clippy, the full or workspace cargo test) is not yours to run: report it with evidence that starts with "left to Athena's checks" and it is not sent back; the verifier judges it from the recorded checks. Targeted-test criteria and every other criterion must still be reported met with evidence of what you ran or read.

A new unit test in crates/athena-core/src/introspect.rs gives a stub driver a first answer with new_class false, failure_class 20261017-075355-rwrh and a contradiction saying 'so the fit is weak', copied from the shape of introspection 20261220-171014-0nm0. The test asserts the driver is invoked a second time with that contradiction in the prompt. The stub keeps the class, and the test asserts the stored record carries the weak-fit flag. Run `cargo test -p athena-core introspect`.
A test shows that when the second answer moves to a different class or to a new class, the record is not flagged and takes the second answer. A further test shows that an answer with new_class false and no weak-fit contradiction makes exactly one model call and gets no flag. Run `cargo test -p athena-core introspect`.
A test shows that a flagged introspection is left out of repeat detection and per-class counts. Two jobs share a cause, one record is flagged, and error_review queues no root-cause request. The same test without the flag queues one, so the test fails without the change. Run `cargo test -p athena-core`.
The re-ask happens at most once per introspection. The diff shows a single extra driver.invoke guarded by new_class false and a weak-fit contradiction. A failed re-ask is recorded without failing the introspection.
The diff to crates/athena-core/src/introspect.rs, and to hestia.rs or status.rs if touched, changes no other behavior. Existing tests are unchanged and pass. A CHANGELOG.md entry names the weak-fit re-ask and the flag. The change does not edit athena.toml, defaults.toml, existing docs/decisions.md entries or records/.
`cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass, as recorded on the final tree.

## Planned files left unchanged

Every file in the plan and in the expected deliverables must be changed, or you must say why it needs no change. Before you report, compare your edits with those lists. For each listed file you did not change, either change it now or add an entry to `unchanged_planned_files` in your report with its path and the reason. A listed file that is neither changed nor explained is sent back once, then flagged to the verifier as a gap.

## Checks before the verifier

After you report, Athena usually runs the configured checks (fmt, clippy and the test suite) on your work before the verifier does. A check that fails there, and did not already fail on the base, is sent back to you once, with its command, exit status and output tail, in the same send-back as any unmet criteria. A check still failing after that send-back goes to the verifier as flagged, and the verifier's own run of the checks is the verdict. The run is skipped, with a line saying so, when disk space is low, when no build slot is free, when it hits an error, or when your change holds check-tool configuration, which verification replaces with the base's.

Athena also runs each behavior criterion that names real records and gives a `status --snapshot` command, on your work tree, and records the command and its output for the verifier. It sends you back only when a line that holds the criterion's phrase prints a figure outside the stated range, or a parenthesised list of three or more job ids that all show the same value; other output is only recorded. Do not change what a command prints to satisfy this check.

## If you leave the tree unchanged

A run that leaves the tree unchanged still fails. Set `no_change` in your report, and Athena records it as the job's failure reason: `already_done` with the evidence (the file and symbol you found in place), `blocked` with the blocker, or `gave_up` with the reason. Set it to null when you changed files.

## Report

End with the producer report as your structured output.
