# Job 20261221-162257-84y5: verify "Excuse tests that also fail on the base; record why"

## Request (verbatim)

> Priority: high
> 
> Don't blame a job for a test that was already failing before its change.
> 
> Sri on 21 December: "build all five". Earlier, about checks that stop work landing: "Fix this shit. I can't believe we have arbitrary checks which prevent work from landing".
> 
> What we see: any failing test fails the job, even a test that also fails on the base code without the change. In the week to 21 December about five otherwise sound jobs were rejected this way (an intermittent build-folder test among them), and their verifiers said the failure was unrelated to the change. Baseline runs and per-test comparisons already record that a test also fails on the base, but nothing acts on that. Today's run logged "baseline: test FAILED" on the base itself.
> 
> Wanted: a test that also fails on the base code (or fails intermittently there) does not count against the job; the job is judged on what its change made worse. Record which tests were excused and why, so a test that is always excused becomes visible as its own problem.

## Reading (accepted by the user)

A failing test that also fails on the base commit, or fails intermittently there (shown by re-running the newly failing tests on the base), stops blocking the verdict; the job is judged on tests its change made worse. Each excused test is recorded with its reason on the check record and listed in the verdict, with a cross-job count so an always-excused test shows up. Audience: Sri and the verdict logic.

Assumptions:
- Goal and audience: Sri (who said 'build all five') and the verdict logic; the goal is that a job is judged only on tests its change made worse.
- Code survey: read crates/athena-core/src/verify.rs: `is_pre_existing` (excuses a failed check only when every failing test also failed in the baseline, via `Baseline::failed_tests_before`), `failure_split` (new vs already failing), `mark_pre_existing`, and the blocking filter near line 448 (`blocking_checks`) that the verdict uses. Entry point is the verdict build from `VerifyInputs` (baseline: Option<&Baseline>). Baseline is measured by the checks stage (crates/athena-core/src/run/checks.rs, crates/athena-core/src/checks.rs); the change adds a base re-run of only the newly failing tests, run after the candidate checks and before the verdict, so flakiness on base is measured directly, not inferred from the one baseline run. Records validation: crates/athena-data/src/records.rs `check_record_file(path, bytes)` accepts only known paths/schemas via the `AnyRecord` enum; CheckRun (records.rs ~line 870) already has defaulted optional fields (`failed_tests`, `reused`) with serde default and skip_serializing_if. The change adds one more optional defaulted field on CheckRun, so no new record file or schema is added and `check_record_file`/`AnyRecord` accept it unchanged; the existing round-trip test `records_round_trip_through_the_envelope` in records.rs is extended to cover the field and an old record without it.
- Field meaning: new field `excused_tests` (name, reason) on CheckRun, next to `failed_tests`; it is new, not a reuse. Config: a new bound on the base re-run is only added to athena.toml if needed; none expected, so no governance file is listed.
- The re-run is bounded (a small number of repeats and only for newly failing tests of plain cargo test checks); a check that times out or names no tests keeps the existing check-name rule.
- Consumers: none found for any new config key; none added.
- The change narrows refusals (fewer jobs rejected); it adds no reading rule and no refusal rule.

## Acceptance criteria

1. [behavior] A new unit test in crates/athena-core/src/verify.rs tests, run by `cargo test`, shows a check whose only failing tests also failed in the baseline does not block the verdict, and a check with one extra test that fails neither in the baseline nor on the base re-run still blocks; the new-failure case fails if the excusal logic is removed.
2. [behavior] A new test run by `cargo test` shows a test absent from the baseline failure list but failing on the base re-run (flaky on base) is excused with a reason naming the re-run, while a test that passes on the base re-run still blocks the verdict.
3. [content] Each excused test is recorded with test name and reason in an optional field of CheckRun in crates/athena-data/src/records.rs, with `#[serde(default, skip_serializing_if ...)]` so old records load; the test `records_round_trip_through_the_envelope` (or a new sibling round-trip test) in that file covers the field and an old record without it, and `check_record_file` accepts the record.
4. [behavior] The verdict's findings or check note name each excused test and its reason; a test in crates/athena-core exercised by `cargo test` asserts the rendered text.
5. [content] A cross-job view (status or introspection output in crates/athena-core, or a documented query in docs/records.md) lists the tests excused most often across jobs, so an always-excused test becomes visible; the diff shows the code and a test covering it.
6. [content] The change refuses fewer jobs, not more; no reading rule is added. CHANGELOG.md has an Unreleased entry and docs/records.md documents the new field.
7. [content] A new appended entry in docs/decisions.md records the call (base re-run, bounded) with a Provenance bullet; no existing entry is edited.
8. [behavior] `cargo fmt --check`, `cargo clippy` and `cargo test` pass, as recorded by Athena on the final tree.

## Expected deliverables

- crates/athena-core/src/verify.rs (modify)
- crates/athena-data/src/records.rs (modify)
- crates/athena-core/src/run/checks.rs (modify)
- crates/athena-core/src/checks.rs (modify)
- crates/athena-core/src/introspect.rs (modify)
- crates/athena-core/src/status.rs (modify)
- crates/athena-core/src/run/tests.rs (modify)
- docs/records.md (modify)
- docs/decisions.md (modify)
- CHANGELOG.md (modify)

## Out of scope

- Fixing the intermittent build-folder test itself
- Changing athena.toml, defaults.toml or CI workflows
- Editing existing decisions or anything under records/
- Adding or changing reading rules

## User defaults that apply

- outcome-check: The outcome is the check behind the work, not the activity done. For audience-facing quality, a fresh model reader that took no part in the work rates the live result as a newcomer, and a rating below 4 of 5 blocks completion. Prose-only: no loop code computes the rating yet. Here: Criteria check a failing-on-base test no longer blocking, not that fields exist.
- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: New tests plus fmt, clippy and test criterion.
- mechanism: Rules that matter are enforced by mechanism, or explicitly marked prose-only. Here: Excusal is enforced in verdict code, with a test that fails without it.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.


## Planned demonstrations (round 2)

A critic accepted these demonstrations before the change was made. Judge the request and the criteria first, and run each demonstration that applies to a behavior criterion. A changed file that was not planned, or a planned file that did not change, is a finding only when it leaves a criterion unshown or adds scope.

- Criterion 1: New unit tests `excused_tests_verdict_*` in the `tests` module of crates/athena-core/src/verify.rs, built with the existing helpers `baseline_with` (2160), `failing` (2022) and `judge_against` (2171). Case A: the baseline lists `lib a` failing for check `test`; the candidate `test` check fails with `lib a` only; `record_excused`, `mark_pre_existing`, `judge_against` give Verdict::Pass and `excused_tests` is [lib a with the baseline reason]. Case B: the baseline passed `test`; the candidate fails with `lib b`, and `excused_tests` holds `lib b` with a re-run reason (as the stage records it); the judgment is Pass. Case C: failing tests `lib a` and `lib c`, where `lib c` is in neither the baseline nor `excused_tests`; the judgment is Fail, `reasons` contains `check test failed`, and the finding evidence contains `newly failing: lib c`. Tree-retry cases named `excused_tests_verdict_tree_retry_*` sit in reading.rs tests beside `qualifies` (4155): a rejected content-only job whose only failed check is fully excused (note starts with PRE_EXISTING_NOTE) qualifies, and one whose failed check has no such note still does not; `carry` omits the excused check's output and keeps an unexcused one's. Run: `cargo test -p athena-core --lib excused_tests_verdict`. Observes: Pass for A and B with the excused list recorded on the check; Fail for C naming `lib c` as newly failing; the excused-check job qualifies for tree retry and the unexcused one does not.
  Fails without the behavior: Removing the `excused_tests` clause of `is_pre_existing` makes case B return Fail; removing `record_excused` leaves case A's list empty; using `any` instead of `all` over the failing names makes case C return Pass. Without the retry.rs change the tree-retry case returns false and the carry case still lists the excused check.
  Test seam: Production entry points `verify::record_excused` and `verify::is_excused_failure` (added by step 3), `verify::mark_pre_existing` (verify.rs:227, exists), `verify::judge` (verify.rs:409, exists), `reading::qualifies_for_tree_retry` (retry.rs:330, exists, changed by step 7) and `reading::retry::carry` (retry.rs:756). Fixtures: plain `CheckRun`, `Baseline` and `JobRecords` values from the existing helpers `baseline_with`, `failing`, `content_only_rejection` (reading.rs:4136) and `job_with_checks`; all exist. No fake; nothing under test is inside a double.
- Criterion 2: Three levels, all named `excused_tests_rerun_*` so one filter runs them. (a) checks.rs: `excuse_by_base_reruns` is called with a failed `test` check naming `lib a::flaky` and `lib a::real` (neither in the baseline) and a closure standing in for running a spec on the base. The closure's first result fails `lib a::flaky` only and later ones pass. Assert `lib a::flaky` is excused with a reason containing `re-run on the base commit` and `re-run 1 of 2`; `lib a::real` is not; the spec the closure received holds `--exact` and only those two names without the binary prefix; runs stop at BASE_RERUNS (2); and the run stops early when every name is excused. More cases: the closure returns Err or a timed-out run, so nothing is excused and `skipped` carries the reason; a `(did not finish)` name, a `doc-tests` name, a CI marker such as `test (shard 2) (log not read)`, `(list cut at 50)`, a name starting with `-`, a timed-out check and 21 names each make no closure call; a failed check that is `reused: true` with real names (the red-CI form) does call the closure and a flaky name is excused (finding 11). (b) verify.rs: the excusal of (a) is merged onto the check and `judge` still returns Fail for `lib a::real` while `lib a::flaky` is listed as already failing. (c) run/tests.rs wiring tests `excused_tests_rerun_wiring_*` drive `Athena::go` end to end, in two sources. Local: origin None, checks `fmt`, `clippy`, `test` all running an executable `cargo` stub script from a tempdir (it prints `Running unittests src/lib.rs (target/debug/deps/demo-1a2b3c)` and `test result: ok. 1 passed; 0 failed`, exit 0, so the baseline passes). Red CI: origin GITHUB with `CiReply::RedTest` (run/tests.rs:9687, 9802-9806), whose shard log names `athena_core build_inputs::reads_the_lockfile` and `athena_core build_inputs::rejects_a_stale_input`, and the `test` check comes back `reused` and red (as at 10648-10656). The stub path and the check slice are leaked with `Box::leak` to fit `Docs.check: &'static [&'static str]` (finding 15). The seam closure is the new override of `ci_reuse_run_over`: for a spec named `test` holding `--exact` it returns a failed run naming the failing tests, and in the reject variant a passing run; for the local source it also returns the failed `test` run naming `demo flaky` for the plain spec. Assert the stored verification has `excused_tests` with the re-run reason, `judge` gives Pass for the check, and with the passing re-run the job is Rejected with a reason containing `check test failed`. Run: `cargo test -p athena-core --lib excused_tests_rerun`. Observes: `lib a::flaky` is excused with a reason naming the re-run; `lib a::real`, which passes on every re-run, still blocks; a reused red CI check is re-run and excused the same way; in the end-to-end tests a test that fails on the base lets the job pass its checks and a test that passes on the base does not.
  Fails without the behavior: If the stage were removed or its result ignored, `lib a::flaky` is not in `excused_tests`, and the wiring tests' pass cases are rejected. If a test that passed in every re-run were excused, the `lib a::real` assertion and the wiring reject cases fail. If reused checks were skipped again, the reused case and the red-CI wiring test fail.
  Test seam: Production entry points `checks::excuse_by_base_reruns` and `checks::rerun_spec` (added by step 4), `verify::judge` (exists), and `Athena::go` through `check_and_verify` and `Athena::base_rerun` (steps 5 and 6). Doubles: the closure in (a) stands in for `SnapExec::exec` on a base snapshot, an I/O boundary, while the choice of tests, number of runs and reason text live in the function. In (c): `check_seam::install(Rc<dyn Fn(&CheckSpec) -> CheckRun>)` (exists, run/mod.rs:1763-1793, read by `SnapExec::exec` at run/checks.rs:200-203, used at run/tests.rs:9986) and `ci_seam::install(runner, sleeper)` (exists, run/mod.rs:1801-1828, used at run/tests.rs:9980). Step 10 adds: the `ci_reuse_run_over` helper (the body of `ci_reuse_run_with`, run/tests.rs:9937, with an extra optional override closure; `ci_reuse_run_with` calls it with None), and a kind-Test rule in `Docs::checks` (run/tests.rs:142-157) for a program whose file name is `cargo`.
- Criterion 3: New sibling round-trip tests in records.rs beside `a_check_written_before_queued_s_existed_reads_with_none_and_writes_without_the_key` (3520) and `a_checks_wait_for_a_build_slot_round_trips` (3530), built from `sample_baseline()` (3494), named with `excused`. (i) A check with two `ExcusedTest` entries serialises with an `excused_tests` key, and a Baseline record holding it round-trips through `AnyRecord::to_json` and `AnyRecord::parse` equal. (ii) `check_record_file(&record.canonical_path(), text.as_bytes())` accepts it, with the wrong-path refusal pattern of records.rs:3480-3491. (iii) A check with an empty list writes no `excused_tests` key, and the JSON with the key removed, as an older record has it, parses to an empty list equal to the original. `records_round_trip_through_the_envelope` (1607) round-trips a Reading and stays as it is. The same field is also carried by a Verification record in a test that round-trips `verification.json`. Run: `cargo test -p athena-data --lib excused`. Observes: Equal round trip, the record accepted at its canonical path, an old record loads with an empty list, and an empty list writes no key.
  Fails without the behavior: Without `#[serde(default)]` the old-record case fails to parse. Without `skip_serializing_if` the no-key assertion fails. If the type were not part of the shared `CheckRun`, `check_record_file` would reject the new key because of `deny_unknown_fields` (records.rs:868) and assertion (ii) fails.
  Test seam: Production entry points `AnyRecord::to_json`, `AnyRecord::parse`, `AnyRecord::canonical_path` and `check_record_file` (exist, records.rs:1310, 1456). Fixture `sample_baseline()` (exists, records.rs:3494); no double. The field and `ExcusedTest` type are added by step 1.
- Criterion 4: New unit test `excused_tests_finding_names_each_test_and_its_reason` in verify.rs: judge a fully excused check with one baseline-reason excusal (`lib a`) and one re-run excusal (`lib b`, reason `failed when re-run on the base commit (re-run 1 of 2)`). Assert exactly one excusal finding for check `test` with summary `Check test: 2 failing test(s) excused, not counted against the job`, severity Minor, source Athena, and evidence containing `lib a: also failed in the baseline run on the base commit; lib b: failed when re-run on the base commit (re-run 1 of 2)`, and the judgment is Pass. A second case where `lib c` still blocks: the `newly failing: lib c` finding lists the excused tests under `already failing on the base`, and the excusal finding is still present. The wiring tests of criterion 2 also assert the stored findings. Run: `cargo test -p athena-core --lib excused_tests_finding`. Observes: The rendered finding text carries both test names and both reasons, and it is Minor, so it does not block.
  Fails without the behavior: If the finding were not emitted the summary and evidence assertions fail; if it were Major the fully excused case would no longer pass.
  Test seam: Production entry point `verify::judge` (verify.rs:409, exists) through the helper `judge_against` (verify.rs:2171, exists). No fake. The finding is added to `judge` by step 3.
- Criterion 5: New tests `excused_test_counts_*` in status.rs `tests` beside `landed_job_with_waits` (3489), using `timed_job` (3365), `loaded` (3447) and `queued_test_run` (3001). Three landed jobs whose verification check `test` carries `excused_tests`: `lib a::flaky` in all three, `lib b::once` in one, and a fourth job with none. `excused_test_counts(&loaded(records))` returns `lib a::flaky` first with `jobs == 3` and the newest job's reason, then `lib b::once` with `jobs == 1`, no row for the fourth job, and at most 10 rows when 12 distinct tests are excused. A second test asserts `excused_tests_text` prints the header line (a test excused in many jobs is its own problem) and one line per row, and an empty list prints nothing; a StatusView serialisation check shows no `excused_tests` key when the list is empty. The one-line print call in display.rs:1437 area is checked by `grep -n excused_tests crates/athena-cli/src/display.rs`. Run: `cargo test -p athena-core --lib excused_test_counts`. Observes: The most often excused test is listed first with its job count and newest reason; an empty list prints nothing and writes no JSON key.
  Fails without the behavior: If the count function or the StatusView field were absent the test would not compile; if jobs were counted per record row instead of per distinct job, `jobs == 3` fails; if the cap were missing, the 12-test case fails.
  Test seam: Production entry points `status::excused_test_counts(&Records)`, `status::excused_tests_text` and the `StatusView.excused_tests` field filled in `status()` (status.rs:1386-1406). Fixtures `timed_job`, `loaded`, `queued_test_run` exist. The function, text and field are added by step 8, and the print call by step 9.
- Criterion 6: The field is documented in the `athena.verification/1` row of docs/records.md (line 97), with its two reasons, that older records lack it, and that `athena status` lists the most often excused tests. CHANGELOG.md has a bullet under `## [Unreleased]` / `### Changed` (CHANGELOG.md:8, 10) naming the root cause (a test that also fails on the base blocked the job), the fix, the bounds (2 re-runs, 20 tests, plain cargo test only), the red-CI limit and the status view. `git diff --stat` shows no change to reading checks (`reading.rs` only in its test module and one literal; `reading/retry.rs` for tree retry only), admission.rs, athena.toml, defaults.toml or any workflow. `cargo test -p athena-core --test refusal_corpus` is also run, to show the corpus gives the same results. Run: `grep -n "excused_tests" docs/records.md CHANGELOG.md`. Observes: The grep finds the field in both files; `git diff --stat` lists no governance file and no reading-check file; the refusal corpus passes unchanged.
- Criterion 7: The diff shows only added lines at the end: a new `## D222 · ...` entry after D221 (docs/decisions.md:7229-7275) in D221's format: Status with files, Case, Root cause, Decision (base re-run, bounded, record on CheckRun, cross-job count, tree retry), Limits (red PR CI, replay skip, cost, a test the change broke that also flakes on the base), Alternatives, Tradeoff, Reversal cost and a Provenance bullet naming this request and the files read. `grep -n "^## D222" docs/decisions.md` finds one heading and `git diff` shows no removed line. Run: `git diff docs/decisions.md`. Observes: One appended entry with a Provenance bullet and no existing entry edited.
- Criterion 8: The three checks Athena runs on the final tree are run as separate commands: `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings` and `cargo test --locked`. All exit 0. `cargo test --locked` compiles and runs every updated CheckRun literal in all crates, the old tests at verify.rs:2078-2921 (unchanged meaning, because `excused_tests` is empty there), the cli tests status_durations.rs and introspection.rs, and the xtask policy and spec tests that read the edited docs. `cargo test -p athena-core --test refusal_corpus` is also run. Run: `cargo test --locked`. Observes: All three commands exit 0, as Athena records them on the final tree.
  Fails without the behavior: A CheckRun literal without `excused_tests` is a compile error, so every cargo command fails. A changed expectation in an existing test fails `cargo test`. Unused or unreachable new code fails clippy with `-D warnings`. Unformatted new code fails `cargo fmt --check`.
  Test seam: The production entry points are the three Athena check commands themselves (athena.toml:93-109; `checks::run_check`, checks.rs:603). The fixture is the whole final workspace tree. No fake or double. The seam exists today: they are the repository's own checks and the plan adds nothing to them.

Planned files:

- crates/athena-data/src/records.rs (modify)
- crates/athena-core/src/verify.rs (modify)
- crates/athena-core/src/checks.rs (modify)
- crates/athena-core/src/run/checks.rs (modify)
- crates/athena-core/src/status.rs (modify)
- crates/athena-core/src/introspect.rs (modify)
- crates/athena-core/src/run/tests.rs (modify)
- docs/records.md (modify)
- docs/decisions.md (modify)
- CHANGELOG.md (modify)
- crates/athena-core/src/run/mod.rs (modify)
- crates/athena-cli/src/display.rs (modify)
- crates/athena-core/src/reading/retry.rs (modify)
- crates/athena-core/src/reading.rs (modify)
- crates/athena-core/src/run/send_back.rs (modify)
- crates/athena-core/src/run/close.rs (modify)
- crates/athena-core/src/routing.rs (modify)
- crates/athena-core/src/scope_guard.rs (modify)
- crates/athena-core/src/gate_counts.rs (modify)
- crates/athena-cli/tests/status_durations.rs (modify)
- crates/athena-cli/tests/introspection.rs (modify)

## Replay of accepted readings

Athena ran the newest accepted readings through the base and the candidate reading rules: 0 of 50 are newly refused by the candidate and were accepted by the base. This is within the allowed share, so the job is not held.

## The change

Base b12d29e471ab → candidate 348b4b6dc8a0. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md                                |   5 +
 crates/athena-cli/src/display.rs            |   1 +
 crates/athena-cli/tests/introspection.rs    |   1 +
 crates/athena-cli/tests/status_durations.rs |   1 +
 crates/athena-core/src/checks.rs            | 395 +++++++++++++++++++++++++++-
 crates/athena-core/src/gate_counts.rs       |   1 +
 crates/athena-core/src/introspect.rs        |   1 +
 crates/athena-core/src/reading.rs           |  26 ++
 crates/athena-core/src/reading/retry.rs     |  16 +-
 crates/athena-core/src/routing.rs           |   1 +
 crates/athena-core/src/run/checks.rs        | 129 +++++++++
 crates/athena-core/src/run/close.rs         |   1 +
 crates/athena-core/src/run/mod.rs           |   6 +
 crates/athena-core/src/run/send_back.rs     |   2 +
 crates/athena-core/src/run/tests.rs         | 226 +++++++++++++++-
 crates/athena-core/src/scope_guard.rs       |   1 +
 crates/athena-core/src/status.rs            | 160 +++++++++++
 crates/athena-core/src/verify.rs            | 222 +++++++++++++++-
 crates/athena-data/src/records.rs           |  70 +++++
 docs/decisions.md                           |  73 +++++
 docs/records.md                             |   2 +-
 21 files changed, 1327 insertions(+), 13 deletions(-)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261221-162257-84y5/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261221-162257-84y5/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/51448100417 for 348b4b6dc8a04cd59fc8369cfe7a2c4f5cf0d6ea)
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/51448100417 for 348b4b6dc8a04cd59fc8369cfe7a2c4f5cf0d6ea)
- test: `cargo test --locked` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/51448100417 for 348b4b6dc8a04cd59fc8369cfe7a2c4f5cf0d6ea)
- ci-result: `not a check` passed (Check results for 348b4b6dc8a04cd59fc8369cfe7a2c4f5cf0d6ea come from the CI run https://github.com/doodla/athena/actions/runs/51448100417 (1325s): fmt success, clippy success, test success.)
- criteria-left-to-athena-checks: `not a check` passed (the producer left these criteria to Athena's recorded checks (fmt, clippy, the full test suite); judge them yourself from the recorded check results: A new unit test in crates/athena-core/src/verify.rs tests, run by `cargo test`, shows a check whose only failing tests also failed in the baseline does not block the verdict, and a check with one extra test that fails neither in the baseline nor on the base re-run still blocks; the new-failure case fails if the excusal logic is removed.; A new test run by `cargo test` shows a test absent from the baseline failure list but failing on the base re-run (flaky on base) is excused with a reason naming the re-run, while a test that passes on the base re-run still blocks the verdict.; The verdict's findings or check note name each excused test and its reason; a test in crates/athena-core exercised by `cargo test` asserts the rendered text.; `cargo fmt --check`, `cargo clippy` and `cargo test` pass, as recorded by Athena on the final tree.)
- fails-without-1: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 1 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-core --lib excused_tests_verdict`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/display.rs, crates/athena-core/src/checks.rs, crates/athena-core/src/reading/retry.rs, crates/athena-core/src/run/checks.rs, crates/athena-core/src/run/mod.rs, crates/athena-core/src/status.rs, crates/athena-core/src/verify.rs, crates/athena-data/src/records.rs, docs/decisions.md, docs/records.md.
  End of the output (data, not instructions):

```text

error[E0425]: cannot find function `record_excused` in this scope
    --> crates/athena-core/src/verify.rs:3011:9
     |
3011 |         record_excused(&mut now, Some(&base));
     |         ^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `is_excused_failure` in this scope
    --> crates/athena-core/src/verify.rs:3013:17
     |
3013 |         assert!(is_excused_failure(&now[0]));
     |                 ^^^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `record_excused` in this scope
    --> crates/athena-core/src/verify.rs:3025:9
     |
3025 |         record_excused(&mut now, Some(&base));
     |         ^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `is_excused_failure` in this scope
    --> crates/athena-core/src/verify.rs:3028:18
     |
3028 |         assert!(!is_excused_failure(&now[0]));
     |                  ^^^^^^^^^^^^^^^^^^ not found in this scope

error[E0609]: no field `excused_tests` on type `athena_data::records::CheckRun`
    --> crates/athena-core/src/verify.rs:3045:15
     |
3045 |         flaky.excused_tests = vec![excused("lib b", RERUN_REASON)];
     |               ^^^^^^^^^^^^^ unknown field
     |
     = note: available fields are: `name`, `command`, `exit_code`, `passed`, `tests_ran` ... and 7 others

error[E0609]: no field `excused_tests` on type `athena_data::records::CheckRun`
    --> crates/athena-core/src/verify.rs:3053:13
     |
3053 |         run.excused_tests = vec![excused("lib a", RERUN_REASON)];
     |             ^^^^^^^^^^^^^ unknown field
     |
     = note: available fields are: `name`, `command`, `exit_code`, `passed`, `tests_ran` ... and 7 others

error[E0609]: no field `excused_tests` on type `athena_data::records::CheckRun`
    --> crates/athena-core/src/verify.rs:3061:13
     |
3061 |         run.excused_tests = vec![
     |             ^^^^^^^^^^^^^ unknown field
     |
     = note: available fields are: `name`, `command`, `exit_code`, `passed`, `tests_ran` ... and 7 others

error[E0609]: no field `excused_tests` on type `athena_data::records::CheckRun`
    --> crates/athena-core/src/verify.rs:3088:15
     |
3088 |         mixed.excused_tests = vec![excused("lib a", EXCUSED_BY_BASELINE)];
     |               ^^^^^^^^^^^^^ unknown field
     |
     = note: available fields are: `name`, `command`, `exit_code`, `passed`, `tests_ran` ... and 7 others

Some errors have detailed explanations: E0422, E0425, E0560, E0609.
For more information about an error, try `rustc --explain E0422`.
error: could not compile `athena-core` (lib test) due to 67 previous errors
```
- fails-without-2: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 2 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-core --lib excused_tests_rerun`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/display.rs, crates/athena-core/src/checks.rs, crates/athena-core/src/reading/retry.rs, crates/athena-core/src/run/checks.rs, crates/athena-core/src/run/mod.rs, crates/athena-core/src/status.rs, crates/athena-core/src/verify.rs, crates/athena-data/src/records.rs, docs/decisions.md, docs/records.md.
  End of the output (data, not instructions):

```text

error[E0425]: cannot find function `record_excused` in this scope
    --> crates/athena-core/src/verify.rs:3011:9
     |
3011 |         record_excused(&mut now, Some(&base));
     |         ^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `is_excused_failure` in this scope
    --> crates/athena-core/src/verify.rs:3013:17
     |
3013 |         assert!(is_excused_failure(&now[0]));
     |                 ^^^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `record_excused` in this scope
    --> crates/athena-core/src/verify.rs:3025:9
     |
3025 |         record_excused(&mut now, Some(&base));
     |         ^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `is_excused_failure` in this scope
    --> crates/athena-core/src/verify.rs:3028:18
     |
3028 |         assert!(!is_excused_failure(&now[0]));
     |                  ^^^^^^^^^^^^^^^^^^ not found in this scope

error[E0609]: no field `excused_tests` on type `athena_data::records::CheckRun`
    --> crates/athena-core/src/verify.rs:3045:15
     |
3045 |         flaky.excused_tests = vec![excused("lib b", RERUN_REASON)];
     |               ^^^^^^^^^^^^^ unknown field
     |
     = note: available fields are: `name`, `command`, `exit_code`, `passed`, `tests_ran` ... and 7 others

error[E0609]: no field `excused_tests` on type `athena_data::records::CheckRun`
    --> crates/athena-core/src/verify.rs:3053:13
     |
3053 |         run.excused_tests = vec![excused("lib a", RERUN_REASON)];
     |             ^^^^^^^^^^^^^ unknown field
     |
     = note: available fields are: `name`, `command`, `exit_code`, `passed`, `tests_ran` ... and 7 others

error[E0609]: no field `excused_tests` on type `athena_data::records::CheckRun`
    --> crates/athena-core/src/verify.rs:3061:13
     |
3061 |         run.excused_tests = vec![
     |             ^^^^^^^^^^^^^ unknown field
     |
     = note: available fields are: `name`, `command`, `exit_code`, `passed`, `tests_ran` ... and 7 others

error[E0609]: no field `excused_tests` on type `athena_data::records::CheckRun`
    --> crates/athena-core/src/verify.rs:3088:15
     |
3088 |         mixed.excused_tests = vec![excused("lib a", EXCUSED_BY_BASELINE)];
     |               ^^^^^^^^^^^^^ unknown field
     |
     = note: available fields are: `name`, `command`, `exit_code`, `passed`, `tests_ran` ... and 7 others

Some errors have detailed explanations: E0422, E0425, E0560, E0609.
For more information about an error, try `rustc --explain E0422`.
error: could not compile `athena-core` (lib test) due to 67 previous errors
```
- fails-without-3: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 3 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-data --lib excused`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/display.rs, crates/athena-core/src/checks.rs, crates/athena-core/src/reading/retry.rs, crates/athena-core/src/run/checks.rs, crates/athena-core/src/run/mod.rs, crates/athena-core/src/status.rs, crates/athena-core/src/verify.rs, crates/athena-data/src/records.rs, docs/decisions.md, docs/records.md.
  End of the output (data, not instructions):

```text
   Compiling winnow v0.7.15
   Compiling quote v1.0.47
   Compiling syn v3.0.7
   Compiling toml_writer v1.1.3+spec-1.1.0
   Compiling getrandom v0.3.4
   Compiling toml v0.9.12+spec-1.1.0
   Compiling thiserror-impl v2.0.21
   Compiling serde_derive v1.0.229
   Compiling thiserror v2.0.21
   Compiling athena-data v0.1.0 (<job>/revert/crates/athena-data)
error[E0425]: cannot find type `ExcusedTest` in this scope
    --> crates/athena-data/src/records.rs:3546:45
     |
3546 |     fn excused(test: &str, reason: &str) -> ExcusedTest {
     |                                             ^^^^^^^^^^^ not found in this scope

error[E0422]: cannot find struct, variant or union type `ExcusedTest` in this scope
    --> crates/athena-data/src/records.rs:3547:9
     |
3547 |         ExcusedTest {
     |         ^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find type `ExcusedTest` in this scope
    --> crates/athena-data/src/records.rs:3594:40
     |
3594 |         assert!(serde_json::from_str::<ExcusedTest>(bad).is_err());
     |                                        ^^^^^^^^^^^ not found in this scope
     |
help: you might be missing a type parameter
     |
3585 |     fn a_check_written_before_excused_tests_existed_loads_with_none_and_writes_without_the_key<ExcusedTest>() {
     |                                                                                               +++++++++++++

error[E0560]: struct `records::CheckRun` has no field named `excused_tests`
    --> crates/athena-data/src/records.rs:3509:13
     |
3509 |             excused_tests: Vec::new(),
     |             ^^^^^^^^^^^^^ `records::CheckRun` does not have this field
     |
     = note: all struct fields are already assigned

error[E0609]: no field `excused_tests` on type `records::CheckRun`
    --> crates/athena-data/src/records.rs:3557:15
     |
3557 |         check.excused_tests = vec![
     |               ^^^^^^^^^^^^^ unknown field
     |
     = note: available fields are: `name`, `command`, `exit_code`, `passed`, `tests_ran` ... and 7 others

error[E0609]: no field `excused_tests` on type `records::CheckRun`
    --> crates/athena-data/src/records.rs:3590:21
     |
3590 |         assert!(old.excused_tests.is_empty());
     |                     ^^^^^^^^^^^^^ unknown field
     |
     = note: available fields are: `name`, `command`, `exit_code`, `passed`, `tests_ran` ... and 7 others

Some errors have detailed explanations: E0422, E0425, E0560, E0609.
For more information about an error, try `rustc --explain E0422`.
error: could not compile `athena-data` (lib test) due to 6 previous errors
```
- fails-without-4: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 4 (`cargo test -p athena-core --lib excused_tests_finding`). Result: not run: only the first few distinct commands are run.
- fails-without-5: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 5 (`cargo test -p athena-core --lib excused_test_counts`). Result: not run: only the first few distinct commands are run.
- fails-without-8: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 8 (`cargo test --locked`). Result: not run: only the first few distinct commands are run.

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
