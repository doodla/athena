# Job 20261109-095039-c6ce: verify "Show retry mode, stop reason and cost range; add retry --dry-run"

## Request (verbatim)

> Make `athena retry <job>` print, before any paid stage runs, the earlier attempt's stop reason and the mode the retry will use: merge a stale candidate, build on the rejected candidate and fix only the findings, or start over from the base. Also print an estimated cost range taken from earlier retries of the same mode. Add a `--dry-run` flag that prints this and exits without calling any model. Correct the retry help text in crates/athena-cli/src/main.rs so it names all three modes, including building on the rejected candidate. Acceptance: (1) one test per mode shows `--dry-run` prints the right mode and stop reason and makes no model call; (2) a test shows the help text names all three modes; (3) a replay of the records of job 20261028-065911-m6m5 shows the printed mode is start over from the base, not reuse of kept work; (4) a CHANGELOG.md entry.
> 
> Acceptance:
> - The change is made as described: Retry mode and cost are stated from guesses because `athena retry` never shows them before it runs
> - No unrelated behavior changes; the existing tests pass
> - fmt, clippy and test pass
> 
> Files: crates/athena-cli/src/main.rs, CHANGELOG.md

## Reading (accepted by the user)

`athena retry <job>` will print the earlier attempt's stop reason, the retry mode (merge a stale candidate, build on the rejected candidate, or start over from the base) and a cost range from earlier retries of that mode before any model call. `--dry-run` prints this and exits. The retry help text names all three modes. Job 20261028-065911-m6m5 is referenced as the replay case; its own candidate is dropped.

Assumptions:
- Goal and audience: the person running `athena retry` (the owner) should see what the retry will do and cost before paying, as the request states.
- Code survey: read crates/athena-cli/src/main.rs (Retry subcommand at lines 46-59, help test at ~1472), crates/athena-cli/src/commands.rs (retry at line 25 calls athena.retry then show_proposal), crates/athena-core/src/reading.rs (Athena::retry at ~1278, which calls ask(), where the reader model runs, after preflight), crates/athena-core/src/reading/retry.rs (tree_retry_seed and qualifies_for_tree_retry decide the build-on-rejected mode; retried_job), and crates/athena-cli/tests/retry.rs (fixtures reject, run_retry, a_stale_job_can_be_retried, a_content_only_rejection_retries_from_the_rejected_tree). The merge mode is the stale case (land.rs); base start is the fallback. The mode and cost are computed from Records with no model call. The entry point resolves the job, then preflight, then ask(); the dry-run exits after the mode is printed, before ask(). No new record or data file is added, so no records validation allow-list change (check_record_file/AnyRecord) applies. Cost is measured directly from recorded spend of earlier retry jobs (request 'try again on ...') grouped by mode.
- Existing code: reuses crates/athena-core/src/reading/retry.rs (tree_retry_seed, qualifies_for_tree_retry, retried_job), crates/athena-core/src/reading.rs Athena::retry and crates/athena-cli/src/commands.rs retry; extends them with a mode-classifying function and a dry-run path.
- Field meaning: the new `--dry-run` flag is a new clap argument on Retry in crates/athena-cli/src/main.rs; it reuses no existing field. Cost range uses the existing per-job spend in records.
- Job 20261028-065911-m6m5 (end state failed, low disk before the verifier, no verification) is addressed as a replay input: its records, replayed through the new mode function, must give start over from the base. Its earlier candidate (it added a reading replay and changed reading.rs, run/mod.rs, briefs.rs, lib.rs, records.rs, verify.rs, store.rs, docs/records.md) is dropped, not kept; only crates/athena-cli/src/main.rs and CHANGELOG.md overlap and are redone here for this request. Its single finding (low disk) is the environment and does not apply to this change.
- Mode terms: merge = stale job whose candidate is kept; build on rejected = content-only rejection with a candidate commit and unchanged base (tree_retry_seed returns Some); start over = anything else, including no candidate or an unmergeable one.
- With too few earlier retries of a mode the output says no estimate is available instead of inventing a range.
- Helper code goes in crates/athena-core/src/reading/retry.rs; core is where the records and the classification rules live, so the CLI only prints.

## Acceptance criteria

1. [behavior] Three tests in crates/athena-cli/tests/retry.rs, one per mode (merge a stale candidate, build on the rejected candidate, start over from the base), each run `athena retry <job> --dry-run`; each asserts the printed mode and the earlier stop reason, and that the scripted model received zero calls. Check by `cargo test -p athena-cli --test retry`.
2. [behavior] A test shows a non-dry-run `athena retry` prints the stop reason, mode and a cost range line before the first model call (the order is asserted against the scripted model's call log). Check by `cargo test -p athena-cli --test retry`.
3. [behavior] A test builds the cost range from the recorded spend of earlier retries of the same mode only, and says no estimate is available when none exist. Check by `cargo test -p athena-core`.
4. [behavior] A test replays the records of job 20261028-065911-m6m5 (failed for low disk, no verification, no kept candidate) and asserts the printed mode is start over from the base, not reuse of kept work. Check by `cargo test -p athena-cli --test retry`.
5. [behavior] A unit test in crates/athena-cli/src/main.rs asserts the rendered long help of `retry` names all three modes, including building on the rejected candidate and fixing only the findings, and `--dry-run`. Check by `cargo test -p athena-cli`.
6. [content] The Retry doc comment in crates/athena-cli/src/main.rs names merging a stale candidate, building on the rejected candidate and fixing only the findings, and starting over from the base; Retry has a `dry_run: bool` `--dry-run` argument; commands.rs passes it through.
7. [content] CHANGELOG.md has a new entry for the retry preview and `--dry-run`, noting the corrected help text.
8. [behavior] No unrelated behavior changes: `cargo test`, `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` pass, and the existing tests in crates/athena-cli/tests/retry.rs pass unchanged.

## Expected deliverables

- crates/athena-cli/src/main.rs (modify)
- crates/athena-cli/src/commands.rs (modify)
- crates/athena-core/src/reading.rs (modify)
- crates/athena-core/src/reading/retry.rs (modify)
- crates/athena-cli/tests/retry.rs (modify)
- crates/athena-cli/src/display.rs (modify)
- CHANGELOG.md (modify)

## Out of scope

- Changing athena.toml, defaults.toml or workflows
- Any change to how a retry runs after the preview (mode choice, seeding, merging) beyond printing it
- Job 20261028-065911-m6m5's candidate work: the reading replay, athena.replay/1 record, check-reading command, and its changes to crates/athena-core/src/run/mod.rs, crates/athena-core/src/lib.rs, crates/athena-core/src/verify.rs, crates/athena-core/src/store.rs, crates/athena-context/src/briefs.rs, crates/athena-data/src/records.rs and docs/records.md are dropped
- Disk cleanup or reservation before the verifier

## User defaults that apply

- outcome-check: The outcome is the check behind the work, not the activity done. For audience-facing quality, a fresh model reader that took no part in the work rates the live result as a newcomer, and a rating below 4 of 5 blocks completion. Prose-only: no loop code computes the rating yet. Here: Criteria check the printed mode, stop reason and zero model calls, not that wiring exists.
- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: Tests per mode, for help text, and the replay; fmt, clippy and test pass.
- small: Prefer one focused change; size is a design choice, not a wish list. Here: One focused change to the retry command, its preview and help.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.

## Replay of accepted readings

Athena ran the newest accepted readings through the base and the candidate reading rules: 0 of 50 are newly refused by the candidate and were accepted by the base. This is within the allowed share, so the job is not held.

## The change

Base a55af7fa5216 → candidate ece77b45e844. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md                            |   2 +
 crates/athena-cli/src/commands.rs       |  11 +-
 crates/athena-cli/src/display.rs        |   7 ++
 crates/athena-cli/src/main.rs           |  49 +++++++-
 crates/athena-cli/tests/retry.rs        | 204 +++++++++++++++++++++++++++++++
 crates/athena-core/src/reading.rs       | 209 ++++++++++++++++++++++++++++----
 crates/athena-core/src/reading/retry.rs | 154 +++++++++++++++++++++++
 crates/athena-core/src/run/mod.rs       |  12 +-
 8 files changed, 613 insertions(+), 35 deletions(-)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261109-095039-c6ce/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261109-095039-c6ce/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/49613707192 for ece77b45e8440d1e8f72d5c4134598c7aab1ea25)
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/49613707192 for ece77b45e8440d1e8f72d5c4134598c7aab1ea25)
- test: `cargo test --locked` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/49613707192 for ece77b45e8440d1e8f72d5c4134598c7aab1ea25)
- ci-result: `not a check` passed (Check results for ece77b45e8440d1e8f72d5c4134598c7aab1ea25 come from the CI run https://github.com/doodla/athena/actions/runs/49613707192 (1138s): fmt success, clippy success, test success.)
- criteria-left-to-athena-checks: `not a check` passed (the producer left these criteria to Athena's recorded checks (fmt, clippy, the full test suite); judge them yourself from the recorded check results: No unrelated behavior changes: `cargo test`, `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` pass, and the existing tests in crates/athena-cli/tests/retry.rs pass unchanged.)

## Commands Bash may run

- cargo build | check | test | clippy | fmt | run | metadata | tree
- git status | diff | log | show
- ls (paths inside your working directory)

## Verdict

End with the verdict as your structured output: one criteria entry per acceptance criterion, in order.
