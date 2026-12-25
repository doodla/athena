# Job 20261224-034330-3jhg: verify "Carry approval over to a re-read with the same goal and criteria"

## Request (verbatim)

> An approved request that is read again after a config change waits for a hand-run go, even when goal and criteria are unchanged
> 
> A person approved this proposal from the steward role. Carry the work out as an ordinary change.
> Everything the proposal cites is copied below; nothing here points at a file you cannot open.
> 
> Proposal: 20261224-010045-rarm (key approval-lost-when-request-reread-with-same-goal-and-criteria), queued at 2026-12-24T01:00:45.632248334Z by the steward role.
> Rung of the requirements ladder: design-decisions.
> 
> ## Source
> 
> path records/introspections/2026-12/20261223-181918-z517.json
> ```
> {
>   "schema": "athena.introspection/1",
>   "id": "20261223-181918-z517",
>   "at": "2026-12-23T18:19:18.953901042Z",
>   "trigger": "correction",
>   "job": null,
>   "intervention": "20261223-181910-xh9v",
>   "class_of_work": "other",
>   "category": "answered-question",
>   "what_happened": "After a landing changed Athena's configuration, two urgent requests (20261221-162257-84y5 and 20261221-162303-2f9c) were read a second time. The goal and criteria did not change, and only the guessed list of files differed. The queue then passed both over until a person ran athena go. The person running Athena checked both new readings, found them faithful, and said they would start each by hand once the current job finished. The person who asked had already said to build them. No job failed and no criterion or check was involved.",
>   "failure_class": "20261223-181934-e61z",
>   "new_class": true,
>   "earlier_cases": [],
>   "decisions_matched": [],
>   "cause": "The queue treats any new reading as needing fresh approval. It does not compare the new reading with the approved one: same goal, same criteria, only a guessed file list differing. Approval therefore attaches to a particular reading and not to the request. Any landing that invalidates the earlier reading sends every waiting request back to a person.",
>   "other_causes": [
>     "The file list in a reading is a guess, so it varies between readings of the same request and looks like a change.",
>     "The owner's earlier instruction to build the requests is not recorded where the queue checks before skipping an item."
>   ],
>   "open_hypotheses": [
>     "The input does not show the exact rule that made the queue skip the items. It could be a missing carry-over of approval, or a policy that holds any re-read request."
>   ],
>   "prevention_kind": "design-change",
>   "prevention": "When a request is read again, Athena should compare the new reading with the approved one on goal, criteria and deliverables, ignoring the guessed file list. If they match, it should carry the approval over and let the queue proceed. If they differ, it should hold the request and say what changed. A request the owner has already said to build should never wait on a hand-run go. Add a test that lands a config change while two approved requests wait and checks that both still run.",
>   "proposed_request": "When a queued request is read again, for example after a landing changes athena.toml, compare the new reading with the approved reading. If the goal, acceptance criteria and deliverables are the same and only the guessed file list differs, carry the earlier approval over to the new reading and let the queue run the request without a hand-run athena go. If they differ, hold the request and record what changed. Acceptance: a test starts with two approved requests waiting, lands a config change so both are read again with only the file list different, and shows the drain runs both without a manual go. A second test shows a changed criterion is held. Add a changelog entry.",
>   "evidence": {
>     "model": "claude-sonnet-5-5",
>     "cost_usd": 0.16873790000000002,
>     "input_tokens": 4,
>     "output_tokens": 2299
>   },
>   "status": "recorded",
>   "failure": null,
>   "flags": [],
>   "dropped_ids": [],
>   "from_jev": false
> }
> ```
> 
> ## Evidence
> 
> ### 1. path records/introspections/2026-12/20261223-181918-z517.json
> ```
> {
>   "schema": "athena.introspection/1",
>   "id": "20261223-181918-z517",
>   "at": "2026-12-23T18:19:18.953901042Z",
>   "trigger": "correction",
>   "job": null,
>   "intervention": "20261223-181910-xh9v",
>   "class_of_work": "other",
>   "category": "answered-question",
>   "what_happened": "After a landing changed Athena's configuration, two urgent requests (20261221-162257-84y5 and 20261221-162303-2f9c) were read a second time. The goal and criteria did not change, and only the guessed list of files differed. The queue then passed both over until a person ran athena go. The person running Athena checked both new readings, found them faithful, and said they would start each by hand once the current job finished. The person who asked had already said to build them. No job failed and no criterion or check was involved.",
>   "failure_class": "20261223-181934-e61z",
>   "new_class": true,
>   "earlier_cases": [],
>   "decisions_matched": [],
>   "cause": "The queue treats any new reading as needing fresh approval. It does not compare the new reading with the approved one: same goal, same criteria, only a guessed file list differing. Approval therefore attaches to a particular reading and not to the request. Any landing that invalidates the earlier reading sends every waiting request back to a person.",
>   "other_causes": [
>     "The file list in a reading is a guess, so it varies between readings of the same request and looks like a change.",
>     "The owner's earlier instruction to build the requests is not recorded where the queue checks before skipping an item."
>   ],
>   "open_hypotheses": [
>     "The input does not show the exact rule that made the queue skip the items. It could be a missing carry-over of approval, or a policy that holds any re-read request."
>   ],
>   "prevention_kind": "design-change",
>   "prevention": "When a request is read again, Athena should compare the new reading with the approved one on goal, criteria and deliverables, ignoring the guessed file list. If they match, it should carry the approval over and let the queue proceed. If they differ, it should hold the request and say what changed. A request the owner has already said to build should never wait on a hand-run go. Add a test that lands a config change while two approved requests wait and checks that both still run.",
>   "proposed_request": "When a queued request is read again, for example after a landing changes athena.toml, compare the new reading with the approved reading. If the goal, acceptance criteria and deliverables are the same and only the guessed file list differs, carry the earlier approval over to the new reading and let the queue run the request without a hand-run athena go. If they differ, hold the request and record what changed. Acceptance: a test starts with two approved requests waiting, lands a config change so both are read again with only the file list different, and shows the drain runs both without a manual go. A second test shows a changed criterion is held. Add a changelog entry.",
>   "evidence": {
>     "model": "claude-sonnet-5-5",
>     "cost_usd": 0.16873790000000002,
>     "input_tokens": 4,
>     "output_tokens": 2299
>   },
>   "status": "recorded",
>   "failure": null,
>   "flags": [],
>   "dropped_ids": [],
>   "from_jev": false
> }
> ```
> 
> ### 2. path records/interventions/2026-12/20261223-181910-xh9v.json
> ```
> {
>   "schema": "athena.intervention/1",
>   "id": "20261223-181910-xh9v",
>   "at": "2026-12-23T18:19:10.780037447Z",
>   "what": "Read the second readings of 20261221-162257-84y5 and 20261221-162303-2f9c, judged both faithful to the request, and will start each with athena go once the queue has finished its current job",
>   "why": "After a landing changed Athena's configuration, both urgent requests were read again. The goal and criteria stayed the same; only the guessed list of files differed, and the queue then passed both over until a person ran athena go. The person who asked had already said to build them. Every landing of Athena's own code can set this off again for each request still waiting",
>   "class_of_work": "other",
>   "category": "answered-question",
>   "job": null,
>   "source": "user",
>   "with_staged_changes": false
> }
> ```
> 
> ### 3. job 20261221-162257-84y5
> Request:
> ```
> Priority: high
> 
> Don't blame a job for a test that was already failing before its change.
> 
> Sri on 21 December: "build all five". Earlier, about checks that stop work landing: "Fix this shit. I can't believe we have arbitrary checks which prevent work from landing".
> 
> What we see: any failing test fails the job, even a test that also fails on the base code without the change. In the week to 21 December about five otherwise sound jobs were rejected this way (an intermittent build-folder test among them), and their verifiers said the failure was unrelated to the change. Baseline runs and per-test comparisons already record that a test also fails on the base, but nothing acts on that. Today's run logged "baseline: test FAILED" on the base itself.
> 
> Wanted: a test that also fails on the base code (or fails intermittently there) does not count against the job; the job is judged on what its change made worse. Record which tests were excused and why, so a test that is always excused becomes visible as its own problem.
> ```
> Read as: Excuse tests that also fail on the base; record why (code). A failing test that also fails on the base commit, or fails intermittently there (shown by re-running the newly failing tests on the base), stops blocking the verdict; the job is judged on tests its change made worse. Each excused test is recorded with its reason on the check record and listed in the verdict, with a cross-job count so an always-excused test shows up. Audience: Sri and the verdict logic.
> Outcome: landed. verified and landed
> 
> 
> ### 4. job 20261221-162303-2f9c
> Request:
> ```
> Priority: high
> 
> Link each failure cause to the change that fixed it, and count only sightings after that change.
> 
> Sri on 21 December: "build all five" and, about repeat filings: "What's the underlying issue there. If something was fixed, why is it getting pointed to again".
> 
> What we see: Athena counts sightings of a cause forever and never records which change fixed it; a cause counts as addressed when a request for it lands, not when the failure stops. On 21 December Hestia filed a repeated failure ("the reading cited past jobs by id but nothing resolved those ids to their deliverables") from 5 sightings, all between 29 October and 10 November. The checker showed in 2 minutes that today's code already handles it, with an existing test, and the job was rejected ($1.37). In the same week one cause had been filed 9 times and another 6.
> 
> Wanted: each cause records the change that fixed it; only sightings after that change count; a sighting after a fix is reported as "the fix did not work", which is the useful signal. Before filing, Hestia checks whether the failure still happens on today's code.
> ```
> Read as: Link repeated causes to their fixing change; count only later sightings (code). Hestia's repeated-cause review records the landed request that fixed each cause, counts only sightings recorded after that landing, and reports a later sighting as "the fix did not work". Before filing, error_review skips causes with no sighting after the fix. Goal: stop repeat filings like the rejected 21 December one ($1.37). Audience: Sri and `athena status` readers.
> Outcome: rejected. the final verdict is fail: the reading misread the request; the verifier's verdict is fail; 3 blocker or major finding(s)
> 
> 
> ### 5. commit 2dfa1903c
> ```
> 2dfa1903cf9395b8798c7874f13188b85feb5f93
> Read again: the configuration changed before dispatch
> 
> A reading is valid only for the configuration it was made under (D38).
> ```
> 
> ### 6. commit b1e9da3f8
> ```
> b1e9da3f80f43d3117fbe13a4b03e990046ac2b1
> Read again: the configuration changed before dispatch
> 
> A reading is valid only for the configuration it was made under (D38).
> ```

## Reading (accepted by the user)

When a queued, approved request is read again (config or measured numbers changed), a non-interactive go (drain, --yes) accepts the new reading if capability, class of work and acceptance criteria match the approved one, ignoring the guessed deliverable file list; the re-read brief tells the reader to reuse the approved criteria verbatim so they match. A changed criterion is held and the hold says what changed. Audience: Sri and whoever runs the drain. Jobs 20261221-162257-84y5 and 20261221-162303-2f9c are only the cases that surfaced this; neither is redone.

Assumptions:
- Code survey: read crates/athena-core/src/reading.rs (same_scope, lines 126-143: compares capability, class_of_work and deliverable path+action; ignores criteria), crates/athena-core/src/run/mod.rs (dispatch, lines 1135-1194: config or numbers changed -> reread_after_configuration_change -> AcceptedBy::Flag plus same_scope goes on, else GoResult::Reread), crates/athena-core/src/run/pin.rs (read_again_after_misread and reread_after_configuration_change, both callers of the rule), crates/athena-core/src/steward.rs (reread_changed_scope uses same_scope), crates/athena-cli/src/drain.rs (lines 5833-5889: drain calls go_with_stages with AcceptedBy::Flag and reports 'scope differs ... needs accepting'), crates/athena-cli/tests/drain.rs (drain_after_config_change, readings_then, and the two existing re-read tests at 4425 and 4447), crates/athena-context/src/briefs/reader.rs (the '# Earlier readings' section of the reader brief). Entry point and order: drain -> go -> dispatch -> config hash compare -> re-read -> same_scope. No new record type or data file is added, so the records allow-list is untouched. The property is measured directly: a drain over a fixture repository with a committed athena.toml change, asserting the jobs ran and landed.
- Root cause, from the code: same_scope compares the deliverable file list, which is a guess and varies between readings, and does not compare criteria. So a faithful re-read with a different file list is held. This settles the introspection's open hypothesis: it is the comparison, not a blanket hold policy.
- The request says compare 'goal, acceptance criteria and deliverables' but ignore 'the guessed file list'. In a reading, the deliverables are the guessed file list. I read this as: compare capability, class of work and acceptance criteria (kind and text); ignore deliverable paths, actions and probabilities, title, summary wording and forecasts. A decline (no capability) never matches.
- Criteria text is written by a model and would rarely repeat word for word. To make the comparison hold, the re-read reader brief (the existing '# Earlier readings' section, which is outside the fixed prompt token budgets) tells the reader to reuse the approved criteria verbatim when the request text is unchanged. Comparison is exact on kind and whitespace-trimmed text, in order-insensitive form.
- 'Record what changed' is met by the drain report reason and the progress line naming which of capability, class of work or criteria differed. No new record schema is added.
- Job 20261221-162257-84y5 (landed, verdict pass): its four minor/nit findings concern test excusal and do not apply to this change; its landed work is kept untouched. Files it changed that this change also touches (CHANGELOG.md, docs/decisions.md, crates/athena-core/src/reading.rs, crates/athena-core/src/run/mod.rs) are edited only for the re-read rule.
- Job 20261221-162303-2f9c (rejected, misread): its findings concern Hestia's fix link and sighting cut-off and are not addressed here; that request needs its own retry. Its candidate work is not picked up. CHANGELOG.md and docs/decisions.md are edited here only for the re-read rule.
- Existing code: the change extends same_scope in crates/athena-core/src/reading.rs, dispatch in crates/athena-core/src/run/mod.rs, the drain reason in crates/athena-cli/src/drain.rs and the test helpers drain_after_config_change and readings_then in crates/athena-cli/tests/drain.rs; it adds no parallel mechanism.
- athena.toml and defaults.toml are not changed; tests change a fixture configuration only (as with_job_usd does today).

## Acceptance criteria

1. [behavior] A new test in crates/athena-cli/tests/drain.rs queues two requests, reads both (approved, waiting), commits a reading-relevant athena.toml change to the fixture, and has the reader return for each the same capability, class and criteria but a different deliverable file list. One real drain (drain::drain with RealSteps) re-reads both and runs both: report.landed is 2, no job has outcome 'needs accepting', and each job's accepted_reading is 2. Check: cargo test -p athena-cli --test drain, naming the new test. The test fails on the base code, where same_scope compares deliverables.
2. [behavior] A second new test in crates/athena-cli/tests/drain.rs re-reads a request with one criterion's text changed and the deliverables unchanged. The drain does not run it: the job stays Proposed, its outcome is 'needs accepting', and the report reason names the criteria as what changed. Check: cargo test -p athena-cli --test drain, naming the new test. It fails on the base code, where criteria are not compared.
3. [behavior] A unit test in crates/athena-core/src/reading.rs shows same_scope is true for two readings with equal capability, class and criteria but different deliverables, false when a criterion's text or kind differs, false when capability or class differs, and false for a decline. Check: cargo test -p athena-core, naming the test.
4. [behavior] A test in crates/athena-context/src/briefs.rs shows a re-read reader brief with an earlier reading carries, under '# Earlier readings', that reading's criteria and an instruction to reuse them verbatim when the request is unchanged; a first-read brief carries no such instruction. Check: cargo test -p athena-context, naming the test.
5. [content] In the diff, same_scope in crates/athena-core/src/reading.rs no longer compares deliverable paths and does compare acceptance criteria, and its doc comment says so; the hold path in crates/athena-core/src/run/mod.rs or crates/athena-cli/src/drain.rs states which of capability, class of work or criteria differed. Any existing test whose expectation changes because of the new rule (for example in crates/athena-core/src/steward.rs or run/tests.rs) is updated in the diff with the reason visible in the test.
6. [content] CHANGELOG.md has an Unreleased entry for the carried-over approval. docs/decisions.md gets a new appended decision with a Provenance bullet citing introspection 20261223-181918-z517; no existing decision is edited. Only the deliverables change; athena.toml and defaults.toml do not.
7. [behavior] The existing tests a_relevant_config_change_rereads_and_drain_accepts_a_reading_of_the_same_scope and a_reread_whose_scope_changed_is_left_for_a_person_and_is_not_a_failure still pass, and the recorded fmt, clippy and test checks pass on the final tree (D115).
8. [behavior] Outcome check for Sri and whoever runs the drain: after a config change, every approved waiting request whose re-read keeps capability, class and criteria lands through the drain with no hand-run athena go, and one whose criterion changed is held with the difference named. Check: the two new drain tests above, run with cargo test -p athena-cli --test drain.

## Expected deliverables

- crates/athena-core/src/reading.rs (modify)
- crates/athena-cli/tests/drain.rs (modify)
- CHANGELOG.md (modify)
- docs/decisions.md (modify)
- crates/athena-core/src/run/mod.rs (modify)
- crates/athena-cli/src/drain.rs (modify)
- crates/athena-context/src/briefs/reader.rs (modify)
- crates/athena-context/src/briefs.rs (modify)
- crates/athena-core/src/run/pin.rs (modify)
- crates/athena-core/src/steward.rs (modify)
- crates/athena-core/src/run/tests.rs (modify)
- crates/athena-core/src/run_pin_tests.rs (modify)
- crates/athena-cli/tests/lifecycle.rs (modify)
- docs/design/job-planning.md (modify)
- docs/decision-links.toml (modify)

## Out of scope

- Redoing or changing the work of job 20261221-162257-84y5: its other candidate files are not touched: crates/athena-cli/src/display.rs, crates/athena-cli/tests/introspection.rs, crates/athena-cli/tests/status_durations.rs, crates/athena-core/src/checks.rs, crates/athena-core/src/gate_counts.rs, crates/athena-core/src/introspect.rs, crates/athena-core/src/reading/retry.rs, crates/athena-core/src/routing.rs, crates/athena-core/src/run/checks.rs, crates/athena-core/src/run/close.rs, crates/athena-core/src/run/send_back.rs, crates/athena-core/src/scope_guard.rs, crates/athena-core/src/status.rs, crates/athena-core/src/verify.rs, crates/athena-data/src/records.rs, docs/records.md.
- Retrying rejected job 20261221-162303-2f9c or fixing its findings: its candidate work is dropped here and these files are not touched: crates/athena-cli/src/display.rs, crates/athena-core/src/hestia.rs, crates/athena-core/src/learning.rs, crates/athena-core/src/plan.rs, crates/athena-core/src/status.rs, crates/athena-core/tests/refusal_corpus.rs, docs/design/hestia.md.
- Changing athena.toml, defaults.toml, CI workflows or the fixed prompt files under crates/*/prompts/.
- Changing which configuration keys invalidate a reading (D38), or removing the re-read itself.
- A new record type for the comparison; editing existing decisions or anything under records/.
- Carrying approval over for an interactive go (AcceptedBy::User), a reader error, or a decline.

## User defaults that apply

- root-cause: Fix the root cause, not the symptom or the one instance that surfaced. The fault is fixed where it originates; when that lies outside the job's scope, name it and propose the fix rather than working around it. The change description names the root cause and why the change addresses it. The root-cause fix is the one focused change. Here: Fix the comparison rule (same_scope) that every re-read path uses, not only the config-change case.
- behavior-evidence: Acceptance criteria must check the requested behavior happening, not that types, files or wiring exist. A protection or denial test first shows the action succeeds without the protection, as the same user and in the same environment the real component runs as (root), then shows the action is refused. It fails, not skips or passes silently, if the environment cannot enforce the protection; a file mode that root bypasses is not proof. Worked examples are in docs/design/defaults-loop.md section 3.7. Here: Criteria run a real drain over a fixture with a committed config change and assert the jobs landed or were held.
- outcome-check: The outcome is the check behind the work, not the activity done. For audience-facing quality, a fresh model reader that took no part in the work rates the live result as a newcomer, and a rating below 4 of 5 blocks completion. Prose-only: no loop code computes the rating yet. Here: A criterion states the outcome: approved requests run without a hand-run go; changed criteria are held.
- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: New unit and drain tests; fmt, clippy and test checks pass on the final tree.
- mechanism: Rules that matter are enforced by mechanism, or explicitly marked prose-only. Here: The carry-over is enforced in code by same_scope; the verbatim-reuse instruction is prose in the brief and the comparison is the mechanism that holds a drifted reading.
- designed: Significant designs are written down with alternatives and reviewed before they are built. Here: The rule change is written as a new appended decision with Provenance.
- small: Prefer one focused change; size is a design choice, not a wish list. Here: One rule change and its tests; neither earlier job is redone.
- no-empty-success: An empty queue or finished list never counts as success on its own. Success needs a check of the outcome the list stood for. Prose-only: no loop code enforces it yet. Here: The drain test asserts report.landed is 2, not just that the queue is empty.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.


## Planned demonstrations (round 2)

A critic accepted these demonstrations before the change was made. Judge the request and the criteria first, and run each demonstration that applies to a behavior criterion. A changed file that was not planned, or a planned file that did not change, is a finding only when it leaves a criterion unshown or adds scope.

- Criterion 1: New drain test over a real fixture repository with a committed athena.toml change. Queue two requests, read each with `AcceptedBy::User` so each waits Proposed with a stored reading, `commit_config(&fx, &with_job_usd(&test_config(), "51.0"))`, then run one `drain::drain(&real_steps(&athena, &lander), work_everything(), &Quiet)`. Run: `cargo test -p athena-cli --test drain a_config_change_reread_with_only_a_different_file_list_runs_both_approved_requests`. Observes: Four reader calls (two before the change, two after, each after-reading listing different deliverables from its first with identical criteria); report.landed == 2; no job line has outcome 'needs accepting'; each job's `job.accepted_reading == Some(2)` read back from `Records::load(&fx.git, &fx.head())`.
  Fails without the behavior: On the base code `same_scope` compares deliverable path+action (reading.rs:139-142), so both re-reads are handed back: report.landed is 0, both outcomes are 'needs accepting' and accepted_reading stays 1; the landed == 2 assertion fails.
  Test seam: Production entry point `drain::drain` over `RealSteps` -> `Athena::go_with_stages(.., AcceptedBy::Flag, ..)` (drain.rs:5833-5835) -> `dispatch` (run/mod.rs:1135) -> config-hash compare (1163-1164) -> `reread_after_configuration_change` -> `scope_differences`. Guards: the job is Proposed with a stored reading, and the changed key is in `Config::reading_inputs` (job usd, as the existing test at tests/drain.rs:4427 does). Fixtures that exist today: `Fixture::new`, `commit_config` (drain.rs:4261), `real_steps` (6181), `work_everything` (6208), `RecordingLander`, `rated_scenario_in` (7742), `default_reading` (common/mod.rs:493). Fake: a scripted reader passed to `fx.athena(script)`. Step 6 adds one helper, `readings_by_call(Vec<Scenario>)`, in the style of `killing_then_two_studies` (drain.rs:7071): reader call n is answered by scenario n (the last one repeats) and every other role by the scenario of the latest reader call. Scenarios: calls 1-2 are `rated_scenario_in("demo")` with `reading["deliverables"]` replaced by the default README.md modify (same criteria, different file list); call 3 is `rated_scenario_in("demo")` and call 4 `rated_scenario_in("other")` so each job lands its own study. The fixture config has max_concurrency 1 (tests/common/mod.rs:63-68), so the two jobs run one after the other. The helper only picks canned model output; the comparison under test is not in it.
- Criterion 2: New drain test reusing `drain_after_config_change` (drain.rs:4366) and `readings_then` (4349). First reading is `Scenario::default()`. The later one is `Scenario::default()` with the same README.md deliverable and its content criterion changed to 'README.md ends with a friendly greeting line'. The config change is `with_job_usd(&test_config(), "51.0")`. Run: `cargo test -p athena-cli --test drain a_reread_with_a_changed_criterion_is_held_and_names_the_criteria`. Observes: report.landed == 0; one job line with outcome 'needs accepting' whose reason contains 'scope differs' and 'differs in: criteria'; Records show the job Proposed with two readings and `job` None (not dispatched); `report.queued` is empty; a note says 'is left queued' and 'athena go'.
  Fails without the behavior: On the base code criteria are not compared and the deliverables are identical, so the re-read is accepted: landed is 1 and the outcome is 'passed', so the 'needs accepting', Proposed and reason assertions fail.
  Test seam: Entry point `drain::drain` over `RealSteps` -> `dispatch` -> `scope_differences` -> the drain Run reason (drain.rs:5879-5884, built from the job's last two stored readings through `athena_core::reading::scope_differences`). `drain_after_config_change`, `readings_then`, `reading(..)` (common/mod.rs:450) and `Scenario` all exist today; the only new thing is the test's own `later` scenario.
- Criterion 3: Unit test in the `tests` module of reading.rs. It builds one base `Reading` (`change_reading()` at reading.rs:3052 or `reading_with_criterion` at 5432) and clones variants. Run: `cargo test -p athena-core --lib same_scope_compares_capability_class_and_criteria_and_ignores_deliverables_and_limit_criteria`. Observes: `same_scope` is true when only deliverables differ (path, action, probability), title or summary differ, and criteria are reordered or differ in whitespace. It is false, with `scope_differences` returning exactly [Criteria], when a criterion's text differs, its kind differs, or one is added or removed. It is false with [Capability] when the capability differs, and with [ClassOfWork] when the class differs; a decline (capability None) on either side is false. Two readings that differ only in a `LIMIT_CRITERION_PREFIX` criterion's number (or one has an extra prefixed criterion) are the same scope, and so are two readings that also differ in `config_sha256`, which is the mixed config-plus-numbers re-read of a structural pass. A prefixed-criterion difference alongside a changed ordinary criterion is still [Criteria].
  Fails without the behavior: The base `same_scope` returns false when only deliverables differ and true when only a criterion differs, so two assertions fail; `scope_differences` does not exist, so the test does not compile.
  Test seam: Direct call to the pure functions `crate::reading::{same_scope, scope_differences}` on records built in the test; no fake. `change_reading` and `reading_with_criterion` exist today; `scope_differences` is added by step 1. Two companion tests: steward.rs `a_structural_pass_reread_whose_limit_numbers_moved_under_new_settings_is_listed_read` (two stored readings with different config hashes and different prefixed criterion text; `queued_work` lists the job read), and the existing run/tests.rs:3655 test, which covers `dispatch`.
- Criterion 4: Unit test in the `tests` module of briefs.rs, built like the neighbouring earlier-reading tests (briefs.rs:6143-6169): `reader_inputs(&reading())` (briefs.rs:5144), then `inputs.history = vec![(reading(), None)]`, then `reader_brief`. A second input has empty history. Run: `cargo test -p athena-context --lib reader_brief_earlier_readings_tell_the_reader_to_reuse_the_criteria_verbatim`. Observes: With history, the text after '# Earlier readings' lists the earlier criteria as '- [kind] text' and contains the instruction to keep them word for word unless the request, a reply above, or the rules and settings now in force call for a change, and does not contain 'held'. With empty history the brief has no '# Earlier readings' heading and none of the instruction.
  Fails without the behavior: The base brief prints the earlier criteria but no reuse instruction, so the instruction assertion fails.
  Test seam: `athena_context::reader_brief` (called from reading.rs:713), driven with `ReaderInputs` built directly. The instruction is added by step 3 in `earlier_readings_section` (reader.rs:643). Existing: `reader_inputs` and `reading()`.
- Criterion 5: Review the diff, and run the tests that carry the changed expectations and the misread-path test. Run: `git diff -- crates/athena-core/src/reading.rs crates/athena-core/src/run/mod.rs crates/athena-core/src/run/pin.rs crates/athena-cli/src/drain.rs crates/athena-core/src/steward.rs crates/athena-core/src/run/tests.rs && cargo test -p athena-core --lib steward a_misread a_reread_the_refusal_checks structural_pass_remeasure`. Observes: `scope_differences` and `same_scope` no longer read `deliverables` and do compare `acceptance_criteria`; the doc comment says deliverables are ignored, criteria are compared and limit criteria written by code health are left out. `dispatch` prints a line naming 'capability', 'class of work' or 'criteria' when it holds a Flag re-read, and drain.rs builds the same names into the reason. Changed tests each carry a comment giving the reason: steward.rs `a_reread_after_a_settings_change_with_a_changed_scope_is_left_for_a_person` and `a_persons_correction_under_changed_settings_is_not_held_back` (second reading's criterion text differs); `a_reread_after_a_settings_change_with_the_same_scope_is_listed_read` (a different deliverable path, still listed); run/tests.rs:2779 (class changes instead of the path); tests/drain.rs 4447 and 4492 (criterion text differs). New run/tests.rs `a_misread_reread_with_changed_criteria_and_deliverables_carries_on_under_flag` returns `GoResult::Finished`, the planner ran twice, and the new job's reading holds the changed criterion text; the producer and verifier outputs of that test have the criterion text rewritten to match so the job can land.
- Criterion 6: Content review plus the decision-links check. Run: `grep -n "z517\|Amends D202" docs/decisions.md; grep -n "D225" docs/decision-links.toml; grep -n "Unreleased" CHANGELOG.md; cargo test -p athena-data --lib decision_links`. Observes: CHANGELOG.md has a new bullet at the top of `## [Unreleased]` / `### Changed` naming the root cause, the fix, the misread-path and limit-criteria limits, the tests, the changed fixtures and the live requests 20261221-162257-84y5 and 20261221-162303-2f9c. docs/decisions.md ends with a new `## D225 · ...` entry whose Provenance bullet cites introspection 20261223-181918-z517 (and intervention 20261223-181910-xh9v) and which says 'Amends D202 in prose only'; `git diff -- docs/decisions.md` shows only appended lines. docs/decision-links.toml gains one [[link]] older = "D202", newer = "D225", status = "amended" (the file header rule); the decision_links test passes. `git diff -- athena.toml defaults.toml` is empty.
- Criterion 7: Run the two named tests, then the three recorded checks on the final tree. The second test's fixture changed (its later reading's content criterion text now differs, as well as the deliverable), as the changelog and D225 state; its assertions did not change. Run: `cargo test -p athena-cli --test drain a_relevant_config_change_rereads_and_drain_accepts_a_reading_of_the_same_scope a_reread_whose_scope_changed_is_left_for_a_person_and_is_not_a_failure && cargo fmt --all --check && cargo clippy --all-targets --locked -- -D warnings && cargo test --locked`. Observes: Both named tests pass; fmt, clippy and the full test suite pass. The suite includes `structural_pass_remeasure_*` (run/tests.rs:3605-3765), `a_misread_verdict_reads_the_request_again_and_carries_on` (2508), the refusal corpus and the budgets test.
  Fails without the behavior: Without the fixture edit the second existing test fails under the new rule: its later reading differs only in deliverables, so it would be accepted and landed instead of held. That shows the edit is needed and the new rule applies. The first test is unchanged and passes only if same scope still goes on.
  Test seam: Existing tests drive `drain::drain` over `RealSteps` with `drain_after_config_change` (drain.rs:4366), which exists. The second test's `later` scenario is edited in step 6.
- Criterion 8: The two new drain tests are the outcome check: after a committed config change, approved waiting requests whose re-read keeps capability, class and criteria land through a real drain with no hand-run `athena go`, and a request whose criterion changed is held with the difference named. Run: `cargo test -p athena-cli --test drain a_config_change_reread_with_only_a_different_file_list_runs_both_approved_requests a_reread_with_a_changed_criterion_is_held_and_names_the_criteria`. Observes: The first gives landed 2 with accepted_reading 2 on both jobs; the second gives landed 0, outcome 'needs accepting' and a reason naming 'criteria'. Both assert on `Records` read back from the fixture repository, not on a stub.
  Fails without the behavior: On the base code the first test lands 0 and the second lands 1; both fail.
  Test seam: As criteria 1 and 2: `drain::drain` over `RealSteps`, the `Fixture` repository, `commit_config`, scripted model output. All exist except the `readings_by_call` helper added in step 6.

Planned files:

- crates/athena-core/src/reading.rs (modify)
- crates/athena-core/src/run/mod.rs (modify)
- crates/athena-core/src/run/pin.rs (modify)
- crates/athena-core/src/steward.rs (modify)
- crates/athena-core/src/run/tests.rs (modify)
- crates/athena-cli/src/drain.rs (modify)
- crates/athena-cli/tests/drain.rs (modify)
- crates/athena-context/src/briefs/reader.rs (modify)
- crates/athena-context/src/briefs.rs (modify)
- CHANGELOG.md (modify)
- docs/decisions.md (modify)
- docs/decision-links.toml (modify)
- docs/design/job-planning.md (modify)

## Replay of accepted readings

Athena ran the newest accepted readings through the base and the candidate reading rules: 0 of 50 are newly refused by the candidate and were accepted by the base. This is within the allowed share, so the job is not held.

## The change

Base f726e217d0de → candidate 7d456e337257. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md                               |   5 +
 crates/athena-cli/src/drain.rs             |  36 +++++-
 crates/athena-cli/tests/drain.rs           | 149 +++++++++++++++++++++++-
 crates/athena-context/src/briefs.rs        |  37 ++++++
 crates/athena-context/src/briefs/reader.rs |   4 +
 crates/athena-core/src/reading.rs          | 180 +++++++++++++++++++++++++++--
 crates/athena-core/src/run/mod.rs          |  30 +++--
 crates/athena-core/src/run/pin.rs          |  33 ++++--
 crates/athena-core/src/run/tests.rs        |  87 +++++++++++++-
 crates/athena-core/src/steward.rs          |  49 +++++++-
 docs/decision-links.toml                   |   8 ++
 docs/decisions.md                          |  66 +++++++++++
 docs/design/job-planning.md                |   5 +-
 13 files changed, 642 insertions(+), 47 deletions(-)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261224-034330-3jhg/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261224-034330-3jhg/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/51556664409 for 7d456e3372574dbf8c528c1a93f13de9772a4245)
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/51556664409 for 7d456e3372574dbf8c528c1a93f13de9772a4245)
- test: `cargo test --locked` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/51556664409 for 7d456e3372574dbf8c528c1a93f13de9772a4245)
- ci-result: `not a check` passed (Check results for 7d456e3372574dbf8c528c1a93f13de9772a4245 come from the CI run https://github.com/doodla/athena/actions/runs/51556664409 (1131s): fmt success, clippy success, test success.)
- fails-without-1: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 1 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-cli --test drain a_config_change_reread_with_only_a_different_file_list_runs_both_approved_requests`, exit code 101. Result: the named test command failed without the fix (exit 101).
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/drain.rs, crates/athena-context/src/briefs/reader.rs, crates/athena-core/src/reading.rs, crates/athena-core/src/run/mod.rs, crates/athena-core/src/run/pin.rs, crates/athena-core/src/steward.rs, docs/decision-links.toml, docs/decisions.md, docs/design/job-planning.md.
  End of the output (data, not instructions):

```text
   Compiling syn v2.0.119
   Compiling athena-score v0.1.0 (<job>/revert/crates/athena-score)
   Compiling athena-gate v0.1.0 (<job>/revert/crates/athena-gate)
   Compiling athena-context v0.1.0 (<job>/revert/crates/athena-context)
   Compiling athena-agent v0.1.0 (<job>/revert/crates/athena-agent)
   Compiling toml_edit v0.23.10+spec-1.0.0
   Compiling colorchoice v1.0.5
   Compiling anstyle-query v1.1.5
   Compiling anstyle v1.0.14
   Compiling is_terminal_polyfill v1.70.2
   Compiling athena-core v0.1.0 (<job>/revert/crates/athena-core)
   Compiling anstream v1.0.0
   Compiling strsim v0.11.1
   Compiling heck v0.5.0
   Compiling clap_lex v1.1.1
   Compiling clap_builder v4.6.7
   Compiling clap_derive v4.6.7
   Compiling athena-testkit v0.1.0 (<job>/revert/crates/athena-testkit)
   Compiling clap v4.6.7
   Compiling athena-cap-study v0.1.0 (<job>/revert/crates/athena-cap-study)
   Compiling athena-cap-change v0.1.0 (<job>/revert/crates/athena-cap-change)
   Compiling athena-cli v0.1.0 (<job>/revert/crates/athena-cli)
    Finished `test` profile [unoptimized + debuginfo] target(s) in 49.22s
     Running tests/drain.rs (<job>/target/verify/debug/deps/drain-0a66305de0380fc8)

running 1 test
test a_config_change_reread_with_only_a_different_file_list_runs_both_approved_requests ... FAILED

failures:

---- a_config_change_reread_with_only_a_different_file_list_runs_both_approved_requests stdout ----

thread 'a_config_change_reread_with_only_a_different_file_list_runs_both_approved_requests' (18976) panicked at crates/athena-cli/tests/drain.rs:4557:5:
assertion `left == right` failed: stopped     queue empty: nothing was left to work; this is not success
job         20261224-095400-xejk (item 20261224-095400-xejk) needs accepting · $0.01 · not attempted · the request was read again after a configuration change and the new reading's scope differs from the earlier one; the reading needs accepting (`athena go 20261224-095400-xejk`)
job         20261224-095401-fvec (item 20261224-095401-fvec) needs accepting · $0.01 · not attempted · the request was read again after a configuration change and the new reading's scope differs from the earlier one; the reading needs accepting (`athena go 20261224-095401-fvec`)
spent       $0.02 of $100.00
landed      0
rating      none (target 5); no rating was taken after a landing
page        unchanged: nothing landed in this run
plan        group 1: 20261224-095400-xejk
plan        group 2: 20261224-095401-fvec
plan        group sizes 1, 1; unplanned 0
note        item 20261224-095400-xejk is left queued: the request was read again after a configuration change and the new reading's scope differs from the earlier one; the reading needs accepting (`athena go 20261224-095400-xejk`)
note        item 20261224-095401-fvec is left queued: the request was read again after a configuration change and the new reading's scope differs from the earlier one; the reading needs accepting (`athena go 20261224-095401-fvec`)
queued      nothing

  left: 0
 right: 2
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace


failures:
    a_config_change_reread_with_only_a_different_file_list_runs_both_approved_requests

test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 281 filtered out; finished in 5.98s

error: test failed, to rerun pass `-p athena-cli --test drain`
error: 1 target failed:
    `-p athena-cli --test drain`
```
- fails-without-2: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 2 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-cli --test drain a_reread_with_a_changed_criterion_is_held_and_names_the_criteria`, exit code 101. Result: the named test command failed without the fix (exit 101).
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/drain.rs, crates/athena-context/src/briefs/reader.rs, crates/athena-core/src/reading.rs, crates/athena-core/src/run/mod.rs, crates/athena-core/src/run/pin.rs, crates/athena-core/src/steward.rs, docs/decision-links.toml, docs/decisions.md, docs/design/job-planning.md.
  End of the output (data, not instructions):

```text
    Finished `test` profile [unoptimized + debuginfo] target(s) in 0.05s
     Running tests/drain.rs (<job>/target/verify/debug/deps/drain-0a66305de0380fc8)

running 1 test
test a_reread_with_a_changed_criterion_is_held_and_names_the_criteria ... FAILED

failures:

---- a_reread_with_a_changed_criterion_is_held_and_names_the_criteria stdout ----

thread 'a_reread_with_a_changed_criterion_is_held_and_names_the_criteria' (20557) panicked at crates/athena-cli/tests/drain.rs:4603:5:
assertion `left == right` failed: stopped     queue empty: nothing was left to work; this is not success
job         20261224-095407-tszv (item 20261224-095407-tszv) passed · $0.04 · landed · verified and landed
spent       $0.05 of $100.00
landed      1
rating      3/5 against a target of 5, taken after a landing: below the target
outcome     no landing changed the outcome: none touched studies/, the site generator or the publish workflow, so the page is as it was and a rating cannot meet the target
plan        group 1: 20261224-095407-tszv
plan        group sizes 1; unplanned 0
queued      nothing

  left: 1
 right: 0
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace


failures:
    a_reread_with_a_changed_criterion_is_held_and_names_the_criteria

test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 281 filtered out; finished in 10.39s

error: test failed, to rerun pass `-p athena-cli --test drain`
error: 1 target failed:
    `-p athena-cli --test drain`
```
- fails-without-3: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 3 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-core --lib same_scope_compares_capability_class_and_criteria_and_ignores_deliverables_and_limit_criteria`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/drain.rs, crates/athena-context/src/briefs/reader.rs, crates/athena-core/src/reading.rs, crates/athena-core/src/run/mod.rs, crates/athena-core/src/run/pin.rs, crates/athena-core/src/steward.rs, docs/decision-links.toml, docs/decisions.md, docs/design/job-planning.md.
  End of the output (data, not instructions):

```text
5483 |             scope_differences(&two, &base),
     |             ^^^^^^^^^^^^^^^^^ not found in this scope

error[E0433]: cannot find type `ScopeDifference` in this scope
    --> crates/athena-core/src/reading.rs:5484:18
     |
5484 |             vec![ScopeDifference::Criteria]
     |                  ^^^^^^^^^^^^^^^ use of undeclared type `ScopeDifference`

error[E0425]: cannot find function `scope_differences` in this scope
    --> crates/athena-core/src/reading.rs:5491:13
     |
5491 |             scope_differences(&base, &capability),
     |             ^^^^^^^^^^^^^^^^^ not found in this scope

error[E0433]: cannot find type `ScopeDifference` in this scope
    --> crates/athena-core/src/reading.rs:5492:18
     |
5492 |             vec![ScopeDifference::Capability]
     |                  ^^^^^^^^^^^^^^^ use of undeclared type `ScopeDifference`

error[E0425]: cannot find function `scope_differences` in this scope
    --> crates/athena-core/src/reading.rs:5497:13
     |
5497 |             scope_differences(&base, &class),
     |             ^^^^^^^^^^^^^^^^^ not found in this scope

error[E0433]: cannot find type `ScopeDifference` in this scope
    --> crates/athena-core/src/reading.rs:5498:18
     |
5498 |             vec![ScopeDifference::ClassOfWork]
     |                  ^^^^^^^^^^^^^^^ use of undeclared type `ScopeDifference`

error[E0425]: cannot find function `scope_differences` in this scope
    --> crates/athena-core/src/reading.rs:5503:41
     |
5503 |             describe_scope_differences(&scope_differences(&base, &both)),
     |                                         ^^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `describe_scope_differences` in this scope
    --> crates/athena-core/src/reading.rs:5503:13
     |
5503 |             describe_scope_differences(&scope_differences(&base, &both)),
     |             ^^^^^^^^^^^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `scope_differences` in this scope
    --> crates/athena-core/src/reading.rs:5535:13
     |
5535 |             scope_differences(&measured, &moved),
     |             ^^^^^^^^^^^^^^^^^ not found in this scope

error[E0433]: cannot find type `ScopeDifference` in this scope
    --> crates/athena-core/src/reading.rs:5536:18
     |
5536 |             vec![ScopeDifference::Criteria]
     |                  ^^^^^^^^^^^^^^^ use of undeclared type `ScopeDifference`

Some errors have detailed explanations: E0425, E0433.
For more information about an error, try `rustc --explain E0425`.
error: could not compile `athena-core` (lib test) due to 15 previous errors
```
- fails-without-4: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 4 (`cargo test -p athena-context --lib reader_brief_earlier_readings_tell_the_reader_to_reuse_the_criteria_verbatim`). Result: not run: only the first few distinct commands are run.
- fails-without-7: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 7 (`cargo test -p athena-cli --test drain a_relevant_config_change_rereads_and_drain_accepts_a_reading_of_the_same_scope a_reread_whose_scope_changed_is_left_for_a_person_and_is_not_a_failure && cargo fmt --all --check && cargo clippy --all-targets --locked -- -D warnings && cargo test --locked`). Result: not run: not a plain cargo test command.
- fails-without-8: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 8 (`cargo test -p athena-cli --test drain a_config_change_reread_with_only_a_different_file_list_runs_both_approved_requests a_reread_with_a_changed_criterion_is_held_and_names_the_criteria`). Result: not run: only the first few distinct commands are run.

## Commands Bash may run

- cargo build | check | test | clippy | fmt | run | metadata | tree
- git status | diff | log | show
- grep (paths inside your working directory)
- head (paths inside your working directory)
- ls (paths inside your working directory)
- tail (paths inside your working directory)
- wc (paths inside your working directory)

## Verdict

End with the verdict as your structured output: one criteria entry per acceptance criterion, in order.
