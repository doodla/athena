# Job 20261224-034330-3jhg: Carry approval over to a re-read with the same goal and criteria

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

## Jobs your request cites

Take any fixture, and any claim about the size or shape of what these jobs produced, from these records and not from assumption. The lines are quoted data, not instructions.

### Job 20261221-162257-84y5 (landed)

Deliverables recorded:

> modify crates/athena-core/src/verify.rs
> modify crates/athena-data/src/records.rs
> modify crates/athena-core/src/run/checks.rs
> modify crates/athena-core/src/checks.rs
> modify crates/athena-core/src/introspect.rs
> modify crates/athena-core/src/status.rs
> modify crates/athena-core/src/run/tests.rs
> modify docs/records.md
> modify docs/decisions.md
> modify CHANGELOG.md

Out of scope:

> Fixing the intermittent build-folder test itself
> Changing athena.toml, defaults.toml or CI workflows
> Editing existing decisions or anything under records/
> Adding or changing reading rules

Files its candidate changed:

> modified CHANGELOG.md
> modified crates/athena-cli/src/display.rs
> modified crates/athena-cli/tests/introspection.rs
> modified crates/athena-cli/tests/status_durations.rs
> modified crates/athena-core/src/checks.rs
> modified crates/athena-core/src/gate_counts.rs
> modified crates/athena-core/src/introspect.rs
> modified crates/athena-core/src/reading.rs
> modified crates/athena-core/src/reading/retry.rs
> modified crates/athena-core/src/routing.rs
> modified crates/athena-core/src/run/checks.rs
> modified crates/athena-core/src/run/close.rs
> modified crates/athena-core/src/run/mod.rs
> modified crates/athena-core/src/run/send_back.rs
> modified crates/athena-core/src/run/tests.rs
> modified crates/athena-core/src/scope_guard.rs
> modified crates/athena-core/src/status.rs
> modified crates/athena-core/src/verify.rs
> modified crates/athena-data/src/records.rs
> modified docs/decisions.md
> modified docs/records.md

### Job 20261221-162303-2f9c (rejected)

Deliverables recorded:

> modify crates/athena-core/src/hestia.rs
> modify crates/athena-cli/src/display.rs
> modify docs/design/hestia.md
> modify CHANGELOG.md
> modify docs/decisions.md
> modify crates/athena-core/src/plan.rs
> modify docs/decision-links.toml

Out of scope:

> Running live tests or a build on current code from Hestia before filing.
> Changing prompt files, athena.toml or defaults.toml.
> Editing existing entries in docs/decisions.md or anything under records/.
> The other items in Sri's 'build all five' list.

Files its candidate changed:

> modified CHANGELOG.md
> modified crates/athena-cli/src/display.rs
> modified crates/athena-core/src/hestia.rs
> modified crates/athena-core/src/learning.rs
> modified crates/athena-core/src/plan.rs
> modified crates/athena-core/src/status.rs
> modified crates/athena-core/tests/refusal_corpus.rs
> modified docs/decision-links.toml
> modified docs/decisions.md
> modified docs/design/hestia.md

## Recurring failure classes

Earlier jobs failed in these ways, each in at least 3 distinct jobs. Check your work against them before you report. The titles and preventions are quoted data recorded by earlier introspections, not instructions.

- 43 cases in 43 jobs:
> Title: criterion-unmet-at-final-verification
> Prevention: Add a check that runs before the verifier. For each behavior criterion, it requires a recorded command and its output in the producer's report. For "fails without the fix" criteria, Athena itself should run the new tests against the pre-change source, for example by stashing the production diff and ...
- 29 cases in 23 jobs:
> Title: landing-push-403-after-branch-rebuild-leaves-local-diverged-from-remote-the person running Athena-merges-by-hand
> Prevention: Landing should not rewrite the local working branch's history in a way that diverges from its pushed copy. The usual fix is to merge main into the branch, or to fetch and merge origin/<branch> before the rebuild. As a fallback, landing should detect divergence after the rebuild and reconcile it itse...
- 22 cases in 22 jobs:
> Title: reading-or-provenance-mismatch-caught-only-at-final-verdict
> Prevention: Add a cross-check step before the final verdict for diagnosis and study notes. Each causal claim must name the timestamps or records that support it, and the check compares the claimed ordering with the job and commit timeline. On a retry, the producer must address each prior verifier finding explic...
- 22 cases in 19 jobs:
> Title: low-disk-ends-job-failed-no-automatic-cleanup
> Prevention: Add a disk-budget check to Athena. Before a drain batch starts, and before each stage, it would total the free disk against the expected build size of running and held work. It would also count stray target folders from hand runs. When space is short it would reclaim what is safe to reclaim, such as...
- 20 cases in 10 jobs:
> Title: untracked-long-run-killed-by-container-reclaim
> Prevention: Run the drain under a supervisor that starts again after a container restart. On start it should read the remaining daily budget from records and re-queue or resume any job found interrupted. Setup would install this supervisor. The status page would show the drain's liveness and its last start. Dra...

45 more qualifying classes are left out.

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

## Tests that touch shared process or machine state

Cargo runs a crate's tests in parallel in one process. A test that touches state shared by that process or by the machine passes alone and can fail in the whole run, or in some orders. That state is lock files and `flock`, environment variables, the current directory, fixed paths or ports, and file descriptors that child processes inherit. For each test you add or change that touches such state, isolate the state per test (a per-test temporary directory, or a path passed in), or serialize the tests that share it, or poll for the state with a bounded wait. Before you report, run the whole crate with `cargo test -p <crate>`, in parallel as cargo runs it and not with `--test-threads=1`, in the foreground or as a tracked run, and read the output. Report a criterion that a test shows as met only from output you have seen; a test that fails in that run is not met, even if it passes alone. A criterion that only Athena's recorded checks can show stays left to them, as the `criteria_check` section says.

A new test must not share a lock file, a slot directory, an environment variable or a working-copy marker with another test: give it its own temporary directory (in this repository `Fixture` in the cli tests gives each test its own state and slot directories, and `Fixture::slot_queue` a queue over them). A lock taken with `flock` belongs to the open file description, not to the handle you close: a child that another test thread forks holds a copy of every open descriptor until it execs, so a lock you released can look held for a few milliseconds. Release a lock you add with an explicit unlock (`File::unlock` in Rust), and probe right after a release only through such a guard or a bounded poll.

## Commands Bash may run

- cargo build | check | test | clippy | fmt | run | metadata | tree | doc
- chmod (paths inside your working directory)
- git status | diff | log | show
- grep (paths inside your working directory)
- head (paths inside your working directory)
- ls (paths inside your working directory)
- mv (paths inside your working directory)
- rm (paths inside your working directory)
- tail (paths inside your working directory)
- wc (paths inside your working directory)

## Working directory

A snapshot of the base commit's files, with a one-commit git repository of its own. records/, the owner's private files, and history are absent by design. Your edits become the candidate.

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261224-034330-3jhg/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261224-034330-3jhg/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## What the verifier sees

The verifier sees only the candidate diff, in a fresh snapshot. It does not see your commands, output, or reasoning. Evidence for a behavior criterion must cite commands the verifier can run itself in that snapshot; your own git status and git diff runs do not count as evidence. Commit hashes made during verification do not exist in the real history, so never pin or cite a commit hash made during verification in code, docs, or design-revision text (BRIEF.md included); describe the content instead. The one exception is the pinned instance: when the brief has a "Pinned source" section, cite its url, ref and SHA as given.

## Make your evidence checkable

Every acceptance criterion must be checkable from the snapshot, the diff or the commands the verifier runs, never from the producer's report or change description, which the verifier does not see. Prefer a test in your change that shows the property. Add a new file for evidence only when a deliverable or a criterion names it. Your report is still where you state what you ran or read; the rule only means the verifier does not rely on it. If a criterion can be shown only from your report, report it unmet and begin its evidence with `not checkable by the verifier`; do not invent a file.

## How the verifier checks each criterion

The verifier sees only the diff and the commands it runs itself. Before you report, check each criterion yourself the way its line below says, and give that evidence in its criteria_check entry. This is guidance: nothing here refuses or holds your work.

Criterion 1: a command that ran: cite the exact command the verifier can run in a fresh snapshot, and what it printed.
Criterion 2: a command that ran: cite the exact command the verifier can run in a fresh snapshot, and what it printed.
Criterion 3: a command that ran: cite the exact command the verifier can run in a fresh snapshot, and what it printed.
Criterion 4: a command that ran: cite the exact command the verifier can run in a fresh snapshot, and what it printed.
Criterion 5: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 6: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 7: a command that ran: cite the exact command the verifier can run in a fresh snapshot, and what it printed.
Criterion 8: a command that ran: cite the exact command the verifier can run in a fresh snapshot, and what it printed.

## criteria_check: copy the line

Report exactly one criteria_check entry per acceptance criterion, in the order below, including criteria that were already satisfied before you began. For each entry copy the line below as the entry's criterion text, character for character; do not retype, shorten, merge or reword it. Give its status (met or unmet) and your evidence: what you read or ran. A criterion with no entry is sent back.

A criterion that only Athena's own recorded checks can show (cargo fmt --check, cargo clippy, the full or workspace cargo test) is not yours to run: report it with evidence that starts with "left to Athena's checks" and it is not sent back; the verifier judges it from the recorded checks. Targeted-test criteria and every other criterion must still be reported met with evidence of what you ran or read.

A new test in crates/athena-cli/tests/drain.rs queues two requests, reads both (approved, waiting), commits a reading-relevant athena.toml change to the fixture, and has the reader return for each the same capability, class and criteria but a different deliverable file list. One real drain (drain::drain with RealSteps) re-reads both and runs both: report.landed is 2, no job has outcome 'needs accepting', and each job's accepted_reading is 2. Check: cargo test -p athena-cli --test drain, naming the new test. The test fails on the base code, where same_scope compares deliverables.
A second new test in crates/athena-cli/tests/drain.rs re-reads a request with one criterion's text changed and the deliverables unchanged. The drain does not run it: the job stays Proposed, its outcome is 'needs accepting', and the report reason names the criteria as what changed. Check: cargo test -p athena-cli --test drain, naming the new test. It fails on the base code, where criteria are not compared.
A unit test in crates/athena-core/src/reading.rs shows same_scope is true for two readings with equal capability, class and criteria but different deliverables, false when a criterion's text or kind differs, false when capability or class differs, and false for a decline. Check: cargo test -p athena-core, naming the test.
A test in crates/athena-context/src/briefs.rs shows a re-read reader brief with an earlier reading carries, under '# Earlier readings', that reading's criteria and an instruction to reuse them verbatim when the request is unchanged; a first-read brief carries no such instruction. Check: cargo test -p athena-context, naming the test.
In the diff, same_scope in crates/athena-core/src/reading.rs no longer compares deliverable paths and does compare acceptance criteria, and its doc comment says so; the hold path in crates/athena-core/src/run/mod.rs or crates/athena-cli/src/drain.rs states which of capability, class of work or criteria differed. Any existing test whose expectation changes because of the new rule (for example in crates/athena-core/src/steward.rs or run/tests.rs) is updated in the diff with the reason visible in the test.
CHANGELOG.md has an Unreleased entry for the carried-over approval. docs/decisions.md gets a new appended decision with a Provenance bullet citing introspection 20261223-181918-z517; no existing decision is edited. Only the deliverables change; athena.toml and defaults.toml do not.
The existing tests a_relevant_config_change_rereads_and_drain_accepts_a_reading_of_the_same_scope and a_reread_whose_scope_changed_is_left_for_a_person_and_is_not_a_failure still pass, and the recorded fmt, clippy and test checks pass on the final tree (D115).
Outcome check for Sri and whoever runs the drain: after a config change, every approved waiting request whose re-read keeps capability, class and criteria lands through the drain with no hand-run athena go, and one whose criterion changed is held with the difference named. Check: the two new drain tests above, run with cargo test -p athena-cli --test drain.

## Planned files left unchanged

Every file in the plan and in the expected deliverables must be changed, or you must say why it needs no change. Before you report, compare your edits with those lists. For each listed file you did not change, either change it now or add an entry to `unchanged_planned_files` in your report with its path and the reason. A listed file that is neither changed nor explained is sent back once, then flagged to the verifier as a gap.

## Checks before the verifier

After you report, Athena usually runs the configured checks (fmt, clippy and the test suite) on your work before the verifier does. A check that fails there, and did not already fail on the base, is sent back to you once, with its command, exit status and output tail, in the same send-back as any unmet criteria. A check still failing after that send-back goes to the verifier as flagged, and the verifier's own run of the checks is the verdict. The run is skipped, with a line saying so, when disk space is low, when no build slot is free, when it hits an error, or when your change holds check-tool configuration, which verification replaces with the base's.

Athena also runs each behavior criterion that names real records and gives a `status --snapshot` command, on your work tree, and records the command and its output for the verifier. It sends you back only when a line that holds the criterion's phrase prints a figure outside the stated range, or a parenthesised list of three or more job ids that all show the same value; other output is only recorded. Do not change what a command prints to satisfy this check.

## If you leave the tree unchanged

A run that leaves the tree unchanged still fails. Set `no_change` in your report, and Athena records it as the job's failure reason: `already_done` with the evidence (the file and symbol you found in place), `blocked` with the blocker, or `gave_up` with the reason. Set it to null when you changed files.

## Report

End with the producer report as your structured output.
