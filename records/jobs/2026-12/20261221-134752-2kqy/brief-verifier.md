# Job 20261221-134752-2kqy: verify "Give the producer brief the recorded shapes of cited jobs"

## Request (verbatim)

> try again on 20261221-021242-9tde

## Reading (accepted by the user)

Retry of 20261221-021242-9tde. Its premise, that cited jobs' deliverables never reach the reader, is false: prior_result_section in reader.rs already prints them. The real gap is the producer brief (ProducerInputs, producer_brief_with_evidence), which carries no cited-job records, so fixtures get invented there. Fix it by passing cited jobs' recorded deliverables and changed files to the producer brief, with no refusal rule, and drop the reader.rs change.

Assumptions:
- Goal and audience: producers (and the verifier judging them) must see the recorded shape of any job the request cites by id, so fixtures and size or shape claims are taken from records, not assumed. The audience that checks the result is the verifier, who reads the stored producer brief and tests.
- Code survey: read crates/athena-context/src/briefs/reader.rs (prior_result_section lines 135-197 prints deliverables, out-of-scope and changed files for earlier_attempt plus referenced_jobs; referenced_jobs_section at 615), crates/athena-context/src/briefs.rs (ProducerInputs at 357 has no cited-job field; producer_brief_with_evidence at 682 never mentions cited jobs), crates/athena-core/src/reading/topics.rs (referenced_jobs at 533 resolves ids in the request to EarlierAttempt via records), crates/athena-core/src/run/mod.rs (ProducerInputs built at ~1294, where records and redactor are in scope) and crates/athena-core/src/reading.rs (a second ProducerInputs at ~4210). No record or data file is added, so no check_record_file or AnyRecord change.
- Existing code: extend EarlierAttempt (crates/athena-context/src/briefs/reader.rs) and referenced_jobs (crates/athena-core/src/reading/topics.rs); reuse their fields reading_deliverables, reading_out_of_scope and changed_files, and reuse carried_work-style rendering where practical.
- Job 20261221-021242-9tde: finding 1 (false root cause, duplicate output) is fixed by dropping its reader.rs change and moving the fix to the producer brief. Finding 2 (test slice not distinguishing base from candidate) is fixed by asserting on the producer brief, which has no such section on the base, so the test fails on base. Finding 3 (lifecycle.rs untouched) is fixed by adding an end-to-end check there. Its CHANGELOG.md and briefs.rs work is kept in changed form; its reader.rs work is dropped.
- Dropped candidates of jobs 20261109-075120-7zqw, 20261029-111121-fzx0 and 20261110-124307-bn3c (check_job_size, check_request_coverage, check_reading_coverage and their fixtures, fake.rs and drain.rs edits) stay dropped: this is an input-side fix and adds no refusal rule, so no refusal-rate figure applies.
- Before-state, which the CHANGELOG entry must state truthfully: the reader already receives cited jobs' deliverables (existing test a_follow_up_brief_carries_the_result_and_scope_of_each_named_job). The producer brief carries no record of cited jobs; this is the one specific gap. The cited-job section is shown in the producer brief only for jobs the request names, with at most MAX_REFERENCED_JOBS, and prints nothing for a job with no recorded reading.
- Reader, planner and critic prompt files are untouched (reader has 2 tokens of headroom); the producer brief is built in code, outside the prompt-set budgets.

## Acceptance criteria

1. [content] crates/athena-context/src/briefs.rs: ProducerInputs gains a field for cited jobs, and producer_brief_with_evidence renders a section for each cited job with its recorded deliverable paths, out-of-scope items and changed files, plus a sentence telling the producer to take fixtures and size or shape claims from them. The section is omitted when no job is cited, and no empty headings appear for a cited job with no recorded reading.
2. [content] crates/athena-core/src/run/mod.rs fills that field at dispatch by calling the existing referenced_jobs (crates/athena-core/src/reading/topics.rs) on the job's request, with the redactor, and the other ProducerInputs constructor (crates/athena-core/src/reading.rs) is updated to compile. crates/athena-context/src/briefs/reader.rs is not changed, so the reader's cited-job output is not duplicated.
3. [behavior] Run `cargo test -p athena-context`: a new test builds ProducerInputs whose cited jobs carry recorded deliverables and changed files, for two different job ids, and asserts the producer brief contains each path. The test must fail on the base code because the producer brief has no cited-job section. It must assert on the producer brief only, not on a slice that also holds the reader's section. A second case checks that a cited job with no recorded reading adds no empty subsection.
4. [behavior] Run `cargo test -p athena-cli --test lifecycle`: a new test, in crates/athena-cli/tests/lifecycle.rs, runs a job whose request cites an earlier job id with recorded deliverables and asserts the stored brief-producer.md contains that job's deliverable paths. The existing referenced-jobs and follow-up tests still pass.
5. [content] CHANGELOG.md (Unreleased) names the verified root cause: the reader already received cited jobs' deliverables, but the producer brief carried no record of cited jobs, so fixtures were invented there. It states that the fix is information given to the producer and that no refusal rule was added. It mentions no change to the reader brief.
6. [behavior] Run `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test`; Athena's recorded fmt, clippy and test checks on the final tree pass, including the budgets test system_facts_budgets_match_computed.

## Expected deliverables

- crates/athena-context/src/briefs.rs (modify)
- crates/athena-core/src/run/mod.rs (modify)
- CHANGELOG.md (modify)
- crates/athena-cli/tests/lifecycle.rs (modify)
- crates/athena-core/src/reading.rs (modify)
- crates/athena-core/src/reading/topics.rs (modify)

## Out of scope

- crates/athena-context/src/briefs/reader.rs: the rejected candidate of 20261221-021242-9tde changed it; that work is dropped because the base already prints the same fields in prior_result_section
- Any new refusal or matching rule, replay harness or size/coverage check, including crates/athena-core/src/reading/checks.rs, crates/athena-core/src/reading/coverage.rs and crates/athena-core/tests/refusal_corpus.rs (dropped candidates of 20261109-075120-7zqw, 20261029-111121-fzx0 and 20261110-124307-bn3c)
- crates/athena-agent/src/fake.rs and crates/athena-cli/tests/drain.rs edits from jobs 20261029-111121-fzx0 and 20261110-124307-bn3c
- Prompt files under crates/*/prompts, athena.toml, defaults.toml and .github/workflows
- Changing which jobs are carried (MAX_REFERENCED_JOBS, selection in referenced_jobs)
- Adding the section to the verifier brief

## User defaults that apply

- outcome-check: The outcome is the check behind the work, not the activity done. For audience-facing quality, a fresh model reader that took no part in the work rates the live result as a newcomer, and a rating below 4 of 5 blocks completion. Prose-only: no loop code computes the rating yet. Here: Criteria check that the producer brief carries cited jobs' recorded deliverables, using a test that fails on the base.
- root-cause: Fix the root cause, not the symptom or the one instance that surfaced. The fault is fixed where it originates; when that lies outside the job's scope, name it and propose the fix rather than working around it. The change description names the root cause and why the change addresses it. The root-cause fix is the one focused change. Here: The fix is where the producer brief is built, which covers any cited job, not one id.
- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: New unit and lifecycle tests, plus fmt, clippy and test.
- behavior-evidence: Acceptance criteria must check the requested behavior happening, not that types, files or wiring exist. A protection or denial test first shows the action succeeds without the protection, as the same user and in the same environment the real component runs as (root), then shows the action is refused. It fails, not skips or passes silently, if the environment cannot enforce the protection; a file mode that root bypasses is not proof. Worked examples are in docs/design/defaults-loop.md section 3.7. Here: A test fails on the base because the producer brief lacks the section.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.


## Planned demonstrations (round 2)

A critic accepted these demonstrations before the change was made. Judge the request and the criteria first, and run each demonstration that applies to a behavior criterion. A changed file that was not planned, or a planned file that did not change, is a finding only when it leaves a criterion unshown or adds scope.

- Criterion 1: Run the new briefs.rs unit tests, which call `producer_brief(&inputs)` and read the diff of briefs.rs for the `cited_jobs` field and the `cited_jobs_section` call. Three tests: (1) `the_producer_brief_carries_the_recorded_shape_of_each_cited_job`. (2) `a_cited_job_with_no_recorded_reading_adds_no_empty_subsection`. (3) `a_retry_brief_lists_the_retried_job_once_and_repeats_none_of_its_findings`. Run: `cargo test -p athena-context cited_job`. Observes: Three tests pass. Test 1 finds `## Jobs your request cites`, `### Job 20261011-000000-abcd (landed)`, `### Job 20261012-000000-wxyz (rejected)`, each deliverable, out-of-scope and changed-file line quoted, the '2 more changed files are not listed.' line and the fixtures-from-records sentence. It also finds none of them in the same inputs with `cited_jobs` cleared. Test 2 shows an all-empty job adds no heading or id, and a job with one out-of-scope item prints only `Out of scope:`. Test 3 (a seeded retry that also cites the retried job) shows one `## Retry: your work starts from the rejected candidate of job <id>`, one `### Job <id>`, the cited section after `## Findings you must address`, and each finding printed the same number of times as without the cited job.
  Fails without the behavior: Without the field and the call in `producer_brief_with_evidence`, the test file does not compile on the base. The run-time proof is the cleared-field comparison in unit test 1. With the field set, the brief holds the heading, both ids and every path. With `cited_jobs` cleared on the same inputs, the brief holds none of them. A field set but never rendered fails the path assertions.
  Test seam: Production entry `producer_brief` (briefs.rs:676), which calls `producer_brief_with_evidence`. Fixture: the existing helper `producer_inputs(None)` (briefs.rs:2480) and the existing `seed()` (2494), both of which exist. `cited_jobs` is set by assigning hand-built `EarlierAttempt { .., ..Default::default() }` values, as the reader test at briefs.rs:5857 does. The rendering under test is production code, and no double stands in for it.
- Criterion 2: Compile every target so each of the 13 `ProducerInputs` literals supplies the field: run/mod.rs:1294, reading.rs:4210 and 11 in briefs.rs tests (lines 1754, 1784, 1820, 1952, 1984, 2428, 2481, 2993, 3016, 3037, 3064). Then read `git diff --stat` and `git diff -- crates/athena-core/src/run/mod.rs` for the `referenced_jobs` call with the redactor and `None`. The dispatch fill is exercised by the criterion 4 tests. Run: `cargo check --all-targets --locked`. Observes: The build succeeds. The diff shows `crate::reading::referenced_jobs(records, request_text, None, &redactor)?` in `dispatch` and `cited_jobs` passed in the literal. The stat lists briefs.rs, run/mod.rs, reading.rs, reading/topics.rs, lifecycle.rs and CHANGELOG.md, and not briefs/reader.rs.
  Fails without the behavior: A ProducerInputs literal without `cited_jobs` fails to compile (E0063), and `cargo test -p athena-cli --test lifecycle recorded_shape` fails if `dispatch` leaves the field empty. A touched reader.rs would appear in `git diff --stat`.
  Test seam: Production entry `Athena::go` into `dispatch` (run/mod.rs:1114), which builds the brief at 1293. The fixture is the lifecycle `Fixture` with scripted fake agents (common/mod.rs:145, 197), and it exists.
- Criterion 3: Run the athena-context tests whose names hold `cited_job`. Every assertion is on the string returned by `producer_brief` and never on `reader_brief` or a slice that also holds the reader's section. Test 1 uses two cited jobs with different ids and paths: `create docs/alpha-fixture.md` with changed file `added docs/alpha-fixture.md`, and `modify crates/x/src/beta-fixture.rs` with changed file `modified crates/x/src/beta-fixture.rs`. Test 2 cites one job with all three lists empty and one with a single out-of-scope item. It asserts the empty job's id appears nowhere, the other job has the only `### Job` line, and the brief with only the empty job equals the brief with no cited jobs. Run: `cargo test -p athena-context cited_job`. Observes: All three tests pass. Each path of both jobs is in the producer brief. A cited job with no recorded reading adds no subsection and no heading.
  Fails without the behavior: On the base the new tests do not compile, because `ProducerInputs` has no `cited_jobs`. The behavioral proof is the run-time comparison in test 1: the same inputs with `cited_jobs` cleared must contain none of the heading, the ids or the four paths (the paths are chosen so the base brief cannot hold them), and the set inputs must contain all of them. If the section rendered something other than the recorded lines, or only one job, the path assertions fail. `a_follow_up_brief_carries_the_result_and_scope_of_each_named_job` (briefs.rs:5855) keeps passing, since the reader is untouched.
  Test seam: Production entry `producer_brief` (briefs.rs:676). Fixture: `producer_inputs(None)` (briefs.rs:2480, exists) with the `cited_jobs` field assigned directly. Step 1 adds the field and the section, and step 4 adds the tests.
- Criterion 4: Two new tests in crates/athena-cli/tests/lifecycle.rs, both reading the stored brief with `fx.git.show_file("HEAD", <job dir>/brief-producer.md)` as job_plan.rs:259-263 does. (A) `a_cited_job_gives_the_producer_its_recorded_shape`: job 1 (`Scenario::default()`, 'add a greeting to the readme') lands, recording the deliverable `modify README.md`, the out-of-scope item `Other files` and the changed file `modified README.md`. Job 2 is run by a second `fx.athena` whose Scenario edits README.md to `"# Demo\n\nHello, reader.\n\nGoodbye.\n"`. Its request is 'add a farewell line after the greeting that job <id1> added', which has none of FOLLOW_UP_PHRASES (topics.rs:467-473) and no 'try again on' prefix. (B) `a_retried_job_gives_the_producer_its_recorded_shape`: job 1 is rejected by `failing_verdict("FINDING-CANARY ...")` with checks passing, as at lifecycle.rs:516-545. Job 2 is `try again on <id1>`, run by a second `fx.athena` whose edit is `"# Demo\n\nHello again, reader.\n"` (the seeded retry starts from job 1's files, so an equal edit would be empty). Run: `cargo test -p athena-cli --test lifecycle recorded_shape`. Observes: In (A) job 2 lands, and its stored brief contains `## Jobs your request cites`, `### Job <id1>`, `> modify README.md`, `> Other files` and `> modified README.md`. The producer's own deliverable line there is `- README.md (modify)`, a different string. In (B) the stored brief contains `## Retry: your work starts from the rejected candidate of job <id1>` and the same cited-job lines. `### Job <id1>` occurs once, and the cited section (from its heading to the next `\n## `) does not hold FINDING-CANARY. The existing tests `a_request_naming_a_job_carries_its_request_and_findings_to_the_reader`, `try_again_on_a_rejected_job_carries_its_request_and_findings_to_the_reader` and `retrying_a_retry_carries_the_original_request_redacted` still pass.
  Fails without the behavior: If `dispatch` did not fill `cited_jobs`, or called `referenced_jobs` with a skip that hid the cited job, the stored brief-producer.md would hold no `### Job <id>` and no `> modify README.md`, and the assertions fail. The tests use only APIs that exist on the base and string literals, so on the base they compile and fail at an assertion, not at a build error.
  Test seam: Production entries `Athena::ask` then `Athena::go` into `dispatch` and `producer_brief_with_evidence` (run/mod.rs:1293). Fixture: `Fixture::new` and `Scenario::default()` fake agents (common/mod.rs:145, 505), with a second `Scenario` value (different `edits`) passed to a second `fx.athena(...)`. The precedent is lifecycle.rs:2568-2585. The seam exists. Step 7 adds the two tests and a small helper that reads the stored brief.
- Criterion 5: Read the CHANGELOG.md diff. One bullet is added under `## [Unreleased]` / `### Changed`, as the first bullet at line 12, in the style of the neighbouring entries. Run: `git diff -- CHANGELOG.md`. Observes: The bullet states the root cause: the reader already received cited jobs' deliverables (`prior_result_section`), but the producer brief carried no record of cited jobs, so fixtures were invented there. It states that the fix is information given to the producer (`ProducerInputs::cited_jobs`, `cited_jobs_section`, filled in `dispatch` from the existing `referenced_jobs`) and that no refusal rule was added (0% of past accepted readings newly refused, because no reading rule changes). It says a retried job is carried too, and gives the limits: at most 3 jobs, full ids only, only a job with a recorded reading, deliverables or changed files printed (and nothing for the others), all redacted. It names the tests (`cargo test -p athena-context cited_job` and `cargo test -p athena-cli --test lifecycle recorded_shape`). It contains no sentence claiming an edit to the reader brief.
  Fails without the behavior: Without the entry, the changelog check (`changelog_required`, admission.rs:869; run/producer.rs:475) flags the producer's work. An entry that says the reader brief changed, or that does not say the producer brief lacked cited-job records, fails this criterion on reading the diff.
- Criterion 6: Run Athena's three checks on the final tree: `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, and `cargo test --locked` (the command above), which includes the budgets test in crates/athena-cli/tests/budgets.rs. Run: `cargo test --locked`. Observes: Formatting and clippy pass. All tests pass, including `system_facts_budgets_match_computed`, whose computed rows equal the recorded ones, because no file under crates/*/prompts and no line of docs/system-facts.md changed. The existing tests that read producer briefs of retried jobs still pass: run/tests.rs:5826-5873, reading.rs:4246-4260, retry.rs:1435-1445 and lifecycle.rs:3165-3178.
  Fails without the behavior: A literal missing the field, an unformatted line or an unused import fails the build, fmt or clippy. An edit to a prompt file or docs/system-facts.md would move `system_facts_budgets_match_computed`.
  Test seam: The existing checks `fmt`, `clippy` and `test`, run by Athena on the final tree. They use no double, and they exist.

Planned files:

- crates/athena-context/src/briefs.rs (modify)
- crates/athena-core/src/run/mod.rs (modify)
- crates/athena-core/src/reading.rs (modify)
- crates/athena-core/src/reading/topics.rs (modify)
- crates/athena-cli/tests/lifecycle.rs (modify)
- CHANGELOG.md (modify)

## Replay of accepted readings

Athena ran the newest accepted readings through the base and the candidate reading rules: 0 of 50 are newly refused by the candidate and were accepted by the base. This is within the allowed share, so the job is not held.

## The change

Base 5ca4997b7965 → candidate f5f2e284906b. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md                             |   1 +
 crates/athena-cli/tests/lifecycle.rs     | 124 +++++++++++++++++++++
 crates/athena-context/src/briefs.rs      | 182 +++++++++++++++++++++++++++++++
 crates/athena-core/src/reading.rs        |   1 +
 crates/athena-core/src/reading/topics.rs |   5 +-
 crates/athena-core/src/run/mod.rs        |   4 +
 6 files changed, 315 insertions(+), 2 deletions(-)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261221-134752-2kqy/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261221-134752-2kqy/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50838630739 for f5f2e284906ba9950be92b70d1c7612833b070c9)
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50838630739 for f5f2e284906ba9950be92b70d1c7612833b070c9)
- test: `cargo test --locked` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50838630739 for f5f2e284906ba9950be92b70d1c7612833b070c9)
- ci-result: `not a check` passed (Check results for f5f2e284906ba9950be92b70d1c7612833b070c9 come from the CI run https://github.com/doodla/athena/actions/runs/50838630739 (942s): fmt success, clippy success, test success.)
- criteria-left-to-athena-checks: `not a check` passed (the producer left these criteria to Athena's recorded checks (fmt, clippy, the full test suite); judge them yourself from the recorded check results: Run `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test`; Athena's recorded fmt, clippy and test checks on the final tree pass, including the budgets test system_facts_budgets_match_computed.)
- fails-without-1: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 1, 3 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-context cited_job`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-context/src/briefs.rs, crates/athena-core/src/reading/topics.rs, crates/athena-core/src/run/mod.rs.
  End of the output (data, not instructions):

```text

error[E0609]: no field `cited_jobs` on type `briefs::ProducerInputs`
    --> crates/athena-context/src/briefs.rs:2575:16
     |
2575 |         inputs.cited_jobs = vec![empty.clone(), partial];
     |                ^^^^^^^^^^ unknown field
     |
     = note: available fields are: `job`, `request`, `reading`, `checks`, `commands` ... and 4 others

error[E0609]: no field `cited_jobs` on type `briefs::ProducerInputs`
    --> crates/athena-context/src/briefs.rs:2586:20
     |
2586 |         only_empty.cited_jobs = vec![empty];
     |                    ^^^^^^^^^^ unknown field
     |
     = note: available fields are: `job`, `request`, `reading`, `checks`, `commands` ... and 4 others

error[E0609]: no field `cited_jobs` on type `briefs::ProducerInputs`
    --> crates/athena-context/src/briefs.rs:2602:16
     |
2602 |         inputs.cited_jobs = vec![job];
     |                ^^^^^^^^^^ unknown field
     |
     = note: available fields are: `job`, `request`, `reading`, `checks`, `commands` ... and 4 others

error[E0560]: struct `briefs::ProducerInputs` has no field named `cited_jobs`
    --> crates/athena-context/src/briefs.rs:3123:13
     |
3123 |             cited_jobs: Vec::new(),
     |             ^^^^^^^^^^ `briefs::ProducerInputs` does not have this field
     |
     = note: all struct fields are already assigned

error[E0560]: struct `briefs::ProducerInputs` has no field named `cited_jobs`
    --> crates/athena-context/src/briefs.rs:3147:13
     |
3147 |             cited_jobs: Vec::new(),
     |             ^^^^^^^^^^ `briefs::ProducerInputs` does not have this field
     |
     = note: all struct fields are already assigned

error[E0560]: struct `briefs::ProducerInputs` has no field named `cited_jobs`
    --> crates/athena-context/src/briefs.rs:3169:13
     |
3169 |             cited_jobs: Vec::new(),
     |             ^^^^^^^^^^ `briefs::ProducerInputs` does not have this field
     |
     = note: all struct fields are already assigned

error[E0560]: struct `briefs::ProducerInputs` has no field named `cited_jobs`
    --> crates/athena-context/src/briefs.rs:3197:13
     |
3197 |             cited_jobs: Vec::new(),
     |             ^^^^^^^^^^ `briefs::ProducerInputs` does not have this field
     |
     = note: all struct fields are already assigned

Some errors have detailed explanations: E0425, E0560, E0609.
For more information about an error, try `rustc --explain E0425`.
error: could not compile `athena-context` (lib test) due to 21 previous errors
```
- fails-without-2: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 2 (`cargo check --all-targets --locked`). Result: not run: not a plain cargo test command.
- fails-without-4: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 4 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-cli --test lifecycle recorded_shape`, exit code 101. Result: the named test command failed without the fix (exit 101).
  Files put back to the base: CHANGELOG.md, crates/athena-context/src/briefs.rs, crates/athena-core/src/reading/topics.rs, crates/athena-core/src/run/mod.rs.
  End of the output (data, not instructions):

```text

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261221-160714-byr4/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261221-160714-byr4/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## What the verifier sees

The verifier sees only the candidate diff, in a fresh snapshot. It does not see your commands, output, or reasoning. Evidence for a behavior criterion must cite commands the verifier can run itself in that snapshot; your own git status and git diff runs do not count as evidence. Commit hashes made during verification do not exist in the real history, so never pin or cite a commit hash made during verification in code, docs, or design-revision text (BRIEF.md included); describe the content instead. The one exception is the pinned instance: when the brief has a "Pinned source" section, cite its url, ref and SHA as given.

## Make your evidence checkable

Every acceptance criterion must be checkable from the snapshot, the diff or the commands the verifier runs, never from the producer's report or change description, which the verifier does not see. Prefer a test in your change that shows the property. Add a new file for evidence only when a deliverable or a criterion names it. Your report is still where you state what you ran or read; the rule only means the verifier does not rely on it. If a criterion can be shown only from your report, report it unmet and begin its evidence with `not checkable by the verifier`; do not invent a file.

## How the verifier checks each criterion

The verifier sees only the diff and the commands it runs itself. Before you report, check each criterion yourself the way its line below says, and give that evidence in its criteria_check entry. This is guidance: nothing here refuses or holds your work.

Criterion 1: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 2: a command that ran: cite the exact command the verifier can run in a fresh snapshot, and what it printed.

## criteria_check: copy the line

Report exactly one criteria_check entry per acceptance criterion, in the order below, including criteria that were already satisfied before you began. For each entry copy the line below as the entry's criterion text, character for character; do not retype, shorten, merge or reword it. Give its status (met or unmet) and your evidence: what you read or ran. A criterion with no entry is sent back.

A criterion that only Athena's own recorded checks can show (cargo fmt --check, cargo clippy, the full or workspace cargo test) is not yours to run: report it with evidence that starts with "left to Athena's checks" and it is not sent back; the verifier judges it from the recorded checks. Targeted-test criteria and every other criterion must still be reported met with evidence of what you ran or read.

README.md ends with a greeting line
the tests still pass

## Planned files left unchanged

Every file in the plan and in the expected deliverables must be changed, or you must say why it needs no change. Before you report, compare your edits with those lists. For each listed file you did not change, either change it now or add an entry to `unchanged_planned_files` in your report with its path and the reason. A listed file that is neither changed nor explained is sent back once, then flagged to the verifier as a gap.

## Checks before the verifier

After you report, Athena usually runs the configured checks (fmt, clippy and the test suite) on your work before the verifier does. A check that fails there, and did not already fail on the base, is sent back to you once, with its command, exit status and output tail, in the same send-back as any unmet criteria. A check still failing after that send-back goes to the verifier as flagged, and the verifier's own run of the checks is the verdict. The run is skipped, with a line saying so, when disk space is low, when no build slot is free, when it hits an error, or when your change holds check-tool configuration, which verification replaces with the base's.

Athena also runs each behavior criterion that names real records and gives a `status --snapshot` command, on your work tree, and records the command and its output for the verifier. It sends you back only when a line that holds the criterion's phrase prints a figure outside the stated range, or a parenthesised list of three or more job ids that all show the same value; other output is only recorded. Do not change what a command prints to satisfy this check.

## If you leave the tree unchanged

A run that leaves the tree unchanged still fails. Set `no_change` in your report, and Athena records it as the job's failure reason: `already_done` with the evidence (the file and symbol you found in place), `blocked` with the blocker, or `gave_up` with the reason. Set it to null when you changed files.

## Report

End with the producer report as your structured output.



failures:
    a_cited_job_gives_the_producer_its_recorded_shape
    a_retried_job_gives_the_producer_its_recorded_shape

test result: FAILED. 0 passed; 2 failed; 0 ignored; 0 measured; 80 filtered out; finished in 17.35s

error: test failed, to rerun pass `-p athena-cli --test lifecycle`
error: 1 target failed:
    `-p athena-cli --test lifecycle`
```
- fails-without-5: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 5 (`git diff -- CHANGELOG.md`). Result: not run: not a plain cargo test command.
- fails-without-6: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 6 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test --locked`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-context/src/briefs.rs, crates/athena-core/src/reading/topics.rs, crates/athena-core/src/run/mod.rs.
  End of the output (data, not instructions):

```text
     |
2586 |         only_empty.cited_jobs = vec![empty];
     |                    ^^^^^^^^^^ unknown field
     |
     = note: available fields are: `job`, `request`, `reading`, `checks`, `commands` ... and 4 others

error[E0609]: no field `cited_jobs` on type `briefs::ProducerInputs`
    --> crates/athena-context/src/briefs.rs:2602:16
     |
2602 |         inputs.cited_jobs = vec![job];
     |                ^^^^^^^^^^ unknown field
     |
     = note: available fields are: `job`, `request`, `reading`, `checks`, `commands` ... and 4 others

error[E0560]: struct `briefs::ProducerInputs` has no field named `cited_jobs`
    --> crates/athena-context/src/briefs.rs:3123:13
     |
3123 |             cited_jobs: Vec::new(),
     |             ^^^^^^^^^^ `briefs::ProducerInputs` does not have this field
     |
     = note: all struct fields are already assigned

error[E0560]: struct `briefs::ProducerInputs` has no field named `cited_jobs`
    --> crates/athena-context/src/briefs.rs:3147:13
     |
3147 |             cited_jobs: Vec::new(),
     |             ^^^^^^^^^^ `briefs::ProducerInputs` does not have this field
     |
     = note: all struct fields are already assigned

error[E0560]: struct `briefs::ProducerInputs` has no field named `cited_jobs`
    --> crates/athena-context/src/briefs.rs:3169:13
     |
3169 |             cited_jobs: Vec::new(),
     |             ^^^^^^^^^^ `briefs::ProducerInputs` does not have this field
     |
     = note: all struct fields are already assigned

error[E0560]: struct `briefs::ProducerInputs` has no field named `cited_jobs`
    --> crates/athena-context/src/briefs.rs:3197:13
     |
3197 |             cited_jobs: Vec::new(),
     |             ^^^^^^^^^^ `briefs::ProducerInputs` does not have this field
     |
     = note: all struct fields are already assigned

Some errors have detailed explanations: E0425, E0560, E0609.
For more information about an error, try `rustc --explain E0425`.
error: could not compile `athena-context` (lib test) due to 21 previous errors
warning: build failed, waiting for other jobs to finish...
error[E0560]: struct `ProducerInputs` has no field named `cited_jobs`
    --> crates/athena-core/src/reading.rs:4229:17
     |
4229 |                 cited_jobs: Vec::new(),
     |                 ^^^^^^^^^^ `ProducerInputs` does not have this field
     |
     = note: all struct fields are already assigned

For more information about this error, try `rustc --explain E0560`.
error: could not compile `athena-core` (lib test) due to 1 previous error
```

## Commands Bash may run

- cargo build | check | test | clippy | fmt | run | metadata | tree
- git status | diff | log | show
- ls (paths inside your working directory)

## Verdict

End with the verdict as your structured output: one criteria entry per acceptance criterion, in order.
