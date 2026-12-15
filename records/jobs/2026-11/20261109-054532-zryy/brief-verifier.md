# Job 20261109-054532-zryy: verify "Refuse hand-run writes to the working copy during landing or rebuild"

## Request (verbatim)

> Guard the shared working copy that drain and landing use against hand-run Athena commands. While a landing or post-landing rebuild holds that copy, any Athena command that would write to it (for example renewing the claim) must refuse with a message naming the running landing, or write outside that copy. Acceptance: (1) a test where a landing is in progress and a claim renewal is attempted shows the renewal refused, or written elsewhere, and the rebuild still finds a clean tree; (2) with no landing in progress the command behaves as before; (3) cargo test, clippy and fmt pass; (4) CHANGELOG.md has an entry.
> 
> Acceptance:
> - The change is made as described: Hand commands change the working copy that drain and landing use; landing or rebuild refuses and the batch stops
> - No unrelated behavior changes; the existing tests pass
> - fmt, clippy and test pass
> 
> Files: CHANGELOG.md

## Reading (accepted by the user)

While a landing or post-landing rebuild holds the shared working copy, any hand-run Athena command that would write to it must refuse with a message naming the running landing (or write elsewhere). Without a landing the command behaves as before. Audience: the operator running Athena by hand beside a drain, and the landing/rebuild that must find a clean tree.

Assumptions:
- Code survey: read crates/athena-core/src/state.rs (StateDir::lock_repository, repository.lock, try_lock_job, job_lock_held), crates/athena-core/src/run/mod.rs (tip_after_rebuild holds the lock only for a read; landing rebuild is resync_onto_merge), crates/athena-core/src/run/close.rs, crates/athena-core/src/land.rs and crates/athena-cli/src/drain.rs. A grep for 'renew' in crates/ and xtask/ found no function named claim renewal, so the producer must first find which hand-run command writes into the working copy (the request's 'renewing the claim' is taken as an example of such a command) and read its entry point before changing it.
- Design assumption: the existing repository lock is held only briefly by some paths. The producer should add a durable 'landing in progress' marker or probe (for example a landing lock probed like job_lock_held, which names the job), set for the whole landing and rebuild. Write commands check it at the start, before any write. When it is set they refuse naming the job, and they never wait on the lock. This is a new refusal rule on hand commands only; drain and landing paths themselves must not be refused by their own marker.
- Existing code: extend crates/athena-core/src/state.rs lock helpers and the call sites in crates/athena-core/src/run/ and crates/athena-cli/src/; do not add a parallel locking mechanism.
- Anything not hand-run (drain, landing, rebuild) is unaffected. Refusal is chosen over writing elsewhere because it is simpler and keeps the tree clean.
- No new refusal of job readings is introduced; this refuses commands, not readings, so no replay refusal-rate figure applies.
- Environment: none; local files and git only, no CI, push or records-branch reach.

## Acceptance criteria

1. [behavior] A new test starts a landing or rebuild (marker held), attempts the hand-run write command (claim renewal or the nearest equivalent), and asserts it returns an error whose message names the running landing's job. It also asserts git status of the working copy is clean afterwards and that the rebuild still finds a clean tree. Run: cargo test, naming the new test.
2. [behavior] A new test runs the same command with no landing in progress and asserts the same result as before the change (it writes and succeeds). Run: cargo test.
3. [behavior] The new refusal test fails if the guard is removed: the guard check is the only thing separating the refused case from the allowed case, and the two tests differ only in the marker. Check by reading the tests in the diff.
4. [behavior] The existing tests, including crates/athena-cli/tests/drain.rs and the landing tests in crates/athena-core/src/land.rs, still pass. Run: cargo test.
5. [behavior] cargo clippy and cargo fmt --check pass on the final tree.
6. [content] CHANGELOG.md has a new entry that describes the guard: hand-run commands that write to the shared working copy refuse while a landing or rebuild holds it.
7. [content] The diff changes only the lock/marker code in crates/athena-core/src/state.rs, the landing and rebuild call sites, the guarded command(s), their tests, and CHANGELOG.md. It changes no governance files (athena.toml, defaults.toml, workflows).

## Expected deliverables

- CHANGELOG.md (modify)
- crates/athena-core/src/state.rs (modify)
- crates/athena-core/src/run/mod.rs (modify)
- crates/athena-core/src/run/close.rs (modify)
- crates/athena-core/src/land.rs (modify)
- crates/athena-cli/src/main.rs (modify)
- crates/athena-cli/tests/lifecycle.rs (modify)
- crates/athena-core/src/run/tests.rs (modify)

## Out of scope

- Changing how drain schedules jobs or how landing decides to land
- Changing the existing repository lock's behavior for other callers
- Edits to records/ or docs/decisions.md
- Governance files such as athena.toml and defaults.toml

## User defaults that apply

- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: New tests in the crate that owns the guard; cargo test, clippy and fmt must pass.
- mechanism: Rules that matter are enforced by mechanism, or explicitly marked prose-only. Here: The guard is enforced by a lock/marker check in code, not by prose.
- behavior-evidence: Acceptance criteria must check the requested behavior happening, not that types, files or wiring exist. A protection or denial test first shows the action succeeds without the protection, as the same user and in the same environment the real component runs as (root), then shows the action is refused. It fails, not skips or passes silently, if the environment cannot enforce the protection; a file mode that root bypasses is not proof. Worked examples are in docs/design/defaults-loop.md section 3.7. Here: The criteria check a refused renewal with a clean tree, plus unchanged behavior with no landing.
- strangers: Code, commits, docs, and records are written for an outside reader. Here: Refusal message and CHANGELOG entry written for an outside reader.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.


## Planned demonstrations (round 2)

A critic accepted these demonstrations before the change was made. Judge the request and the criteria first, and run each demonstration that applies to a behavior criterion. A changed file that was not planned, or a planned file that did not change, is a finding only when it leaves a criterion unshown or adds scope.

- Criterion 1: Three binary-level tests in crates/athena-cli/tests/lifecycle.rs, each on a real landing section, plus section tests in athena-core. (i) `a_hand_command_is_refused_while_a_landing_holds_the_working_copy`: `Fixture::new()`; the in-process `athena.state` is replaced by `StateDir::new(fx.state.path().join(repo_state_dir(&fx.root().join(".git")).file_name().unwrap())).with_free_space(plenty_of_space)`, so it is the directory the spawned binary uses (the binary.rs:283-290 pattern). `ask`, then `go` (production `Athena::go` -> `land_or_block`) with a test `Ui`. On the first line starting `landed` (close.rs:420, emitted while `land_or_block` holds the marker and the repository lock) the `Ui` records `fx.head()`, then spawns in turn `athena focus "mid landing"`, `athena ask --later "queued mid landing"`, `athena start` and `athena go 20990101-000000-zzzz`, each with `CARGO_BIN_EXE_athena`, `current_dir(fx.root())`, `ATHENA_STATE_DIR=fx.state.path()`, `ATHENA_NESTED` and `ATHENA_SCRATCH_DIR` removed (as status_bin, lifecycle.rs:2787-2795). It records each child's `{code, stderr, timed_out}`, then the head and `git status --porcelain`. After `go` returns the test asserts: every child `!timed_out`, exit code 1, stderr naming the landing job and `nothing was written`; head unchanged; porcelain empty in the hook and after; `go` returned `Landed`; the marker probe is `None`; then `athena focus "after"` through the binary succeeds and commits focus-1. (ii) `a_hand_command_is_refused_while_a_retried_landing_holds_the_working_copy`: the blocked-job setup of lifecycle.rs:1733-1761, with the hook on the second `go` (the `landed` line at close.rs:568, inside `retry_landing`). (iii) `a_hand_command_is_refused_while_the_landing_rebuild_holds_the_working_copy` (answers finding 5): `Fixture::new()`; `landed` is a hand commit of a README change (`commit_by_hand`); `merged` is `git commit-tree <landed tree> -p <base>` (the host's squash, as gh/after_merge_tests.rs:70-84 does). With `head == landed`, `resync_tip` returns `Some` (land.rs:254-257, and `replay` returns `onto` when there is nothing to carry, athena-git lib.rs:925), `reset_keep` succeeds and the line at land.rs:355 fires with both guards held. The `Ui` hook on that line spawns the same four children. The test asserts the children are refused with stderr naming `landing rebuild` and both 12-character commit ids, the branch ends on `merged`, porcelain is empty, and the marker is free after. Section tests in athena-core: state.rs `working_copy_marker_*`; run/tests.rs `landing_holds_the_working_copy_while_it_lands`; land.rs `resync_holds_the_working_copy_while_it_rebuilds`. Run: `cargo test -p athena-cli --test lifecycle a_hand_command_is_refused_while`. Observes: Inside a real landing (go, retried go) and inside a real rebuild, each spawned hand command exits 1 at once with a message naming the landing, nothing is committed, the working copy stays clean, the landing ends `Landed` (or the branch ends on the merged commit), and the same command works after the section.
  Fails without the behavior: With the call removed from `run` (main.rs), `focus` and `ask --later` block on `repository.lock` until the 20 s deadline, so `timed_out` is true and the test fails; `start` exits 0 and `go <unknown>` errors without naming the landing, so the exit-code and stderr assertions fail. With the marker removed from `land_or_block`, `retry_landing` or `resync_onto_merge`, the probe is `None` inside the section, the child is not refused, and the matching test and the section test fail. The clean-tree and head checks are regression guards only and would pass either way.
  Test seam: Production entry points: the `athena` binary's `run` (main.rs:1050) calling `guard_hand_command` -> `refuse_during_landing` -> `StateDir::refuse_if_working_copy_held`; and the marker taken by the production `land_or_block`, `retry_landing` and `resync_onto_merge`. No fake takes the marker. The injected observer is a test `Ui` (trait athena-core lib.rs:181, passed as the `ui` argument of `Athena::go` and `resync_onto_merge`) that spawns the real binary; the state directory is shared as in binary.rs:283-290. Preconditions: a clean fixture repository and `CARGO_BIN_EXE_athena` (used at lifecycle.rs:2788). Exists today: `Fixture`, `Scenario.during_verification`, `finished`, `Lines`, `commit_by_hand` (lifecycle.rs:3644), the `go` flow, `resync_onto_merge`. Added by plan steps 1-3 and 6: the marker API, the guard, the hook `Ui` and the deadline-polling spawn helper.
- Criterion 2: Companion test in lifecycle.rs with the same fixture, shared state directory and spawn helper as criterion 1. Part 1, no marker file: `athena focus "speed first"` and `athena ask --later "queued with no landing"` exit 0; focus-1 (`records/focus/focus-1.json`, as focus.rs:57-72 asserts) and the queued request are committed at HEAD; `git status --porcelain` is empty. Part 2: the test takes the real `StateDir::hold_working_copy("landing of job 20261109-000000-test")` and drops it, leaving a file with stale text; `athena focus "again"` exits 0 and writes focus-2. Part 3: the marker is held again; `athena status` (exempt) exits 0 and `athena focus "x"` exits 1 naming that holder; after the drop `athena focus "x"` exits 0. The existing binary tests that run guarded commands with no marker (focus.rs, binary.rs, reconcile.rs, review.rs, introspection.rs, labeled.rs, drain.rs:8555-8615) run unchanged in `cargo test --locked`. Run: `cargo test -p athena-cli --test lifecycle a_hand_command_writes_as_before_when_no_landing_holds_the_working_copy`. Observes: With no landing, or after the marker is released, each guarded command writes its record and exits 0 as before; an exempt command runs while the marker is held.
  Fails without the behavior: If the guard refused whenever `working-copy.lock` exists (not when its lock is held), part 2 fails. If it refused every command while the marker is held, the `status` check fails. If it refused with no marker, part 1 fails and so do focus.rs and the `hold` tests in drain.rs.
  Test seam: Same production entry points as criterion 1 (`run` -> `guard_hand_command` -> `refuse_if_working_copy_held`). The only difference from criterion 1 is whether the marker is held. In parts 2 and 3 the marker is the real `StateDir::hold_working_copy` taken by the test on the shared directory, not a double. The fixture, binary and `focus` command exist (focus.rs:16-42); the hold API and the helper are added by steps 1 and 6.
- Criterion 3: Read the diff: the refused tests (criterion 1) and the allowed test (criterion 2) use the same fixture, the same shared state directory and the same spawn helper, and `focus` runs in both. They differ only in whether a landing section, or the test's own `hold_working_copy`, holds the marker. In state.rs `refuse_if_working_copy_held` is the only code that turns a held marker into a refusal, and in main.rs the guard is one call at the top of `run`. Then run `cargo test -p athena-core working_copy` (state.rs unit tests `working_copy_marker_is_free_when_nothing_holds_it`, `working_copy_marker_names_the_holder_while_held`, `working_copy_marker_is_free_after_release_and_a_stale_file_is_ignored`, `working_copy_refusal_names_the_holder_and_says_nothing_was_written`; run/tests.rs and land.rs section tests) and `cargo test -p athena-cli working_copy` (the main.rs tests). Run: `git diff -- crates/athena-cli/tests/lifecycle.rs crates/athena-cli/src/main.rs crates/athena-core/src/state.rs`. Observes: The probe gives opposite answers in the two states: `None` when free, after release or for a stale file, `Some(text)` while held. The section tests see `Some(...)` inside each landing section and `None` after it.
  Fails without the behavior: If `refuse_if_working_copy_held` returned Ok while the marker is held, or the call in `run` were removed, the refused tests fail and the allowed test still passes. If a landing section did not take the marker, its section test sees `None` inside the section and fails.
  Test seam: Reads the diff, then runs the production `StateDir` probe tests (state.rs, step 1) and the section tests: run/tests.rs `landing_holds_the_working_copy_while_it_lands` (a test `Ui` whose `line` records `athena.state.working_copy_holder()`, with `go` run on the existing `athena(&repo, &state)` helper, run/tests.rs:180, as at run/tests.rs:8738-8766; it only observes the marker and never takes it) and land.rs `resync_holds_the_working_copy_while_it_rebuilds` (commits built with `crate::code_health::tests::{set_up, land}` as in gh/after_merge_tests.rs:57-95; the `Ui` observes the marker from inside `resync_onto_merge`, calls the production `refuse_if_working_copy_held("focus")`, and the test asserts the error names both commits). Production `land_or_block` and `resync_onto_merge` take the marker (steps 2-3). Fixtures exist; tests added by steps 1-4.
- Criterion 4: Run the whole suite. It includes crates/athena-cli/tests/drain.rs, the landing and resync tests in land.rs, run/tests.rs `tip_after_rebuild_waits_for_the_repository_lock` (8714) and `go_waits_for_the_repository_lock_and_reads_the_tip_after_the_rebuild` (8739), gh/after_merge_tests.rs, crates/athena-cli/tests/trailer_stop.rs (calls `resync_onto_merge`), `local_edits_block_the_landing_and_go_retries_it` (lifecycle.rs:1733), the binary tests that run guarded commands with no marker, and crates/athena-core/tests/refusal_corpus.rs. Run: `cargo test --locked`. Observes: All existing tests pass: the drain and landing paths are not refused by their own marker, guarded commands run when no landing holds the copy, and `go` still waits on the repository lock.
  Fails without the behavior: A guard placed in `Committer`, `go` or the drain would fail run/tests.rs:8714 and 8739 or a parallel drain test. A marker that nested badly with the repository lock would hang the landing tests. A guard that refused with no marker would fail focus.rs and the `hold` tests in drain.rs. A guard that refused a carried-on drain would fail the main.rs test `a_drain_carrying_on_after_its_rebuild_is_not_refused`.
  Test seam: The existing suite is the seam; no new double. Entry points are the unchanged public functions (`Athena::go`, `resync_onto_merge`, the binary commands). Exists today.
- Criterion 5: One demonstration, two runs on the final tree after the last edit: `cargo fmt --all --check`, then `cargo clippy --all-targets --locked -- -D warnings` (the flags of Athena's own clippy check). Run: `cargo fmt --all --check`. Observes: fmt prints nothing and exits 0. clippy exits 0 with no warnings: the exhaustive `Command` match has no `_` arm or unused binding, and the new lock and probe code has no unused import or needless borrow.
  Fails without the behavior: Unformatted new code (the long exhaustive match, the long tests) makes `cargo fmt --all --check` print a diff and exit non-zero. A clippy warning in the new code (unused import, needless borrow, a binding named `_` that drops the guard at once instead of `_hold`) makes the clippy run exit non-zero.
  Test seam: No behavior seam: these are the toolchain checks Athena runs on the result (the check list in the brief). The input is the final working tree; there is no fake. Exists today.
- Criterion 6: Read the diff. One new bullet under `## [Unreleased]` / `### Added` (CHANGELOG.md:8-12), written for an outside reader: the request; the cause (a hand-run command committed to the shared checkout while a landing or the rebuild after a merge used it, and could only wait silently on `repository.lock`, which is free between landing sections); the fix (a `working-copy.lock` marker held by the landing and rebuild sections, and the binary refusing every command that can write at process start with a message that names the landing); which commands are refused and which are exempt, with the drain carrying on after its rebuild; the limits (a command that passes the check just before a landing starts still waits on the repository lock; the drain's `setup.sh` rebuild and `drain-restart`'s rebuild are not covered, and the follow-up is to wrap `RealSteps::rebuild` with `hold_working_copy`; the rebuild after a PR merge names its two commits, not the job; the nested-run copy is not guarded); and the test names. Run: `git diff -- CHANGELOG.md`. Observes: One new entry in Unreleased saying that hand-run commands that write to the shared working copy refuse while a landing or rebuild holds it.
  Fails without the behavior: Without the entry the diff of CHANGELOG.md is empty.
- Criterion 7: Read the file list of the diff. Only these change: CHANGELOG.md, crates/athena-core/src/state.rs, crates/athena-core/src/run/close.rs, crates/athena-core/src/land.rs, crates/athena-core/src/run/tests.rs, crates/athena-cli/src/main.rs, crates/athena-cli/tests/lifecycle.rs. All are listed deliverables. gh/landing.rs, drain.rs, run/mod.rs, athena.toml, defaults.toml, workflows, records/ and docs/decisions.md do not appear. Run: `git diff --stat`. Observes: Only the marker code in state.rs, the landing and rebuild call sites, the guard and its classification in main.rs, their tests and the CHANGELOG change.
  Fails without the behavior: A file outside the list (for example drain.rs or a governance file) would appear in the stat.

Planned files:

- crates/athena-core/src/state.rs (modify)
- crates/athena-core/src/run/close.rs (modify)
- crates/athena-core/src/land.rs (modify)
- crates/athena-core/src/run/tests.rs (modify)
- crates/athena-cli/src/main.rs (modify)
- crates/athena-cli/tests/lifecycle.rs (modify)
- CHANGELOG.md (modify)

## Replay of accepted readings

Athena ran the newest accepted readings through the base and the candidate reading rules: 0 of 50 are newly refused by the candidate and were accepted by the base. This is within the allowed share, so the job is not held.

## The change

Base 5205a73c5aab → candidate 49df660ec0a9. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md                         |   1 +
 crates/athena-cli/src/main.rs        | 207 ++++++++++++++++++++++
 crates/athena-cli/tests/lifecycle.rs | 320 +++++++++++++++++++++++++++++++++++
 crates/athena-core/src/land.rs       |  87 ++++++++++
 crates/athena-core/src/run/close.rs  |   8 +
 crates/athena-core/src/run/tests.rs  |  44 +++++
 crates/athena-core/src/state.rs      | 129 ++++++++++++++
 7 files changed, 796 insertions(+)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261109-054532-zryy/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261109-054532-zryy/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/49586337222 for 49df660ec0a903b3af7388c083516c037db2cbc1)
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/49586337222 for 49df660ec0a903b3af7388c083516c037db2cbc1)
- test: `cargo test --locked` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/49586337222 for 49df660ec0a903b3af7388c083516c037db2cbc1)
- ci-result: `not a check` passed (Check results for 49df660ec0a903b3af7388c083516c037db2cbc1 come from the CI run https://github.com/doodla/athena/actions/runs/49586337222 (1101s): fmt success, clippy success, test success.)
- criteria-left-to-athena-checks: `not a check` passed (the producer left these criteria to Athena's recorded checks (fmt, clippy, the full test suite); judge them yourself from the recorded check results: A new test starts a landing or rebuild (marker held), attempts the hand-run write command (claim renewal or the nearest equivalent), and asserts it returns an error whose message names the running landing's job. It also asserts git status of the working copy is clean afterwards and that the rebuild still finds a clean tree. Run: cargo test, naming the new test.; A new test runs the same command with no landing in progress and asserts the same result as before the change (it writes and succeeds). Run: cargo test.; The existing tests, including crates/athena-cli/tests/drain.rs and the landing tests in crates/athena-core/src/land.rs, still pass. Run: cargo test.; cargo clippy and cargo fmt --check pass on the final tree.)
- fails-without-1: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 1 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-cli --test lifecycle a_hand_command_is_refused_while`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/main.rs, crates/athena-core/src/land.rs, crates/athena-core/src/run/close.rs, crates/athena-core/src/state.rs.
  End of the output (data, not instructions):

```text
   Compiling athena-data v0.1.0 (<job>/revert/crates/athena-data)
   Compiling athena-git v0.1.0 (<job>/revert/crates/athena-git)
   Compiling athena-testkit v0.1.0 (<job>/revert/crates/athena-testkit)
   Compiling athena-score v0.1.0 (<job>/revert/crates/athena-score)
   Compiling athena-agent v0.1.0 (<job>/revert/crates/athena-agent)
   Compiling athena-context v0.1.0 (<job>/revert/crates/athena-context)
   Compiling athena-gate v0.1.0 (<job>/revert/crates/athena-gate)
   Compiling athena-core v0.1.0 (<job>/revert/crates/athena-core)
   Compiling athena-cap-change v0.1.0 (<job>/revert/crates/athena-cap-change)
   Compiling athena-cap-study v0.1.0 (<job>/revert/crates/athena-cap-study)
   Compiling athena-cli v0.1.0 (<job>/revert/crates/athena-cli)
error[E0599]: no method named `working_copy_holder` found for struct `StateDir` in the current scope
    --> crates/athena-cli/tests/lifecycle.rs:4525:29
     |
4525 |     assert_eq!(athena.state.working_copy_holder(), None);
     |                             ^^^^^^^^^^^^^^^^^^^ method not found in `StateDir`

error[E0599]: no method named `working_copy_holder` found for struct `StateDir` in the current scope
    --> crates/athena-cli/tests/lifecycle.rs:4567:29
     |
4567 |     assert_eq!(athena.state.working_copy_holder(), None);
     |                             ^^^^^^^^^^^^^^^^^^^ method not found in `StateDir`

error[E0599]: no method named `working_copy_holder` found for struct `StateDir` in the current scope
    --> crates/athena-cli/tests/lifecycle.rs:4606:29
     |
4606 |     assert_eq!(athena.state.working_copy_holder(), None);
     |                             ^^^^^^^^^^^^^^^^^^^ method not found in `StateDir`

error[E0599]: no method named `hold_working_copy` found for struct `StateDir` in the current scope
    --> crates/athena-cli/tests/lifecycle.rs:4627:14
     |
4626 | /         state
4627 | |             .hold_working_copy("landing of job 20261109-000000-test")
     | |             -^^^^^^^^^^^^^^^^^ method not found in `StateDir`
     | |_____________|
     |

error[E0599]: no method named `hold_working_copy` found for struct `StateDir` in the current scope
    --> crates/athena-cli/tests/lifecycle.rs:4638:10
     |
4637 |       let held = state
     |  ________________-
4638 | |         .hold_working_copy("landing of job 20261109-000000-test")
     | |         -^^^^^^^^^^^^^^^^^ method not found in `StateDir`
     | |_________|
     |

For more information about this error, try `rustc --explain E0599`.
error: could not compile `athena-cli` (test "lifecycle") due to 5 previous errors
warning: build failed, waiting for other jobs to finish...
```
- fails-without-2: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 2 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-cli --test lifecycle a_hand_command_writes_as_before_when_no_landing_holds_the_working_copy`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/main.rs, crates/athena-core/src/land.rs, crates/athena-core/src/run/close.rs, crates/athena-core/src/state.rs.
  End of the output (data, not instructions):

```text
   Compiling athena-cli v0.1.0 (<job>/revert/crates/athena-cli)
error[E0599]: no method named `working_copy_holder` found for struct `StateDir` in the current scope
    --> crates/athena-cli/tests/lifecycle.rs:4525:29
     |
4525 |     assert_eq!(athena.state.working_copy_holder(), None);
     |                             ^^^^^^^^^^^^^^^^^^^ method not found in `StateDir`

error[E0599]: no method named `working_copy_holder` found for struct `StateDir` in the current scope
    --> crates/athena-cli/tests/lifecycle.rs:4567:29
     |
4567 |     assert_eq!(athena.state.working_copy_holder(), None);
     |                             ^^^^^^^^^^^^^^^^^^^ method not found in `StateDir`

error[E0599]: no method named `working_copy_holder` found for struct `StateDir` in the current scope
    --> crates/athena-cli/tests/lifecycle.rs:4606:29
     |
4606 |     assert_eq!(athena.state.working_copy_holder(), None);
     |                             ^^^^^^^^^^^^^^^^^^^ method not found in `StateDir`

error[E0599]: no method named `hold_working_copy` found for struct `StateDir` in the current scope
    --> crates/athena-cli/tests/lifecycle.rs:4627:14
     |
4626 | /         state
4627 | |             .hold_working_copy("landing of job 20261109-000000-test")
     | |             -^^^^^^^^^^^^^^^^^ method not found in `StateDir`
     | |_____________|
     |

error[E0599]: no method named `hold_working_copy` found for struct `StateDir` in the current scope
    --> crates/athena-cli/tests/lifecycle.rs:4638:10
     |
4637 |       let held = state
     |  ________________-
4638 | |         .hold_working_copy("landing of job 20261109-000000-test")
     | |         -^^^^^^^^^^^^^^^^^ method not found in `StateDir`
     | |_________|
     |

For more information about this error, try `rustc --explain E0599`.
error: could not compile `athena-cli` (test "lifecycle") due to 5 previous errors
```
- fails-without-3: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 3 (`git diff -- crates/athena-cli/tests/lifecycle.rs crates/athena-cli/src/main.rs crates/athena-core/src/state.rs`). Result: not run: not a plain cargo test command.
- fails-without-4: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 4 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test --locked`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/main.rs, crates/athena-core/src/land.rs, crates/athena-core/src/run/close.rs, crates/athena-core/src/state.rs.
  End of the output (data, not instructions):

```text
     | |             -^^^^^^^^^^^^^^^^^ method not found in `StateDir`
     | |_____________|
     |

error[E0425]: cannot find function `refuse_during_landing` in this scope
    --> crates/athena-cli/src/main.rs:1878:21
     |
1878 |         let error = refuse_during_landing(&focus, &state)
     |                     ^^^^^^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `refuse_during_landing` in this scope
    --> crates/athena-cli/src/main.rs:1886:9
     |
1886 |         refuse_during_landing(&status, &state).unwrap();
     |         ^^^^^^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `refuse_during_landing` in this scope
    --> crates/athena-cli/src/main.rs:1888:9
     |
1888 |         refuse_during_landing(&focus, &state).unwrap();
     |         ^^^^^^^^^^^^^^^^^^^^^ not found in this scope

error[E0599]: no method named `hold_working_copy` found for struct `StateDir` in the current scope
    --> crates/athena-cli/src/main.rs:1900:14
     |
1899 |           let _held = state
     |  _____________________-
1900 | |             .hold_working_copy("landing of job 20261109-000000-test")
     | |             -^^^^^^^^^^^^^^^^^ method not found in `StateDir`
     | |_____________|
     |

error[E0425]: cannot find function `refuse_during_landing` in this scope
    --> crates/athena-cli/src/main.rs:1903:21
     |
1903 |         let error = refuse_during_landing(&drain_command, &state)
     |                     ^^^^^^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `refuse_during_landing` in this scope
    --> crates/athena-cli/src/main.rs:1917:17
     |
1917 |         assert!(refuse_during_landing(&drain_command, &state).is_err());
     |                 ^^^^^^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `refuse_during_landing` in this scope
    --> crates/athena-cli/src/main.rs:1920:9
     |
1920 |         refuse_during_landing(&drain_command, &state).unwrap();
     |         ^^^^^^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `refuse_during_landing` in this scope
    --> crates/athena-cli/src/main.rs:1925:17
     |
1925 |         assert!(refuse_during_landing(&focus, &state).is_err());
     |                 ^^^^^^^^^^^^^^^^^^^^^ not found in this scope

Some errors have detailed explanations: E0425, E0599.
For more information about an error, try `rustc --explain E0425`.
error: could not compile `athena-cli` (bin "athena" test) due to 11 previous errors
warning: build failed, waiting for other jobs to finish...
```
- fails-without-5: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 5 (`cargo fmt --all --check`). Result: not run: not a plain cargo test command.
- fails-without-6: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 6 (`git diff -- CHANGELOG.md`). Result: not run: not a plain cargo test command.
- fails-without-7: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 7 (`git diff --stat`). Result: not run: not a plain cargo test command.

## Commands Bash may run

- cargo build | check | test | clippy | fmt | run | metadata | tree
- git status | diff | log | show
- ls (paths inside your working directory)

## Verdict

End with the verdict as your structured output: one criteria entry per acceptance criterion, in order.
