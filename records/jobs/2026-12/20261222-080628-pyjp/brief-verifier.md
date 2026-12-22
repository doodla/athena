# Job 20261222-080628-pyjp: verify "Hold jobs as an environment stop when agent login is expired"

## Request (verbatim)

> try again on 20261101-163757-483n

## Reading (accepted by the user)

Retry of job 20261101-163757-483n (dispatched, never verified, no findings, no candidate recorded): add a login-validity probe run before dispatch and before each agent stage. An expired login, or one expiring within the stage deadline, holds the job as an environment stop with a re-authenticate message and starts no producer. Audience: whoever drains jobs.

Assumptions:
- Previous result, job 20261101-163757-483n: it was never verified, recorded no findings and no changed files, so there is nothing to fix or keep. This retry redoes the whole change from the base, with the same seven deliverables and out_of_scope items as that job.
- Code survey: read crates/athena-core/src/run/mod.rs (dispatch at ~1183 calls dispatch_disk_gate, then start_hold, then clear_hold; stage gate at ~2007 returns hold_for_disk), crates/athena-core/src/run/close.rs (hold_for_disk), crates/athena-core/src/disk.rs (disk_gate, write_hold) and crates/athena-agent/src/claude.rs (ClaudeCodeDriver::invoke retries a 401 once via retry_after_login_expiry; api_error_status). No record or data file is added under crates/, so no records allow-list or round-trip test is affected. The property is measured directly: a stub login probe returns expired and a stub producer counts calls.
- Existing code: crates/athena-core/src/disk.rs (disk_gate, write_hold, LowDisk), crates/athena-core/src/run/close.rs (hold_for_disk) and crates/athena-agent/src/claude.rs (ClaudeCodeDriver, the 401 handling) are extended or reused. The new hold follows the disk hold path, so a held job stays queued and a later drain picks it up.
- Where the login expiry is read (a credentials file expiry time or a cheap authenticated call) is left to the producer. It is added as a method on the agent driver trait or a small probe in claude.rs, with a test stub for it. If the expiry is unknown, the probe passes, so the existing mid-run 401 retry still applies.
- Drain output in crates/athena-cli/src/drain.rs shows the hold as an environment stop, not a failure. A hold changes no state.

## Acceptance criteria

1. [content] crates/athena-agent/src/claude.rs gains a login-validity probe that returns expired when the login is expired or expires within a given deadline. git diff shows crates/athena-core/src/run/mod.rs calling it before the dispatch_disk_gate/producer start and before each agent stage, not only after a 401.
2. [content] On an expired result the job is held through the existing environment-stop path modelled on hold_for_disk/write_hold, and the message tells the user to re-authenticate. The diff shows no candidate or resume mark is created on this path. crates/athena-cli/src/drain.rs reports it as an environment hold.
3. [behavior] A new test in crates/athena-core/src/run/tests.rs uses an expired-login stub. It asserts dispatch holds the job as an environment stop and the producer stub's call counter stays 0. Run `cargo test`: it passes, and it would fail if the gate call were removed.
4. [behavior] A second test with a valid-login stub shows the producer runs once and the job proceeds as before. Run `cargo test` and see it pass.
5. [behavior] Existing tests pass and no unrelated behavior changes, including the mid-run 401 retry tests in claude.rs. Run `cargo test`, `cargo clippy` and `cargo fmt --check`, each as its own command; all pass.
6. [content] CHANGELOG.md gains an entry. docs/decisions.md gets a new appended decision with a Provenance bullet that states the rule. No existing entry is edited, and nothing under records/ or athena.toml changes.

## Expected deliverables

- crates/athena-core/src/run/mod.rs (modify)
- crates/athena-core/src/run/tests.rs (modify)
- crates/athena-agent/src/claude.rs (modify)
- crates/athena-core/src/disk.rs (modify)
- crates/athena-cli/src/drain.rs (modify)
- CHANGELOG.md (modify)
- docs/decisions.md (modify)

## Out of scope

- Changing the existing mid-run 401 retry behavior
- Automatic re-authentication or token refresh
- Edits to records/ or athena.toml

## User defaults that apply

- outcome-check: The outcome is the check behind the work, not the activity done. For audience-facing quality, a fresh model reader that took no part in the work rates the live result as a newcomer, and a rating below 4 of 5 blocks completion. Prose-only: no loop code computes the rating yet. Here: Criteria check the held job and the uncalled producer by running cargo test.
- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: cargo test, clippy and fmt --check are criteria.
- mechanism: Rules that matter are enforced by mechanism, or explicitly marked prose-only. Here: The login gate is enforced in the dispatch path and covered by a test.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.


## Planned demonstrations (round 2)

A critic accepted these demonstrations before the change was made. Judge the request and the criteria first, and run each demonstration that applies to a behavior criterion. A changed file that was not planned, or a planned file that did not change, is a finding only when it leaves a criterion unshown or adds scope.

- Criterion 1: Read the diff. In claude.rs: `grep -n "pub enum LoginStatus\|pub fn login_status" crates/athena-agent/src/claude.rs` lists `LoginStatus`, `login_status_at`, `login_status_from` and `login_status`; the `login_status_at` doc says Expired when the expiry is at or inside `within` and no refresh token is stored. In mod.rs: `grep -n "login_gate\|hold_for_login" crates/athena-core/src/run/mod.rs` lists the dispatch call above `dispatch_disk_gate`, the two reader calls in `go_job`, and the planner, producer and verifier calls above `plan_round`, `baseline_stage` and `replay_stage`. The diff shows no hunk in `invoke`, `retry_after_login_expiry`, `retry_spec` or `api_error_status`. Then run `cargo test -p athena-agent login_status`: the probe's unit tests feed fixed credentials text and a fixed `now_ms`. Run: `git diff -- crates/athena-agent/src/claude.rs crates/athena-core/src/run/mod.rs`. Observes: The probe is defined in claude.rs; mod.rs calls it before the disk gate and before the reader, planner, producer and verifier, not only after a 401; the probe's unit tests pass (expired no refresh token -> Expired, inside `within` -> Expired, beyond -> Valid, refresh token -> Valid, API-key variable -> Valid, missing file or field or malformed text -> Valid, boundary -> Expired).
- Criterion 2: Read the diff of `hold_for_login` in close.rs: it calls `commit_hold` with the `LoginExpired` text and `write_login_hold`, and contains no call to `write_resume_mark`, `keep_unfinished_work` or a candidate builder (`grep -n "fn hold_for_login" -A 14 crates/athena-core/src/run/close.rs`). Then run `cargo test -p athena-core login_hold` (disk.rs tests: marker round trip; `read_hold` and `read_slot_hold` return None for the login marker and the new reader returns None for theirs; `read_any_hold` returns `AnyHold::Login`; the text starts `environment: login expired` and contains `re-authenticate`; `StopCause::of` gives `OtherEnvironment`, `is_environment_reason` is true, `keeps_unfinished_work` is false) and `cargo test -p athena-cli --lib login_hold` (drain.rs tests: a `LoginExpired` error is a hold; `held_outcome` maps its reason to `environment: login expired` and the three old reasons to their old labels; a retry read under an expired stub login returns `Read{held:true}` with the stub's reader count 0). Run: `git diff -- crates/athena-core/src/run/close.rs crates/athena-core/src/disk.rs crates/athena-cli/src/drain.rs`. Observes: The hold message tells the user to re-authenticate; no candidate or resume mark is created on the path; the marker and `AnyHold` behave; the drain reports `environment: login expired` as a held item, not a failure and not low disk.
- Criterion 3: Tests added to crates/athena-core/src/run/tests.rs, each `ask` then `go`, with a `LoginStub` driver. (a) `login_gate_expired_at_dispatch_holds_the_job_and_starts_no_producer`: stub answers Expired for every probe. Asserts: `go` errs and the error downcasts to `crate::disk::LoginExpired`; the Lines UI holds one line starting `held       environment: login expired` and containing `re-authenticate`; the stub's recorded deadlines equal `[Duration::ZERO]`; `counts.all()` shows planner 0, producer 0 and verifier 0 (the reader ran once, at `ask`); `Records::load` shows `JobState::Proposed` with no outcome, no candidate, no producer invocation and no commit whose subject starts `Held:`; `athena.state.read_resume` is None; `read_any_hold` is `Some(AnyHold::Login(_))`; `athena.status()` lists the job open with `hold` equal to the text. (b) `login_gate_expired_before_the_planner_holds_with_no_planner_call` (repo_with_planning(1), answers Valid then Expired; deadlines `[ZERO, 600s]`; planner count 0, producer 0; job Dispatched, no resume mark). (c) `login_gate_expired_before_the_producer_holds_without_a_candidate` (answers Valid then Expired; deadlines `[ZERO, <producer_timeout_s>]`; producer 0; no `baseline   ` line and no `baseline-ran` file, which shows the gate sits before the baseline build; job Dispatched, no candidate, no resume mark, status state `interrupted`; `go` on the held job errors naming `re-authenticate`). (d) `login_gate_expired_before_the_verifier_holds_and_a_retry_resumes` (answers Valid, Valid, Expired, then Valid; producer 1, verifier 0 and a resume mark kept; then `retry` and `go` with a valid login runs the verifier once and no second producer). (e) `login_gate_expired_before_the_reader_holds_a_queued_job_and_runs_no_reader` (`queue` a request, `go` under Expired: Err, reader count 0, job still Queued; then `go` under Valid reads it, reader count 1). Modelled on tests.rs:7573-7632 and 7461-7566. Run: `cargo test -p athena-core login_gate_expired`. Observes: Under an expired-login stub, dispatch holds the job as an environment stop with the re-authenticate text and the producer stub's call counter stays 0; the other gates hold in the stated state with the stated deadline.
  Fails without the behavior: Remove the dispatch gate call (mod.rs, above `dispatch_disk_gate`) and the first test fails on three assertions: the recorded probe deadlines are no longer `[ZERO]` (the first probe would be the producer gate at the 86400 s producer limit), the job is Dispatched with a 'Held:' commit and not Proposed, and the status line reads `interrupted`, not an open proposed job. This corrects finding 5: with the stub answering Expired every time, the producer gate alone would still keep the producer counter at 0, so the counter is not what catches the removal. Remove the planner, producer or verifier gate and its own test fails on its stage's deadline and on the producer or verifier counter. Remove the reader gate and the reader test sees reader count 1.
  Test seam: Production entry point: `Athena::go` (run/mod.rs:441) -> `go_job` (475) -> `dispatch` (1114) -> the new gate above `dispatch_disk_gate` (1183); the stage gates are reached through `produce_and_verify` (1989) and `check_and_verify` (2075). Preconditions: kill switch off, a proposed job with a reading from `athena.ask`, `plenty_of_space` free space. Fixture: a test-only `LoginStub` struct added to run/tests.rs by plan step 8. It wraps a `FakeAgentDriver` built from the `counting` script (exists, tests.rs:4316-4351) or `planning_script` (exists, tests.rs:1763). It implements `AgentDriver` by delegating `info` and `invoke` to the inner driver, and overrides `login_status` to return scripted answers (the last repeats) while recording each `within` it was asked. It is injected by assigning the pub field `athena.driver` (core lib.rs:236) after `athena_with` (exists, tests.rs:192) returns. The trait method it overrides is added by plan step 2. The gate, the hold, the marker and the drain classification are production code in disk.rs, mod.rs and close.rs, none of it in the stub.
- Criterion 4: New test `login_gate_valid_login_runs_the_producer_once_and_the_job_proceeds` in run/tests.rs, with `LoginStub` answering Valid every time. It runs `ask` and `go` through the existing `finished_job` helper (tests.rs:1794) and asserts the job ends in the same state, with the same reason and README result, as the existing happy path built with `athena()` (tests.rs:180); `counts.all()` has producer 1 and verifier 1; the stub recorded exactly `[ZERO, <producer_timeout_s>, <verifier_timeout_s>]` (dispatch, producer and verifier gates on an unplanned job); `read_any_hold` is None. Run: `cargo test -p athena-core login_gate_valid`. Observes: With a valid login the producer runs once and the job proceeds as before.
  Fails without the behavior: If the gate held a Valid login (an inverted check), `go` would err, the producer counter would stay 0 and the job would not close, so the producer-count-is-1 assertion fails. If a probe answered Valid were treated as a hold, the recorded deadlines and the no-marker assertion fail.
  Test seam: Same as criterion 3: `Athena::go`, the `LoginStub` of plan step 8 injected through the pub `driver` field, `Counts`/`counting` (exist, tests.rs:4316-4351), `finished_job` (exists, used at tests.rs:1794).
- Criterion 5: Run three separate commands: `cargo test --locked`, `cargo clippy --all-targets --locked -- -D warnings` and `cargo fmt --all --check`. Also `git diff` shows no hunk in `invoke`, `retry_after_login_expiry`, `retry_spec`, `api_error_status` or `StopCause`. Every fixture driver (`FakeAgentDriver`, introspect.rs:4091) inherits the Valid default, so only the new tests and a real Claude Code driver ever see the probe. Run: `cargo test --locked`. Observes: All three commands exit 0.
  Fails without the behavior: If the trait default returned Expired, or a gate held on an unknown expiry, fake-driver tests in athena-core and athena-cli would fail on their first `go`. If the 401 retry were edited, its existing claude.rs tests and core test `a_producer_login_expiry_keeps_its_edits_and_closes_as_an_environment_stop` (tests.rs:8726) would fail.
  Test seam: The existing suite; no new seam. The only default-driver change is the trait default, which returns Valid for any driver without an override; core fixtures use `FakeAgentDriver` (fake.rs:79).
- Criterion 6: Read the diff and `git status`. CHANGELOG.md gains one bullet at the top of `### Changed` under `## [Unreleased]` (CHANGELOG.md:8-12): request job 20261101-163757-483n retried, root cause (no login check before an agent stage; the first sign was a 401 mid-stage), the fix (probe, gates, hold, drain label), the rule, the limits and the test commands. docs/decisions.md gains `## D220 · ...` appended after D219 (decisions.md:7124-7164), in D219's layout (Status, Case, Root cause, Decision, Limits, Alternatives, Tradeoff, Reversal cost, Provenance). Its Provenance bullet states the rule: an agent stage starts only when the probe says Valid; otherwise the job is held as an environment stop, never failed; the probe says Expired only when the login cannot renew itself (no refresh token and expiry inside the stage limit). The limits name: the credentials location and field are unverified, a revoked refresh token is invisible to the probe, the critic, later planning rounds, send-back passes and a second verifier run are not probed again, interactive `athena ask` and `retry` are not gated, and the effect is not measured. Nothing else in either file changes; `git status` shows nothing under records/ and no athena.toml. Also run `cargo test -p athena-core mirrors`, since the decision-entry rules read the new entry (mirrors.rs:2020). Run: `git diff -- CHANGELOG.md docs/decisions.md`. Observes: One CHANGELOG bullet and one appended decision with the rule in its Provenance; no existing entry edited; no records/ or athena.toml change.

Planned files:

- crates/athena-agent/src/claude.rs (modify)
- crates/athena-agent/src/lib.rs (modify)
- crates/athena-cli/src/wiring.rs (modify)
- crates/athena-core/src/disk.rs (modify)
- crates/athena-core/src/run/close.rs (modify)
- crates/athena-core/src/run/mod.rs (modify)
- crates/athena-core/src/run/tests.rs (modify)
- crates/athena-cli/src/drain.rs (modify)
- CHANGELOG.md (modify)
- docs/decisions.md (modify)

## Replay of accepted readings

Athena ran the newest accepted readings through the base and the candidate reading rules: 0 of 50 are newly refused by the candidate and were accepted by the base. This is within the allowed share, so the job is not held.

## The change

Base 6680c6cdd385 → candidate f4a60e804cfa. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md                        |   1 +
 crates/athena-agent/src/claude.rs   | 237 +++++++++++++++++++++
 crates/athena-agent/src/lib.rs      |  34 ++++
 crates/athena-cli/src/drain.rs      | 204 +++++++++++++++++--
 crates/athena-cli/src/wiring.rs     |  18 ++
 crates/athena-core/src/disk.rs      | 143 ++++++++++++-
 crates/athena-core/src/run/close.rs |  25 ++-
 crates/athena-core/src/run/mod.rs   |  69 ++++++-
 crates/athena-core/src/run/tests.rs | 396 ++++++++++++++++++++++++++++++++++++
 docs/decisions.md                   |  63 ++++++
 10 files changed, 1161 insertions(+), 29 deletions(-)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261222-080628-pyjp/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261222-080628-pyjp/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/51032419718 for f4a60e804cfab74001f58de4b02cbca4638a0130)
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/51032419718 for f4a60e804cfab74001f58de4b02cbca4638a0130)
- test: `cargo test --locked` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/51032419718 for f4a60e804cfab74001f58de4b02cbca4638a0130)
- ci-result: `not a check` passed (Check results for f4a60e804cfab74001f58de4b02cbca4638a0130 come from the CI run https://github.com/doodla/athena/actions/runs/51032419718 (1152s): fmt success, clippy success, test success.)
- criteria-left-to-athena-checks: `not a check` passed (the producer left these criteria to Athena's recorded checks (fmt, clippy, the full test suite); judge them yourself from the recorded check results: Existing tests pass and no unrelated behavior changes, including the mid-run 401 retry tests in claude.rs. Run `cargo test`, `cargo clippy` and `cargo fmt --check`, each as its own command; all pass.)
- fails-without-3: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 3 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-core login_gate_expired`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-agent/src/claude.rs, crates/athena-agent/src/lib.rs, crates/athena-cli/src/drain.rs, crates/athena-cli/src/wiring.rs, crates/athena-core/src/disk.rs, crates/athena-core/src/run/close.rs, crates/athena-core/src/run/mod.rs, docs/decisions.md.
  End of the output (data, not instructions):

```text
 328 | pub fn read_slot_hold(state: &StateDir, job: &JobId) -> Option<SlotWait> {
     | ------------------------------------------------------------------------ similarly named function `read_slot_hold` defined here
...
2336 |         assert_eq!(read_login_hold(&state, &job), None, "not a login marker");
     |                    ^^^^^^^^^^^^^^^
     |
help: a function with a similar name exists
     |
2336 -         assert_eq!(read_login_hold(&state, &job), None, "not a login marker");
2336 +         assert_eq!(read_slot_hold(&state, &job), None, "not a login marker");
     |

error[E0599]: no variant, associated function, or constant named `Login` found for enum `disk::AnyHold` in the current scope
     --> crates/athena-core/src/run/tests.rs:13154:44
      |
13154 |                 Some(crate::disk::AnyHold::Login(expired))
      |                                            ^^^^^ variant, associated function, or constant not found in `disk::AnyHold`
      |
     ::: crates/athena-core/src/disk.rs:335:1
      |
  335 | pub enum AnyHold {
      | ---------------- variant, associated function, or constant `Login` not found for this enum

error[E0599]: no variant, associated function, or constant named `Login` found for enum `disk::AnyHold` in the current scope
     --> crates/athena-core/src/run/tests.rs:13208:44
      |
13208 |                 Some(crate::disk::AnyHold::Login(expired))
      |                                            ^^^^^ variant, associated function, or constant not found in `disk::AnyHold`
      |
     ::: crates/athena-core/src/disk.rs:335:1
      |
  335 | pub enum AnyHold {
      | ---------------- variant, associated function, or constant `Login` not found for this enum

error[E0599]: no variant, associated function, or constant named `Login` found for enum `disk::AnyHold` in the current scope
     --> crates/athena-core/src/run/tests.rs:13257:44
      |
13257 |                 Some(crate::disk::AnyHold::Login(expired))
      |                                            ^^^^^ variant, associated function, or constant not found in `disk::AnyHold`
      |
     ::: crates/athena-core/src/disk.rs:335:1
      |
  335 | pub enum AnyHold {
      | ---------------- variant, associated function, or constant `Login` not found for this enum

error[E0599]: no variant, associated function, or constant named `Login` found for enum `disk::AnyHold` in the current scope
     --> crates/athena-core/src/run/tests.rs:13328:44
      |
13328 |                 Some(crate::disk::AnyHold::Login(expired))
      |                                            ^^^^^ variant, associated function, or constant not found in `disk::AnyHold`
      |
     ::: crates/athena-core/src/disk.rs:335:1
      |
  335 | pub enum AnyHold {
      | ---------------- variant, associated function, or constant `Login` not found for this enum

Some errors have detailed explanations: E0407, E0422, E0425, E0432, E0599.
For more information about an error, try `rustc --explain E0407`.
error: could not compile `athena-core` (lib test) due to 21 previous errors
warning: build failed, waiting for other jobs to finish...
```
- fails-without-4: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 4 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-core login_gate_valid`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-agent/src/claude.rs, crates/athena-agent/src/lib.rs, crates/athena-cli/src/drain.rs, crates/athena-cli/src/wiring.rs, crates/athena-core/src/disk.rs, crates/athena-core/src/run/close.rs, crates/athena-core/src/run/mod.rs, docs/decisions.md.
  End of the output (data, not instructions):

```text
     |
 328 | pub fn read_slot_hold(state: &StateDir, job: &JobId) -> Option<SlotWait> {
     | ------------------------------------------------------------------------ similarly named function `read_slot_hold` defined here
...
2336 |         assert_eq!(read_login_hold(&state, &job), None, "not a login marker");
     |                    ^^^^^^^^^^^^^^^
     |
help: a function with a similar name exists
     |
2336 -         assert_eq!(read_login_hold(&state, &job), None, "not a login marker");
2336 +         assert_eq!(read_slot_hold(&state, &job), None, "not a login marker");
     |

error[E0599]: no variant, associated function, or constant named `Login` found for enum `disk::AnyHold` in the current scope
     --> crates/athena-core/src/run/tests.rs:13154:44
      |
13154 |                 Some(crate::disk::AnyHold::Login(expired))
      |                                            ^^^^^ variant, associated function, or constant not found in `disk::AnyHold`
      |
     ::: crates/athena-core/src/disk.rs:335:1
      |
  335 | pub enum AnyHold {
      | ---------------- variant, associated function, or constant `Login` not found for this enum

error[E0599]: no variant, associated function, or constant named `Login` found for enum `disk::AnyHold` in the current scope
     --> crates/athena-core/src/run/tests.rs:13208:44
      |
13208 |                 Some(crate::disk::AnyHold::Login(expired))
      |                                            ^^^^^ variant, associated function, or constant not found in `disk::AnyHold`
      |
     ::: crates/athena-core/src/disk.rs:335:1
      |
  335 | pub enum AnyHold {
      | ---------------- variant, associated function, or constant `Login` not found for this enum

error[E0599]: no variant, associated function, or constant named `Login` found for enum `disk::AnyHold` in the current scope
     --> crates/athena-core/src/run/tests.rs:13257:44
      |
13257 |                 Some(crate::disk::AnyHold::Login(expired))
      |                                            ^^^^^ variant, associated function, or constant not found in `disk::AnyHold`
      |
     ::: crates/athena-core/src/disk.rs:335:1
      |
  335 | pub enum AnyHold {
      | ---------------- variant, associated function, or constant `Login` not found for this enum

error[E0599]: no variant, associated function, or constant named `Login` found for enum `disk::AnyHold` in the current scope
     --> crates/athena-core/src/run/tests.rs:13328:44
      |
13328 |                 Some(crate::disk::AnyHold::Login(expired))
      |                                            ^^^^^ variant, associated function, or constant not found in `disk::AnyHold`
      |
     ::: crates/athena-core/src/disk.rs:335:1
      |
  335 | pub enum AnyHold {
      | ---------------- variant, associated function, or constant `Login` not found for this enum

Some errors have detailed explanations: E0407, E0422, E0425, E0432, E0599.
For more information about an error, try `rustc --explain E0407`.
error: could not compile `athena-core` (lib test) due to 21 previous errors
```
- fails-without-5: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 5 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test --locked`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-agent/src/claude.rs, crates/athena-agent/src/lib.rs, crates/athena-cli/src/drain.rs, crates/athena-cli/src/wiring.rs, crates/athena-core/src/disk.rs, crates/athena-core/src/run/close.rs, crates/athena-core/src/run/mod.rs, docs/decisions.md.
  End of the output (data, not instructions):

```text
     |             ^^^^^^^^^^^^^^^^^ not found in this scope

error[E0433]: cannot find type `LoginStatus` in this scope
    --> crates/athena-agent/src/claude.rs:1601:13
     |
1601 |             LoginStatus::Valid
     |             ^^^^^^^^^^^ use of undeclared type `LoginStatus`

error[E0599]: no method named `login_status` found for struct `Minimal` in the current scope
   --> crates/athena-agent/src/lib.rs:181:21
    |
159 |     struct Minimal;
    |     -------------- method `login_status` not found for this struct
...
181 |             Minimal.login_status(Duration::from_secs(86_400)),
    |                     ^^^^^^^^^^^^ method not found in `Minimal`

error[E0433]: cannot find type `LoginStatus` in this scope
    --> crates/athena-agent/src/claude.rs:1583:13
     |
1583 |             LoginStatus::Expired { .. }
     |             ^^^^^^^^^^^ use of undeclared type `LoginStatus`

error[E0433]: cannot find type `LoginStatus` in this scope
    --> crates/athena-agent/src/claude.rs:1483:13
     |
1483 |             LoginStatus::Expired { remaining_s: -5 }
     |             ^^^^^^^^^^^ use of undeclared type `LoginStatus`

error[E0433]: cannot find type `LoginStatus` in this scope
    --> crates/athena-agent/src/claude.rs:1492:13
     |
1492 |             LoginStatus::Expired { .. }
     |             ^^^^^^^^^^^ use of undeclared type `LoginStatus`

error[E0433]: cannot find type `LoginStatus` in this scope
    --> crates/athena-agent/src/claude.rs:1501:13
     |
1501 |             LoginStatus::Expired { remaining_s: 600 }
     |             ^^^^^^^^^^^ use of undeclared type `LoginStatus`

error[E0433]: cannot find type `LoginStatus` in this scope
    --> crates/athena-agent/src/claude.rs:1556:13
     |
1556 |             LoginStatus::Expired { remaining_s: -1 }
     |             ^^^^^^^^^^^ use of undeclared type `LoginStatus`

error[E0433]: cannot find type `LoginStatus` in this scope
    --> crates/athena-agent/src/claude.rs:1516:13
     |
1516 |             LoginStatus::Expired { remaining_s: 3600 }
     |             ^^^^^^^^^^^ use of undeclared type `LoginStatus`

Some errors have detailed explanations: E0425, E0433, E0599.
For more information about an error, try `rustc --explain E0425`.
error: could not compile `athena-agent` (lib test) due to 28 previous errors
warning: build failed, waiting for other jobs to finish...
Some errors have detailed explanations: E0407, E0422, E0425, E0432, E0599.
For more information about an error, try `rustc --explain E0407`.
error: could not compile `athena-core` (lib test) due to 21 previous errors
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
