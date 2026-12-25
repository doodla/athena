# Job 20261224-010758-rknm: verify "Link each repeated cause to its fixing job; count only later jobs"

## Request (verbatim)

> try again on 20261221-162303-2f9c

## Reading (accepted by the user)

Retry of rejected job 20261221-162303-2f9c. Hestia's repeated-cause review records the job that fixed each cause (found through "try again on" retry lines and the scope guard's superseded close, not only a landed citing request), counts only sightings whose described job ran after that fix landed, reports those as "the fix did not work", and files nothing for a fixed cause with no later sighting. Goal: stop repeat filings like 20261221-021242-9tde; audience: Sri and readers of `athena status`.

Assumptions:
- Previous result, job 20261221-162303-2f9c (rejected, verdict fail): each finding is addressed. (1) Fix link missed the retry-line and superseded-close shape: criterion 1 builds that exact shape. (2) Boundary used the introspection's record date: criterion 2 requires the described job's date. (3) Changelog and design doc misstated the case: criterion 8 requires the recorded facts. (4) status.rs, learning.rs and refusal_corpus.rs were unlisted: now listed as deliverables. (5) One cited id made a request the fix of the whole cause: criterion 4. (6) Reading misread the request: this reading takes the motivating case as a fix landed through a retry line with the citing request closed as superseded.
- All ten files the earlier candidate changed are kept as deliverables; its code was discarded and the producer starts from the base.
- Timeline: crates/athena-core/src/run/mod.rs runs reading (estimate, about 2 min), then planning (estimate, about 8 min), then producer (estimate, about 15 min), then checks (estimate, about 8 min), then verifier (estimate, about 8 min), then landing and rebuild (estimate, about 5 min); order from StageMinutes::named in crates/athena-core/src/status/throughput.rs, and no records are visible to the reader so none of these is measured (athena.toml only gives limits: role timeouts 86400 s, check_timeout_s 14400). The request's figure, 'the checker showed in 2 minutes' that the code already handled the cause, sits in planning (the critic rejecting a 'No change:' plan) and is an unchecked estimate. This reading claims no speed-up of any stage: the new check runs in error_review, after an introspection is recorded and outside the six stages, and its effect is fewer filed jobs, not a shorter stage.
- Code survey: read crates/athena-core/src/hestia.rs (REPEAT_JOBS, AddressingRequest, RepeatedCause, cause_key, addressing_request, closed_by_person, repeated_causes, improvement_of, error_review), crates/athena-core/src/introspect.rs (Event.job, Event.at), crates/athena-core/src/scope_guard.rs (SUPERSEDED_PREFIX at line 99; the close reason written at line 1516), crates/athena-core/src/reading/retry.rs (retried_job) and crates/athena-core/src/status/throughput.rs. Entry point: error_review runs after an introspection is committed and calls try_error_review, which uses repeated_causes; repeated_causes groups by cause_key, then addressing_request resolves the request by substring match of any one introspection id and compares landing with the newest introspection `at`. No new record file is added, so check_record_file and AnyRecord are untouched; the new fields are computed and only serialized for status output. The property is measured directly by asserting repeated_causes output and whether error_review queued a job.
- Existing code: crates/athena-core/src/hestia.rs (RepeatedCause, addressing_request, repeated_causes, error_review), crates/athena-core/src/reading/retry.rs (retried_job), crates/athena-core/src/scope_guard.rs (SUPERSEDED_PREFIX) and crates/athena-cli/src/display.rs (repeated_causes_section) exist and are extended or reused, not replaced.
- Field meaning: the introspection's `job` (crates/athena-core/src/introspect.rs:946, `pub job: Option<JobId>` in 'The stored fields of the event that started an introspection') is the job the introspection describes; its id starts with the job's date and clock reading (for example 20261108-083542), which fits as the date of the failure. `at` (introspect.rs:953) is when the introspection was written and is not used for the boundary. The planner may use the job record's own first timestamp instead if it is available in Records.
- The fix of a cause is the latest landed job reached from a request citing the cause's introspections: the request itself if it landed, the landed end of its 'try again on' line, or the job named in its superseded close. 'Before filing, checks whether the failure still happens on today's code' is read as this records check (a fix exists and no later job shows the cause), not a live build or test run by Hestia.
- A request counts as citing a cause when it was filed for that cause (cites the cause's ids as error_review writes them), not when it mentions one id in passing; the planner picks the exact rule and criterion 4 bounds it.
- The reader sees no records/, so the 21 December shape is taken from the verifier's findings quoted in the brief; tests rebuild that shape with the test kit, using the recorded job ids as fixture names where practical.

## Acceptance criteria

1. [behavior] Real 21 December case. A unit test in crates/athena-core/src/hestia.rs builds records in the recorded shape: five introspections of one cause; two requests citing their ids, both rejected; a 'try again on' request for the second, rejected; a 'try again on' request for that retry, landed; a third citing request closed with the scope guard's reason 'closed: superseded: the work it asks for landed as job <landed job>'. Run `cargo test -p athena-core hestia`. The test asserts repeated_causes names the landed retry job as the fix, reports 0 sightings after it, and error_review queues no request. It fails if the retry-line or the superseded-close handling is removed.
2. [behavior] Old failures written up late. A unit test has two introspections whose own `at` is after the fix landed but whose `job` ids are of jobs that ran before it (the shape of 20261214-205158-hn30 about job 20261108-083542-0bkk, and 20261215-184528-xh9x about job 20261109-095039-c6ce). Run `cargo test -p athena-core hestia`. The test asserts they are not counted and the cause is not reported as 'the fix did not work'. It fails if the boundary compares the introspection's `at` and not the described job's own date.
3. [behavior] Real recurrence. A unit test has sightings of one cause about 2 distinct jobs that ran after the fix landed. Run `cargo test -p athena-core hestia`. The test asserts the cause is reported as 'the fix did not work', names the fixing job, counts only the later sightings, and error_review queues one request whose text cites the fixing job.
4. [behavior] Partial citation. A unit test shows a landed request that cites only one id of a five-id cause, and was filed for a different cause (the 20261221-021229-yfvy shape), does not become this cause's fix and does not reset its counts. Run `cargo test -p athena-core hestia`.
5. [behavior] Pre-filing check. error_review queues no request for a cause that has a fix and no sighting of a later job, and prints one `hestia` line naming the fixing job. A test run with `cargo test -p athena-core hestia` asserts both and fails without the check.
6. [content] RepeatedCause in crates/athena-core/src/hestia.rs extends the existing struct with a field for the fixing job and a field for the sightings after the fix; repeated_causes sets them; the REPEAT_JOBS threshold and is_open use only post-fix sightings once a fix exists. The fix link reuses crate::reading::retried_job and crate::scope_guard::SUPERSEDED_PREFIX and does not re-parse those forms by hand. A grep of hestia.rs for the new field names, `retried_job` and `SUPERSEDED_PREFIX` shows this.
7. [behavior] `cargo test -p athena-cli display` runs a test of repeated_causes_section in crates/athena-cli/src/display.rs that asserts the printed line names the fixing job and holds the text 'the fix did not work' for a recurrence, so a reader of `athena status` sees which fix failed. The test fails if the wording is removed.
8. [content] docs/design/hestia.md describes the fix link (citing request, retry line, superseded close), the job-date boundary, the 'fix did not work' report and the pre-filing check. It and the CHANGELOG.md Unreleased entry state the 21 December case as recorded: no citing request had landed; the fix landed as retry job 20261219-220502-jmrc; two of the five introspections were written on 14 and 15 December about early-November jobs.
9. [content] A new appended decision in docs/decisions.md records the change, with a Provenance bullet citing Sri's 21 December request ('build all five' and the repeat-filings question) and a line naming the recorded case each rule was checked against. No existing entry is edited. docs/decision-links.toml gets a link only if the new entry amends an earlier one or the change touches a [[governs]] path.
10. [behavior] `cargo fmt --check`, `cargo clippy --all-targets` and `cargo test --locked` pass on the final tree; a passing check Athena recorded on the same tree counts as evidence (D115). Changes outside the deliverables are limited to struct-literal updates forced by the new RepeatedCause fields.

## Expected deliverables

- crates/athena-core/src/hestia.rs (modify)
- crates/athena-cli/src/display.rs (modify)
- docs/design/hestia.md (modify)
- CHANGELOG.md (modify)
- docs/decisions.md (modify)
- crates/athena-core/src/status.rs (modify)
- crates/athena-core/src/learning.rs (modify)
- crates/athena-core/tests/refusal_corpus.rs (modify)
- crates/athena-core/src/plan.rs (modify)
- docs/decision-links.toml (modify)
- crates/athena-core/src/scope_guard.rs (modify)
- crates/athena-core/src/reading/retry.rs (modify)

## Out of scope

- Hestia running a live build or tests on current code before filing.
- Changing prompt files, athena.toml or defaults.toml.
- Editing existing entries in docs/decisions.md or anything under records/.
- The other items in Sri's 'build all five' list.
- The introspection's proposed pipeline step and critic rule for linking or counting requests, and letting compound read-only commands through the checks: separate requests.

## User defaults that apply

- root-cause: Fix the root cause, not the symptom or the one instance that surfaced. The fault is fixed where it originates; when that lies outside the job's scope, name it and propose the fix rather than working around it. The change description names the root cause and why the change addresses it. The root-cause fix is the one focused change. Here: The fix link follows retry lines and superseded closes, the real path by which fixes land, not only the one shape first assumed.
- behavior-evidence: Acceptance criteria must check the requested behavior happening, not that types, files or wiring exist. A protection or denial test first shows the action succeeds without the protection, as the same user and in the same environment the real component runs as (root), then shows the action is refused. It fails, not skips or passes silently, if the environment cannot enforce the protection; a file mode that root bypasses is not proof. Worked examples are in docs/design/defaults-loop.md section 3.7. Here: Each rule has a test built from the recorded case shape that fails when the rule is removed.
- outcome-check: The outcome is the check behind the work, not the activity done. For audience-facing quality, a fresh model reader that took no part in the work rates the live result as a newcomer, and a rating below 4 of 5 blocks completion. Prose-only: no loop code computes the rating yet. Here: Criterion 1 checks the outcome: the 21 December filing would not be queued.
- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: cargo test, clippy and fmt pass on the final tree.
- evidence: Claims cite their sources, and numbers are measured or labeled as estimates. Here: Docs and changelog state the 21 December case as recorded, and the Timeline durations are labeled estimates.
- small: Prefer one focused change; size is a design choice, not a wish list. Here: One change in the Hestia review and its display; other 'build all five' items are excluded.
- strangers: Code, commits, docs, and records are written for an outside reader. Here: Design doc, decision and changelog explain the rule for an outside reader.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.


## Planned demonstrations (round 2)

A critic accepted these demonstrations before the change was made. Judge the request and the criteria first, and run each demonstration that applies to a behavior criterion. A changed file that was not planned, or a planned file that did not change, is a finding only when it leaves a criterion unshown or adds scope.

- Criterion 1: Unit tests in the hestia.rs `mod tests`, built from the recorded shape. Fixtures (added in step 9): `outcome(job, state, reason, at)` generalizing `landed()` (hestia.rs:4671), `request_at(id, text, received)` and `recorded(id, at, job, class)`; they write `AnyRecord::Request` and `AnyRecord::Outcome` with fixed ids through `put` (hestia.rs:3957), as `backlog()` does at 5334. Test 1 `fix_link_21_december_shape_names_the_retry_job_and_files_nothing`: a class; five introspections (ids 20261214-205158-hn30 about job 20261108-083542-0bkk, 20261215-184528-xh9x about 20261109-095039-c6ce, three more about jobs before the fix, the newest recorded 21 December); two requests citing their ids, both Rejected; a request `try again on <second>` Rejected; a request `try again on <that retry>` with id 20261219-220502-jmrc, Landed; a third citing request closed Dropped with reason `format!("closed: {}", superseded_why("20261219-220502-jmrc"))`. Asserts `repeated_causes` gives one cause with `fixed_by == Some(jmrc)`, `after_fix` empty, `request` the landed fix, `is_open()` false; `error_review` on the newest introspection returns None and `request_jobs().len()` is unchanged. Test 2 `fix_link_through_the_retry_line_alone`: same without the superseded request. Test 3 `fix_link_through_the_superseded_close_alone`: the landed job is a plain request no retry line reaches, named only by the superseded close. Test 4 `fix_link_none_without_retry_line_or_superseded_close`: `fixed_by` None, cause open. Test 5 `gate_scope_still_reads_a_superseded_close_as_a_persons`: `addressing_request` returns the turned-down request while `Scope::Cause` returns (None, None). Tests 2 and 3 are the isolating variants, so removing either handling fails a test. Run: `cargo test -p athena-core hestia`. Observes: The 21 December shape names retry job 20261219-220502-jmrc as the fix with 0 later sightings and queues nothing. The retry line alone and the superseded close alone each name the fix; with neither, no fix is named.
  Fails without the behavior: Test 2 fails if the retry walk (`retried_job`) is removed: the fix is None. Test 3 fails if `superseded_job` is removed. Test 1 fails without the fix link, or without the `Scope::Cause` skip of the superseded close: `request` would be a turned-down dropped request and the assertions on the landed fix fail. Test 5 fails if the gate scope is changed.
  Test seam: Production entry points `repeated_causes(&Records)` (hestia.rs:908) and `Athena::error_review(&IntrospectionRecord, &dyn Ui)` (hestia.rs:2995). Fixture: `athena_in`, `put`, `put_introspection`, `records`, `class`, `introspection`, `Lines` (hestia.rs:3566, 3957, 3971, 3979, 3907, 3919, 5779; all exist). The new fixture helpers are added by step 9. The retry and close logic under test is not doubled.
- Criterion 2: Test `old_failures_written_up_late_are_not_sightings_after_the_fix`: a request citing the cause's earlier introspections lands at 2026-12-13T10:00:00Z (a fixture time; the recorded landing is in the brief only as retry job 20261219-220502-jmrc). Introspections 20261214-205158-hn30 (at 2026-12-14T20:51:58Z) about job 20261108-083542-0bkk, and 20261215-184528-xh9x (at 2026-12-15T18:45:28Z) about job 20261109-095039-c6ce: `at` after the landing, jobs run before it. Asserts `after_fix` empty and `fix_did_not_work()` false. `error_review` on each returns None, queues nothing and prints the Fixed line. A control cause in the same records, with two introspections about jobs dated 20261220 and 20261221 after its own landed fix, has `fix_did_not_work()` true. A second test, `a_jobs_dispatch_time_decides_before_the_time_in_its_id`, builds an in-memory `Records` with a JobRecords stub whose `dispatched_at` (JSON `Job` stub as at status.rs:2613-2624) is after the landing while its id time is before: counted; the reverse is not counted. Run: `cargo test -p athena-core hestia`. Observes: Late write-ups of early-November jobs are not counted; jobs that ran after the landing are; a dispatch time beats the id time.
  Fails without the behavior: If the boundary compares the introspection's `at` (base, hestia.rs:873), the two late write-ups count, `after_fix` has 2 entries and the assertion fails. Without the `dispatched_at` branch the dispatch-time case fails.
  Test seam: `repeated_causes` and `Athena::error_review` with the same fixtures. The dispatch-time test calls `repeated_causes(&Records)` on an in-memory value. Both exist today; the stub Job is built the way status.rs:2613 does.
- Criterion 3: Test `a_recurrence_after_the_fix_is_reported_as_the_fix_did_not_work_and_one_request_cites_the_fix`: a request filed for the cause (cites its ids) is Landed at at(500). Introspections about two jobs with `late_job` ids dated 2026-10-28 (after the landing), plus earlier ones about jobs 'a' and 'b'. `error_review` on the first later one queues nothing and prints the Fixed line. `error_review` on the second queues exactly one request. Asserts `repeated_causes()[0].fixed_by` is the fix, `after_fix.len() == 2` over 2 distinct jobs, `fix_did_not_work()`. The queued text has `Priority: high`, contains the fixing job id, 'the fix did not work' and the two later introspection ids, and not the pre-fix ids; it passes `request_text_acceptance` and `plain_boundary_text`. Then the verifier runs `cargo test -p athena-core --test refusal_corpus`, which holds the new case `root-cause-recurrence-cites-the-fixing-job` (the generated recurrence text, expected Accept; form `root-cause-recurrence-lines` is added to `INPUT_FORMS` and its length 91 becomes 92). Run: `cargo test -p athena-core hestia`. Observes: One request, citing the fixing job, counting only the later sightings, accepted by the reading checks.
  Fails without the behavior: If the threshold counts all jobs, the first later introspection already queues a request and the 'nothing yet' assertion fails. If the text omits the fixing job or the phrase, the content assertions fail. If `after_fix` includes pre-fix sightings, the count assertion fails.
  Test seam: `Athena::error_review` with the `Lines` Ui (hestia.rs:5779, exists) and `root_cause_request_at` (hestia.rs:1020), which step 7 extends with the recurrence lines. The `late_job(n)` helper is added by step 9. The corpus case is added by step 10 and builds its text with `hestia::root_cause_request` from a `RepeatedCause` literal.
- Criterion 4: Test `a_request_filed_for_another_cause_is_not_this_causes_fix`: cause A has five introspections in five jobs; cause B has three introspections in two jobs. A landed request cites one of A's ids and all three of B's (1 of 4). Asserts for A: `fixed_by` None, `after_fix` empty, `count()` 5, `request` None, `is_open()` true. For B: the request is its fix (3 of 4, a majority). Two further assertions: a landed request that cites 1 id of A and nothing else is A's fix (1 of 1, the footer shape); a request citing 1 id of A and 1 of B is a tie and is neither's fix. Run: `cargo test -p athena-core hestia`. Observes: A partial citation filed for another cause never becomes the fix and leaves the counts alone; a one-id request filed for the cause does.
  Fails without the behavior: With the base rule (any cited id) the cause links to the landed request, `fixed_by` is Some and the first assertion fails. With a rule that ignores the other cause's ids, the yfvy-shape assertion fails.
  Test seam: `repeated_causes(&Records)` on git fixtures built with `put`. The strict-citing test is a private function in hestia.rs added by step 5 and is exercised only through `repeated_causes`. Fixtures exist.
- Criterion 5: Test `a_fixed_cause_with_no_later_job_queues_nothing_and_prints_one_line_naming_the_fix`, two cases. Zero later: a cause with a landed fix, then a late write-up of a job that ran before the fix. `error_review` with a `Lines` Ui returns None, `request_jobs().len()` is unchanged, and exactly one captured line starts with `hestia` and contains the fixing job id. One later: one later job; same assertions. `plan_backfill` over the same records gives a `Step::Skip` whose reason contains 'has landed' and the fixing job. The tests that call `backlog()` (hestia.rs:5366, 5497, 5705, 5746, 5954, 6002) are re-run: the 'Footer is cut' cause stays fixed with no later job and is skipped with 'has landed'. Run: `cargo test -p athena-core hestia`. Observes: No request for a cause with a fix and no later sighting; one `hestia` line naming the fixing job; the backfill skips it.
  Fails without the behavior: Without the `Fixed` outcome in `try_error_review`, no line is printed. Without the post-fix threshold, one later job already queues a request. Without the landed-request skip naming the fix, the backfill reason does not name it.
  Test seam: `Athena::error_review` and the private `plan_backfill(&Records, &[Stage])` (hestia.rs:1896, called from the test module as at hestia.rs:5502); `Lines` Ui exists. Both exist.
- Criterion 6: Read hestia.rs after the change. `RepeatedCause` has `fixed_by` and `after_fix`; `repeated_causes` sets them; `is_open` and `fix_did_not_work` read them; `retried_job` is called directly in the retry-chain function; `SUPERSEDED_PREFIX` is used in `Scope::Cause` and with `superseded_job` in the fix-link function. A grep of hestia.rs for 'landed as job' finds nothing (no hand parse). Run: `grep -n "fixed_by\|after_fix\|retried_job\|SUPERSEDED_PREFIX\|superseded_job" crates/athena-core/src/hestia.rs`. Observes: Each named item appears at the struct, in repeated_causes, in is_open and in the fix-link function; no hand parse of either form.
- Criterion 7: Test `a_recurrence_names_the_fixing_job_and_says_the_fix_did_not_work` in display.rs: a `RepeatedCause` literal with `fixed_by` Some and two later sightings in two jobs prints a line that contains the fixing job id, 'the fix did not work' and the later counts ('2 time(s) in 2 jobs' after the fix). A cause with no fix keeps the line asserted at display.rs:2664 byte for byte. The two existing struct literals (display.rs:2647, 2691) get the new fields. Run: `cargo test -p athena-cli display`. Observes: A reader of `athena status` sees which fix failed and how many later times it recurred.
  Fails without the behavior: If the wording is removed from `repeated_causes_section`, the content assertions fail. If the counts are not the post-fix ones, the counts assertion fails.
  Test seam: `repeated_causes_section` (display.rs:1211, private, tested in the same module as the test at display.rs:2645). The input is a struct literal; no double. Exists.
- Criterion 8: Read docs/design/hestia.md section 11 (lines 236-251 state the old rule) and the CHANGELOG.md Unreleased entry. The design section describes: the 'filed for the cause' rule; the three fix paths (citing request, retry line, superseded close); the job-date boundary; the 'fix did not work' report; the pre-filing check line; and that a person's close still blocks filing. Both files state the case as the brief records it: no citing request had landed; the fix landed as retry job 20261219-220502-jmrc; introspections 20261214-205158-hn30 and 20261215-184528-xh9x, written on 14 and 15 December, were about early-November jobs 20261108-083542-0bkk and 20261109-095039-c6ce. No stage speed-up is claimed; the effect is fewer filed jobs; the brief's Timeline durations are estimates and are not stated as facts. Run: `grep -n "20261219-220502-jmrc\|20261214-205158-hn30\|20261215-184528-xh9x\|fix did not work" docs/design/hestia.md CHANGELOG.md`. Observes: Both files carry the recorded ids and the wording; no file claims a faster stage.
- Criterion 9: Append `## D226 · ...` after D225 (docs/decisions.md:7466), with the entry's usual fields, a Limits line (an open retry in flight is not an open request; a job queued before the fix and run across the landing counts as before) and a Provenance bullet citing Sri's 21 December request ('build all five' and the repeat-filings question). Each rule has one line naming the recorded case it was checked against: strict citing rule and yfvy shape, retry line and jmrc, superseded close, job-date boundary and hn30/xh9x, person's close, pre-filing check and 9tde. State that the tests were built from the ids quoted in the brief, not from the stored records. Do not write 'amends', 'supersedes' or 'superseded by' next to a D-number (decision_links.rs:505 scans for them). No existing entry is edited. docs/decision-links.toml is unchanged: its only `[[governs]]` table (lines 293-298) names snapshot.rs and candidate.rs, and no earlier decision states the landed-request rule (decisions.md mentions `repeated_causes` only in D216's provenance, line 7063). `git diff -- docs/decision-links.toml` is empty and `git diff docs/decisions.md` shows only added lines. Run: `grep -n "^## D226\|Provenance" docs/decisions.md`. Observes: The D226 heading exists after D225 with a Provenance bullet; the diff only adds lines; the links file is unchanged.
- Criterion 10: Run the three checks of the checks table on the final tree: `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked`; a passing check Athena recorded on the same tree counts (D115). `cargo test --locked` includes `cargo test -p athena-core --test refusal_corpus` (the new case, and `corpus_covers_the_listed_input_forms` at refusal_corpus.rs:3379 for the new form) and the scope_guard tests (test at scope_guard.rs:2841 still passes because `superseded_why` makes the same text). Changes outside the deliverables are limited to the forced struct-literal updates. Run: `cargo test --locked`. Observes: fmt, clippy and test all pass.
  Fails without the behavior: A missed struct literal (refusal_corpus.rs:703 and 1807, display.rs:2647 and 2691, learning.rs:86, hestia.rs:5242, 5265 and 6162) fails `cargo clippy --all-targets` and `cargo test`. A test whose assertion shifted under the new boundary fails.
  Test seam: Athena's own check runner commands (fmt, clippy, test). No double.

Planned files:

- crates/athena-core/src/hestia.rs (modify)
- crates/athena-core/src/scope_guard.rs (modify)
- crates/athena-core/src/status.rs (modify)
- crates/athena-core/src/learning.rs (modify)
- crates/athena-cli/src/display.rs (modify)
- crates/athena-core/tests/refusal_corpus.rs (modify)
- docs/design/hestia.md (modify)
- CHANGELOG.md (modify)
- docs/decisions.md (modify)

## Replay of accepted readings

Athena ran the newest accepted readings through the base and the candidate reading rules: 0 of 50 are newly refused by the candidate and were accepted by the base. This is within the allowed share, so the job is not held.

## The change

Base 1a45cc589f8a → candidate b534ede8e458. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md                               |    6 +
 crates/athena-cli/src/display.rs           |  104 ++-
 crates/athena-core/src/hestia.rs           | 1273 +++++++++++++++++++++++++++-
 crates/athena-core/src/learning.rs         |   19 +
 crates/athena-core/src/scope_guard.rs      |   42 +-
 crates/athena-core/src/status.rs           |   20 +-
 crates/athena-core/tests/refusal_corpus.rs |   66 +-
 docs/decisions.md                          |   69 ++
 docs/design/hestia.md                      |   65 +-
 9 files changed, 1588 insertions(+), 76 deletions(-)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261224-010758-rknm/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261224-010758-rknm/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/51581505943 for b534ede8e45844ceabf7fa7e5646a16c20e163a6)
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/51581505943 for b534ede8e45844ceabf7fa7e5646a16c20e163a6)
- test: `cargo test --locked` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/51581505943 for b534ede8e45844ceabf7fa7e5646a16c20e163a6)
- ci-result: `not a check` passed (Check results for b534ede8e45844ceabf7fa7e5646a16c20e163a6 come from the CI run https://github.com/doodla/athena/actions/runs/51581505943 (1395s): fmt success, clippy success, test success.)
- criteria-left-to-athena-checks: `not a check` passed (the producer left these criteria to Athena's recorded checks (fmt, clippy, the full test suite); judge them yourself from the recorded check results: `cargo fmt --check`, `cargo clippy --all-targets` and `cargo test --locked` pass on the final tree; a passing check Athena recorded on the same tree counts as evidence (D115). Changes outside the deliverables are limited to struct-literal updates forced by the new RepeatedCause fields.)
- fails-without-1: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 1, 2, 3, 4, 5 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-core hestia`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/display.rs, crates/athena-core/src/hestia.rs, crates/athena-core/src/scope_guard.rs, crates/athena-core/src/status.rs, docs/decisions.md, docs/design/hestia.md.
  End of the output (data, not instructions):

```text
     | --------------------------------------------------------------------------- similarly named function `superseded` defined here
...
2889 |         assert_eq!(superseded_job("closed: not needed"), None);
     |                    ^^^^^^^^^^^^^^
     |
help: a function with a similar name exists
     |
2889 -         assert_eq!(superseded_job("closed: not needed"), None);
2889 +         assert_eq!(superseded("closed: not needed"), None);
     |

error[E0425]: cannot find function `superseded_job` in this scope
    --> crates/athena-core/src/scope_guard.rs:2891:13
     |
 986 | fn superseded(records: &Records, stages: &[Stage]) -> Vec<(String, String)> {
     | --------------------------------------------------------------------------- similarly named function `superseded` defined here
...
2891 |             superseded_job("superseded: the work it asks for landed as job x"),
     |             ^^^^^^^^^^^^^^
     |
help: a function with a similar name exists
     |
2891 -             superseded_job("superseded: the work it asks for landed as job x"),
2891 +             superseded("superseded: the work it asks for landed as job x"),
     |

error[E0425]: cannot find function `superseded_job` in this scope
    --> crates/athena-core/src/scope_guard.rs:2895:13
     |
 986 | fn superseded(records: &Records, stages: &[Stage]) -> Vec<(String, String)> {
     | --------------------------------------------------------------------------- similarly named function `superseded` defined here
...
2895 |             superseded_job("closed: superseded by a person's choice"),
     |             ^^^^^^^^^^^^^^
     |
help: a function with a similar name exists
     |
2895 -             superseded_job("closed: superseded by a person's choice"),
2895 +             superseded("closed: superseded by a person's choice"),
     |

error[E0425]: cannot find function `superseded_job` in this scope
    --> crates/athena-core/src/scope_guard.rs:2899:13
     |
 986 | fn superseded(records: &Records, stages: &[Stage]) -> Vec<(String, String)> {
     | --------------------------------------------------------------------------- similarly named function `superseded` defined here
...
2899 |             superseded_job("closed: superseded: the work it asks for landed as job "),
     |             ^^^^^^^^^^^^^^
     |
help: a function with a similar name exists
     |
2899 -             superseded_job("closed: superseded: the work it asks for landed as job "),
2899 +             superseded("closed: superseded: the work it asks for landed as job "),
     |

Some errors have detailed explanations: E0425, E0433, E0560, E0599, E0609.
For more information about an error, try `rustc --explain E0425`.
error: could not compile `athena-core` (lib test) due to 48 previous errors
warning: build failed, waiting for other jobs to finish...
```
- fails-without-7: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 7 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-cli display`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/display.rs, crates/athena-core/src/hestia.rs, crates/athena-core/src/scope_guard.rs, crates/athena-core/src/status.rs, docs/decisions.md, docs/design/hestia.md.
  End of the output (data, not instructions):

```text
error[E0560]: struct `RepeatedCause` has no field named `fixed_by`
    --> crates/athena-cli/src/display.rs:2656:13
     |
2656 |             fixed_by: None,
     |             ^^^^^^^^ `RepeatedCause` does not have this field
     |
     = note: all struct fields are already assigned

error[E0560]: struct `RepeatedCause` has no field named `after_fix`
    --> crates/athena-cli/src/display.rs:2657:13
     |
2657 |             after_fix: Vec::new(),
     |             ^^^^^^^^^ `RepeatedCause` does not have this field
     |
     = note: all struct fields are already assigned

error[E0560]: struct `RepeatedCause` has no field named `fixed_by`
    --> crates/athena-cli/src/display.rs:2714:13
     |
2714 |             fixed_by: Some("20261219-220502-jmrc".into()),
     |             ^^^^^^^^ `RepeatedCause` does not have this field
     |
     = note: all struct fields are already assigned

error[E0560]: struct `RepeatedCause` has no field named `after_fix`
    --> crates/athena-cli/src/display.rs:2715:13
     |
2715 |             after_fix: vec![
     |             ^^^^^^^^^ `RepeatedCause` does not have this field
     |
     = note: all struct fields are already assigned

error[E0560]: struct `RepeatedCause` has no field named `after_fix`
    --> crates/athena-cli/src/display.rs:2737:13
     |
2737 |             after_fix: vec![sighting(10, "20261220-080000-cccc")],
     |             ^^^^^^^^^ `RepeatedCause` does not have this field
     |
     = note: available fields are: `key`, `class`, `cause`, `introspections`, `jobs`, `request`

error[E0560]: struct `RepeatedCause` has no field named `fixed_by`
    --> crates/athena-cli/src/display.rs:2760:17
     |
2760 |                 fixed_by: None,
     |                 ^^^^^^^^ `RepeatedCause` does not have this field
     |
     = note: all struct fields are already assigned

error[E0560]: struct `RepeatedCause` has no field named `after_fix`
    --> crates/athena-cli/src/display.rs:2761:17
     |
2761 |                 after_fix: Vec::new(),
     |                 ^^^^^^^^^ `RepeatedCause` does not have this field
     |
     = note: all struct fields are already assigned

Some errors have detailed explanations: E0432, E0560.
For more information about an error, try `rustc --explain E0432`.
error: could not compile `athena-cli` (lib test) due to 8 previous errors
warning: build failed, waiting for other jobs to finish...
```
- fails-without-10: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 10 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test --locked`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/display.rs, crates/athena-core/src/hestia.rs, crates/athena-core/src/scope_guard.rs, crates/athena-core/src/status.rs, docs/decisions.md, docs/design/hestia.md.
  End of the output (data, not instructions):

```text
error[E0560]: struct `RepeatedCause` has no field named `fixed_by`
    --> crates/athena-cli/src/display.rs:2656:13
     |
2656 |             fixed_by: None,
     |             ^^^^^^^^ `RepeatedCause` does not have this field
     |
     = note: all struct fields are already assigned

error[E0560]: struct `RepeatedCause` has no field named `after_fix`
    --> crates/athena-cli/src/display.rs:2657:13
     |
2657 |             after_fix: Vec::new(),
     |             ^^^^^^^^^ `RepeatedCause` does not have this field
     |
     = note: all struct fields are already assigned

error[E0560]: struct `RepeatedCause` has no field named `fixed_by`
    --> crates/athena-cli/src/display.rs:2714:13
     |
2714 |             fixed_by: Some("20261219-220502-jmrc".into()),
     |             ^^^^^^^^ `RepeatedCause` does not have this field
     |
     = note: all struct fields are already assigned

error[E0560]: struct `RepeatedCause` has no field named `after_fix`
    --> crates/athena-cli/src/display.rs:2715:13
     |
2715 |             after_fix: vec![
     |             ^^^^^^^^^ `RepeatedCause` does not have this field
     |
     = note: all struct fields are already assigned

error[E0560]: struct `RepeatedCause` has no field named `after_fix`
    --> crates/athena-cli/src/display.rs:2737:13
     |
2737 |             after_fix: vec![sighting(10, "20261220-080000-cccc")],
     |             ^^^^^^^^^ `RepeatedCause` does not have this field
     |
     = note: available fields are: `key`, `class`, `cause`, `introspections`, `jobs`, `request`

error[E0560]: struct `RepeatedCause` has no field named `fixed_by`
    --> crates/athena-cli/src/display.rs:2760:17
     |
2760 |                 fixed_by: None,
     |                 ^^^^^^^^ `RepeatedCause` does not have this field
     |
     = note: all struct fields are already assigned

error[E0560]: struct `RepeatedCause` has no field named `after_fix`
    --> crates/athena-cli/src/display.rs:2761:17
     |
2761 |                 after_fix: Vec::new(),
     |                 ^^^^^^^^^ `RepeatedCause` does not have this field
     |
     = note: all struct fields are already assigned

Some errors have detailed explanations: E0432, E0560.
For more information about an error, try `rustc --explain E0432`.
error: could not compile `athena-cli` (lib test) due to 8 previous errors
warning: build failed, waiting for other jobs to finish...
```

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
