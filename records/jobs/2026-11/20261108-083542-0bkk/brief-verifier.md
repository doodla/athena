# Job 20261108-083542-0bkk: verify "Enforce the small default: decline or split bundled requests at reading"

## Request (verbatim)

> Enforce the existing `small` default (defaults.toml) when a request is read. If a request, including a retry, asks for two or more changes that could each land on their own (for example a study plus a fix to checks already failing on main, or a ceiling change plus new recording), the reading should decline it with a reason, or propose separate ordered requests, before any planning or producer spend. Acceptance: (1) the `small` default says that separable changes, and inherited check repairs, go to separate jobs; (2) a test replays the request shapes from the cited interventions and job 20261108-031148-h23t and shows each is split or declined; (3) a test shows a single-change request is still read normally; (4) a CHANGELOG entry is added.
> 
> Acceptance:
> - The change is made as described: Requests that bundle two separate changes run as one job; the the person running Athena splits them by hand or the job fails
> - No unrelated behavior changes; the existing tests pass
> - fmt, clippy and test pass
> 
> Files: defaults.toml

## Reading (accepted by the user)

Reword the `small` default in defaults.toml so separable changes and inherited check repairs go to separate jobs, and add a reading check that declines or splits a request bundling two independently landable changes. Job 20261108-031148-h23t (a study retry that also repaired failing spec coverage) is one replayed shape; the audience is the person running Athena, who no longer splits bundles by hand.

Assumptions:
- Code survey: crates/athena-core/src/reading/checks.rs holds the check_* functions (check_prior_result_and_scope at line 33, check_governance_coverage at line 626); crates/athena-core/src/reading.rs wires them with step!(...) in build_reading and holds their unit tests; crates/athena-core/tests/refusal_corpus.rs replays past requests with Expected::Refuse(rule). No new record or data file is added under crates/, so check_record_file and AnyRecord are not touched. The property is measured directly by calling the new check on request text and reading shape.
- Existing code: crates/athena-core/src/reading/checks.rs, crates/athena-core/src/reading.rs and crates/athena-core/tests/refusal_corpus.rs are extended, not replaced; the new check follows the step! pattern of check_scope_limit and check_governance_coverage and reuses the decline path of build_reading (capability null plus decline_reason).
- The request cites interventions but does not list them. I take the request shapes to be: study plus a fix to checks already failing on main, a ceiling change plus new recording, and job 20261108-031148-h23t (a retry whose original request, job 20261108-023653-70wy, was a study, and which also needed a spec-coverage repair). The producer finds the cited interventions in the repository (refusal_corpus.rs, docs/decisions.md) and uses their request text; where it cannot find text, it builds a fixture of that shape and says so in the test comment.
- Job 20261108-031148-h23t is addressed by not redoing its work: its candidate changes (CHANGELOG.md and docs/spec.toml, the OLY-A-55..60 additions) are not kept or altered here, and its blocker, major and minor findings (missing M2 study, missing changelog entry, the OLY-A-55 wording) belong to the separate study retry and are out of scope. Its request shape is the replay case.
- Field meaning: the check keys off the existing reading outputs (deliverables, summary, capability, decline_reason) and request text. It adds no new field or config key; the change is to defaults.toml text only.
- Consumers: defaults.toml is read by the reader prompt (the defaults section) and the defaults loader in athena-core. The producer greps for consumers and notes any prompt token limit. The reader prompt has 2 tokens of headroom, so the reworded `small` statement must be about as long as the current one or the budget test must be considered; the producer keeps the text short.
- The refusal is intended to raise the refusal rate for bundled requests. Expected 5% of newly refused readings on a replay of past readings. Past bundled requests should be refused because the small default now asks that separable changes and inherited check repairs go to separate jobs.
- Heuristic: a request is bundled when it names two or more independent changes (distinct deliverable groups, or an explicit 'plus', 'and also', 'as well as' pairing a change with a repair of checks failing on main). A single change with its own test, changelog and docs stays one job. Exact heuristic details are the producer's call, documented in a code comment.

## Acceptance criteria

1. [content] defaults.toml: the `small` default's statement says that separable changes, and repairs of checks already failing on main (inherited check repairs), go to separate jobs; id, applies_to and source are unchanged, and no other default changes (git diff defaults.toml).
2. [behavior] A new test in crates/athena-core/src/reading.rs or crates/athena-core/tests/refusal_corpus.rs replays the request shapes of the cited interventions and of job 20261108-031148-h23t and asserts each is declined with a reason or split into ordered separate requests before planning. Run `cargo test -p athena-core` and name the new test in the output. The test fails if the new check is removed.
3. [behavior] A new test shows a single-change request, including one with its own test and CHANGELOG entry, is still read normally and passes the new check. Run `cargo test -p athena-core`.
4. [content] The new check is a named function in crates/athena-core/src/reading/checks.rs wired into build_reading in crates/athena-core/src/reading.rs before any planning or producer spend, and a decline records a reason naming the `small` default (Grep for the step! line and the reason text).
5. [content] CHANGELOG.md has a new entry describing the small-default enforcement at reading, naming the declined or split request shapes.
6. [content] Expected 5% of newly refused readings on a replay of past readings; the higher refusal rate is intended. Existing refusal-corpus cases that were accepted still pass, or any changed expectation is justified in the test comment.
7. [behavior] No unrelated behavior changes: existing tests pass. Recorded Athena checks fmt, clippy and test pass on the final tree (cargo fmt --check, cargo clippy, cargo test).

## Expected deliverables

- defaults.toml (modify) (a governance file: allowed because the reading lists it)
- crates/athena-core/src/reading/checks.rs (modify)
- crates/athena-core/src/reading.rs (modify)
- crates/athena-core/tests/refusal_corpus.rs (modify)
- CHANGELOG.md (modify)
- docs/spec.toml (modify)
- crates/athena-context/prompts/reader.md (modify)

## Out of scope

- Writing the studies/firstmate-long-running-sessions study (the retry of 20261108-023653-70wy)
- Keeping or reverting the OLY-A-55..60 spec additions and CHANGELOG lines from job 20261108-031148-h23t (already handled outside this job)
- Changes to athena.toml, workflows, xtask code or BRIEF.md
- Changes to the other defaults
- Rewording the OLY-A-55 statement

## User defaults that apply

- small: Prefer one focused change; size is a design choice, not a wish list. Here: One focused change: the default's wording plus one reading check and its tests.
- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: New tests for the declined and normal cases; fmt, clippy and test are required to pass.
- mechanism: Rules that matter are enforced by mechanism, or explicitly marked prose-only. Here: The rule is enforced by a reading check, not prose only.
- behavior-evidence: Acceptance criteria must check the requested behavior happening, not that types, files or wiring exist. A protection or denial test first shows the action succeeds without the protection, as the same user and in the same environment the real component runs as (root), then shows the action is refused. It fails, not skips or passes silently, if the environment cannot enforce the protection; a file mode that root bypasses is not proof. Worked examples are in docs/design/defaults-loop.md section 3.7. Here: Criteria run replay tests on request shapes rather than checking that wiring exists.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.


## Planned demonstrations (round 2)

A critic accepted these demonstrations before the change was made. Judge the request and the criteria first, and run each demonstration that applies to a behavior criterion. A changed file that was not planned, or a planned file that did not change, is a finding only when it leaves a criterion unshown or adds scope.

- Criterion 1: A new test in refusal_corpus.rs (step 4) parses the real defaults.toml with `athena_data::DefaultsModel::parse(include_str!("../../../defaults.toml"))` (exists). It asserts that the `small` statement starts 'Prefer one focused change; size is a design choice, not a wish list.', that it also says separable changes and repairs of checks already failing on main go to separate jobs and that a request bundling them is declined, that `small` keeps applies_to ["*"] and source 'BRIEF.md O1', that the id list of the other defaults is unchanged, and that `render()` still holds the exact line `- small [*]: Prefer one focused change; size is a design choice, not a wish list.` Also run `git diff defaults.toml`. Run: `cargo test -p athena-core --test refusal_corpus the_small_default_sends_separable_changes_to_separate_jobs`. Observes: The test passes and the diff shows one changed statement line in the `small` entry, with id, applies_to, source and every other default untouched.
  Fails without the behavior: Without the second sentence the statement assertion fails; if the first sentence were reworded the render assertion fails, and so would `system_facts_budgets_match_computed` (budgets.rs:125).
- Criterion 2: Two layers. (a) Corpus: `separable_change_cases()` (step 4) runs through `refusing_check` via `run` (refusal_corpus.rs:3070). Refuse cases: separable-study-plus-failing-checks, separable-study-plus-a-fix-to-failing-checks (a study plus a fix to checks already failing on main), separable-ceiling-change-plus-recording, separable-also-sentence, separable-retry-adds-check-repair (the assumed shape of job 20261108-031148-h23t: attempt = earlier('20261108-023653-70wy', study request), the repair written into the retry request), separable-retried-request-was-bundled and separable-declined-without-small. Accept: separable-declined-naming-small (reason names `small` and lists 1. and 2.) and separable-plain-retry-of-study-passes (the documented limit). (b) Reader level, in reading.rs (step 6): `separable_changes_bundled_request_is_refused_on_both_reads_and_only_the_reader_runs` asks `read_for` for 'Study the demo, plus fix the checks already failing on main.' with a reader that returns the same study reading both times, and asserts reading None, an error naming `small`, two invocations, every invocation Role::Reader, and `reading_attempt.refusal.rule == 'check_separable_changes'` on both. `separable_changes_declined_bundle_naming_small_is_read_as_a_decline` scripts a decline naming `small` on the read whose brief holds `athena_context::briefs::REFUSAL_HEADING` and asserts reading Some with capability None, no error, two invocations, a first attempt refused by the rule and a second with refusal None. `separable_changes_retry_that_adds_a_check_repair_is_refused` passes `attempt = Some(&earlier)` and the retry text. Run: `cargo test -p athena-core --test refusal_corpus && cargo test -p athena-core separable_changes`. Observes: Every bundled shape is refused or declined with a reason naming `small`; the reader runs at most twice and no other role runs. The new test names (`separable_changes_*`, and the corpus case ids listed by `corpus_cases_get_the_expected_outcome`) appear in the output.
  Fails without the behavior: Delete the `step!(check_separable_changes(...))` line or the function body: every separable-* Refuse case is accepted (`corpus_cases_get_the_expected_outcome`, refusal_corpus.rs:3081, lists them), `every_acceptance_check_has_a_refusing_corpus_case` (:3205) reports no refusing case for the check, and the read_for test finds a reading and no error.
  Test seam: Production entry points: `athena_core::reading::refusing_check` (exists, refusal_corpus.rs:3070-3071), fed by `Case`, `case()`, `base_reading()` and `earlier()` (exist, refusal_corpus.rs:72-290) with the cases added by step 4; and `Athena::read_for` (exists, reading.rs:525), which runs the real `read_once`, `build_reading` and `refusing_check`. read_for is driven from the reading.rs tests module through `crate::test_support::make_athena` (exists, test_support.rs:893) with a scripted `Script` closure as its last argument returning `FakeTurn::output(json)` (exists, athena-agent/src/fake.rs:29,43), a local `StudyStub` capability and a throwaway git repo (all added by step 6). Preconditions: the repo's HEAD is `JobConfig.commit` so `ls_tree` works, and athena.toml has `[capabilities.study]` so the stub is enabled. Only the model's JSON is scripted; the check is not in the double.
- Criterion 3: Corpus Accept cases through `refusing_check`: separable-single-change-with-test-changelog-docs, separable-example-list-in-parentheses (this job's own request verbatim, with both shapes in a 'for example' parenthesis), separable-quoted-joiner, separable-joiner-only-in-acceptance-bullet, separable-joiner-before-a-noun-use ('along with the change since last week', 'plus a record of each run'), separable-retry-joiner-before-a-noun-use ('plus the build warning') and separable-retry-also-fixes-own-finding; the existing Accept cases named in decision 8 keep their outcome. Reader level: `separable_changes_single_change_request_is_read_in_one_run` calls `read_for` for 'Study the demo, plus add a test and a changelog entry for it.' with the study-reading script (it differs from the refused request only in the right clause, so it exercises the companion rule through the same joiner) and asserts one invocation, reading Some with capability Some('study') and no error. It also calls `check_separable_changes` directly on that reading and expects Ok. Run: `cargo test -p athena-core --test refusal_corpus && cargo test -p athena-core separable_changes`. Observes: Single-change requests, including one with its own test and changelog entry and one that uses a stem word as a noun after a joiner, are read in one reader run and pass the new check.
  Fails without the behavior: An over-broad check (refusing any `plus`, reading bullets or quoted examples, counting a stem used as a noun, or not skipping companion nouns) refuses the cases above, and the read_from test then sees a refusal on both reads. The same scripted reader is accepted for 'Study the demo.' when the check does not fire.
  Test seam: The same production entry points as criterion 2: `refusing_check` (exists) with the Accept cases added by step 4, and `Athena::read_for` (exists) over `make_athena` (exists) with the stub capability, git repo and scripted `Script` added by step 6. The scripted JSON is the one `Athena::ask` accepts today (run_pin_tests.rs:166-190).
- Criterion 4: `separable_changes_has_one_step_line` in reading.rs (a copy of `scope_limit_has_one_step_line`, reading.rs:9667-9680) counts exactly one `step!(check_separable_changes(` line in the body of `refusing_check` and asserts it comes before the `step!(check_prior_result_and_scope(` line. `separable_changes_refusal_text_names_the_small_default` calls `check_separable_changes` on a bundled request and a reading with a capability and asserts the error text contains `small`, 'bundles separable changes' and 'in order'; `separable-declined-without-small` shows the reason must name `small`. The producer's criteria_check for this criterion states that the step line runs inside `read_once` (reading.rs:714-745) directly after `build_reading`, before any planner or producer run, because `build_reading` has no request or attempt and `step!` exists only in `refusing_check`; the evidence is the `read_for` test, where every invocation is Role::Reader. A reviewer can Grep `pub fn check_separable_changes` and the `step!` line in checks.rs. Run: `cargo test -p athena-core separable_changes`. Observes: One named check, wired as one step line, before the other checks; the refusal text names the `small` default; no planner, producer or verifier invocation follows a refused or declined read.
  Fails without the behavior: Without the step line the count test finds zero lines; without `small` in the text the text test fails.
- Criterion 5: The new test (step 4, modelled on refusal_corpus.rs:3515-3587) reads CHANGELOG.md with `include_str!`, collapses white space with `collapsed` (:3510) and asserts the item naming `reading::check_separable_changes` holds: the `small` default, 'a study plus a fix to checks already failing on main', 'a ceiling change plus new recording', 'job 20261108-031148-h23t', 'job 20261108-023653-70wy', 'assumed', 'a plain retry', 'higher refusal rate is intended', 'expected 5% of newly refused readings', 'estimate' and 'Limits:'. It asserts that `athena_core::reading::replay_declaration` (exists, replay.rs:263) reads `share == Some(5)` from a criterion with that text and from the check's own doc comment (taken from the source text before `pub fn check_separable_changes(`, as the timing test does), and that the doc comment holds the same sentences, 'Limits:' and the two job ids. Run: `cargo test -p athena-core --test refusal_corpus separable_changes_refusal_is_declared_intended`. Observes: The changelog entry and the doc comment both state the cause, the declined shapes, the assumed status of the h23t shape and the declared share.
  Fails without the behavior: Without the entry or the doc sentences the needle assertions fail.
- Criterion 6: Run the whole corpus: every pre-existing Accept case stays Accept and every pre-existing Refuse case keeps its named check, because the new first step passes them. A search of crates/**/*.rs for string literals holding 'plus', 'and also', 'as well as', 'in addition to', 'while you're at it' finds only comments, messages and `source` strings, and a search for a sentence-opening 'also' finds two request-like strings: 'Also fix the ladder.' (refusal_corpus.rs:1814), whose previous sentence 'keep the names' holds no stem, and the correction line 'also describe the license' (run/tests.rs:11066), which `correct` keeps out of the scanned request (reading.rs:1426-1447). The 5% share is an estimate; only the verification replay (replay.rs:54-65) measures it and is not run here. No existing expectation changes, so no test comment needs a justification. Run: `cargo test -p athena-core --test refusal_corpus && cargo test -p athena-core reading:: && cargo test -p athena-cli --test budgets`. Observes: No previously accepted corpus case is refused; the declared share is recorded as an estimate; the reader set stays 1998 of 2000.
  Fails without the behavior: If the new rule refused an existing accepted shape, or took an earlier sentence as the left of the 'Also' opener, `corpus_cases_get_the_expected_outcome` (refusal_corpus.rs:3081) names the case. If the `small` edit moved the reader render, `system_facts_budgets_match_computed` (budgets.rs:125) fails.
  Test seam: Production entry point `refusing_check` over the existing corpus (exists, refusal_corpus.rs:3070) and `DefaultsModel::render` (exists, athena-data/src/defaults.rs:58) through the budgets sets (exists, budgets.rs:34-39). No double is added.
- Criterion 7: Run the three recorded checks on the final tree. Pins to watch: `reading_rs_functions_stay_under_the_function_limit` (code_health.rs:1903; MAX_FN_LINES 200, code_health.rs:41), MAX_FILE_LINES 2000 (code_health.rs:39) for checks.rs, the budgets test, `repository_defaults_parse` (athena-data/src/defaults.rs:92), the corpus mechanism tests, and the step-order tests in reading.rs (5305, 5787, 7810, 8509, 8989, 9031), which compare positions of other step lines and are unaffected by a first-position insert. The new first step is exercised unchanged by existing ask-level tests: `a_refused_reading_is_read_again_at_once_with_the_refusal_text_and_the_second_is_recorded` (run_pin_tests.rs:1948, request 'study the demo'), `preflight_correct_is_not_gated_by_admission` (run/tests.rs:11058, request 'describe the demo', correction 'also describe the license') and the athena-cli drain and retry tests. Run: `cargo fmt --all --check && cargo clippy --all-targets --locked -- -D warnings && cargo test --locked`. Observes: fmt, clippy and the whole test suite pass.
  Fails without the behavior: A regression in any existing test, for example the new check refusing 'study the demo' or 'describe the demo', a clippy lint in the new helpers, a name clash with outcome.rs's `LEAD_INS`, or a function over the length limit, fails the run.
  Test seam: The production entry points are the existing suites that `cargo test --locked` runs: `refusing_check` over the existing corpus (exists, refusal_corpus.rs:3070), `Athena::ask`, `correct` and `go` through the existing fake-agent harnesses `athena_with` (run_pin_tests.rs:154, exists), `ask_with_costly_reader` (run/tests.rs:11048, exists) and crates/athena-cli/tests/drain.rs (exists), and `DefaultsModel::render` through budgets.rs. The fixtures are the existing scripted `FakeAgentDriver` readers injected through `Athena.driver`; this plan adds or edits none of them (the read_for fixture is added only inside the reading.rs tests module).

Planned files:

- defaults.toml (modify)
- crates/athena-core/src/reading/checks.rs (modify)
- crates/athena-core/src/reading.rs (modify)
- crates/athena-core/tests/refusal_corpus.rs (modify)
- CHANGELOG.md (modify)

## Replay of accepted readings

Athena ran the newest accepted readings through the base and the candidate reading rules: 0 of 50 are newly refused by the candidate and were accepted by the base. This is within 5 points of the declared share, so the job is not held.

Declared share: 5% of newly refused readings (the job is held above the declared share plus 5 points).

## The change

Base e71e4f9897a1 → candidate 4ca1dd1dfac4. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md                               |   1 +
 crates/athena-core/src/reading.rs          | 450 +++++++++++++++++++++++++++++
 crates/athena-core/src/reading/checks.rs   | 328 ++++++++++++++++++++-
 crates/athena-core/tests/refusal_corpus.rs | 364 ++++++++++++++++++++++-
 defaults.toml                              |   2 +-
 5 files changed, 1142 insertions(+), 3 deletions(-)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261108-083542-0bkk/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261108-083542-0bkk/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/49385279859 for 4ca1dd1dfac43f7c593b723e4b1bd0c603a6015a)
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/49385279859 for 4ca1dd1dfac43f7c593b723e4b1bd0c603a6015a)
- test: `cargo test --locked` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/49385279859 for 4ca1dd1dfac43f7c593b723e4b1bd0c603a6015a)
- ci-result: `not a check` passed (Check results for 4ca1dd1dfac43f7c593b723e4b1bd0c603a6015a come from the CI run https://github.com/doodla/athena/actions/runs/49385279859 (1076s): fmt success, clippy success, test success.)
- criteria-left-to-athena-checks: `not a check` passed (the producer left these criteria to Athena's recorded checks (fmt, clippy, the full test suite); judge them yourself from the recorded check results: No unrelated behavior changes: existing tests pass. Recorded Athena checks fmt, clippy and test pass on the final tree (cargo fmt --check, cargo clippy, cargo test).)
- fails-without-1: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 1 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-core --test refusal_corpus the_small_default_sends_separable_changes_to_separate_jobs`, exit code 101. Result: the named test command failed without the fix (exit 101).
  Files put back to the base: CHANGELOG.md, crates/athena-core/src/reading/checks.rs, defaults.toml.
  End of the output (data, not instructions):

```text
   Compiling sha2 v0.10.9
   Compiling serde_derive v1.0.229
   Compiling thiserror-impl v2.0.21
   Compiling serde_spanned v1.1.2
   Compiling jiff-core v0.1.1
   Compiling rustix v1.1.5
   Compiling toml v0.9.12+spec-1.1.0
   Compiling linux-raw-sys v0.12.1
   Compiling jiff v0.2.38
   Compiling bitflags v2.13.2
   Compiling ref-cast v1.0.27
   Compiling ref-cast-impl v1.0.27
   Compiling serde_derive_internals v0.30.0
   Compiling aho-corasick v1.1.5
   Compiling fastrand v2.5.0
   Compiling regex-syntax v0.8.11
   Compiling athena-data v0.1.0 (<job>/revert/crates/athena-data)
   Compiling once_cell v1.21.4
   Compiling tempfile v3.27.0
   Compiling regex-automata v0.4.18
   Compiling schemars_derive v1.2.2
   Compiling hashbrown v0.17.1
   Compiling anyhow v1.0.104
   Compiling equivalent v1.0.2
   Compiling dyn-clone v1.0.20
   Compiling regex v1.13.1
   Compiling indexmap v2.14.2
   Compiling schemars v1.2.2
   Compiling athena-git v0.1.0 (<job>/revert/crates/athena-git)
   Compiling syn v2.0.119
   Compiling toml_edit v0.23.10+spec-1.0.0
   Compiling athena-testkit v0.1.0 (<job>/revert/crates/athena-testkit)
   Compiling athena-score v0.1.0 (<job>/revert/crates/athena-score)
   Compiling athena-agent v0.1.0 (<job>/revert/crates/athena-agent)
   Compiling athena-gate v0.1.0 (<job>/revert/crates/athena-gate)
   Compiling athena-context v0.1.0 (<job>/revert/crates/athena-context)
   Compiling athena-core v0.1.0 (<job>/revert/crates/athena-core)
    Finished `test` profile [unoptimized + debuginfo] target(s) in 44.91s
     Running tests/refusal_corpus.rs (<job>/target/verify/debug/deps/refusal_corpus-a935feb820f2850a)

running 1 test
test the_small_default_sends_separable_changes_to_separate_jobs ... FAILED

failures:

---- the_small_default_sends_separable_changes_to_separate_jobs stdout ----

thread 'the_small_default_sends_separable_changes_to_separate_jobs' (6713) panicked at crates/athena-core/tests/refusal_corpus.rs:3850:5:
the first sentence is unchanged: Prefer one focused change; size is a design choice, not a wish list.
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace


failures:
    the_small_default_sends_separable_changes_to_separate_jobs

test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 26 filtered out; finished in 0.00s

error: test failed, to rerun pass `-p athena-core --test refusal_corpus`
error: 1 target failed:
    `-p athena-core --test refusal_corpus`
```
- fails-without-2: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 2, 3 (`cargo test -p athena-core --test refusal_corpus && cargo test -p athena-core separable_changes`). Result: not run: not a plain cargo test command.
- fails-without-4: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 4 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-core separable_changes`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-core/src/reading/checks.rs, defaults.toml.
  End of the output (data, not instructions):

```text
   Compiling athena-core v0.1.0 (<job>/revert/crates/athena-core)
error[E0425]: cannot find function `check_separable_changes` in this scope
    --> crates/athena-core/src/reading.rs:9921:9
     |
9921 |         check_separable_changes(reading, request, None).unwrap();
     |         ^^^^^^^^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `check_separable_changes` in this scope
     --> crates/athena-core/src/reading.rs:10008:9
      |
10008 |         check_separable_changes(&separable_reading(), request, attempt)
      |         ^^^^^^^^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `check_separable_changes` in this scope
     --> crates/athena-core/src/reading.rs:10081:17
      |
10081 |         assert!(check_separable_changes(&reading, request, None).is_err());
      |                 ^^^^^^^^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `check_separable_changes` in this scope
     --> crates/athena-core/src/reading.rs:10084:17
      |
10084 |         assert!(check_separable_changes(&reading, request, None).is_err());
      |                 ^^^^^^^^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `check_separable_changes` in this scope
     --> crates/athena-core/src/reading.rs:10087:9
      |
10087 |         check_separable_changes(&reading, request, None).unwrap();
      |         ^^^^^^^^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `check_separable_changes` in this scope
     --> crates/athena-core/src/reading.rs:10090:13
      |
10090 |             check_separable_changes(&reading, request, None).is_err(),
      |             ^^^^^^^^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `check_separable_changes` in this scope
     --> crates/athena-core/src/reading.rs:10095:9
      |
10095 |         check_separable_changes(&question, request, None).unwrap();
      |         ^^^^^^^^^^^^^^^^^^^^^^^ not found in this scope

For more information about this error, try `rustc --explain E0425`.
error: could not compile `athena-core` (lib test) due to 7 previous errors
```
- fails-without-5: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 5 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-core --test refusal_corpus separable_changes_refusal_is_declared_intended`, exit code 101. Result: the named test command failed without the fix (exit 101).
  Files put back to the base: CHANGELOG.md, crates/athena-core/src/reading/checks.rs, defaults.toml.
  End of the output (data, not instructions):

```text
    Finished `test` profile [unoptimized + debuginfo] target(s) in 0.05s
     Running tests/refusal_corpus.rs (<job>/target/verify/debug/deps/refusal_corpus-a935feb820f2850a)

running 1 test
test separable_changes_refusal_is_declared_intended ... FAILED

failures:

---- separable_changes_refusal_is_declared_intended stdout ----

thread 'separable_changes_refusal_is_declared_intended' (7422) panicked at crates/athena-core/tests/refusal_corpus.rs:3908:5:
assertion failed: acceptance_check_names(reading_source()).contains(&"check_separable_changes".to_string())
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace


failures:
    separable_changes_refusal_is_declared_intended

test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 26 filtered out; finished in 0.00s

error: test failed, to rerun pass `-p athena-core --test refusal_corpus`
error: 1 target failed:
    `-p athena-core --test refusal_corpus`
```
- fails-without-6: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 6 (`cargo test -p athena-core --test refusal_corpus && cargo test -p athena-core reading:: && cargo test -p athena-cli --test budgets`). Result: not run: not a plain cargo test command.
- fails-without-7: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 7 (`cargo fmt --all --check && cargo clippy --all-targets --locked -- -D warnings && cargo test --locked`). Result: not run: not a plain cargo test command.

## Commands Bash may run

- cargo build | check | test | clippy | fmt | run | metadata | tree
- git status | diff | log | show
- ls (paths inside your working directory)

## Verdict

End with the verdict as your structured output: one criteria entry per acceptance criterion, in order.
