# Job 20261221-190641-h7a4: verify "Retry 6dka: show producers decisions naming their files; fix flaky disk"

## Request (verbatim)

> try again on 20261217-223501-6dka

## Reading (accepted by the user)

Retries job 20261217-223501-6dka (rejected only because the recorded full `cargo test --locked` failed on disk::tests::dropping_the_build_folder_removes_the_jobs_target_and_the_holder_file_before_the_slot_is_free, a file the change never touched). The reading keeps the 6dka change (producer brief lists decisions that mention planned files, advisory only) and adds a test-only fix that makes the disk test reliable under parallel runs. Goal: the producer sees prose decisions that name the files it changes; audience: producers and verifiers of later jobs.

Assumptions:
- Previous result, job 20261217-223501-6dka: its fmt and clippy checks passed. It failed because the recorded `cargo test --locked` failed on a disk test (disk.rs:1405) and criterion 6 then could not cite a passing run (D43). Its minor findings: bare-name matching is noisy; run/tests.rs changed but was unlisted; run/producer.rs was listed but did not change. This retry addresses them: the disk test is fixed and the full test run is repeated; run/tests.rs is added as a deliverable; run/producer.rs is dropped from the deliverables because the plan did not need it. The bare-name noise is not fixed beyond the 6dka cap of 5 and specificity ranking, because it is advisory text only and a tracked-file uniqueness rule needs a file list the producer brief does not have; this is listed in out_of_scope.
- Candidate files of 6dka, kept or dropped: CHANGELOG.md, crates/athena-context/src/briefs.rs, crates/athena-core/src/run/checks.rs, crates/athena-core/src/run/tests.rs, crates/athena-data/src/decision_links.rs, docs/decision-links.toml, docs/decisions.md and docs/enforcement.md are all kept as deliverables. The work is redone from the base, since the candidate was discarded.
- Code survey: read crates/athena-core/src/disk.rs (test at lines 1390-1406, `hold_the_folder` at 1341, `build_folder_queue` at 655), crates/athena-core/src/slots.rs (`try_acquire` 172, `try_slots` 221, `enqueue` 246, `live_tickets` 274) and crates/athena-data/src/decision_links.rs (`governing` at 192, `parse_governs` at 92, `link_problems` at 416). The test already uses its own `tempfile::tempdir()` state, so state is not shared by path. `try_acquire` returns None if any live ticket exists or the slot flock is WouldBlock. The most likely cause (an estimate, not measured here) is that a parallel test forks a child (a git or cargo spawn) while this test holds the slot lock file. The child holds a copy of the open file description until it execs, so the flock outlives `drop(folder)` and `try_lock` returns WouldBlock. The window widens in the 886 s loaded shard run. The producer must confirm or refute this by running the test repeatedly and under load before naming the cause in the changelog. Records validation: no record or data file is added under crates/, so check_record_file and AnyRecord are not touched. Properties are measured directly: the brief text is asserted in unit tests, and the flake is measured by repeated full runs.
- Existing code: extends crates/athena-data/src/decision_links.rs (`governing`, `parse_governs`), crates/athena-context/src/briefs.rs (producer brief governing-decisions section) and docs/decision-links.toml; reuses the existing decision gate in crates/athena-core/src/run/checks.rs unchanged in behavior.
- The disk fix is test-only (a bounded retry or poll of `try_acquire` in the test, or an equivalent isolation fix) with no production change to slots.rs or disk.rs outside #[cfg(test)]. If the producer finds the cause is a real production race, it reports that and the changelog names it; it does not weaken the assertion to hide it.
- The 6dka design stands: decision_links.rs gains pure functions (`mentioning`, `briefed`) that match the full path, a `/` suffix or the bare file name against the base decision log, skip Provenance bullets and the header, and cap at 5 per path. No refusal rule is added: 0% of newly refused readings.
- Environment: none needed; the work edits files, and the checks run in CI shards that Athena records.

## Acceptance criteria

1. [content] A new appended entry in docs/decisions.md (with a Provenance bullet, no edit to existing entries) names the root cause: decisions are prose with no link to the files they govern, and the producer brief listed only decisions linked by path in [[governs]]. It cites introspections 20261106-042756-h268, 20261106-191104-tvy1 and 20261217-223443-dqwx and jobs 20261010-225741-yvk0, 20261105-180339-w5h7 and 20261102-223344-sqs9. CHANGELOG.md names the same cause and also names the cause of the disk test flake.
2. [content] crates/athena-data/src/decision_links.rs has a new pub function that takes the decision log text and the planned paths and returns each decision whose prose names a planned path (full path, `/` suffix or bare file name), skipping Provenance bullets. The producer brief built in crates/athena-context/src/briefs.rs lists those decisions (id and matched path) under the governing-decisions heading and tells the producer to amend, supersede or reword them in the same change.
3. [behavior] Run `cargo test -p athena-data` and `cargo test -p athena-context`. New unit tests in decision_links.rs and briefs.rs show that a decision mentioning a planned file only in prose (no [[governs]] entry; fixtures use main.rs help text and decisions.md-style mentions) appears in the producer brief. They also show that a decision naming no planned path is not listed and that a longer file name or another directory is not matched. The tests fail when the new function is removed.
4. [content] The change adds no refusal or gate rule: the diff of crates/athena-core/src/run/checks.rs (and run/tests.rs) leaves the decision gate refusing the same readings as before (expected 0% of newly refused readings); the new information is advisory brief text only.
5. [behavior] The test `disk::tests::dropping_the_build_folder_removes_the_jobs_target_and_the_holder_file_before_the_slot_is_free` in crates/athena-core/src/disk.rs passes reliably under parallel load. Evidence: run `cargo test -p athena-core --lib disk::tests` and the recorded `cargo test --locked` check passing on the final tree. The diff in disk.rs is inside #[cfg(test)] only, and the assertion on the freed slot is not removed.
6. [behavior] The recorded Athena checks `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test --locked` all pass on the same final tree, including crates/athena-cli/tests/budgets.rs, with the full `cargo test --locked` result cited (a recorded passing check on that tree counts under D115).

## Expected deliverables

- crates/athena-data/src/decision_links.rs (modify)
- crates/athena-context/src/briefs.rs (modify)
- crates/athena-core/src/disk.rs (modify)
- crates/athena-core/src/run/checks.rs (modify)
- crates/athena-core/src/run/tests.rs (modify)
- CHANGELOG.md (modify)
- docs/decisions.md (modify)
- docs/decision-links.toml (modify)
- docs/enforcement.md (modify)

## Out of scope

- Any new refusal or gate rule on docs/decisions.md
- Redoing or re-landing the candidates of jobs 20261010-225741-yvk0, 20261105-180339-w5h7 and 20261102-223344-sqs9
- Editing existing entries in docs/decisions.md
- Changes to athena.toml, defaults.toml, workflows, or prompt files
- Changes to production behavior of crates/athena-core/src/slots.rs or non-test code in disk.rs
- Making help text derive from the ceiling constant
- Restricting bare file-name matching to names unique among tracked files (the 6dka minor finding); the cap of 5, specificity ranking and advisory wording stay
- crates/athena-core/src/run/producer.rs (listed in 6dka but not needed; dropped)

## User defaults that apply

- outcome-check: The outcome is the check behind the work, not the activity done. For audience-facing quality, a fresh model reader that took no part in the work rates the live result as a newcomer, and a rating below 4 of 5 blocks completion. Prose-only: no loop code computes the rating yet. Here: Criteria check that the brief lists mentioned decisions and that the full test run passes, not that functions exist.
- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: Unit tests for the new matching and brief section; fmt, clippy and the full test run must pass.
- behavior-evidence: Acceptance criteria must check the requested behavior happening, not that types, files or wiring exist. A protection or denial test first shows the action succeeds without the protection, as the same user and in the same environment the real component runs as (root), then shows the action is refused. It fails, not skips or passes silently, if the environment cannot enforce the protection; a file mode that root bypasses is not proof. Worked examples are in docs/design/defaults-loop.md section 3.7. Here: Behavior criteria name the commands and recorded checks that must run.
- mechanism: Rules that matter are enforced by mechanism, or explicitly marked prose-only. Here: The new brief text is built by code and asserted by tests; it is marked advisory, not a gate.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.


## Planned demonstrations (round 1)

A critic accepted these demonstrations before the change was made. Judge the request and the criteria first, and run each demonstration that applies to a behavior criterion. A changed file that was not planned, or a planned file that did not change, is a finding only when it leaves a criterion unshown or adds scope.

- Criterion 1: Read the diff. The docs/decisions.md diff must contain only added lines, and the added entry must be `## D218 ·` with a `**Provenance:**` bullet. It must give the root cause: decisions are prose with no link to the files they govern, and the producer brief listed only decisions linked by path in `[[governs]]`. It must cite introspections 20261106-042756-h268, 20261106-191104-tvy1 and 20261217-223443-dqwx and jobs 20261010-225741-yvk0, 20261105-180339-w5h7 and 20261102-223344-sqs9. The CHANGELOG diff must name the same cause and the disk-test cause, stated as an estimate unless the producer measured it. Then run `cargo test -p athena-cli decisions` and `cargo test -p xtask`; they read the real log and list. Run: `git diff -- docs/decisions.md CHANGELOG.md docs/decision-links.toml`. Observes: Only added lines in decisions.md, a D218 entry with the named ids, and a changelog bullet with both causes. The decisions tests pass, which shows the "Amends D156" statement and its D156→D218 link resolve, and the xtask policy tests pass, which shows the entry and bullets break no scan.
- Criterion 2: Read the diff. decision_links.rs must show a new `pub fn mentioning` taking the log text and the planned paths and returning one entry per decision with its id and matched planned paths, skipping Provenance bullets and matching the three forms, plus `pub fn briefed` and `pub struct Briefed`. In briefs.rs, `governing_decisions_section` must print, under `GOVERNING_HEADING`, one `- D<n> names <path>` line per mentioned decision and the words amend, supersede and reword. Then run the briefs tests, which assert the printed text. Run: `git diff -- crates/athena-data/src/decision_links.rs crates/athena-context/src/briefs.rs && cargo test -p athena-context governing_decisions`. Observes: The new pub function and struct exist, and the producer brief text carries the id, the matched path and the amend, supersede or reword instruction.
- Criterion 3: Three layers of new tests. (a) decision_links.rs tests call the pure `mentioning` and `briefed` with a literal log and planned paths. The log has: a decision whose prose says `the help text in main.rs` (planned `crates/athena-cli/src/main.rs`, bare form); a decision that mentions `docs/decisions.md` in decisions.md style (full path); one that names only unrelated files; one whose only mention is in a Provenance continuation line; one that mentions `xtask/src/main.rs`, `main.rs.bak` and `remain.rs`; and a preamble line naming the file. Assertions: the first two are returned with the matched path; the unrelated, Provenance-only, longer-name, other-directory and preamble ones are not; with seven decisions mentioning one file at most 5 come back, full-path ones first; a (decision, path) pair already in `[[governs]]` is absent from `mentioned` but present in `governing`. (b) briefs.rs tests build `Briefed` values and assert the section text, and that an empty `Briefed` gives an empty section and an unchanged prompt. (c) a new test `the_producer_prompt_lists_decisions_that_only_mention_a_planned_file` in run/tests.rs, next to tests.rs:5001, drives `Athena::go` end to end. Run: `cargo test -p athena-data decision_links && cargo test -p athena-context governing_decisions && cargo test -p athena-core the_producer_prompt`. Observes: The decisions that mention a planned file only in prose appear in the producer brief with id and matched path, and the negative cases (no planned path, longer name, other directory, Provenance, preamble) do not. The end-to-end prompt also still carries `D02 governs README.md`.
  Fails without the behavior: Delete `mentioning` or `briefed` and the new tests do not compile, so the run fails. Break the matching so that it ignores prose, and `a_decision_that_only_mentions_a_planned_file_is_briefed` fails because D50 is missing from the brief. Loosen the boundary, and `a_longer_name_or_another_directory_is_not_matched` fails. Drop the Provenance skip and the Provenance-only decision appears, which fails its test.
  Test seam: Production entry points: `decision_links::mentioning` and `briefed` (pure; new in step 2); `briefs::governing_decisions_section` and `producer_prompt_with_governing` (briefs.rs:1664 and 1689; exist, signatures change in step 3). End to end: `Athena::go` through `dispatch` (run/mod.rs:1503-1509) calls `governing_decisions` (checks.rs:816). Fake: the existing scripted agent, where `editing(counts, prompts, extra)` (run/tests.rs:4433) records each producer `user_prompt`, and `governed_repo` (4405) and `governed_job_with` (4462) build the repository and run the job; all exist. The repository is injected by `commit_file` (tests.rs:361) of a decision log whose D14 prose names `README.md`. The unit layers need no fake: the log text is the input. The matching logic is in production code, not in the fake.
- Criterion 4: Read the checks.rs diff. It must show a change only in the body and return type of `governing_decisions` (checks.rs:816-823) with its doc comment, with `decision_gate` (80-115), `unreconciled_decisions` (697) and `unreconciled_in_snapshot` (734) not in the diff, and no `Err` or hold path added. The tests.rs diff must only add the new test. The existing `governed_` tests (tests.rs:4502-5222) cover the gate's refusals and pass unchanged. The refusal corpus reads docs/decisions.md and CHANGELOG.md by splitting at fixed headings, so the appended D218 leaves them intact. The matcher is a string scan for advisory text, not a reading rule, so no corpus case is added and no case id is cited; the corpus run is only a check that nothing it reads was disturbed. Run: `git diff -- crates/athena-core/src/run/checks.rs crates/athena-core/src/run/tests.rs && cargo test -p athena-core governed_ && cargo test -p athena-core --test refusal_corpus && cargo test -p athena-cli decisions`. Observes: The gate diff is limited to the brief-reading method. The governed_ tests, the refusal corpus and the decisions tests pass with no changed expectations: 0% of newly refused readings.
- Criterion 5: Run the command, then run it 5 or more times, including once with `-- --test-threads=16` and once beside the rest of `cargo test -p athena-core --lib` in the same run. Read the disk.rs diff: every changed line is inside `mod tests`, `build_folder_queue` (disk.rs:655), `BuildFolder` and its `Drop` (disk.rs:684) are untouched, and the line at 1405 still asserts the slot is acquired. The recorded `cargo test --locked` on the final tree is cited under criterion 6. Run: `cargo test -p athena-core --lib disk::tests`. Observes: All disk tests pass on each repeated run. The helper test shows that a slot held for a moment is picked up and a never-freed slot is reported as not free. The immediate assertions at disk.rs:1402-1404 (target gone, source kept, holder file gone) still run right after `drop(folder)`.
  Fails without the behavior: Put the single `try_acquire().unwrap().is_some()` back at disk.rs:1405: the test then fails whenever a parallel test's forked child still holds the slot's file description at that instant, which is not deterministic. The deterministic evidence is the helper test: with a hold of about 150 ms a plain `try_acquire` gives None and `slot_within` returns the slot, and with a never-released slot `slot_within` returns None, so the helper cannot hide a never-freed slot. If `drop(folder)` left the target or the holder file in place, the immediate assertions at 1402-1404 fail without any wait.
  Test seam: Production code driven: `build_folder_queue(&state)` (disk.rs:655), `SlotQueue::try_acquire` (slots.rs:172), `hold_the_folder` (disk.rs:1341, a test helper that calls `acquire` and builds a `BuildFolder`) and `BuildFolder::drop` (disk.rs:684). Fixture: a `tempfile::tempdir()` state per test (as at disk.rs:1392-1393), so no state is shared by path. The new test-only helper `slot_within(queue, limit)` (added in step 6) polls the real `try_acquire`. The brief hold in the helper test is a real `Slot` taken with `queue.try_acquire()` on a scoped thread (a scoped thread with `queue.acquire` already exists at disk.rs:1368-1386) and dropped after a sleep; no fake lock is used. The poll helper is new (step 6); every other piece exists.
- Criterion 6: After the last edit, run the three Athena checks in this order on the final tree and cite the recorded passing result of each, with the test counts of the full `cargo test --locked`, which includes crates/athena-cli/tests/budgets.rs and `disk::tests`. If any file is edited after the run, run all three again. A recorded passing check on that tree counts under D115. The producer brief section is built by code at run time and sits outside the always-loaded prompt sets, and docs/system-facts.md and the prompt files are not edited, so the budget lines are unchanged. Run: `cargo fmt --all --check && cargo clippy --all-targets --locked -- -D warnings && cargo test --locked`. Observes: fmt reports no diff, clippy reports no warning on all targets, and the full test run passes in every crate, including `every_role_set_is_within_its_budget` (crates/athena-cli/tests/budgets.rs:340), `system_facts_budgets_match_computed` (budgets.rs:125), `the_real_list_and_log_leave_no_link_unresolved` (crates/athena-cli/src/decisions.rs:589) and the disk test `dropping_the_build_folder_removes_the_jobs_target_and_the_holder_file_before_the_slot_is_free` (disk.rs:1390), all on the same tree.
  Fails without the behavior: Each check fails if its part of the change is missing or wrong. fmt: any unformatted new code fails `cargo fmt --all --check`. clippy and test: if the tests at briefs.rs:4064-4096 are not updated to build `Briefed`, `--all-targets` does not compile, so clippy and test fail. Disk: without the poll helper, the single `try_acquire` at disk.rs:1405 can return None under the parallel full run, which is how the recorded `cargo test --locked` of 6dka failed (D43). Docs: if D218 holds a bare `supersedes` or `amends` with no id, or the D156→D218 link is missing, `the_real_list_and_log_leave_no_link_unresolved` fails. Budgets: if a prompt file or a system-facts budget line changed, `every_role_set_is_within_its_budget` or `system_facts_budgets_match_computed` fails.
  Test seam: Production entry points: the three Athena checks as Athena runs them (`cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked`), which build and run every crate's lib, unit and integration tests, including `Athena::go` tests in crates/athena-core/src/run/tests.rs, `disk::tests` in crates/athena-core/src/disk.rs and crates/athena-cli/tests/budgets.rs. Fixture: the real final working tree of the job, with no fake and no injection; the parallel test threads of `cargo test --locked` are themselves the load under which the 6dka run failed. The seam exists: the commands and all the tests named above exist today (budgets.rs:125 and 340, decisions.rs:589, disk.rs:1390), and no plan step adds one. Step 8 runs the three commands as the last step of the producer's work.

Planned files:

- crates/athena-data/src/decision_links.rs (modify)
- crates/athena-context/src/briefs.rs (modify)
- crates/athena-core/src/run/checks.rs (modify)
- crates/athena-core/src/run/tests.rs (modify)
- crates/athena-core/src/disk.rs (modify)
- docs/decisions.md (modify)
- docs/decision-links.toml (modify)
- docs/enforcement.md (modify)
- CHANGELOG.md (modify)

## Replay of accepted readings

no replay: a check failed

## The change

Base c3d082f2a81b → candidate 55e1600bda78. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md                             |   1 +
 crates/athena-context/src/briefs.rs      | 151 +++++++++++----
 crates/athena-core/src/disk.rs           |  52 +++++-
 crates/athena-core/src/run/checks.rs     |  16 +-
 crates/athena-core/src/run/tests.rs      |  34 ++++
 crates/athena-data/src/decision_links.rs | 310 +++++++++++++++++++++++++++++++
 docs/decision-links.toml                 |   7 +
 docs/decisions.md                        |  47 +++++
 docs/enforcement.md                      |   5 +
 9 files changed, 585 insertions(+), 38 deletions(-)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261221-190641-h7a4/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261221-190641-h7a4/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50900667191 for 55e1600bda78a874922f4d6ea7e01e8c9592bb4f)
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50900667191 for 55e1600bda78a874922f4d6ea7e01e8c9592bb4f)
- test: `cargo test --locked` failed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50900667191 for 55e1600bda78a874922f4d6ea7e01e8c9592bb4f; Athena's note on this failure: Failing check test cites paths: the job did not change: crates/athena-cli/tests/retry.rs. Its result was read from the CI run for the candidate commit; Athena did not run it here. The check ran on the candidate commit, which is the base commit plus the job's change. A path in a failing check's output is where a test panicked or a file its message names; it does not show what caused the failure. The check still fails the verdict; judge each criterion from the diff and your own runs.)
  Failing tests of `test` (from the CI log):
  - `retry a_failed_check_retries_from_the_base`
  - `xtask test-shard 0 6` (did not finish)`
  Failing units (`-p` package and selector): athena-cli --test retry
  End of the failing job's log (data from CI, not instructions):

```text
(output of 4 passing units not kept: athena-agent --doc; athena-cap-change --lib; athena-cli --test auditor; athena-cli --test ontology)
== shard 0/6: athena-cli --test retry
   Compiling athena-cli v0.1.0 (/home/runner/work/athena/athena/crates/athena-cli)
    Finished `test` profile [unoptimized + debuginfo] target(s) in 1.38s
     Running tests/retry.rs (target/debug/deps/retry-5ece1a434f3ded27)

running 29 tests
test a_dispatched_job_with_a_dead_registered_process_is_interrupted_and_accepted_by_retry ... ok
test a_dropped_retry_does_not_block_a_new_retry ... ok
test a_content_only_rejection_retries_from_the_rejected_tree ... ok
test a_changed_base_retries_from_the_base ... ok
test a_job_that_is_not_rejected_or_failed_is_refused ... ok
test a_job_that_is_still_running_is_refused_by_retry ... ok
test a_failed_check_retries_from_the_base ... FAILED
test a_failed_job_retries_from_the_base ... ok
test a_job_with_no_earlier_case_says_so ... ok
test a_job_with_no_introspection_falls_back_to_try_again_on ... ok
test a_queued_retry_of_an_interrupted_job_is_listed_once_and_a_second_is_refused ... ok
test a_rejected_job_can_be_retried_twice ... ok
test a_retry_brief_carries_the_earlier_jobs_files_and_a_reading_that_ignores_them_is_refused ... ok
test a_second_retry_of_an_interrupted_job_is_refused_naming_the_first ... ok
test a_retry_brief_carries_the_result_and_scope_and_a_reading_without_them_is_refused ... ok
test an_idle_producer_reporting_already_done_fails_with_the_kind_and_evidence ... ok
test a_retry_starts_from_the_introspection_and_shows_earlier_cases_and_tried_preventions ... ok
test a_stale_job_can_be_retried ... ok
test an_idle_producer_reporting_blocked_fails_with_the_blocker ... ok
test a_seeded_retry_that_changes_nothing_goes_on_with_the_seeded_candidate ... ok
test an_idle_producer_reporting_gave_up_fails_with_the_reason ... ok
test an_idle_producer_reporting_nothing_fails_naming_the_missing_no_change_field ... ok
test an_unseeded_run_whose_producer_changes_nothing_still_fails ... ok
test an_interrupted_job_is_tried_again_with_its_original_request ... ok
test an_unmet_behavior_criterion_retries_from_the_base ... ok
test the_retry_command_takes_a_job_and_the_same_options_as_ask ... ok
test status_shows_retried_as_and_no_retry_hint ... ok
test status_names_the_follow_up_of_a_rejected_retry ... ok
test retrying_a_login_expiry_stop_resumes_from_the_kept_work ... ok

failures:

---- a_failed_check_retries_from_the_base stdout ----

thread 'a_failed_check_retries_from_the_base' (23321) panicked at crates/athena-cli/tests/retry.rs:1006:5:
assertion `left == right` failed: first run, its send-back, and the retry
  left: 2
 right: 3
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace


failures:
    a_failed_check_retries_from_the_base

test result: FAILED. 28 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 69.47s

error: test failed, to rerun pass `-p athena-cli --test retry`

(output of 9 passing units not kept: athena-cli --test status_role_need; athena-context --doc; athena-core --test comparison; athena-core --test learnings_recorded; athena-git --lib; athena-testkit --doc; +3 more)
error: shard 0 of 6: 1 of 14 units failed: athena-cli --test retry
##[error]Process completed with exit code 1.
```
- ci-result: `not a check` passed (Check results for 55e1600bda78a874922f4d6ea7e01e8c9592bb4f come from the CI run https://github.com/doodla/athena/actions/runs/50900667191 (1330s): fmt success, clippy success, test failure.)
- criteria-left-to-athena-checks: `not a check` passed (the producer left these criteria to Athena's recorded checks (fmt, clippy, the full test suite); judge them yourself from the recorded check results: The recorded Athena checks `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test --locked` all pass on the same final tree, including crates/athena-cli/tests/budgets.rs, with the full `cargo test --locked` result cited (a recorded passing check on that tree counts under D115).)
- fails-without-3: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 3 (`cargo test -p athena-data decision_links && cargo test -p athena-context governing_decisions && cargo test -p athena-core the_producer_prompt`). Result: not run: not a plain cargo test command.
- fails-without-5: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 5 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-core --lib disk::tests`, exit code 0. Result: passed without the fix: the revert did not make the test fail.
  Files put back to the base: CHANGELOG.md, crates/athena-context/src/briefs.rs, crates/athena-core/src/run/checks.rs, crates/athena-data/src/decision_links.rs, docs/decision-links.toml, docs/decisions.md, docs/enforcement.md.
  End of the output (data, not instructions):

```text
…na-agent v0.1.0 (<job>/revert/crates/athena-agent)
   Compiling athena-context v0.1.0 (<job>/revert/crates/athena-context)
   Compiling athena-gate v0.1.0 (<job>/revert/crates/athena-gate)
   Compiling athena-core v0.1.0 (<job>/revert/crates/athena-core)
    Finished `test` profile [unoptimized + debuginfo] target(s) in 1m 13s
     Running unittests src/lib.rs (<job>/target/verify/debug/deps/athena_core-18f5333b8c967527)

running 38 tests
test disk::tests::a_build_slot_wait_is_an_environment_stop_that_uses_no_attempt ... ok
test disk::tests::a_disk_below_the_reserve_and_check_slots_fits_none_and_zero_cost_is_unbounded ... ok
test disk::tests::a_producer_stop_on_an_expired_login_is_resumable ... ok
test disk::tests::a_failure_of_the_work_is_never_an_environment_stop ... ok
test disk::tests::a_simulated_reading_is_used_only_when_it_is_a_whole_number ... ok
test disk::tests::a_hold_marker_round_trips_and_clears ... ok
test disk::tests::a_start_waits_only_when_the_disk_fits_fewer_than_max_in_flight_and_others_fill_it ... ok
test disk::tests::check_timeout_reason_names_the_duration_and_the_limit ... ok
test disk::tests::df_output_is_read_as_available_kibibytes ... ok
test disk::tests::a_probe_failure_hold_has_no_free_bytes_and_a_marker_names_the_amounts ... ok
test disk::tests::a_slot_wait_marker_shares_the_file_and_each_reader_reads_only_its_own_kind ... ok
test disk::tests::every_kind_of_environment_stop_is_classified_by_its_own_text ... ok
test disk::tests::directory_bytes_count_files_below_it ... ok
test disk::tests::kept_work_is_resumed_only_for_a_timeout_or_a_login_expiry ... ok
test disk::tests::dropping_the_build_folder_removes_the_jobs_target_and_the_holder_file_before_the_slot_is_free ... ok
test disk::tests::interrupted_targets_are_reclaimed_but_running_jobs_keep_theirs ... ok
test disk::tests::a_second_job_waits_for_the_build_folder_until_the_first_guard_drops ... ok
test disk::tests::measure_build_records_nothing_and_cleans_up_when_a_build_fails ... ok
test disk::tests::not_a_usage_limit_in_a_models_own_words_or_a_normal_reply ... ok
test disk::tests::one_classifier_decides_environment_reasons ... ok
test disk::tests::only_an_environment_failure_or_an_interrupted_job_is_resumable ... ok
test disk::tests::sccache_totals_are_read_from_its_text_and_garbage_is_refused ... ok
test disk::tests::the_check_timeout_reason_is_an_environment_reason ... ok
test disk::tests::the_credit_counts_only_the_slot_holder ... ok
test disk::tests::the_figures_are_those_of_the_latest_record_not_the_first ... ok
test disk::tests::the_limit_is_floor_of_free_less_reserve_and_check_slots_over_t_plus_s ... ok
test disk::tests::the_real_driver_detail_of_an_expired_login_is_an_api_error_401 ... ok
test disk::tests::the_real_reader_reports_some_space_for_a_real_directory ... ok
test disk::tests::measure_build_refuses_installed_sccache_without_counts_and_a_repository_without_a_lock ... ok
test disk::tests::the_sweep_removes_target_keeps_source_and_skips_locked_jobs ... ok
test disk::tests::the_verifier_environment_check_holds_the_job_for_any_job ... ok
test disk::tests::the_write_probe_fails_where_nothing_can_be_written ... ok
test disk::tests::the_write_probe_succeeds_in_a_normal_workspace_and_leaves_nothing_behind ... ok
test disk::tests::usage_limit_text_is_an_environment_stop_with_its_reset_time ... ok
test disk::tests::with_no_record_the_design_estimates_are_used ... ok
test disk::tests::the_slot_poll_returns_a_slot_freed_late_and_none_for_one_never_freed ... ok
test disk::tests::measure_build_says_so_when_sccache_is_not_installed ... ok
test disk::tests::measure_build_writes_t_s_both_times_and_the_cache_counts ... ok

test result: ok. 38 passed; 0 failed; 0 ignored; 0 measured; 1660 filtered out; finished in 1.02s

```
- fails-without-6: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 6 (`cargo fmt --all --check && cargo clippy --all-targets --locked -- -D warnings && cargo test --locked`). Result: not run: not a plain cargo test command.

## Failing tests from the CI run

Athena read these failing tests from the CI log of the run it reused. Run only the failing tests (`cargo test -p <crate> <name>`) unless you have a reason to run more; do not rerun the whole suite to find them.

A name has the form `<binary> <test>`: the binary is the library crate (`athena_core`), an integration-test file, or `doc-tests <crate>`. The failing-units line gives the `-p` package and the selector for it (`--lib`, `--test <file>`, `--doc`), so the command reads `cargo test -p athena-core --lib <test>`. A name in parentheses means the list is incomplete: run the whole unit or shard it names.

## Commands Bash may run

- cargo build | check | test | clippy | fmt | run | metadata | tree
- git status | diff | log | show
- ls (paths inside your working directory)

## Verdict

End with the verdict as your structured output: one criteria entry per acceptance criterion, in order.
