# Job 20261218-000436-q2fw: verify "Write Hades one-cut role design; move cleanup out of Hestia"

## Request (verbatim)

> try again on 20261217-233453-cq2n

## Reading (accepted by the user)

Retry of job 20261217-233453-cq2n (dispatched, never verified, no findings, no candidate): rewrite docs/design/hades.md as the one-cut-per-job role over three cut kinds, take the cleanup folded into Hestia, and append D204 amending D129. Audience: Sri and the producers who will build it. Docs only.

Assumptions:
- Job 20261217-233453-cq2n had no candidate, no changed files and no findings, so nothing is kept and nothing needs fixing; its full scope is re-listed here: all seven deliverables below are kept as deliverables, and its out_of_scope items are repeated.
- Existing code: docs/design/hades.md, docs/design/hestia.md, docs/decisions.md, docs/decision-links.toml, docs/spec.toml, crates/athena-cli/src/decisions.rs (the design reuses and extends these; none is created by the job).
- The earlier refusal was a design-reading rule: criteria must require an Existing code section that reuses or extends the listed files; added below.
- Audience: Sri (approves governance cuts) and the producers who will build Hades from the build plan.
- Docs only: no Rust, prompts, athena.toml, defaults.toml or workflows change; crates/athena-cli/src/decisions.rs only if a test fix is needed (p low).

## Acceptance criteria

1. [content] docs/design/hades.md has an Existing code section that reuses or extends docs/design/hestia.md, docs/decisions.md and crates/athena-cli/src/decisions.rs, naming the gate and record sources it reads; every cited path exists (Grep).
2. [content] hades.md states the three cut kinds (unowned/never-firing/redundant checks and sensors; context that changes no outcome; stuck work: two failed attempts awaiting diagnosis, requests passed over as needing rewording, never-merged PRs), each with its evidence and source file or record; 'never fires' cites a full gate list, and overruled gates are kept apart from redundant ones.
3. [content] hades.md states the rules: one cut per job with evidence; short note on the owning role's record; never adds a check or context; governance checks (permissions, personal data) cut only with Sri's approval; rollback and restart recovery out of scope. Each rule is marked enforced by a named mechanism or prose-only.
4. [content] hades.md has Alternatives (keep folded into Hestia; Hades gating work), a build plan of one-producer-sized jobs each with a check, a boundary section with Hestia, Artemis and hestia.md section 11, and says who owns cache and worktree deletion.
5. [content] hades.md works through a stuck line with two failed attempts and no diagnosis: the evidence read, the one cut, who is told and the note written.
6. [content] docs/design/hestia.md no longer folds Hades's cleanup into Hestia in its header, section 1, section 6 and alternative 3, points to hades.md sections that exist, and still says Hestia does not gate.
7. [content] D204 is appended at the end of docs/decisions.md with a Provenance bullet saying 'Amends D129' (and D203 where it conflicts); git diff shows only added lines in that file; docs/decision-links.toml gains [[link]] older=D129 newer=D204 status=amended (and D203 if amended); CHANGELOG.md lists the job.
8. [behavior] Athena's recorded cargo test, cargo clippy --all-targets -- -D warnings and cargo fmt --check pass on the final tree; git diff shows no change to athena.toml, defaults.toml, .github/workflows, or crates/ other than a needed test fix in crates/athena-cli/src/decisions.rs.

## Expected deliverables

- docs/design/hades.md (modify)
- docs/design/hestia.md (modify)
- docs/decisions.md (modify)
- CHANGELOG.md (modify)
- docs/decision-links.toml (modify)
- docs/spec.toml (modify)
- crates/athena-cli/src/decisions.rs (modify)

## Out of scope

- Rollback and restart recovery, as the request says.
- Rust code, prompts, the role registry, athena.toml, defaults.toml and .github/workflows: later jobs from the build plan.
- Making any actual cut of a check, prompt or request: no cut is made in this job.
- Editing any existing entry of docs/decisions.md or anything under records/.

## User defaults that apply

- outcome-check: The outcome is the check behind the work, not the activity done. For audience-facing quality, a fresh model reader that took no part in the work rates the live result as a newcomer, and a rating below 4 of 5 blocks completion. Prose-only: no loop code computes the rating yet. Here: Criteria check the design states evidence and a worked example, not just that files exist.
- designed: Significant designs are written down with alternatives and reviewed before they are built. Here: The doc includes alternatives and a build plan.
- evidence: Claims cite their sources, and numbers are measured or labeled as estimates. Here: Cited paths checked by Grep; figures measured or labeled estimates.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.

## Replay of accepted readings

no replay: a check failed

## The change

Base 91aa92d27829 → candidate f2b55880f2fc. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md                       |   1 +
 crates/athena-cli/src/decisions.rs |   4 +-
 docs/decision-links.toml           |  12 ++
 docs/decisions.md                  |  29 ++++
 docs/design/hades.md               | 329 +++++++++++++++++++++++++------------
 docs/design/hestia.md              |  44 ++---
 docs/spec.toml                     |   2 +-
 7 files changed, 288 insertions(+), 133 deletions(-)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261218-000436-q2fw/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261218-000436-q2fw/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50197271760 for f2b55880f2fc1d55ac7418b2554d00394ab52d0a)
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50197271760 for f2b55880f2fc1d55ac7418b2554d00394ab52d0a)
- test: `cargo test --locked` failed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50197271760 for f2b55880f2fc1d55ac7418b2554d00394ab52d0a; Athena's note on this failure: Failing check test cites paths: the job did not change: crates/athena-core/src/disk.rs. Its result was read from the CI run for the candidate commit; Athena did not run it here. The check ran on the candidate commit, which is the base commit plus the job's change. A path in a failing check's output is where a test panicked or a file its message names; it does not show what caused the failure. The check still fails the verdict; judge each criterion from the diff and your own runs.)
  Failing tests of `test` (from the CI log):
  - `athena_core disk::tests::dropping_the_build_folder_removes_the_jobs_target_and_the_holder_file_before_the_slot_is_free`
  - `xtask test-shard 5 6` (did not finish)`
  Failing units (`-p` package and selector): athena-core --lib
  End of the failing job's log (data from CI, not instructions):

```text
test verify::tests::replay_hold_is_a_blocker_that_names_the_list_and_fails_an_otherwise_passing_verdict ... ok
test verify::tests::reused_red_incomplete_list_is_not_pre_existing ... ok
test verify::tests::reused_red_with_names_is_compared_test_by_test ... ok
test verify::tests::revert_keeping_tests_carries_a_bodiless_test_declaration_over ... ok
test verify::tests::revert_keeping_tests_takes_the_fix_out_and_keeps_the_candidates_tests ... ok
test verify::tests::revert_plan_reverts_a_file_that_does_not_parse_whole_and_names_it ... ok
test verify::tests::revert_plan_reverts_the_fix_and_keeps_tests_manifests_and_declared_modules ... ok
test verify::tests::revert_record_keeps_the_run_and_marks_the_criteria_it_is_for ... ok
test verify::tests::rule_sources_appear_in_the_header_or_judge_format_strings ... ok
test verify::tests::shipped_verifier_prompts_have_no_verdict_rule_conflict ... ok
test verify::tests::soundness_finding_blocker_fails_the_verdict_with_all_criteria_met ... ok
test verify::tests::soundness_finding_minor_or_nit_leaves_a_passing_verdict_passing ... ok
test verify::tests::the_drift_haystack_leaves_out_the_table ... ok
test verify::tests::the_finding_for_a_failed_check_separates_new_from_base_failures ... ok
test verify::tests::the_reuse_statement_names_the_run_and_exists_only_for_the_same_sha ... ok
test verify::tests::the_same_test_name_in_another_binary_is_a_new_failure ... ok
test verify::tests::the_sza7_reason_with_request_misread_false_adds_nothing ... ok
test verify::tests::with_no_names_on_either_side_the_check_name_rule_stands ... ok
test watcher::tests::a_code_outside_the_http_range_derives_nothing ... ok
test watcher::tests::a_marked_and_an_unmarked_refusal_together_fire_citing_only_the_unmarked_one ... ok
test watcher::tests::a_merge_refusal_marked_as_made_while_checks_were_pending_does_not_fire_d87 ... ok
test watcher::tests::a_record_is_not_evaluated_twice_and_a_decision_under_review_does_not_fire_again ... ok
test watcher::tests::a_refusal_stated_in_an_intervention_derives_a_marked_record ... ok
test watcher::tests::a_refused_merge_fires_on_the_first_occurrence ... ok
test watcher::tests::a_value_outside_the_vocabulary_is_refused_with_the_valid_values ... ok
test watcher::tests::a_version_number_does_not_cut_the_clause ... ok
test watcher::tests::an_intervention_without_a_job_derives_nothing ... ok
test watcher::tests::d87s_signal_is_in_the_vocabulary ... ok
test watcher::tests::soft_and_unrelated_errors_do_not_fire ... ok
test watcher::tests::text_without_the_exact_pattern_derives_nothing ... ok
test watcher::tests::the_code_must_be_tied_to_the_refusal_of_the_merge ... ok
test work_decisions::tests::a_proposal_is_in_limit_only_for_a_recorded_role_whose_limit_covers_its_rung ... ok
test work_decisions::tests::a_rejection_needs_a_reason ... ok
test work_decisions::tests::an_unbriefed_proposal_above_the_limit_is_not_open_and_a_briefed_one_in_limit_is ... ok
test scope_guard::watcher_tests::two_verified_but_not_landed_attempts_on_one_line_are_two_attempts_that_did_not_land ... ok
test work_decisions::tests::long_text_is_clipped_and_fences_cannot_be_closed_by_the_text ... ok
test work_decisions::tests::only_undecided_proposals_are_open_and_a_second_decision_is_refused ... ok
test steward::tests::note_finished_checks_code_health_after_a_landing_and_only_then ... ok
test work_decisions::tests::approve_work_succeeds_on_a_proposal_whose_text_holds_a_boundary_word ... ok
test scope_guard::watcher_tests::t4_pause_via_go_and_ask ... ok

failures:

---- disk::tests::dropping_the_build_folder_removes_the_jobs_target_and_the_holder_file_before_the_slot_is_free stdout ----

thread 'disk::tests::dropping_the_build_folder_removes_the_jobs_target_and_the_holder_file_before_the_slot_is_free' (54366) panicked at crates/athena-core/src/disk.rs:1405:9:
assertion failed: build_folder_queue(&state).try_acquire().unwrap().is_some()
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace


failures:
    disk::tests::dropping_the_build_folder_removes_the_jobs_target_and_the_holder_file_before_the_slot_is_free

test result: FAILED. 1645 passed; 1 failed; 1 ignored; 0 measured; 0 filtered out; finished in 718.87s

error: test failed, to rerun pass `-p athena-core --lib`

(output of 5 passing units not kept: athena-core --test learnings_recorded; athena-data --doc; athena-testkit --test no_in_process_exec_writes; athena-testkit --test stand_in_stress; xtask --test site_page)
error: shard 5 of 6: 1 of 14 units failed: athena-core --lib
##[error]Process completed with exit code 1.
```
- ci-result: `not a check` passed (Check results for f2b55880f2fc1d55ac7418b2554d00394ab52d0a come from the CI run https://github.com/doodla/athena/actions/runs/50197271760 (1144s): fmt success, clippy success, test failure.)
- criteria-left-to-athena-checks: `not a check` passed (the producer left these criteria to Athena's recorded checks (fmt, clippy, the full test suite); judge them yourself from the recorded check results: Athena's recorded cargo test, cargo clippy --all-targets -- -D warnings and cargo fmt --check pass on the final tree; git diff shows no change to athena.toml, defaults.toml, .github/workflows, or crates/ other than a needed test fix in crates/athena-cli/src/decisions.rs.)

## Failing tests from the CI run

Athena read these failing tests from the CI log of the run it reused. Run only the failing tests (`cargo test -p <crate> <name>`) unless you have a reason to run more; do not rerun the whole suite to find them.

A name has the form `<binary> <test>`: the binary is the library crate (`athena_core`), an integration-test file, or `doc-tests <crate>`. The failing-units line gives the `-p` package and the selector for it (`--lib`, `--test <file>`, `--doc`), so the command reads `cargo test -p athena-core --lib <test>`. A name in parentheses means the list is incomplete: run the whole unit or shard it names.

## Commands Bash may run

- cargo build | check | test | clippy | fmt | run | metadata | tree
- git status | diff | log | show
- ls (paths inside your working directory)

## Verdict

End with the verdict as your structured output: one criteria entry per acceptance criterion, in order.
