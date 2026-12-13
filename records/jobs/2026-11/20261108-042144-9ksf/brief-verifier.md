# Job 20261108-042144-9ksf: verify "Set aside a queued request refused twice for the same reading reason"

## Request (verbatim)

> When a queued request's reading is refused for the same reason on consecutive reads, for example 'relies on repo paths that are not in the snapshot' (reading.rs), stop re-reading it. Mark it as needing rewording, with the refusal reason recorded, and move on to the next item so it no longer blocks the queue. Acceptance: (1) a test queues a request that names a path missing from the snapshot, ahead of a valid request; after at most 2 refused reads the stale item is set aside with its reason recorded, and the valid request is read and dispatched; (2) the set-aside item stays visible in the queue listing with its refusal reason; (3) cargo test, clippy and fmt pass.
> 
> Acceptance:
> - The change is made as described: A queued request that names a file that was later split was refused at every reading (8 reader runs) and held up about 40 queued items until the the person running Athena closed it
> - No unrelated behavior changes; the existing tests pass
> - fmt, clippy and test pass
> 
> Files: reading.rs

## Reading (accepted by the user)

When a queued request's reader is refused for the same reason on two consecutive reads (e.g. 'relies on repo paths that are not in the snapshot'), stop re-reading it across drains: mark it as needing rewording with the reason recorded, keep it visible in the queue listing, and let the drain go on to the next item. Audience: the person running Athena, whose queue was blocked by a stale item (8 reader runs, ~40 items held).

Assumptions:
- Code survey: read crates/athena-core/src/reading.rs (read_queued, read_unread, first_reading, failed_reading_body), crates/athena-core/src/reading/checks.rs:467 (the 'relies on repo paths that are not in the snapshot' refusal), crates/athena-core/src/steward.rs (queued_work, QueuedWork, DRAINED_CHANNELS), crates/athena-core/src/run/mod.rs (go_job: Queued -> read_queued, Proposed with no reading -> read_unread), crates/athena-cli/src/drain.rs (attempts: unread counter skips an item after 2 unread reads within one drain only; run_job; RunStep::Unread; queue()/QueueView), and crates/athena-data/src/records.rs (AnyRecord list: no record of a refusal reason exists today; hold records carry no reason). Entry point: drain -> attempts -> run_job -> read_queued/read_unread. Today the 2-read limit is in-memory per drain, so each new drain re-reads the stale item; that is the root cause.
- Existing code: the change extends crates/athena-cli/src/drain.rs (attempts/unread counter) and crates/athena-core/src/steward.rs (queued_work listing) rather than adding a new loop.
- Assumed design: persist the refusal across drains using what a failed read already records (reader failure commit with its error text and invocation) or, only if that is not enough, one new small record kind; the producer chooses the smaller option and records it. 'Same reason' means the same refusal text after normalising the paths/ids.
- Field meaning: QueuedWork.read in crates/athena-core/src/steward.rs documents 'no stored reading... both readings were refused is not marked read: the drain reads it'; the set-aside state is a new field or marker, not a reuse of read.
- Term: 'consecutive reads' means two reads of the same job in a row with no successful reading between them, counted across drains.
- This adds a rule that can hold work, so it is a hard job; it newly refuses no readings (it stops re-reading), so no replay refusal-rate criterion applies: expected 0% of newly refused readings.

## Acceptance criteria

1. [behavior] A new test queues a request naming a path absent from the snapshot ahead of a valid request, runs the real drain path with the reader returning the 'relies on repo paths that are not in the snapshot' refusal; after at most 2 refused reads the stale item is set aside, the valid request is read and dispatched. Check: `cargo test` runs it and it passes; the test fails if the set-aside logic is removed.
2. [behavior] A new test shows the set-aside item still appears in the queue listing (status/plan/queue view) with its refusal reason and a 'needs rewording' marker, and a later drain does not read it again (reader call count unchanged). Check: `cargo test`.
3. [content] The set-aside state and refusal reason are persisted so they survive across drains (derived from stored records or a new record kind). If a record kind is added, it is covered by the AnyRecord round-trip and records validation tests in crates/athena-data/src/records.rs; the change does not edit existing records or docs/decisions.md entries.
4. [behavior] Reads refused for different reasons, or a single refusal, are not set aside; a non-consecutive repeat resets the count. A test covers this. Check: `cargo test`.
5. [behavior] Reader failures (no reading because the reader errored) keep their existing behavior: read once more, then skipped for this drain only. Existing tests pass unchanged. Check: `cargo test`.
6. [content] A person can bring a set-aside item back by rewording or closing it (existing `athena correct`/`athena close` paths still work on it); the diff shows no change that makes it unrecoverable.
7. [content] CHANGELOG.md has an entry for the change; no governance files (athena.toml, defaults.toml, workflows) are changed.
8. [behavior] cargo fmt --check, cargo clippy and cargo test all pass on the final tree (Athena's recorded checks, or each run as its own command).

## Expected deliverables

- crates/athena-core/src/reading.rs (modify)
- crates/athena-core/src/steward.rs (modify)
- crates/athena-cli/src/drain.rs (modify)
- crates/athena-data/src/records.rs (modify)
- CHANGELOG.md (modify)
- crates/athena-cli/tests/drain.rs (modify)
- crates/athena-cli/src/display.rs (modify)

## Out of scope

- Changing the reading checks themselves or which paths are considered in the snapshot
- Auto-rewording requests
- Editing records/ or existing docs/decisions.md entries

## User defaults that apply

- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: New tests plus cargo test, clippy, fmt criterion
- behavior-evidence: Acceptance criteria must check the requested behavior happening, not that types, files or wiring exist. A protection or denial test first shows the action succeeds without the protection, as the same user and in the same environment the real component runs as (root), then shows the action is refused. It fails, not skips or passes silently, if the environment cannot enforce the protection; a file mode that root bypasses is not proof. Worked examples are in docs/design/defaults-loop.md section 3.7. Here: Criteria run the drain path end to end and check the valid request is dispatched
- mechanism: Rules that matter are enforced by mechanism, or explicitly marked prose-only. Here: Set-aside enforced in code, with a test that fails without it
- root-cause: Fix the root cause, not the symptom or the one instance that surfaced. The fault is fixed where it originates; when that lies outside the job's scope, name it and propose the fix rather than working around it. The change description names the root cause and why the change addresses it. The root-cause fix is the one focused change. Here: Persist across drains rather than only the per-drain counter
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.


## Planned demonstrations (round 2)

A critic accepted these demonstrations before the change was made. Judge the request and the criteria first, and run each demonstration that applies to a behavior criterion. A changed file that was not planned, or a planned file that did not change, is a finding only when it leaves a criterion unshown or adds scope.

- Criterion 1: Add to crates/athena-cli/tests/drain.rs tests whose names begin `a_request_refused_twice_for_the_same_reason`, so one filter runs them all. The shared setup: the new helper `reader_refused_for_first_request()` returns the script and an `Arc<AtomicUsize>` of Reader calls for the request that says 'first demo study'. The stale request is `UNREAD_FIRST` (tests/drain.rs:4192) and the valid ones are `UNREAD_SECOND` (4194) and a new third constant. (1) `..._is_set_aside_and_the_valid_request_runs`: queue the stale request, then the valid one, run `drain::drain` with `limits(100.0)`. Assert the stale job has exactly 4 reader invocations (2 reads of 2) whose last invocations have `reading_attempt.refusal.rule == "check_reading_references"` and text containing 'relies on repo paths that are not in the snapshot'; the lander got exactly the valid job; `report.landed == 1`; the `Lines` log has `plan       <stale> passed over:` containing 'needs rewording' and that phrase; `report.notes` holds a note with the reason; the stale job is not in `report.jobs` after the second 'not read' line. Then queue the third request and run a second drain: the third lands, the Reader counter stays 4, the invocation count stays 4, and the log again has the passed-over line. (2) `..._by_one_ask_plus_one_drain_read`: `athena.ask(UNREAD_FIRST, &Quiet)` makes one refused read on channel `cli`; then queue a valid request and drain: the stale job ends with exactly 4 invocations (not 6), the valid one lands and the stale one is set aside. (3) `..._when_read_for_its_plan`: the stale request is `UNREAD_FIRST_NO_BULLET` (4335), so `prepare` planning-reads it. Drain 1 makes one planning read (2 invocations) and drain 2 the second; assert that after drain 2 the plan's refusal reason says 'needs rewording', and that after a third drain the invocation count is still 4. (4) `..._with_two_workers`: queue the stale and the valid request and run `drain::drain_concurrent(&steps, limits(100.0), &Quiet, 2)`. Assert only what holds in every interleaving: the valid request lands exactly once and the stale job has at most 4 reader invocations. Then run at most one more `drain_concurrent` with one worker (only the stale item is left, so the run is serial) and assert the stale job has exactly 4 invocations and is listed by `steward::set_aside_work`. The target-met stop can end drain 1 while the stale item has made 0 to 2 reads (tests/drain.rs:4263-4264; drain.rs:2587-2592), and the single-item drain makes up the rest, so the end state is the same in every interleaving. Run: `cargo test --locked -p athena-cli --test drain a_request_refused_twice_for_the_same_reason`. Observes: The stale item has exactly 2 refused reads (4 reader invocations) over its whole life, whatever mix of drain, `ask` and planning reads made them. It is set aside in the drain that made the second read, with 'needs rewording' and the refusal reason on its pass-over line and in the report notes. The valid request is read, run and landed in the same drain. A later drain makes no reader call for the stale item. With two workers the end state is the same.
  Fails without the behavior: Without the persisted derivation (`reading::set_aside_reason`, `RealSteps::set_aside`) the second drain reads the stale item again and its reader invocations go from 4 to 8, the reported 8 reader runs, so the `== 4` assertion fails. Without check (b) in the Unread arm drain 1 ends the stale item as Skipped ('skipped: ...', no 'needs rewording'), so the pass-over and notes assertions fail. Without the `prepare` skip, variant (3) planning-reads the stale request in every drain, so its count goes to 6. Without any in-drain check, variant (2) ends with 6 invocations.
  Test seam: Production entry points: `drain::drain` (drain.rs:3021), `drain::drain_concurrent` (drain.rs:3034), `Athena::ask` (reading.rs:947), over `RealSteps` from `real_steps_with` (tests/drain.rs:4793), with `RecordingLander` (2565), `Lines` (tests/common/mod.rs:308), `Quiet` and `Fixture::new()`; all exist. Guards: the item is Proposed or Queued on channel `cli`, has no stored reading and is read through `RealSteps::read`, which calls `Athena::go` (drain.rs:4623-4635). Injected double: the new helper `reader_refused_for_first_request()` (added by step 8), modelled on `reader_fails_for_first_request` (tests/drain.rs:4201, exists). It wraps `rated_scenario().script()`, appends ' It builds on crates/gone/old.rs.' to `structured["summary"]` of each Reader reply whose prompt contains 'first demo study', and counts those calls. It decides nothing about the set-aside: the refusal comes from the real check `check_reading_references` (checks.rs:408-473), `crates` is in KNOWN_TOP_DIRS (checks.rs:313), and the corpus case `text-relies-on-an-absent-file` (refusal_corpus.rs:2567) covers that shape. The new `Steps::set_aside` and `ItemEnd::SetAside` are added by steps 4 and 5.
- Criterion 2: Add `a_set_aside_request_stays_in_the_plan_with_its_reason_and_is_not_read_again` to tests/drain.rs. After the criterion 1 setup (stale item set aside by one drain), assert: (a) `steps.queue()` still lists the stale job in `items` and `steward::queued_work` still lists it; (b) `drain::plan(&steps, 10.0, &Quiet)` has the stale id in `report.plan.refused` with a reason containing 'needs rewording' and 'relies on repo paths that are not in the snapshot', and `display::plan(&report)` has a line starting `held` with the id and that reason; (c) a queued request that says it depends on the stale job is held with 'depends on <id>, which needs rewording'; (d) `athena.status()` has a `view.open` line for the stale job with `set_aside` set to that reason, `display::status(&view)` contains 'needs rewording' on its open line, and `view.next` has `athena close <id>` for it and not `athena correct <id>`; (e) the Reader counter is unchanged after `plan`, after `status`, and after a further `drain::drain`, whose report notes name the item with its reason. A unit test in display.rs checks `plan_suffix` for a `JobLine` with `set_aside` set. Run: `cargo test --locked -p athena-cli --test drain a_set_aside_request_stays_in_the_plan`. Observes: The set-aside item stays listed in the plan, the queue, `athena status` and the drain notes with its refusal reason and a 'needs rewording' marker, and no listing or drain calls the reader for it again.
  Fails without the behavior: Without the hold in `prepare`, `drain::plan` lists the stale item as a normal entry or reads it again, so the 'needs rewording' and counter assertions fail. Without `JobLine.set_aside` the status assertions fail. Without the note in the drain report, assertion (e) on `report.notes` fails.
  Test seam: Production entry points: `drain::plan` (drain.rs:3461), `display::plan` (display.rs:628), `display::status` (display.rs:1274), `Athena::status` (status.rs:1189) and `RealSteps::queue` (drain.rs:4496), over `RealSteps` from `real_steps_with`; all exist. Double: the criterion 1 scripted reader. `Steps::set_aside`, `RealSteps::set_aside`, `JobLine.set_aside` and the display change are added by steps 3 to 6.
- Criterion 3: Add `a_set_aside_request_survives_a_new_athena_and_is_derived_from_the_records` to tests/drain.rs. After the criterion 1 drain, build a fresh `Athena` over the same repository (`fx.athena(...)`), call `Records::load(&fx.git, &fx.head())`, and assert `steward::set_aside_work` and `reading::set_aside_reason` give the same reason for the stale job, and that the reason text carries the stored refusal text from the invocation record. List the paths changed by the drain's commits with `fx.git` (`git log --name-only` through `fx.git.run`) and assert they are only request, invocation, reading, job and candidate records, with no new record kind and no earlier record path edited. The verifier also runs `git diff --stat -- docs/decisions.md crates/athena-data` as its own plain command; it prints nothing. Run: `cargo test --locked -p athena-cli --test drain a_set_aside_request_survives`. Observes: The set-aside state and its reason are read from stored records, so a fresh process sees them. No `AnyRecord` variant is added, so the round-trip and validation tests in records.rs (for example `a_reading_attempt_on_an_invocation_round_trips_and_is_checked_at_its_path`, records.rs:1663) already cover the field that is read, and records.rs is unchanged.
  Fails without the behavior: If the state lived only in memory, `set_aside_work` over reloaded records would return nothing and the test would fail. If a record kind were added or a record edited, the file-list assertion and the empty `git diff` would fail.
  Test seam: Production entry points: `Records::load` (store.rs), the new `steward::set_aside_work` (step 2) and `reading::set_aside_reason` (step 1), over `fx.git` and `fx.head()`; the fixtures exist. No double beyond the criterion 1 reader.
- Criterion 4: Every test of this criterion has `set_aside` in its name, so the filter finds them across the workspace. Unit tests `set_aside_reason_*` in reading.rs `mod tests` on synthetic `JobRecords`, built with `crate::status::reading_rule_tests::reading_invocation(n, seq, at, attempt, refusal)` (status.rs:3937, exists) and a request on channel `cli`. Cases: (a) one refused read: None; (b) two refused reads by `check_reading_references` with different paths and counts of missing items: Some; (c) two `check_reading_size` refusals with different p50 text ('median wall time of 400s' and '650s'): Some (answer to finding 1); (d) a `check_reading_references` read then a `check_code_survey` read: None; (e) two `other` refusals, with the same text and with unrelated text: None; (f) refused, reader failed (an invocation with no `reading_attempt`), refused: None; (g) refused by A, refused by B, refused by B: Some, the reason names B; (h) two refusals plus a stored reading: None; (i) a first run refused and a second run that could not start (the last invocation of a read has attempt 1): not a refusal; (j) a Dispatched job, a closed job and a job on channel `web`: None; (k) a job whose request text is 'try again on <id>' on channel `cli`: Some (answer to finding 2). Steward tests `set_aside_work_*` in steward.rs: a steward-channel job and a cli retry-text job are listed oldest first, a `web` job is not, a closed job is not. Real-path tests in tests/drain.rs: `a_single_refusal_is_not_set_aside`, and `a_non_consecutive_repeat_is_not_set_aside` (the scripted reader alternates refusal, failure, refusal over three `athena.go` calls, and `set_aside_work` stays empty until two refusals are consecutive). The verifier also runs `cargo test -p athena-core --test refusal_corpus` as its own plain command. Input forms of the rule map to corpus cases: each of the 14 `step!` rule names (checks.rs:535-551) has at least one refusing corpus case, because the corpus fails when a `step!` line has none (reading.rs:515-517), for example `check_reading_references` has `text-relies-on-an-absent-file` (refusal_corpus.rs:2567) and its accepting twin `text-says-the-file-does-not-exist-yet` (2578) is not a refusal and sets nothing aside. `check_reading_size` and `other` are raised outside `refusing_check` (reading.rs:743-748, 823-831), so they have the unit cases (c) and (e) and no corpus case. This change adds no reading check, so no corpus case is added. Run: `cargo test --locked set_aside`. Observes: A single refusal, refusals by different rules, refusals by `other`, and a repeat with a reader failure between do not set the item aside. Two consecutive reads refused by one named rule do, whatever the refusal text says; a non-consecutive repeat resets the count.
  Fails without the behavior: If the key ignored the rule, cases (d) and (g) would give the wrong answer. If `other` counted, case (e) would be Some. If a reader failure did not reset the run, case (f) would be Some. If a single refusal counted, case (a) would be Some. If the key compared text, case (c) would be None. If a retry job on `cli` were excluded, case (k) would be None.
  Test seam: Production function `reading::set_aside_reason` (new, step 1) over data records, with the double `reading_invocation` (status.rs:3937, exists), which only builds records. Production `steward::set_aside_work` (step 2) over `Records::default()` as in steward.rs:2461-2500, which exists. Production `Athena::go` (run/mod.rs:417) over `Fixture` for the real-path tests. The alternating reader is a script closure over the real rated scenario that drops `structured` or appends the missing path by call index, as `reader_fails_for_first_request` does (tests/drain.rs:4201, exists).
- Criterion 5: Run the existing `a_reader_that_gives_no_reading_is_read_once_more_then_skipped_with_its_error` (tests/drain.rs:4220) unchanged; it asserts 2 reader calls, a 'skipped' note and the next item landing. Add `a_reader_failure_is_never_set_aside_and_is_read_again_by_the_next_drain`: two reader failures in a drain (`reader_fails_for_first_request(2)`, call index below `bad` fails) leave the item Skipped for that drain; a second drain reads it again (call count 3) and runs it once the reader works; `set_aside_work` is empty throughout. The unit case (f) of criterion 4 covers a failure between refusals. `a_re_read_that_succeeds_runs_the_item` (4298) and the budget-short `ItemEnd::Held` tests in tests/drain.rs and src/drain.rs run unchanged in the criterion 8 run. Run: `cargo test --locked -p athena-cli --test drain a_reader_`. Observes: A reader failure still gets one more read and then a skip with a 'skipped' note, for this drain only; it is never set aside, and a later drain reads it again.
  Fails without the behavior: If reader failures counted as refusals, the existing test at tests/drain.rs:4220 would see 'needs rewording' where it expects the 'skipped' note and would fail. If a failure set the item aside for good, the new test's second drain would not read it again and would fail.
  Test seam: Production entry point `drain::drain` (drain.rs:3021) over `RealSteps` via `real_steps_with`, with the scripted reader `reader_fails_for_first_request` (tests/drain.rs:4201, exists). The new test uses the same helper.
- Criterion 6: Add `a_set_aside_request_comes_back_when_reworded_or_closed` to tests/drain.rs. The scripted reader reads a shared `AtomicBool` that makes it accept. After the set-aside: (a) `athena.correct(job, "line", &Quiet)` returns Ok and makes a read (the Reader counter rises by 2; it records no correction, as reading.rs:1369 shows); (b) flip the switch and call `athena.go(job, ...)`: the job now has a stored reading, `steward::set_aside_work` is empty and `queued_work` lists it with `read: true`; (c) in a second case close the set-aside job with `athena.close(job, "needs rewording", &Quiet)` (manage.rs:74), then `athena.ask` a reworded request: neither `queued_work` nor `set_aside_work` lists the closed job, and the new request is read normally. The diff edits none of `correct` (reading.rs:1336), `go_job` (run/mod.rs:446), `close` (manage.rs:74), `ask` or `retry`. Run: `cargo test --locked -p athena-cli --test drain a_set_aside_request_comes_back`. Observes: `correct`, `go` and `close` still work on a set-aside job, an accepted reading ends the set-aside, and a closed job is no longer listed.
  Fails without the behavior: If the set-aside latched, the item would stay listed after an accepted reading or after close and the test would fail. If `correct`, `go` or `close` were edited to refuse a set-aside job, their calls would return Err and the test would fail.
  Test seam: Production entry points `Athena::correct`, `Athena::go`, `Athena::close` and `Athena::ask`, over the criterion 1 fixture (exists). The shared-flag scripted reader is added in step 8.
- Criterion 7: The verifier runs `git diff --stat` on the final tree and reads the list. It must list only crates/athena-core/src/reading.rs, crates/athena-core/src/steward.rs, crates/athena-core/src/status.rs, crates/athena-cli/src/drain.rs, crates/athena-cli/src/display.rs, crates/athena-cli/tests/drain.rs and CHANGELOG.md. It must list none of athena.toml, defaults.toml, any workflow, docs/decisions.md, records.rs or anything under records/. The CHANGELOG.md hunk is under `## [Unreleased]` (line 8) and names the root cause (the 2-read limit was kept per drain, so each drain read a stale request again) and the change. Run: `git diff --stat`. Observes: The change is recorded in the changelog, and no governance file, decision entry or record file is edited.
  Fails without the behavior: A diff that touched a governance file or an existing record would show in the stat; a missing changelog entry would show no CHANGELOG.md line.
  Test seam: Production check: the git diff of the final tree. No seam or double is involved.
- Criterion 8: The verifier runs the three Athena checks on the final tree, one plain command at a time, with no pipe, `&&`, `then` or subshell: first `cargo fmt --all --check`, then `cargo clippy --all-targets --locked -- -D warnings`, then `cargo test --locked` (the command field). `cargo test --locked` runs the whole workspace: the new tests of criteria 1 to 6, the existing drain tests, the status and display tests, the reading-check corpus (`text-relies-on-an-absent-file` at refusal_corpus.rs:2567, `text-says-the-file-does-not-exist-yet` at 2578, which this change does not alter), and the AnyRecord round-trip and validation tests in records.rs, which stay green because no record kind is added. Run: `cargo test --locked`. Observes: Format, clippy and the whole test suite pass on the final tree, and the new tests are among those that ran and passed.
  Fails without the behavior: With the new tests in the tree and the set-aside logic missing, the criterion 1 and 2 tests fail. Code that calls `Steps::set_aside`, `ItemEnd::SetAside` or `JobLine.set_aside` without its definition does not compile, and the exhaustive `match end` in `Drain::finish` (drain.rs:2685) needs the new arm. Unformatted code fails `cargo fmt --all --check`, and a helper nobody calls or a needless clone fails clippy with `-D warnings`.
  Test seam: Production entry point: the three Athena checks (fmt, clippy, test), which are cargo runs over the whole workspace, including the cli crate's integration test binary tests/drain.rs. Fixture: the new tests added by steps 1 to 8. The checks exist today.

Planned files:

- crates/athena-core/src/reading.rs (modify)
- crates/athena-core/src/steward.rs (modify)
- crates/athena-core/src/status.rs (modify)
- crates/athena-cli/src/drain.rs (modify)
- crates/athena-cli/src/display.rs (modify)
- crates/athena-cli/tests/drain.rs (modify)
- CHANGELOG.md (modify)

## Replay of accepted readings

Athena ran the newest accepted readings through the base and the candidate reading rules: 0 of 50 are newly refused by the candidate and were accepted by the base. This is within the allowed share, so the job is not held.

## The change

Base 74191ab904da → candidate c6ee7f4f5207. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md                      |   1 +
 crates/athena-cli/src/display.rs  |  15 +-
 crates/athena-cli/src/drain.rs    | 259 +++++++++++++++-
 crates/athena-cli/tests/drain.rs  | 626 +++++++++++++++++++++++++++++++++++++-
 crates/athena-core/src/reading.rs | 277 +++++++++++++++++
 crates/athena-core/src/status.rs  |  11 +
 crates/athena-core/src/steward.rs | 131 +++++++-
 7 files changed, 1299 insertions(+), 21 deletions(-)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261108-042144-9ksf/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261108-042144-9ksf/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/49178874320 for c6ee7f4f5207172e547cec8341301f007b8d3989)
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/49178874320 for c6ee7f4f5207172e547cec8341301f007b8d3989)
- test: `cargo test --locked` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/49178874320 for c6ee7f4f5207172e547cec8341301f007b8d3989)
- ci-result: `not a check` passed (Check results for c6ee7f4f5207172e547cec8341301f007b8d3989 come from the CI run https://github.com/doodla/athena/actions/runs/49178874320 (809s): fmt success, clippy success, test success.)
- criteria-left-to-athena-checks: `not a check` passed (the producer left these criteria to Athena's recorded checks (fmt, clippy, the full test suite); judge them yourself from the recorded check results: A new test queues a request naming a path absent from the snapshot ahead of a valid request, runs the real drain path with the reader returning the 'relies on repo paths that are not in the snapshot' refusal; after at most 2 refused reads the stale item is set aside, the valid request is read and dispatched. Check: `cargo test` runs it and it passes; the test fails if the set-aside logic is removed.; A new test shows the set-aside item still appears in the queue listing (status/plan/queue view) with its refusal reason and a 'needs rewording' marker, and a later drain does not read it again (reader call count unchanged). Check: `cargo test`.; Reads refused for different reasons, or a single refusal, are not set aside; a non-consecutive repeat resets the count. A test covers this. Check: `cargo test`.; Reader failures (no reading because the reader errored) keep their existing behavior: read once more, then skipped for this drain only. Existing tests pass unchanged. Check: `cargo test`.; cargo fmt --check, cargo clippy and cargo test all pass on the final tree (Athena's recorded checks, or each run as its own command).)
- fails-without-1: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 1 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test --locked -p athena-cli --test drain a_request_refused_twice_for_the_same_reason`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/display.rs, crates/athena-cli/src/drain.rs, crates/athena-core/src/reading.rs, crates/athena-core/src/status.rs, crates/athena-core/src/steward.rs.
  End of the output (data, not instructions):

```text
error[E0425]: cannot find function `set_aside_reason` in module `athena_core::reading`
    --> crates/athena-cli/tests/drain.rs:4825:31
     |
4825 |         athena_core::reading::set_aside_reason(&records.jobs[stale.as_str()]),
     |                               ^^^^^^^^^^^^^^^^ not found in `athena_core::reading`

error[E0425]: cannot find function `set_aside_work` in module `athena_core::steward`
    --> crates/athena-cli/tests/drain.rs:4851:31
     |
4851 |         athena_core::steward::set_aside_work(&records)
     |                               ^^^^^^^^^^^^^^ not found in `athena_core::steward`

error[E0425]: cannot find function `set_aside_work` in module `athena_core::steward`
    --> crates/athena-cli/tests/drain.rs:4886:38
     |
4886 |     assert_eq!(athena_core::steward::set_aside_work(&records), []);
     |                                      ^^^^^^^^^^^^^^ not found in `athena_core::steward`

error[E0425]: cannot find function `set_aside_work` in module `athena_core::steward`
    --> crates/athena-cli/tests/drain.rs:4906:38
     |
4906 |     assert_eq!(athena_core::steward::set_aside_work(&records).len(), 1);
     |                                      ^^^^^^^^^^^^^^ not found in `athena_core::steward`

error[E0425]: cannot find function `set_aside_work` in module `athena_core::steward`
    --> crates/athena-cli/tests/drain.rs:4916:38
     |
4916 |     assert_eq!(athena_core::steward::set_aside_work(&records), []);
     |                                      ^^^^^^^^^^^^^^ not found in `athena_core::steward`

error[E0425]: cannot find function `set_aside_work` in module `athena_core::steward`
    --> crates/athena-cli/tests/drain.rs:4934:38
     |
4934 |     assert_eq!(athena_core::steward::set_aside_work(&records), []);
     |                                      ^^^^^^^^^^^^^^ not found in `athena_core::steward`

error[E0425]: cannot find function `set_aside_work` in module `athena_core::steward`
    --> crates/athena-cli/tests/drain.rs:4944:38
     |
4944 |     assert_eq!(athena_core::steward::set_aside_work(&records), []);
     |                                      ^^^^^^^^^^^^^^ not found in `athena_core::steward`

error[E0609]: no field `set_aside` on type `&athena_core::status::JobLine`
    --> crates/athena-cli/tests/drain.rs:4684:14
     |
4684 |         line.set_aside
     |              ^^^^^^^^^ unknown field
     |
     = note: available fields are: `id`, `state`, `title`, `class`, `cost_usd` ... and 5 others

error[E0599]: no method named `set_aside` found for struct `athena_cli::drain::RealSteps<'a>` in the current scope
    --> crates/athena-cli/tests/drain.rs:4831:22
     |
4831 |     assert_eq!(steps.set_aside(&[stale.as_str().to_string()]), []);
     |                      ^^^^^^^^^ method not found in `athena_cli::drain::RealSteps<'_>`

Some errors have detailed explanations: E0425, E0599, E0609.
For more information about an error, try `rustc --explain E0425`.
error: could not compile `athena-cli` (test "drain") due to 16 previous errors
warning: build failed, waiting for other jobs to finish...
```
- fails-without-2: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 2 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test --locked -p athena-cli --test drain a_set_aside_request_stays_in_the_plan`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/display.rs, crates/athena-cli/src/drain.rs, crates/athena-core/src/reading.rs, crates/athena-core/src/status.rs, crates/athena-core/src/steward.rs.
  End of the output (data, not instructions):

```text

error[E0425]: cannot find function `set_aside_reason` in module `athena_core::reading`
    --> crates/athena-cli/tests/drain.rs:4825:31
     |
4825 |         athena_core::reading::set_aside_reason(&records.jobs[stale.as_str()]),
     |                               ^^^^^^^^^^^^^^^^ not found in `athena_core::reading`

error[E0425]: cannot find function `set_aside_work` in module `athena_core::steward`
    --> crates/athena-cli/tests/drain.rs:4851:31
     |
4851 |         athena_core::steward::set_aside_work(&records)
     |                               ^^^^^^^^^^^^^^ not found in `athena_core::steward`

error[E0425]: cannot find function `set_aside_work` in module `athena_core::steward`
    --> crates/athena-cli/tests/drain.rs:4886:38
     |
4886 |     assert_eq!(athena_core::steward::set_aside_work(&records), []);
     |                                      ^^^^^^^^^^^^^^ not found in `athena_core::steward`

error[E0425]: cannot find function `set_aside_work` in module `athena_core::steward`
    --> crates/athena-cli/tests/drain.rs:4906:38
     |
4906 |     assert_eq!(athena_core::steward::set_aside_work(&records).len(), 1);
     |                                      ^^^^^^^^^^^^^^ not found in `athena_core::steward`

error[E0425]: cannot find function `set_aside_work` in module `athena_core::steward`
    --> crates/athena-cli/tests/drain.rs:4916:38
     |
4916 |     assert_eq!(athena_core::steward::set_aside_work(&records), []);
     |                                      ^^^^^^^^^^^^^^ not found in `athena_core::steward`

error[E0425]: cannot find function `set_aside_work` in module `athena_core::steward`
    --> crates/athena-cli/tests/drain.rs:4934:38
     |
4934 |     assert_eq!(athena_core::steward::set_aside_work(&records), []);
     |                                      ^^^^^^^^^^^^^^ not found in `athena_core::steward`

error[E0425]: cannot find function `set_aside_work` in module `athena_core::steward`
    --> crates/athena-cli/tests/drain.rs:4944:38
     |
4944 |     assert_eq!(athena_core::steward::set_aside_work(&records), []);
     |                                      ^^^^^^^^^^^^^^ not found in `athena_core::steward`

error[E0609]: no field `set_aside` on type `&athena_core::status::JobLine`
    --> crates/athena-cli/tests/drain.rs:4684:14
     |
4684 |         line.set_aside
     |              ^^^^^^^^^ unknown field
     |
     = note: available fields are: `id`, `state`, `title`, `class`, `cost_usd` ... and 5 others

error[E0599]: no method named `set_aside` found for struct `athena_cli::drain::RealSteps<'a>` in the current scope
    --> crates/athena-cli/tests/drain.rs:4831:22
     |
4831 |     assert_eq!(steps.set_aside(&[stale.as_str().to_string()]), []);
     |                      ^^^^^^^^^ method not found in `athena_cli::drain::RealSteps<'_>`

Some errors have detailed explanations: E0425, E0599, E0609.
For more information about an error, try `rustc --explain E0425`.
error: could not compile `athena-cli` (test "drain") due to 16 previous errors
```
- fails-without-3: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 3 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test --locked -p athena-cli --test drain a_set_aside_request_survives`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/display.rs, crates/athena-cli/src/drain.rs, crates/athena-core/src/reading.rs, crates/athena-core/src/status.rs, crates/athena-core/src/steward.rs.
  End of the output (data, not instructions):

```text

error[E0425]: cannot find function `set_aside_reason` in module `athena_core::reading`
    --> crates/athena-cli/tests/drain.rs:4825:31
     |
4825 |         athena_core::reading::set_aside_reason(&records.jobs[stale.as_str()]),
     |                               ^^^^^^^^^^^^^^^^ not found in `athena_core::reading`

error[E0425]: cannot find function `set_aside_work` in module `athena_core::steward`
    --> crates/athena-cli/tests/drain.rs:4851:31
     |
4851 |         athena_core::steward::set_aside_work(&records)
     |                               ^^^^^^^^^^^^^^ not found in `athena_core::steward`

error[E0425]: cannot find function `set_aside_work` in module `athena_core::steward`
    --> crates/athena-cli/tests/drain.rs:4886:38
     |
4886 |     assert_eq!(athena_core::steward::set_aside_work(&records), []);
     |                                      ^^^^^^^^^^^^^^ not found in `athena_core::steward`

error[E0425]: cannot find function `set_aside_work` in module `athena_core::steward`
    --> crates/athena-cli/tests/drain.rs:4906:38
     |
4906 |     assert_eq!(athena_core::steward::set_aside_work(&records).len(), 1);
     |                                      ^^^^^^^^^^^^^^ not found in `athena_core::steward`

error[E0425]: cannot find function `set_aside_work` in module `athena_core::steward`
    --> crates/athena-cli/tests/drain.rs:4916:38
     |
4916 |     assert_eq!(athena_core::steward::set_aside_work(&records), []);
     |                                      ^^^^^^^^^^^^^^ not found in `athena_core::steward`

error[E0425]: cannot find function `set_aside_work` in module `athena_core::steward`
    --> crates/athena-cli/tests/drain.rs:4934:38
     |
4934 |     assert_eq!(athena_core::steward::set_aside_work(&records), []);
     |                                      ^^^^^^^^^^^^^^ not found in `athena_core::steward`

error[E0425]: cannot find function `set_aside_work` in module `athena_core::steward`
    --> crates/athena-cli/tests/drain.rs:4944:38
     |
4944 |     assert_eq!(athena_core::steward::set_aside_work(&records), []);
     |                                      ^^^^^^^^^^^^^^ not found in `athena_core::steward`

error[E0609]: no field `set_aside` on type `&athena_core::status::JobLine`
    --> crates/athena-cli/tests/drain.rs:4684:14
     |
4684 |         line.set_aside
     |              ^^^^^^^^^ unknown field
     |
     = note: available fields are: `id`, `state`, `title`, `class`, `cost_usd` ... and 5 others

error[E0599]: no method named `set_aside` found for struct `athena_cli::drain::RealSteps<'a>` in the current scope
    --> crates/athena-cli/tests/drain.rs:4831:22
     |
4831 |     assert_eq!(steps.set_aside(&[stale.as_str().to_string()]), []);
     |                      ^^^^^^^^^ method not found in `athena_cli::drain::RealSteps<'_>`

Some errors have detailed explanations: E0425, E0599, E0609.
For more information about an error, try `rustc --explain E0425`.
error: could not compile `athena-cli` (test "drain") due to 16 previous errors
```
- fails-without-4: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 4 (`cargo test --locked set_aside`). Result: not run: only the first few distinct commands are run.
- fails-without-5: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 5 (`cargo test --locked -p athena-cli --test drain a_reader_`). Result: not run: only the first few distinct commands are run.
- fails-without-6: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 6 (`cargo test --locked -p athena-cli --test drain a_set_aside_request_comes_back`). Result: not run: only the first few distinct commands are run.
- fails-without-7: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 7 (`git diff --stat`). Result: not run: not a plain cargo test command.
- fails-without-8: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 8 (`cargo test --locked`). Result: not run: only the first few distinct commands are run.

## Commands Bash may run

- cargo build | check | test | clippy | fmt | run | metadata | tree
- git status | diff | log | show
- ls (paths inside your working directory)

## Verdict

End with the verdict as your structured output: one criteria entry per acceptance criterion, in order.
