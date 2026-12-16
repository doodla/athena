# Job 20261213-143714-p3ma: verify "Show what a long-running command will do before it starts"

## Request (verbatim)

> Priority: high
> 
> Fix the root cause of a repeated failure: Athena does not show what a command will do before it runs. A command named like an approval also st
> 
> The same cause has produced failures in more than one job. Find the cause where it originates and fix it there, so the whole class is prevented; do not work around one instance.
> 
> First ask what information the failing stage lacked, and change the code so that information is given to it: in its brief, in the system facts it is shown, or in the inputs its reader receives. Prefer this over any rule that refuses work.
> 
> A refusal rule is allowed only when giving the stage that information cannot prevent the failure. A request that adds one must state the expected share of past accepted readings the rule would refuse.
> 
> Failure class: command-name-hides-long-run-the person running Athena-runs-it-in-time-limited-foreground (20261102-005323-42yz)
> Cause: Athena does not show what a command will do before it runs. A command named like an approval also starts a long job. It does not say how long the run will take, and it does not refuse to start in a foreground call that has a time limit. Saf...
> Seen 2 time(s) in 2 jobs. The introspections that record it:
> Introspection 20261102-005313-xm7b (job 20261102-001719-1fva); prevention it proposed: Make approve-work only approve by default, so that running the job takes an explicit flag (for example --run). When it would run the job, it should print before starting that it will run the whole job and roughly how long that takes. It sho...
> Introspection 20261213-143659-cpsc (job 20261213-123530-7zzm); prevention it proposed: Make `athena retry`, `go` and `approve-work` run the job as a tracked detached process by default. They should print the process id, the mode and a liveness command, and refuse or warn when started from a foreground call with a time limit. ...
> 
> Acceptance:
> - The root cause is named in the change description and fixed where it originates, not at one instance
> - A test fails without the change and passes with it, for the cause and not only for one job
> - fmt, clippy and test pass
> 
> Files: crates/

## Reading (accepted by the user)

Root cause (jobs 20261102-001719-1fva, 20261213-123530-7zzm): `approve-work`, `retry` and `go` start a whole job in the calling process without saying so, how long it takes, or that a time-limited foreground call will kill it. Fix at the shared entry, `go_and_report` in athena-cli main.rs, so every command that runs a job first prints a notice with the whole-job run, the forecast time (when known), the process id and a liveness command. No refusal rule is added.

Assumptions:
- Goal and audience: the person or agent running the athena CLI, who must learn before a run starts that the command runs the whole job in the foreground, for roughly how long, and how to check on it. That reader is the judge of the result.
- Code survey: read crates/athena-cli/src/main.rs. Command::Retry, Command::ApproveWork and Command::Go all end in `go_and_report` (line ~946) or `show_proposal` (line ~1015), which calls `athena.go(job, AcceptedBy::Flag, ...)`. Resolution and reading run first, then `go` runs the job to its end with no output before it. The cause is the missing pre-run notice at that shared point; the `--yes` flag already exists on retry and approve-work. No record or data file is added under crates/, so no AnyRecord or round-trip change is needed.
- Fix the cause at the shared run entry, not per command, so any future command that runs a job gets the notice. The notice goes to stderr so `--json` stdout stays parseable. It gives the process id, the mode (foreground), and a liveness command such as `athena status`. The time estimate uses the reading's forecast wall_time when present and is labelled an estimate.
- Not adopted: detaching by default, a required --run flag, or refusing from a time-limited call. Athena cannot detect a caller's time limit, so a refusal could not work. Giving the information is the preferred route, so no refusal rule is added and no refusal-rate figure applies.
- The 20261102-001719-1fva and 20261213-123530-7zzm candidates changed no files and neither was verified. Nothing is kept from them. Their scoped deliverables (watcher.rs, landing.rs, reading.rs, drain.rs and others) belong to different subjects and are dropped; this job does not touch them.
- No governance file (athena.toml, defaults.toml, workflows) needs to change. CHANGELOG.md gets an entry as the default.

## Acceptance criteria

1. [content] The change description names the root cause: job-running commands (approve-work, retry, go) start a whole job with no pre-run statement of what will happen or how long it takes. The fix is in the shared `go_and_report` path in crates/athena-cli/src/main.rs, not in one command (check with git diff).
2. [behavior] A new test in crates/athena-cli/tests/ runs the built athena binary for approve-work --yes, retry --yes and go, and asserts that each prints the pre-run notice (whole job runs in this process, an estimate, a pid and a liveness command) to stderr before the job starts. Run `cargo test -p athena-cli`. The test fails on the base tree and passes with the change.
3. [behavior] The notice goes to stderr and stdout stays valid JSON when --json is given. A test asserts this and is run by `cargo test -p athena-cli`.
4. [content] No new refusal rule is added; a diff check shows no new early exit or error for a foreground start.
5. [content] CHANGELOG.md has a new entry for the pre-run notice.
6. [behavior] `cargo fmt --check`, `cargo clippy` and `cargo test` pass (a passing Athena-recorded check on the final tree counts).

## Expected deliverables

- crates/athena-cli/src/main.rs (modify)
- crates/athena-cli/src/display.rs (modify)
- crates/athena-cli/tests/run_notice.rs (create)
- crates/athena-cli/tests/drain.rs (modify)
- CHANGELOG.md (modify)

## Out of scope

- Detaching jobs as background processes by default or adding a --run flag
- Any refusal rule for foreground starts
- Changes to the watcher, landing, reading or drain code scoped by the two earlier jobs
- Editing records/ or docs/decisions.md entries
- Changes to athena.toml, defaults.toml or workflows
- Changing reader prompt files

## User defaults that apply

- outcome-check: The outcome is the check behind the work, not the activity done. For audience-facing quality, a fresh model reader that took no part in the work rates the live result as a newcomer, and a rating below 4 of 5 blocks completion. Prose-only: no loop code computes the rating yet. Here: Criteria check the notice printed before a run, not that the code exists.
- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: New tests plus fmt, clippy and test passing.
- root-cause: Fix the root cause, not the symptom or the one instance that surfaced. The fault is fixed where it originates; when that lies outside the job's scope, name it and propose the fix rather than working around it. The change description names the root cause and why the change addresses it. The root-cause fix is the one focused change. Here: The fix sits at the shared run entry.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.


## Planned demonstrations (round 1)

A critic accepted these demonstrations before the change was made. Judge the request and the criteria first, and run each demonstration that applies to a behavior criterion. A changed file that was not planned, or a planned file that did not change, is a finding only when it leaves a criterion unshown or adds scope.

- Criterion 1: Read the diff. The only call of the notice is at the top of `go_and_report` (main.rs:946), before `athena.go`; `commands::go`, `show_proposal`, `prompt_loop` and the approve-work, retry and ask arms contain no notice code. The CHANGELOG entry states the cause in its own sentence: job-running commands start a whole job with no pre-run statement of what happens or how long it takes. Run: `git diff -- crates/athena-cli/src/main.rs CHANGELOG.md`. Observes: One call site in `go_and_report`, no per-command printing, and an entry in CHANGELOG.md that names the root cause and the shared fix point.
- Criterion 2: New tests in crates/athena-cli/tests/run_notice.rs (`mod common; use common::*;`). A helper runs `CARGO_BIN_EXE_athena` with `current_dir(fx.root())`, `ATHENA_NESTED`, a persistent `ATHENA_SCRATCH_DIR` (tempdir), `env_remove("CI")` and null stdin. Cases: (a) `approve-work <ITEM> --yes` on the seeded work item; (b) `retry <failed job> --yes` on the in-process failed job; (c) `ask <request>` then `go <job>`; (d) `ask <request> --yes`. Each asserts on stderr: the whole-job-in-this-process wording, `estimate` with `5s` and `1m` (the fake reading's p50 and p90 through `display::duration`), `pid ` followed by digits, `athena status` and `kill -0`; and that the notice's position is before the first later progress line `candidate ` (candidate.rs:208) in the same stderr, so it comes before the job starts. A negative case runs `go` on an unknown id and on the already-landed job: stderr has no notice and the core's existing error text (`already closed`) still appears with a non-zero exit. Run: `cargo test -p athena-cli --test run_notice`. Observes: Each of the four runs shows the notice on stderr ahead of the run's progress lines, with the exit code the command had before; the negative runs show no notice and the same errors.
  Fails without the behavior: On the base tree `go_and_report` prints nothing before `athena.go`, so stderr lacks the whole-job text, the estimate, the pid and the `athena status` liveness command, and every notice assertion fails (the failure message prints the stderr).
  Test seam: Production entry point: the `athena` binary's `run` (main.rs:1050) into `commands::go`, `show_proposal` and `go_and_report` (main.rs:946). Preconditions: the job is Proposed with a capability reading, the kill switch is off. Fixture: `Fixture::new()` (common/mod.rs:127, exists), the seeded work item copied from work_decisions.rs:26-79, and a failed job built as in retry.rs:1044-1058 (all exist; step 3 copies them into run_notice.rs). Injection: env `ATHENA_NESTED` and `ATHENA_SCRATCH_DIR` select `FakeAgentDriver::deterministic()` in a scratch copy (wiring.rs:180-201, nested.rs:23-94; exists). Step 3 adds only the test file; step 2 adds the notice itself.
- Criterion 3: In run_notice.rs, run `go <job> --json` (after a nested `ask`) and `approve-work <ITEM> --yes --json` through the same nested setup. Parse stdout with `serde_json::from_str` as one JSON value, check it holds the keys `job` and `state` that `go_and_report` prints (main.rs:963-972), assert stdout contains neither `estimate` nor the pid text, and assert stderr contains the notice. Run: `cargo test -p athena-cli --test run_notice`. Observes: Stdout is exactly one valid JSON value with no notice text, and stderr holds the notice.
  Fails without the behavior: If the notice were printed with `println!`, `serde_json::from_str` of stdout would fail on both runs; if it were skipped on the `--json` path, or absent as on the base tree, the stderr assertion would fail.
  Test seam: Same binary, fixture and nested-driver injection as criterion 2 (exists: wiring.rs:180-201, nested.rs:23-94, common/mod.rs:127); the test file is added in step 3. Entry point: `go_and_report` with `json = true` (main.rs:946-972).
- Criterion 4: Read the diff of `go_and_report` and `pre_run_notice`: the helper returns `Option<String>` (its `?` and `.ok()` apply to Option and swallow errors), the function body of `go_and_report` gains one `if let Some(text)` statement and no `?`, `return`, `bail!` or `Err`, and `athena.go` is still reached on every path. Then run `cargo test -p athena-cli --test binary` (the nested `go`, exit code and low-disk refusal tests at binary.rs:149-239 keep their outcomes) and the negative run_notice case of criterion 2. Run: `git diff -- crates/athena-cli/src/main.rs`. Observes: No new `bail!`, `Err`, `return` or condition on the foreground start in the diff; the existing refusals and exit codes are unchanged and the unknown-job and closed-job runs print no notice.
- Criterion 5: Read the diff: a new bullet under `## [Unreleased]` / `### Added` (CHANGELOG.md:8-12) in the style of the neighbouring bullets. It names the request, the root cause, the fix point `go_and_report`, what is printed and that it goes to stderr, the limits (an estimate from the reading's forecast; no detection of a caller's time limit; a config-forced reread can print a notice then reread), that no refusal rule, detach or `--run` flag is added (0% of past readings newly refused), the timings line, and the tests. Run: `git diff -- CHANGELOG.md`. Observes: The entry is present, names the root cause, and states the stderr-only choice and the absence of a refusal rule.
- Criterion 6: Run three separate whole commands on the final tree: `cargo fmt --all --check`, then `cargo clippy --all-targets --locked -- -D warnings`, then `cargo test --locked` (the argv of the `fmt`, `clippy` and `test` checks in athena.toml:94-109). The test run includes `athena-cli --test run_notice`, the `display` unit test of the notice wording, `athena-cli --test mirrors` (timings rule) and `xtask --test ci_shards`. Run: `cargo test --locked`. Observes: All three exit 0; the run lists `run_notice` among the athena-cli test targets with every test passing.
  Fails without the behavior: On the base tree with the new test files but without the change, `cargo test --locked` fails: the run_notice binary tests find no notice on stderr and the display unit test calls `display::run_notice`, which does not exist. With the change but without the `athena-cli --test run_notice` line in xtask/shard-timings.txt, `cargo test --locked` fails in `checked_in_timings_cover_every_workspace_test_unit` (ci_shards.rs:411-421) and in the mirrors test. An unformatted file fails `cargo fmt --all --check`; an unused import (for example `Records` or `JobState` left unused) or a needless borrow fails clippy under `-D warnings`.
  Test seam: Production entry points are the three check commands themselves, the same argv Athena runs as checks (athena.toml:94-109; exists). No fake is involved in the commands; the tests they run use the nested-binary seam of criterion 2 (exists: wiring.rs:180-201, nested.rs:23-94). No step adds a seam; step 3 adds the test file and step 4 the timings line.

Planned files:

- crates/athena-cli/src/main.rs (modify)
- crates/athena-cli/src/display.rs (modify)
- crates/athena-cli/tests/run_notice.rs (create)
- xtask/shard-timings.txt (modify)
- CHANGELOG.md (modify)

## Replay of accepted readings

Athena ran the newest accepted readings through the base and the candidate reading rules: 0 of 50 are newly refused by the candidate and were accepted by the base. This is within the allowed share, so the job is not held.

## The change

Base c6af6235f8ac → candidate 44c91f51e3db. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md                          |   1 +
 crates/athena-cli/src/display.rs      |  32 +++++
 crates/athena-cli/src/main.rs         |  25 ++++
 crates/athena-cli/tests/run_notice.rs | 239 ++++++++++++++++++++++++++++++++++
 xtask/shard-timings.txt               |   1 +
 5 files changed, 298 insertions(+)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261213-143714-p3ma/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261213-143714-p3ma/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/49734250927 for 44c91f51e3dbc41732da75e3353c655bc7699514)
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/49734250927 for 44c91f51e3dbc41732da75e3353c655bc7699514)
- test: `cargo test --locked` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/49734250927 for 44c91f51e3dbc41732da75e3353c655bc7699514)
- ci-result: `not a check` passed (Check results for 44c91f51e3dbc41732da75e3353c655bc7699514 come from the CI run https://github.com/doodla/athena/actions/runs/49734250927 (941s): fmt success, clippy success, test success.)
- criteria-left-to-athena-checks: `not a check` passed (the producer left these criteria to Athena's recorded checks (fmt, clippy, the full test suite); judge them yourself from the recorded check results: `cargo fmt --check`, `cargo clippy` and `cargo test` pass (a passing Athena-recorded check on the final tree counts).)
- fails-without-2: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 2, 3 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-cli --test run_notice`, exit code 101. Result: the named test command failed without the fix (exit 101).
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/display.rs, crates/athena-cli/src/main.rs, xtask/shard-timings.txt.
  End of the output (data, not instructions):

```text
checks     fmt ok · test ok (0s)
replay     no replay: no accepted readings in the history
verifier   claude-opus-5-5 · 0s · $0.00 · pass
landed     ece611a982da "Record the request in FAKE-CHANGE.md" on nested
reclaimed 151.6 KB
code health  1 file(s) measured, 0 structural pass request(s) queued
code health  baseline set at 1 landings; the first design review is due 10 landings later


---- json_stdout_stays_one_value_and_the_notice_goes_to_stderr stdout ----

thread 'json_stdout_stays_one_value_and_the_notice_goes_to_stderr' (622) panicked at crates/athena-cli/tests/run_notice.rs:101:9:
"runs the whole job" missing from:
nested run (ATHENA_NESTED=20261010-153012-k7q2): working in a scratch copy at /tmp/.tmplKnsmL/repo with fake agents; the repository it was started in is untouched
dispatched 20261216-063923-eh8x · prediction commit fda55f7cd5b7
baseline   no checks (not run: a nested run skips checks; the outer job runs its own)
producer   claude-haiku-5-5 · 0s · $0.00 · 0 commands run
candidate  CHANGELOG.md (added), FAKE-CHANGE.md (added) · fingerprint sha256:bcbd382fe50…
checks     fmt ok · test ok (0s)
replay     no replay: no accepted readings in the history
verifier   claude-opus-5-5 · 0s · $0.00 · pass
landed     d15b3a21aee4 "Record the request in FAKE-CHANGE.md" on nested
reclaimed 114.7 KB
code health  1 file(s) measured, 0 structural pass request(s) queued
code health  baseline set at 1 landings; the first design review is due 10 landings later


---- retry_yes_prints_the_notice_before_the_run stdout ----

thread 'retry_yes_prints_the_notice_before_the_run' (638) panicked at crates/athena-cli/tests/run_notice.rs:101:9:
"runs the whole job" missing from:
nested run (ATHENA_NESTED=20261010-153012-k7q2): working in a scratch copy at /tmp/.tmp4Ar6fK/repo with fake agents; the repository it was started in is untouched
reading    20261216-063929-fgaa · claude-sonnet-5-5 reads the request (reading 1)
job 20261216-063923-ec7v has no introspection record with a proposed request; retrying as 'try again on' does, from its request and findings
dispatched 20261216-063929-fgaa · prediction commit 9e9bc961f00a
baseline   no checks (not run: a nested run skips checks; the outer job runs its own)
producer   claude-haiku-5-5 · 0s · $0.00 · 0 commands run
candidate  CHANGELOG.md (added), FAKE-CHANGE.md (added) · fingerprint sha256:35b769e9031…
checks     fmt ok · test ok (0s)
replay     no replay: a nested run builds nothing
verifier   claude-opus-5-5 · 0s · $0.00 · pass
landed     8feaf2141662 "Record the request in FAKE-CHANGE.md" on nested
reclaimed 184.3 KB
code health  1 file(s) measured, 0 structural pass request(s) queued
code health  baseline set at 1 landings; the first design review is due 10 landings later



failures:
    approve_work_yes_prints_the_notice_before_the_run
    ask_yes_prints_the_notice_before_the_run
    go_prints_the_notice_before_the_run
    json_stdout_stays_one_value_and_the_notice_goes_to_stderr
    retry_yes_prints_the_notice_before_the_run

test result: FAILED. 1 passed; 5 failed; 0 ignored; 0 measured; 0 filtered out; finished in 20.80s

error: test failed, to rerun pass `-p athena-cli --test run_notice`
error: 1 target failed:
    `-p athena-cli --test run_notice`
```
- fails-without-6: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 6 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test --locked`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/display.rs, crates/athena-cli/src/main.rs, xtask/shard-timings.txt.
  End of the output (data, not instructions):

```text
   Compiling crc32fast v1.5.2
   Compiling simd-adler32 v0.3.10
   Compiling adler2 v2.0.1
   Compiling xattr v1.6.1
   Compiling filetime v0.2.29
   Compiling miniz_oxide v0.9.1
   Compiling tar v0.4.46
   Compiling athena-cli v0.1.0 (<job>/revert/crates/athena-cli)
   Compiling flate2 v1.1.10
   Compiling xtask v0.1.0 (<job>/revert/xtask)
   Compiling athena-core v0.1.0 (<job>/revert/crates/athena-core)
error[E0425]: cannot find function `run_notice` in this scope
    --> crates/athena-cli/src/display.rs:2079:20
     |
2079 |         let text = run_notice("20261010-153012-k7q2", 4242, &q);
     |                    ^^^^^^^^^^ not found in this scope

For more information about this error, try `rustc --explain E0425`.
error: could not compile `athena-cli` (lib test) due to 1 previous error
warning: build failed, waiting for other jobs to finish...
```

## Commands Bash may run

- cargo build | check | test | clippy | fmt | run | metadata | tree
- git status | diff | log | show
- ls (paths inside your working directory)

## Verdict

End with the verdict as your structured output: one criteria entry per acceptance criterion, in order.
