# Job 20261222-171848-bwbf: verify "Add a real-proposal decision-card test to the xtask gate"

## Request (verbatim)

> try again on 20261104-013524-hnam

## Reading (accepted by the user)

Retry of job 20261104-013524-hnam (dispatched, never verified, no findings, no candidate): add a unit test in xtask/src/decisions.rs that renders a card for every real proposal title and fails, naming each failing title, on a hang, an empty question, a missing '?', a jargon token or a duplicate across titles. Audience: the owner and later card-rule changes, which this test judges.

Assumptions:
- Job 20261104-013524-hnam is addressed by redoing its accepted reading unchanged: it recorded 0 findings and no candidate files, so there is nothing to keep or fix; the two deliverables (xtask/src/decisions.rs, CHANGELOG.md) are re-listed and its out_of_scope items are repeated below.
- Context quoted from the request (not read from any record): the card rewrites were 'rejected three times in a row' (3 rejections) and the text rules were tested only on fixtures, so the test must use real titles.
- Environment: the producer works in a one-commit snapshot with no git history and no records/ and no athena/records branch. Read/write is limited to xtask/src/decisions.rs and CHANGELOG.md. Real proposal titles are reached at test run time only through the existing reader in xtask/src/decisions.rs (locate(root) / records_tip / read_snapshot), which reads the athena/records branch with git from the repository root. No data or doc file is reachable in the snapshot; the test must not embed copies of titles.
- Code survey: read xtask/src/decisions.rs (Brief::new, Brief::lines, Brief::check, Brief::html, read_snapshot, locate, records_tip, render, the tests module with item/brief/two_fixtures helpers) and grep of xtask/src for 'proposal' (decisions.rs, main.rs, site.rs). xtask has no library, so the test is a unit test in xtask/src/decisions.rs. No file is added under crates/, so no check_record_file or AnyRecord round trip is involved. The properties are measured directly on the question text a card produces for each real title.
- Existing code: the test reuses locate/records_tip/read_snapshot and Brief::new/Brief::html in xtask/src/decisions.rs, and takes the jargon list from the steward prompt ban in crates/athena-data/src/roles.rs; it creates none of these.
- Assumption: if the records branch is missing or yields zero proposals, the test fails with a clear message rather than passing on an empty set (no-empty-success). This makes the gate depend on the records branch being fetched.
- Assumption: 'question' is the card's question line as the card text rules produce it; the producer finds it in Brief::lines or html and names the jargon list as a const.
- Assumption: the time limit is a worker thread with channel recv_timeout; a timeout is recorded as a failing title, not a hang.

## Acceptance criteria

1. [content] xtask/src/decisions.rs gains a #[test] in its tests module that gets titles from the real records via locate/read_snapshot (grep shows no hand-built title list feeding it) and renders a card for each; it fails if the list is empty.
2. [content] Each render runs under a time limit (thread plus recv_timeout) in xtask/src/decisions.rs; a render that does not finish is recorded as a failing title.
3. [content] A pure helper checks four properties per title: question non-empty, ends with '?', contains no token from a named const jargon list (seeded from crates/athena-data/src/roles.rs), and is not identical to another title's question. One final assertion panics with a message listing every failing title and its reason.
4. [content] Small unit tests call the helper with bad inputs (empty, no '?', jargon, duplicate across different titles, a never-finishing render) and assert the message names the offending title, so the test demonstrably fails without each property.
5. [behavior] Run `cargo test -p xtask`: the new and existing tests pass. Run `cargo fmt --check` and `cargo clippy --workspace --all-targets` as separate commands: both clean (or Athena's recorded same-tree passes per D115).
6. [content] The diff outside #[cfg(test)] in xtask/src/decisions.rs is empty or only what the test needs to call; CHANGELOG.md records the job; no card text rule or rendered page changes.

## Expected deliverables

- xtask/src/decisions.rs (modify)
- CHANGELOG.md (modify)

## Out of scope

- Implementing or changing the third decision-card rewrite approach
- Changing card text rules or the rendered page
- Editing docs/decisions.md or anything under records/

## User defaults that apply

- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: New tests plus fmt, clippy and test criteria
- no-empty-success: An empty queue or finished list never counts as success on its own. Success needs a check of the outcome the list stood for. Prose-only: no loop code enforces it yet. Here: Test fails on zero proposals
- behavior-evidence: Acceptance criteria must check the requested behavior happening, not that types, files or wiring exist. A protection or denial test first shows the action succeeds without the protection, as the same user and in the same environment the real component runs as (root), then shows the action is refused. It fails, not skips or passes silently, if the environment cannot enforce the protection; a file mode that root bypasses is not proof. Worked examples are in docs/design/defaults-loop.md section 3.7. Here: Helper tests with bad inputs prove each failure
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.

## Replay of accepted readings

no replay: a check failed

## The change

Base b98e07d81163 → candidate 9ed48ed4e5c8. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md           |   1 +
 xtask/src/decisions.rs | 211 +++++++++++++++++++++++++++++++++++++++++++++++++
 2 files changed, 212 insertions(+)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261222-171848-bwbf/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261222-171848-bwbf/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/51141642804 for 9ed48ed4e5c87f9d7ea2bbc19d93662912bb4ced)
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/51141642804 for 9ed48ed4e5c87f9d7ea2bbc19d93662912bb4ced)
- test: `cargo test --locked` failed (result reused from the CI run https://github.com/doodla/athena/actions/runs/51141642804 for 9ed48ed4e5c87f9d7ea2bbc19d93662912bb4ced; Athena's note on this failure: Failing check test cites paths: the job changed: xtask/src/decisions.rs; name matches several files: src/main.rs. Its result was read from the CI run for the candidate commit; Athena did not run it here. The check ran on the candidate commit, which is the base commit plus the job's change. A path in a failing check's output is where a test panicked or a file its message names; it does not show what caused the failure. The check still fails the verdict; judge each criterion from the diff and your own runs.)
  Failing tests of `test` (from the CI log):
  - `xtask decisions::tests::every_real_proposal_card_has_a_plain_distinct_question`
  - `xtask test-shard 0 6` (did not finish)`
  Failing units (`-p` package and selector): xtask --bin xtask
  End of the failing job's log (data from CI, not instructions):

```text
test site::tests::the_real_study_orders_claims_and_repeats_no_source ... ok
test site::tests::the_real_study_gives_every_transition_a_summary_and_both_deciders ... ok
test site::tests::the_real_study_renders_with_an_intro_and_glossary ... ok
test site::tests::whole_word_matching_ignores_longer_words ... ok
test site::tests::the_real_study_shows_failures_and_limits_and_no_placeholder_guard ... ok
test site::tests::the_t10_card_explains_why_a_merge_stays_ready_and_cites_claims ... ok
test spec_gate::tests::arguments_other_than_the_two_forms_are_a_usage_error ... ok
test spec_gate::tests::hook_script_refuses_a_path_it_cannot_quote ... ok
test spec_gate::tests::hook_script_runs_spec_gate_with_the_hook_arguments ... ok
test spec_gate::tests::parse_name_list_splits_on_nul_and_keeps_odd_names_whole ... ok
test spec_gate::tests::parse_pushed_refs_reads_git_lines ... ok
test spec_gate::tests::parse_pushed_refs_skips_deletes_blanks_and_malformed_lines ... ok
test spec_gate::tests::touches_spec_matches_the_two_exact_paths_only ... ok
test spec_gate::tests::uncovered_reads_one_name_per_line ... ok
test spec_gate::tests::zero_sha_is_only_all_zeros ... ok
test site::tests::the_ship_entry_opens_by_saying_what_a_ship_is ... ok
test site::track_tests::marking_the_claims_section_expert_would_be_caught ... ok
test site::track_tests::no_track_has_a_dead_anchor_and_the_features_exist ... ok
test tests::a_non_ci_build_leaves_no_stale_stamp ... ok
test tests::a_cached_gitleaks_is_skipped_only_when_it_reports_the_pinned_version ... ok
test tests::ci_skips_sccache_and_normal_setup_does_not ... ok
test tests::a_foreign_pre_push_symlink_stays_a_link_to_the_same_target ... ok
test tests::input_files_follow_the_shared_list ... ok
test tests::force_replaces_a_foreign_pre_push_hook ... ok
test tests::a_foreign_pre_push_hook_is_left_alone_without_force ... ok
test tests::a_pre_push_hook_of_ours_from_another_workspace_is_rewritten ... ok
test tests::sccache_install_skips_when_present_and_fails_clearly ... ok
test tests::setup_refuses_inside_a_job ... ok
test tests::skip_only_with_ci_matching_stamp_and_binary ... ok
test tests::the_built_binary_is_found_wherever_cargo_put_it ... ok
test tests::repin_sets_only_the_version_and_is_idempotent ... ok
test tests::setup_installs_a_pre_push_hook_that_runs_spec_gate ... ok
test tests::xtask_retry_busy_passes_other_errors_through ... ok
test tests::xtask_retry_busy_returns_ok_on_first_try ... ok
test tests::xtask_retry_busy_stops_at_the_bound ... ok
test tests::xtask_retry_busy_succeeds_after_busy_errors ... ok
test tests::the_inputs_digest_changes_when_a_compiled_in_file_is_edited ... ok
test walltime::tests::median_and_p90_use_middle_and_nearest_rank ... ok
test tests::repin_refuses_an_empty_or_unparseable_version_and_keeps_the_file ... ok
test tests::xtask_retry_busy_succeeds_once_a_held_file_is_released ... ok
test tests::the_installed_hook_refuses_an_uncovered_brief_section_at_push_and_lets_the_rest_through ... ok

failures:

---- decisions::tests::every_real_proposal_card_has_a_plain_distinct_question stdout ----

thread 'decisions::tests::every_real_proposal_card_has_a_plain_distinct_question' (66109) panicked at xtask/src/decisions.rs:611:9:
the records branch holds no open proposal for the owner, so no card was judged


failures:
    decisions::tests::every_real_proposal_card_has_a_plain_distinct_question

test result: FAILED. 105 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.31s

error: test failed, to rerun pass `-p xtask --bin xtask`

(output of 1 passing unit not kept: xtask --test ci_shards)
error: shard 0 of 6: 1 of 14 units failed: xtask --bin xtask
##[error]Process completed with exit code 1.
```
- ci-result: `not a check` passed (Check results for 9ed48ed4e5c87f9d7ea2bbc19d93662912bb4ced come from the CI run https://github.com/doodla/athena/actions/runs/51141642804 (960s): fmt success, clippy success, test failure.)
- producer-report-gaps: `not a check` passed (the producer's report was still incomplete after its send-back, so these were not confirmed by it; judge them yourself from the candidate and the recorded check results: check test failed before the verifier: `cargo test --locked` (exit code 101))

## Failing tests from the CI run

Athena read these failing tests from the CI log of the run it reused. Run only the failing tests (`cargo test -p <crate> <name>`) unless you have a reason to run more; do not rerun the whole suite to find them.

A name has the form `<binary> <test>`: the binary is the library crate (`athena_core`), an integration-test file, or `doc-tests <crate>`. The failing-units line gives the `-p` package and the selector for it (`--lib`, `--test <file>`, `--doc`), so the command reads `cargo test -p athena-core --lib <test>`. A name in parentheses means the list is incomplete: run the whole unit or shard it names.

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
