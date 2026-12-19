# Job 20261219-053402-nw76: verify "Rebuild after every self-code landing so the drain never restarts stale"

## Request (verbatim)

> The queue ended itself with $50.94 of its budget left. After a job landed that changed Athena's own code (Build Hades cut 1, 19 December around 9:15pm Pacific), the queue said it was continuing with the new build, but the installed build was from before that landing. Its own start check then refused with 'stale build: run ./setup.sh', and the run exited with code 1. Earlier in the same run, after a different landing, it did rebuild. Make the queue rebuild after every landing that changes its own code before it continues, so it never stops itself on a stale build.

## Reading (accepted by the user)

The drain restarted onto an installed binary older than the landed code, and its own start check then refused with "stale build". I read it as: check the installed build against the landed head before every continue or restart, rebuild when it is behind, and fix the landing path that skipped the rebuild. The audience is Sri, who runs long unattended queues.

Assumptions:
- Goal and audience: Sri's unattended queue (`athena drain`) must never end on 'stale build: run ./setup.sh' after a landing that changed Athena's own code. The queue itself, and the verifier who runs cargo test, are the judges.
- Code survey: I read crates/athena-cli/src/drain.rs and crates/athena-core/src/status.rs. In drain.rs, `Worker::land` (about line 2137) sets `rebuild_due |= touches_build(&changed)`. `rebuild_if_due` (about 3206) runs `Steps::rebuild`, which runs setup.sh. It is called only from `finish` on `ItemEnd::Landed` (about 3235). The pass report turns a stored `Stop::Rebuilt` into a `Restart` (about 3872). `follow_restart` (about 3944) prints 'continuing with the new build' and re-execs. `refuse_start` (about 4663) and `stale_build_line` in status.rs refuse a start whose installed build is behind HEAD for BUILD_PATHS. The existing `Lifecycle::installed_stale` and `RealLifecycle` read the installed binary's `--version` commit. I did not find the exact path that skipped the rebuild, so the producer must reproduce it first.
- Root-cause reading: the rebuild is driven by a per-landing flag (`rebuild_due`) and only at `finish`. Nothing compares the installed build with the landed head before the re-exec. The fix is a direct check at the point of continuing: before `follow_restart` re-execs, and before a pass ends, compare the installed build with HEAD (`stale_build_line`). If it is behind, rebuild first, retry a bounded number of times, and on repeated failure stop with the existing `Stop::RebuildFailed` and its build output, not a stale restart. Per thrash-stop, one retry at most. The producer should also fix any landing path found to skip the flag, such as a sweep landing or a landing whose `changed` list misses build paths.
- Existing code: extend `drain::rebuild_if_due`, `follow_restart`, `Steps::rebuild`, `Lifecycle::installed_stale` and `athena_core::status::{BUILD_PATHS, touches_build, stale_build_line}`. Do not add a parallel staleness rule.
- Field meaning: `Stop::Rebuilt`, `Stop::RebuildFailed`, and `Report::restart` are reused with their documented meanings in drain.rs: a rebuild installed a new build and the run carries on, or the rebuild failed and the run ends with the build output. No new record or config key is added.
- Environment: none. No CI, push or PR is touched. The tests use the stub `Steps` in crates/athena-cli/tests/drain.rs and the unit tests in drain.rs. No records are added, so the records allow-list is unaffected.
- This is a bug fix that makes the drain refuse fewer runs, not more. The start check itself is unchanged, so no refusal-rate criterion applies.
- Defaults applied: tested (cargo test, clippy and fmt pass), outcome-check, and the changelog entry. The change is recorded in a new appended docs/decisions.md decision with a Provenance bullet.

## Acceptance criteria

1. [behavior] A new test in crates/athena-cli/tests/drain.rs scripts a drain in which a landing changes a path under crates/ and the installed build is still behind HEAD when the pass ends in `Stop::Rebuilt`. The scripted rebuild runs before the restart, and the restarted run never meets the stale-build refusal. It fails on the old code. Run `cargo test -p athena-cli --test drain`.
2. [behavior] A new test covers a run with several landings in one pass: one code landing, then another code landing after the first rebuild. The run rebuilds again, so the build installed at restart matches the last landed head. Also covered: a sweep landing of an unmerged job that changes BUILD_PATHS. Run `cargo test -p athena-cli --test drain`.
3. [behavior] A test shows that when the rebuild still leaves the installed build stale, or fails, the run ends with `Stop::RebuildFailed` and the build output and does not re-exec. The rebuild is tried at most twice. Run `cargo test -p athena-cli`.
4. [content] In crates/athena-cli/src/drain.rs the staleness check before a restart reuses `Steps`/`Lifecycle` and `athena_core::status::stale_build_line`. A Grep shows no second copy of the BUILD_PATHS list or of the stale-build text.
5. [content] A new decision is appended to docs/decisions.md with a Provenance bullet, and CHANGELOG.md has an entry. The existing entries are untouched. The module doc in drain.rs (the 'Athena rebuilds itself after landing its own code' bullet) states the new guarantee.
6. [behavior] `cargo fmt --check`, `cargo clippy` and `cargo test` pass on the final tree, as Athena's recorded checks on the same candidate show.

## Expected deliverables

- crates/athena-cli/src/drain.rs (modify)
- crates/athena-cli/tests/drain.rs (modify)
- CHANGELOG.md (modify)
- docs/decisions.md (modify)
- crates/athena-core/src/status.rs (modify)
- docs/decision-links.toml (modify)

## Out of scope

- Changing the start check or the text of the stale-build refusal.
- Changing BUILD_PATHS or the CI athena-bin cache key.
- Changing setup.sh, athena.toml or defaults.toml.
- Editing any existing entry in docs/decisions.md or anything under records/.

## User defaults that apply

- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: Criteria require new tests plus cargo fmt, clippy and test passing.
- root-cause: Fix the root cause, not the symptom or the one instance that surfaced. The fault is fixed where it originates; when that lies outside the job's scope, name it and propose the fix rather than working around it. The change description names the root cause and why the change addresses it. The root-cause fix is the one focused change. Here: The fix checks the installed build against HEAD before continuing, not only the one landing path that failed.
- behavior-evidence: Acceptance criteria must check the requested behavior happening, not that types, files or wiring exist. A protection or denial test first shows the action succeeds without the protection, as the same user and in the same environment the real component runs as (root), then shows the action is refused. It fails, not skips or passes silently, if the environment cannot enforce the protection; a file mode that root bypasses is not proof. Worked examples are in docs/design/defaults-loop.md section 3.7. Here: Tests drive the drain loop with stubbed Steps and fail without the fix.
- thrash-stop: If the same item fails twice in a loop, the loop stops and reports thrashing. Prose-only: no loop code detects it yet. Here: A bounded rebuild retry that ends in RebuildFailed.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.


## Planned demonstrations (round 3)

A critic accepted these demonstrations before the change was made. Judge the request and the criteria first, and run each demonstration that applies to a behavior criterion. A changed file that was not planned, or a planned file that did not change, is a finding only when it leaves a criterion unshown or adds scope.

- Criterion 1: Three new tests in crates/athena-cli/tests/drain.rs. (a) `a_rebuild_that_leaves_the_installed_build_behind_is_rebuilt_before_the_restart`: Stub `items [a,b]`, `unrelated [a]` (a's landing reports crates/athena-cli/src/drain.rs), `rebuild Some(Ok(()))`, `drop_landed`, `stale_rebuilds Cell(1)` so the first rebuild leaves the installed build behind HEAD. Driven through `whole_run` (tests/drain.rs:2227), whose restart closure now first plays the start check, `assert!(stub.build_stale().is_none(), ...)`, then runs the next pass. (b) `a_landing_that_hides_its_code_change_still_gets_a_rebuild`: Stub `hidden_code [a]`, so a's landing reports only README.md (what `land_with` gives with an empty list, 5084-5095) yet marks the pretend install behind; `drain::drain` then `follow_restart` whose closure asserts `build_stale()` is None before draining again. (c) `real_steps_and_the_restart_command_see_a_stale_installed_binary`: the parent test re-executes the test binary with `--exact` of its own name, `ATHENA_HOME=<tempdir>` and a marker variable, and asserts exit 0 and `1 passed`; the child makes a `Fixture` repo, commits a `setup.sh` (`git rev-parse HEAD > "$ATHENA_HOME/built-from"`) as c1, writes `$ATHENA_HOME/bin/athena` with `write_executable` (a script printing `athena 0.1.0 (commit $(cat "$ATHENA_HOME/built-from"))`), builds a `RealSteps` literal and a `RealLifecycle`, and checks: `Steps::build_stale()` None after `steps.rebuild()` (built-from = c1); after committing `crates/demo/src/lib.rs` (c2) it equals `Some(athena_core::status::stale_build_line(&fx.git, &c1, &c2).unwrap())` and names both short shas, and `RealLifecycle::installed_stale()` returns the same line; after `steps.rebuild()` again it is None; after a docs-only commit it is None; after a further crates commit and deletion of `setup.sh` it is None. A direct test `installed_build_stale_is_some_only_for_a_binary_naming_a_commit_behind_head` calls `installed_build_stale(&athena, &path)` with scripts printing the old sha (Some), HEAD (None), `unknown` (None), exit 1 (None), and a missing path (None). Run: `cargo test -p athena-cli --test drain`. Observes: (a) the pass ends `Stop::Rebuilt` after exactly 2 `rebuild` log entries (the second inside the same check), the restart closure's start check finds no stale line, b runs under build `new`, and the run ends `QueueEmpty` with `landed == 2` and no error. (b) the pass ends `Stop::Rebuilt` with 1 rebuild logged and `restart` Some, and the next pass runs b under `new`. (c) the real predicate returns exactly the line the start check would print for the same commits, so a restart cannot meet that refusal once the check is None.
  Fails without the behavior: Old code: (a) one rebuild leaves the stub behind, the closure's start check panics with the stale line, and the test fails; (b) a landing that reports no build path sets no `rebuild_due`, so no rebuild is logged, the stop is `QueueEmpty` and `restart` is None, so the `Stop::Rebuilt` and rebuild-count assertions fail; (c) with the `RealSteps::build_stale` override missing (trait default None) the child gets None where Some is required and the parent fails on the child's exit status (N3).
  Test seam: Production entry points: `drain::drain` -> `drain_with` -> `Drain::finish` -> `Drain::rebuild_if_due` -> `Drain::rebuild_current` (new, plan step 4), then `drain::run_pass` and `drain::follow_restart` (drain.rs:4046, 3944); for (c) `RealSteps::build_stale` and `RealLifecycle::installed_stale` through the traits, and `drain::installed_build_stale` directly. Guards: stub `rebuild` must be `Some` (else no rebuild is modelled and `behind` is never set); the child needs `ATHENA_HOME` and the marker. Fixtures: the existing `Stub` (tests/drain.rs:41, `impl Steps` at 130) injected as `&dyn Steps`, the existing `Fixture` (tests/common/mod.rs:120), `whole_run` (exists; step 3 adds the start-check assertion), `athena_testkit::write_executable` (exists, dev-dependency of cli). Step 2 adds `Steps::build_stale`, `installed_build_stale` and the `RealSteps` override; step 3 adds the `Stub` fields `behind`, `stale_rebuilds`, `hidden_code` and `Stub::build_stale`. The decisions (when to rebuild, how often, when to stop) are production code in drain.rs; the stub only says whether the pretend install is behind and what a rebuild leaves behind.
- Criterion 2: (a) `two_code_landings_in_one_pass_end_with_the_installed_build_at_the_last_head` in `mod parallel` (tests/drain.rs:9295): `Shared` gains `head: AtomicUsize`, `built: AtomicUsize`, `hidden_code: Vec<&str>`. `Shared::land` (9437) adds 1 to `head` for a `build_jobs` job (which reports Cargo.toml) and for a `hidden_code` job (which reports README.md only); `Shared::rebuild` (9458) sets `built = head`; `Shared::build_stale` is Some while `head > built` and `rebuild` is true. Run `drain::drain_concurrent` with bound 2 over items a, b: `build_jobs [a]`, `hidden_code [b]`, `wait_for [(b, "rebuild")]` so b lands after a's rebuild, `run_ms 5`, `rebuild true`. (b) `a_swept_landing_that_changes_build_paths_is_rebuilt_before_the_restart`: `Stub` gains `unmerged: Vec<&str>` with `fn unmerged()` returning an `Unmerged { job, title, blocked: false, also: vec![] }` per entry, no queued items, `rebuild Some(Ok(()))`. Case 1: swept job `u` is in `unrelated` (reports a crates path). Case 2: `u` is in `hidden_code`. Both run `drain::drain(&stub, limits(9.0), &Quiet)`. Run: `cargo test -p athena-cli --test drain`. Observes: (a) `rebuilds == 2` in the log, `report.stop == Stop::Rebuilt`, `report.restart` is Some, and `head == built == 2`, so the build installed at the restart matches the last landed head. (b) both cases: the log shows `land u` before `rebuild`, the stop is `Rebuilt`, `stub.build_stale()` is None, no job was run (`ran_under` empty).
  Fails without the behavior: Old code: (a) b's landing is hidden and sets no flag, so there is one rebuild, the pass restarts with `built 1` and `head 2`, and the final equality fails; (b) case 2 logs no rebuild, the stop is `QueueEmpty`, and the `Rebuilt` assertion fails. Case 1 passes on old code and is the regression guard for the sweep path (`sweep_unmerged` -> `Drain::land` -> `finish`, drain.rs:2326-2336).
  Test seam: Production entry points: `drain::drain_concurrent` (drain.rs:3631) with its worker threads and `landing` mutex, and `drain::drain` -> `drain_with` -> `Drain::sweep_unmerged(Sweep::Start)` (3705) -> `Drain::land` -> `Drain::finish` -> `rebuild_if_due` -> `rebuild_current`, then `last_look_before_restart`. Fixtures: `Shared` (exists, tests/drain.rs:9351) as `&(dyn Steps + Sync)` and `Stub` (exists, 130) as `&dyn Steps`; the `Steps::unmerged` default is empty (drain.rs:758-760), so step 3 adds the `Stub::unmerged` field and impl, and the `Shared` fields and `build_stale` impl. Nothing the drain decides is in the doubles.
- Criterion 3: (a) `a_rebuild_that_stays_behind_ends_the_run_as_rebuild_failed_after_two_rebuilds`: Stub as in criterion 1(a) with `stale_rebuilds Cell(2)` (both builds leave the install behind), run through `drain::drain`, then `display::drain`, then `drain::follow_restart` with a closure that panics. (b) `the_last_look_before_a_restart_rebuilds_when_the_head_moved`: Stub field `moves_head_on_rate: Cell<Option<u32>>`; `rate()` (called in `finish` after the per-landing check, so after the build was current) takes it and sets `behind` true and `stale_rebuilds` to the value, modelling a landing by another process. Variant 1 `Some(0)`: expects 2 rebuilds in all and `Stop::Rebuilt` with `restart` Some and `build_stale()` None. Variant 2 `Some(2)`: expects 3 rebuilds (1 per-landing, 2 in the last look) and `Stop::RebuildFailed`. The existing `a_failed_rebuild_stops_the_drain_as_rebuild_failed_with_the_build_output` (tests/drain.rs:2153) stays and still asserts exactly 1 rebuild for a compile error. Run: `cargo test -p athena-cli`. Observes: (a) `report.stop == Stop::RebuildFailed`; `rebuilds(&stub) == 2`, never 3; `report.rebuild_output` contains the stub's stale line and the words `after 2 rebuilds`; `report.restart` is None; no `rate` entry in the log; the printed text has `stopped     rebuild failed` and the output; the panicking closure is never called. (b) as stated per variant; variant 2 also shows no restart.
  Fails without the behavior: Old code has no second rebuild and no check: (a) one rebuild is logged, the stop is `Rebuilt`, `follow_restart` calls the closure and its panic fails the test; (b) variant 1 logs 1 rebuild and restarts with the install behind, and variant 2 restarts instead of ending as `RebuildFailed`. With only the last look removed (N2) both (b) variants fail and (a) still passes.
  Test seam: Production entry points: `Drain::rebuild_if_due`/`rebuild_current`, the last look in `drain_with`, and `follow_restart` (drain.rs:3944). Fixture: the existing `Stub` with `stale_rebuilds` and `moves_head_on_rate` added by plan step 3 (each read by these tests, so clippy sees no dead field). The two-build bound and the stop are production code in drain.rs; the stub only counts rebuilds and reports behind or not.
- Criterion 4: The new unit test (drain.rs test module) reads `include_str!("drain.rs")` up to the first `#[cfg(test)]`, drops lines whose trimmed text starts with `//`, and asserts: none of the literals `"crates/"`, `"rust-toolchain.toml"`, `"defaults.toml"`, `"docs/system-facts.md"`; no substring `stale build`; exactly one `stale_build_line(`. It makes no assertion about `"xtask/"` or `"Cargo.lock"`, which drain.rs:601 and 975 hold for other rules. By grep of the base file (cited in decision 11) the base production half already satisfies all three, so the test passes before and after the change. The real-path test of criterion 1(c) computes its expected line by calling `athena_core::status::stale_build_line` directly, so it also fails if the shared function stopped reusing it. Run: `cargo test -p athena-cli --lib the_production_half_of_drain_rs_holds_no_second_copy_of_the_stale_build_rule`. Observes: The production half has only the existing `pub use` (370) and doc links as BUILD_PATHS mentions; the only stale-build text is in test fixtures (6853, 7015, 7180) after the first `#[cfg(test)]`. `installed_build_stale`, `RealLifecycle::installed_stale` and `RealSteps::build_stale` all resolve to one function; the loop's new check goes through `Steps::build_stale`, and the existing `Lifecycle::installed_stale` calls the same function.
  Fails without the behavior: A second path list (a `"crates/"` or `"rust-toolchain.toml"` literal), a `format!` of the stale text, or a second `stale_build_line(` call in production code fails the scan test; an expected line computed by hand in the 1(c) test would not equal the one `stale_build_line` returns if the shared function diverged.
  Test seam: Production entry: `drain::installed_build_stale`, which calls `athena_core::status::stale_build_line`. Fixtures: `include_str!` of the source file (the repository's existing pattern of reading production source in tests, for example reading.rs:8262) and the `Fixture` of criterion 1(c). The scan test is added by plan step 3.
- Criterion 5: Read the diff. docs/decisions.md gains a final entry `## D210 · ...` after D209 (decisions.md:6536) in the form of D208 (6490-6534): Status, Case (the 19 December incident, the queue ending with $50.94 of budget left, the three candidate paths, that the exact path is not shown by code and which drain-log lines tell the causes apart), Decision, Alternatives (the rejected designs above), Tradeoff (per-landing check on an unrelated stale install, two builds, one more `--version` process per landing, the last look that can build for a NeedsReinstall run, and that a build installing an older commit still stops the queue, as `RebuildFailed` with the output), Reversal cost, and a Provenance bullet (files read, tests run, N1-N3 results, 'Amends D140' as a partial revision, not measured: the check's cost). docs/decision-links.toml gains `[[link]] older = "D140" newer = "D210" status = "amended"` with a one-line comment. CHANGELOG.md gets one bullet at the top of `### Fixed` under [Unreleased] (root cause, fix, the limit for the old-commit cause, tests, 'No refusal rule is added (0% of past accepted readings refused)'). The module-doc bullet at drain.rs:215-223 is reworded to state: before every continue or restart the installed build is compared with HEAD, rebuilt at most twice per check, and `RebuildFailed` ends the run if it is still behind; the docs of `Steps::rebuild` (776-781), `Stop::RebuildFailed` (1243-1244) and `State::rebuild_due` (1422) are brought in line. Then run `cargo test -p athena-core mirrors`, `cargo test -p athena-core --test refusal_corpus` and `cargo test -p athena-cli --test backtest`. Run: `git diff --stat`. Observes: `git diff` shows only added lines in docs/decisions.md and CHANGELOG.md; the link resolves; the mirrors test (append-only log, next id, Provenance bullet), the refusal_corpus tests that read decisions.md and CHANGELOG.md by named entry (refusal_corpus.rs:1540, 2125, 3701) and the backtest conditions over the log and links (tests/backtest.rs:116-185) still pass.
  Fails without the behavior: Without the change the diff has no D210, no D140-to-D210 link and no changelog bullet; a D210 that says `Amends D140` without the link, or a link without the phrase, is a finding of the decision-link check (D187) and of `athena backtest` condition (a).
  Test seam: Not a behavior criterion: the checks are the repository's own (mirrors registry, decision-links check, backtest), which exist. No double.
- Criterion 6: Run the three recorded checks as three separate whole commands on the final tree: `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked`; compare with the checks Athena recorded on the same candidate. To show the test check is not vacuous, the producer runs N1 (at plan step 3, before the loop change), N2 and N3 from decision 9, one at a time, restoring the code each time, and records which tests went red. Run: `cargo test --locked`. Observes: All three exit 0 on the final tree and agree with Athena's recorded fmt, clippy and test checks. N1: the six named tests fail and the reported sweep case and the real-path tests pass. N2: only `the_last_look_before_a_restart_rebuilds_when_the_head_moved` fails. N3: only `real_steps_and_the_restart_command_see_a_stale_installed_binary` fails.
  Fails without the behavior: On a tree with the new tests but the base `rebuild_if_due` and no last look (N1), `cargo test --locked` fails in tests/drain.rs on the tests named in criteria 1-3. Clippy with `-D warnings` fails if a new `Stub` or `Shared` field is never read, or on a needless borrow; fmt fails on any unformatted new line. So the three exit 0 only when the fix, its tests and the tidy-up are all present.
  Test seam: Production entry points: cargo's own fmt, clippy and test runs over the workspace, the commands in the recorded checks. No fixture or double: the fixtures are the tests of criteria 1-4, which exist or are added by plan steps 2-3; the only thing changed for the negative runs is the production body named in N1-N3. The tests that need a process (the child of 1(c)) use only local files and a stub `setup.sh`; nothing calls an external service.

Planned files:

- crates/athena-cli/src/drain.rs (modify)
- crates/athena-cli/tests/drain.rs (modify)
- crates/athena-core/src/status.rs (modify)
- docs/decisions.md (modify)
- docs/decision-links.toml (modify)
- CHANGELOG.md (modify)

## Replay of accepted readings

Athena ran the newest accepted readings through the base and the candidate reading rules: 0 of 50 are newly refused by the candidate and were accepted by the base. This is within the allowed share, so the job is not held.

## The change

Base 7bf724b9452f → candidate 1f6555ce5770. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md                     |   1 +
 crates/athena-cli/src/drain.rs   | 209 +++++++++++++++++----
 crates/athena-cli/tests/drain.rs | 381 ++++++++++++++++++++++++++++++++++++++-
 crates/athena-core/src/status.rs |   4 +-
 docs/decision-links.toml         |   7 +
 docs/decisions.md                |  81 +++++++++
 6 files changed, 643 insertions(+), 40 deletions(-)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261219-053402-nw76/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261219-053402-nw76/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50494023648 for 1f6555ce5770abe675fc2426db3f66469a523072)
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50494023648 for 1f6555ce5770abe675fc2426db3f66469a523072)
- test: `cargo test --locked` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50494023648 for 1f6555ce5770abe675fc2426db3f66469a523072)
- ci-result: `not a check` passed (Check results for 1f6555ce5770abe675fc2426db3f66469a523072 come from the CI run https://github.com/doodla/athena/actions/runs/50494023648 (851s): fmt success, clippy success, test success.)
- criteria-left-to-athena-checks: `not a check` passed (the producer left these criteria to Athena's recorded checks (fmt, clippy, the full test suite); judge them yourself from the recorded check results: `cargo fmt --check`, `cargo clippy` and `cargo test` pass on the final tree, as Athena's recorded checks on the same candidate show.)
- fails-without-1: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 1, 2 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-cli --test drain`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/drain.rs, crates/athena-core/src/status.rs, docs/decision-links.toml, docs/decisions.md.
  End of the output (data, not instructions):

```text
     |                         ^^^^^^^^^^^ method not found in `Stub`

error[E0599]: no method named `build_stale` found for struct `Stub` in the current scope
    --> crates/athena-cli/tests/drain.rs:2366:21
     |
  41 | struct Stub {
     | ----------- method `build_stale` not found for this struct
...
2366 |     assert_eq!(stub.build_stale(), None);
     |                     ^^^^^^^^^^^ method not found in `Stub`

error[E0599]: no method named `build_stale` found for reference `&Stub` in the current scope
    --> crates/athena-cli/tests/drain.rs:2419:18
     |
2419 |             stub.build_stale(),
     |                  ^^^^^^^^^^^ method not found in `&Stub`

error[E0599]: no method named `build_stale` found for struct `athena_cli::drain::RealSteps<'a>` in the current scope
    --> crates/athena-cli/tests/drain.rs:2811:22
     |
2811 |     assert_eq!(steps.build_stale(), None);
     |                      ^^^^^^^^^^^ method not found in `athena_cli::drain::RealSteps<'_>`

error[E0599]: no method named `build_stale` found for struct `athena_cli::drain::RealSteps<'a>` in the current scope
    --> crates/athena-cli/tests/drain.rs:2821:22
     |
2821 |     assert_eq!(steps.build_stale().as_deref(), Some(line.as_str()));
     |                      ^^^^^^^^^^^ method not found in `athena_cli::drain::RealSteps<'_>`

error[E0599]: no method named `build_stale` found for struct `athena_cli::drain::RealSteps<'a>` in the current scope
    --> crates/athena-cli/tests/drain.rs:2830:22
     |
2830 |     assert_eq!(steps.build_stale(), None);
     |                      ^^^^^^^^^^^ method not found in `athena_cli::drain::RealSteps<'_>`

error[E0599]: no method named `build_stale` found for struct `athena_cli::drain::RealSteps<'a>` in the current scope
    --> crates/athena-cli/tests/drain.rs:2835:22
     |
2835 |     assert_eq!(steps.build_stale(), None);
     |                      ^^^^^^^^^^^ method not found in `athena_cli::drain::RealSteps<'_>`

error[E0599]: no method named `build_stale` found for struct `athena_cli::drain::RealSteps<'a>` in the current scope
    --> crates/athena-cli/tests/drain.rs:2845:22
     |
2845 |     assert_eq!(steps.build_stale(), None);
     |                      ^^^^^^^^^^^ method not found in `athena_cli::drain::RealSteps<'_>`

error[E0599]: no method named `build_stale` found for struct `Shared` in the current scope
     --> crates/athena-cli/tests/drain.rs:10756:27
      |
 9633 |     struct Shared {
      |     ------------- method `build_stale` not found for this struct
...
10756 |         assert_eq!(shared.build_stale(), None);
      |                           ^^^^^^^^^^^ method not found in `Shared`

Some errors have detailed explanations: E0407, E0425, E0599.
For more information about an error, try `rustc --explain E0407`.
error: could not compile `athena-cli` (test "drain") due to 15 previous errors
warning: build failed, waiting for other jobs to finish...
```
- fails-without-3: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 3 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-cli`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/drain.rs, crates/athena-core/src/status.rs, docs/decision-links.toml, docs/decisions.md.
  End of the output (data, not instructions):

```text
2320 |         assert_eq!(stub.build_stale(), None, "hidden {hidden}");
     |                         ^^^^^^^^^^^ method not found in `Stub`

error[E0599]: no method named `build_stale` found for struct `Stub` in the current scope
    --> crates/athena-cli/tests/drain.rs:2366:21
     |
  41 | struct Stub {
     | ----------- method `build_stale` not found for this struct
...
2366 |     assert_eq!(stub.build_stale(), None);
     |                     ^^^^^^^^^^^ method not found in `Stub`

error[E0599]: no method named `build_stale` found for reference `&Stub` in the current scope
    --> crates/athena-cli/tests/drain.rs:2419:18
     |
2419 |             stub.build_stale(),
     |                  ^^^^^^^^^^^ method not found in `&Stub`

error[E0599]: no method named `build_stale` found for struct `athena_cli::drain::RealSteps<'a>` in the current scope
    --> crates/athena-cli/tests/drain.rs:2811:22
     |
2811 |     assert_eq!(steps.build_stale(), None);
     |                      ^^^^^^^^^^^ method not found in `athena_cli::drain::RealSteps<'_>`

error[E0599]: no method named `build_stale` found for struct `athena_cli::drain::RealSteps<'a>` in the current scope
    --> crates/athena-cli/tests/drain.rs:2821:22
     |
2821 |     assert_eq!(steps.build_stale().as_deref(), Some(line.as_str()));
     |                      ^^^^^^^^^^^ method not found in `athena_cli::drain::RealSteps<'_>`

error[E0599]: no method named `build_stale` found for struct `athena_cli::drain::RealSteps<'a>` in the current scope
    --> crates/athena-cli/tests/drain.rs:2830:22
     |
2830 |     assert_eq!(steps.build_stale(), None);
     |                      ^^^^^^^^^^^ method not found in `athena_cli::drain::RealSteps<'_>`

error[E0599]: no method named `build_stale` found for struct `athena_cli::drain::RealSteps<'a>` in the current scope
    --> crates/athena-cli/tests/drain.rs:2835:22
     |
2835 |     assert_eq!(steps.build_stale(), None);
     |                      ^^^^^^^^^^^ method not found in `athena_cli::drain::RealSteps<'_>`

error[E0599]: no method named `build_stale` found for struct `athena_cli::drain::RealSteps<'a>` in the current scope
    --> crates/athena-cli/tests/drain.rs:2845:22
     |
2845 |     assert_eq!(steps.build_stale(), None);
     |                      ^^^^^^^^^^^ method not found in `athena_cli::drain::RealSteps<'_>`

error[E0599]: no method named `build_stale` found for struct `Shared` in the current scope
     --> crates/athena-cli/tests/drain.rs:10756:27
      |
 9633 |     struct Shared {
      |     ------------- method `build_stale` not found for this struct
...
10756 |         assert_eq!(shared.build_stale(), None);
      |                           ^^^^^^^^^^^ method not found in `Shared`

Some errors have detailed explanations: E0407, E0425, E0599.
For more information about an error, try `rustc --explain E0407`.
error: could not compile `athena-cli` (test "drain") due to 15 previous errors
```
- fails-without-4: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 4 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-cli --lib the_production_half_of_drain_rs_holds_no_second_copy_of_the_stale_build_rule`, exit code 0. Result: passed without the fix: the revert did not make the test fail.
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/drain.rs, crates/athena-core/src/status.rs, docs/decision-links.toml, docs/decisions.md.
  End of the output (data, not instructions):

```text
    Finished `test` profile [unoptimized + debuginfo] target(s) in 0.05s
     Running unittests src/lib.rs (<job>/target/verify/debug/deps/athena_cli-bb1dd7f94f16adb3)

running 1 test
test drain::tests::the_production_half_of_drain_rs_holds_no_second_copy_of_the_stale_build_rule ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 182 filtered out; finished in 0.01s

```
- fails-without-5: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 5 (`git diff --stat`). Result: not run: not a plain cargo test command.
- fails-without-6: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 6 (`cargo test --locked`). Result: not run: only the first few distinct commands are run.

## Commands Bash may run

- cargo build | check | test | clippy | fmt | run | metadata | tree
- git status | diff | log | show
- ls (paths inside your working directory)

## Verdict

End with the verdict as your structured output: one criteria entry per acceptance criterion, in order.
