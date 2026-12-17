# Job 20261216-203231-gkya: verify "Re-verify and land stale jobs whose files don't overlap main's changes"

## Request (verbatim)

> try again on 20261216-121048-gg00

## Reading (accepted by the user)

Retry of job 20261216-121048-gg00, redirected to the root cause its critic found. The seven evidence jobs were already read and grouped on their deliverables, but each went stale because a sibling landed disjoint governed content (the landing fingerprint's class: everything except records/ and owner paths). The fix is to carry a verified stale job onto the new main and re-verify it. The audience is the maintainer reading the drain log and tests.

Assumptions:
- Previous result, job 20261216-121048-gg00: it failed in planning with no candidate files, so there is no work to keep. Its critic's findings are addressed as follows. (1) The 'governed' misreading is fixed: governed content means the landing fingerprint class in crates/athena-git/src/attrs.rs:135-139, and admission::is_governance is not used. (2) The unproven root cause is replaced by one the evidence shows. (3) The retry-item finding (use the new job's reading, not the old job's) no longer applies, because no pre-start serialization check is built. (4) The directory-versus-file overlap finding no longer applies, because the is_governance narrowing is dropped.
- Root cause as read: land.rs reports staleness whenever the governed fingerprint on main differs from the job's base, even if the changed files are disjoint from the job's own diff. The evidence jobs were all pre-read retries, so drain.rs paths_disjoint and the topics.rs deliverables grouping already applied to them. Serializing by deliverables would have prevented none. Athena has no path to move verified work onto a new base. The producer must first check this against the cited records or HISTORY and state in the change how many of the seven the new rule would have rescued.
- Code survey: read crates/athena-cli/src/drain.rs (SHARED_APPEND_ONLY at 1083, paths_disjoint at 1107, pick_ahead at 3162) and crates/athena-git/src/attrs.rs (fingerprint at 139). The producer must read crates/athena-core/src/land.rs (plan and the stale outcome), crates/athena-core/src/run/mod.rs (go, landing and verification entry) and crates/athena-core/src/verify.rs. Entry point is the landing step of a verified job. The order is: fingerprint compare, then stale. The change adds: list files changed on main since the job's base, compare them to the job's candidate paths, and if disjoint re-apply the candidate on the new main, re-run the recorded checks and the verifier, then land. Otherwise queue one retry from the new base that keeps the original request. No record or data file is added, so no check_record_file or AnyRecord change is expected.
- Existing code: extend land.rs staleness handling and the landing path in crates/athena-core/src/run/mod.rs and crates/athena-git; reuse the fingerprint and classify code in crates/athena-git/src/attrs.rs and paths_disjoint-style path comparison. Do not add a second governed-path list.
- Term ladder: 'governed content' means the landing fingerprint's class, which is every path except records/ and owner paths. It does not mean the is_governance config-file list in admission.rs.
- Reused field: the stale outcome and 'governed content changed' reason text in land.rs is kept as is for the overlapping case. athena.toml and defaults.toml are not changed; Consumers: none found.
- The rule only widens landing, because it lets a stale job land after re-verification. It adds no refusal rule, so no refusal-rate figure applies.

## Acceptance criteria

1. [behavior] A new test, built from the recorded shape of one evidence job (a verified job with deliverables disjoint from a sibling's landed governed change), shows the job lands after re-running checks and verifier on the new main, with no new producer run. It must fail on the base. Run `cargo test` and the test named in the diff.
2. [behavior] A new test where main's changed files overlap the job's own changed paths shows exactly one retry queued from the new base with the original request kept, and nothing landed. Run `cargo test`.
3. [behavior] Existing parallel and serial landing tests still pass, and a max_concurrency 1 drain gives the same order and outcomes as before. Run `cargo test`.
4. [content] The diff in land.rs, run/mod.rs or drain.rs defines governed content through the attrs.rs fingerprint and classify, and reuses an existing path-overlap rule. It does not use admission::is_governance and adds no second hard-coded governed-path list.
5. [content] A new appended docs/decisions.md entry with a Provenance bullet states the root cause the evidence shows (stale from disjoint sibling landings, not from overlap, with how many of the seven evidence jobs it covers) and the rule. docs/design/parallel-jobs.md is updated to match. No existing decision entry is edited. docs/decision-links.toml changes only if the entry amends an earlier decision.
6. [content] CHANGELOG.md has an entry for an outside reader that names the same evidence-backed root cause and the fix, and claims nothing the data does not show.
7. [behavior] Athena's recorded fmt, clippy and test checks on the final tree pass. Nothing under records/, athena.toml or defaults.toml changes, and only the deliverables change.

## Expected deliverables

- crates/athena-core/src/land.rs (modify)
- crates/athena-core/src/run/mod.rs (modify)
- crates/athena-cli/src/drain.rs (modify)
- docs/design/parallel-jobs.md (modify)
- docs/decisions.md (modify)
- CHANGELOG.md (modify)
- docs/decision-links.toml (modify)
- crates/athena-git/src/lib.rs (modify)

## Out of scope

- Serializing jobs by overlapping deliverables before they start, and any use of admission::is_governance. Plan groups already do the overlap grouping. The prior candidate had no changes, so nothing from it is kept.
- Retrying the seven earlier stale jobs themselves (egnb, qbwe, h7je, k8mh, 0j4b, 042815-ntc7, 030952-0f7a); their changes are dropped.
- Changing athena.toml, defaults.toml, CI workflows or the [parallel] max_concurrency ceiling.
- Splitting drain.rs or any other refactor.
- Editing or annotating any existing entry in docs/decisions.md or anything under records/.

## User defaults that apply

- outcome-check: The outcome is the check behind the work, not the activity done. For audience-facing quality, a fresh model reader that took no part in the work rates the live result as a newcomer, and a rating below 4 of 5 blocks completion. Prose-only: no loop code computes the rating yet. Here: Criteria check a stale job landing after re-verification, not the existence of code.
- root-cause: Fix the root cause, not the symptom or the one instance that surfaced. The fault is fixed where it originates; when that lies outside the job's scope, name it and propose the fix rather than working around it. The change description names the root cause and why the change addresses it. The root-cause fix is the one focused change. Here: The fix targets the stale-on-disjoint-change gap shown by the evidence, not the one instance.
- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: Criteria require cargo test, clippy and fmt to pass.
- strangers: Code, commits, docs, and records are written for an outside reader. Here: The decision and CHANGELOG entries are written for an outside reader.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.


## Planned demonstrations (round 2)

A critic accepted these demonstrations before the change was made. Judge the request and the criteria first, and run each demonstration that applies to a behavior criterion. A changed file that was not planned, or a planned file that did not change, is a finding only when it leaves a criterion unshown or adds scope.

- Criterion 1: Two tests, run by one filter: the cli test `a_stale_job_on_disjoint_landings_is_carried_and_lands` is the proof that fails on the base by behavior; the core test `a_job_that_goes_stale_on_a_disjoint_landing_is_carried_and_lands_with_no_producer_run` proves the real no-producer carry on the merged tree. The core test's doc comment says its shape (a README change plus a sibling `docs/sibling.md`) is a made-up stand-in, because the evidence jobs' records are unreadable, and not a replay of a real job. Production entry points: `drain::drain` driving `Drain::attempts` (cli) and `Athena::stale_changes`, `Athena::retry`, `Athena::go` (core). Guards and preconditions: the job is `Closed(Stale)`, its candidate has a commit and no violations, the objects are present and `equivalent_base` finds a base on the head (run/mod.rs:612-635); the drain has an attempt left (`failures + 1 < ATTEMPTS`). Core flow: a repository from the minimal shape of run/tests.rs:309-356 (athena.toml, defaults.toml, README.md); the script's Verifier turn commits `docs/sibling.md` to the branch once (an AtomicBool), which is the sibling's landing and is disjoint from the README change; `ask` then `go` ends Stale with the reason `governed content changed ...` (land.rs:224-227, unchanged); then `Athena::stale_changes(job)`; then `retry` and `go` on the retry job. Cli flow: scripted `Steps` returns run results [Stale, Landed] and a canned `stale_changes` of candidate [src/a.rs], main [src/b.rs]. Run: `cargo test --locked stale_carry_tests`. Observes: Core: the first `go` is Stale. `stale_changes` is Some with candidate [README.md] and main [docs/sibling.md]. The retry job's request is `try again on <first job>` and its `go` ends Landed. Invocation counts: planner 0, producer 1 (no new producer run), verifier 2. The retry's UI lines include `merge` and `checks` (run/mod.rs:723-725 and the checks line, as run/tests.rs:8456-8463), so the checks ran on the merged tree. `done.verification` is present. The branch holds both `docs/sibling.md` and the README change, and `Records::load` shows the retry job landed. Cli: the call log is `read Queued`, `run job-a`, `stale_changes job-a`, `read Retry("job-a")`, `run job-b`, `land job-b`; one drain note says no governed file changed on the branch overlaps the job's files and that its candidate is carried; the report shows landed 1. All of it also passes under plain `cargo test --locked`.
  Fails without the behavior: On the base the cli test fails: `run_job` leaves Stale out of the retry set (drain.rs:1938-1946), so the log has no `read Retry` and no `land`, and the item ends Failed. The core test fails on the base only because `Athena::stale_changes` does not exist and the module does not compile there; the carry itself (retry, go, landing) already works on the base, so the core test is not the base-failing proof.
  Test seam: Production entries: `drain::drain` with `Drain::attempts` (cli module added by step 7) and `Athena::stale_changes`, `retry`, `go` on a real git repository built in the test (core module added by step 4). Doubles: `athena_agent::fake::FakeAgentDriver` with a script of canned reader, producer and verifier turns, injected through `crate::test_support::make_athena` (exists, test_support.rs:893; compiled under `cfg(test)`, lib.rs:164). The sibling landing is a real git commit made inside the script's Verifier turn. In the cli, a scripted `Steps` returns canned `Run`, `Read`, `Landing` and `stale_changes` answers (pattern of the unit `Stub`, drain.rs:5346, exists). It holds no decision: the overlap rule `stale_paths`, the retry choice and the hold skip are real drain code. `Athena::stale_changes` and `Steps::stale_changes` are added by steps 3 and 5.
- Criterion 2: Cli test `a_stale_job_whose_paths_overlap_the_branch_gets_exactly_one_retry_and_lands_nothing`: scripted `Steps` run results [Stale, Stale], canned `stale_changes` of candidate [src/a.rs], main [src/a.rs, docs/x.md], and `held` answering held once a run was made (this covers the `carrying` skip). Calls `drain(&steps, limits, &Quiet)`. The second outcome is canned and is not the evidence for 'nothing landed'; the cli test shows the drain's own decisions (one retry read, no third attempt, no land call). Core test `a_job_that_goes_stale_on_an_overlapping_landing_gets_one_retry_with_its_request_kept_and_lands_nothing_before_it_is_verified`: the Verifier hook commits a conflicting README edit (`# Demo` plus a different line) instead of the sibling file. The test reads `stale_changes` (candidate [README.md], main [README.md]); asserts that nothing landed after the stale attempt (no `Landed` job in `Records::load`, the stale job's landing not attempted, the branch tip is the sibling's commit, the README is the sibling's text); then runs `retry` and `go`. The script records the producer prompt, as `Seen` does in run/tests.rs:11826. Guards: the same `stale_seed` preconditions; `ATTEMPTS = 2`. Run: `cargo test --locked stale_carry_tests`. Observes: Cli: exactly one `read Retry("job-a")`, exactly one `stale_changes` call (the second stale outcome ends the item without asking again), two `run` calls, no `land`, a note that names `src/a.rs`, and the item ends Failed after the second attempt with no third read (drain.rs:2208-2226). Core: after the first `go` the stale job is `Closed(Stale)` with landing not attempted and nothing landed. Records then hold exactly two jobs for the request. The retry's request starts `try again on <first job>`, and its producer prompt contains the original request text and the conflicted path `README.md` (`StaleSeed::Conflict`, run/mod.rs:649-667, 1261-1269). Producer runs are 2, so the conflict started the seeded producer. The script's producer resolves the conflict, real checks and the real verifier run, and the retry ends Landed, so the retry lands only after its own re-verification. This is the narrower meaning of 'nothing landed' the user is asked to accept.
  Fails without the behavior: On the base the cli log has zero `read Retry`: the second attempt is a bare `go` on the closed job, so the test fails on its `read Retry` count and its `stale_changes` count. In core the module does not build because `stale_changes` does not exist.
  Test seam: Same real seams as criterion 1: core `go`/`retry`/`stale_changes` over `make_athena` with a scripted `FakeAgentDriver`, and `drain::drain` over a scripted `Steps`, all added by steps 3 to 7. The `held` canned answer is a flag that switches on after the first run; it holds no logic. The overlap list comes from the real `stale_paths`, not from the double.
- Criterion 3: Run the whole suite. Existing tests that guard the old paths stay unchanged: tests/drain.rs `a_timed_out_run_is_retried_to_resume_from_its_kept_work` (1823), `a_run_with_no_outcome_is_run_again_and_never_retried` (1841), `every_item_failing_twice_is_passed_over_and_none_stops_the_batch` (1689), `items_are_worked_in_plan_order_not_oldest_first` (360), `the_drain_dispatches_in_the_order_the_plan_showed_and_reports_the_turns_it_took` (477), and the Lane and World concurrent doubles in drain.rs; run/tests.rs `two_jobs_plan_together_and_build_one_after_the_other` (11822) and `stale_seed_*` (8511-8720); the land.rs `plan` tests; lifecycle.rs. One new cli test, `a_drain_that_never_sees_a_stale_job_asks_for_no_stale_changes_and_logs_as_before`, scripts run results [Failed, Landed]: the log must equal the pre-change shape (`read Queued`, `run`, `read Retry`, `run`, `land`) with zero `stale_changes` calls. Entry: `drain::drain`, which both the serial path (drain.rs:3297) and `drain_concurrent` (3310) reach through `Drain::work`. The claim is exact: with `[parallel] max_concurrency = 1` the order and outcomes are identical to the base unless a run returns Stale. A serial drain can still see Stale, from a hand commit of governed content during a run, a branch switch (run/close.rs:278-294), a moved classification (land.rs:200-206) or a records replay conflict (land.rs:213-217); such an item is now retried once when `stale_changes` is Some, where before it ended Failed. D198 and the CHANGELOG say so. Run: `cargo test --locked`. Observes: All existing tests pass unchanged. The new log test shows the same call log, order and report as before and no `stale_changes` call. The new branch is reachable only when a run returns Stale.
  Fails without the behavior: If Stale were retried without the `stale_changes` guard, or the retry set were widened to other outcomes, `a_run_with_no_outcome_is_run_again_and_never_retried` and the new log test would fail with an extra read or a `stale_changes` call.
  Test seam: The existing suite and its existing fakes: `Stub` in tests/drain.rs:41, `Fixture` and `Scenario` in tests/common/mod.rs (exist, not edited), and the scripted Steps of `drain::stale_carry_tests` added by step 7. Entry: `drain::drain` and `Drain::attempts`.
- Criterion 4: Review the diff, then run the land.rs tests. `governed_changes_since` calls `athena_git::attrs::classify` and keeps `PathClass::Governed`. The overlap is the existing `stale_paths` in drain.rs. A search of the diff for `is_governance` and for a new path-list constant finds nothing. The tests use `repo()` (a `.gitattributes` with `athena-exclude`, as land.rs:814-826) and a second repository with an `athena-readonly` rule. The realistic branch is: base P; a sibling job landing (`docs/sibling.md`, trailer `Athena-Job`); a records-only commit (`records/x.json`); an intervention commit editing the excluded path; a hand governed edit. It differs from the real repository in having no `athena/records` branch and no squash merges. Entry: `land::governed_changes_since(git, base, head)` on a temp repository (`Git::isolated`, as land.rs:814-856). Run: `cargo test --locked governed_changes_since`. Observes: The result is exactly the governed paths (`docs/sibling.md` and the hand edit). The `records/` path, the excluded path and the readonly path are left out. A path Governed under the base's rules but excluded under the head's rules still follows the base's rules, as `plan` does (land.rs:196-206). `git diff -- crates/athena-core/src/land.rs crates/athena-core/src/run/mod.rs crates/athena-cli/src/drain.rs` shows no `is_governance` and no new path list.
- Criterion 5: Review the diff, then `cargo test --locked` (the decision-links reconcile check and the xtask policy scans parse these files). docs/decisions.md gets one new entry, D198 (D197 is the last, at line 5934), appended at the end in the form of D197 (Case, Decision, Alternatives, Tradeoff, Reversal cost, Provenance). The Provenance bullet states the root cause the code shows (the drain never retried a stale job, drain.rs:1938-1946, although `athena retry` already carries one, run/mod.rs:605-669, so a job stale from other landings was dropped and not carried), the rule, the unchanged landing gate, what was read and run, and that the count of the seven evidence jobs is 'not measured' because their ids occur in no readable file. It also says the criterion-1 test shape is a stand-in, names the serial causes of Stale, states the narrower meaning of 'nothing landed', and states that no test joins the real drain with a real stale job. It says 'Amends D10'. docs/decision-links.toml gains one `[[link]] older = "D10" newer = "D198" status = "amended"`, placed before the [[governs]] table. docs/design/parallel-jobs.md is updated at section 3 (line 122), section 7 points 3 and 4 and 'Consequence for use' (365-385), and alternative E (549), to say that the drain carries a stale job whose kept candidate can be merged, and that `athena retry` is the same path by hand. Run: `git diff -- docs/decisions.md docs/decision-links.toml docs/design/parallel-jobs.md`. Observes: The decisions.md diff shows only added lines at the end. The link resolves, so the decision-links check passes, and `cargo test --locked` passes (including the xtask boundary-word and personal-data scans).
- Criterion 6: Review the diff. One entry is added at the top of `### Changed` under `[Unreleased]` (CHANGELOG.md:17), in the form of the entries there. It gives the request (a retry of job 20261216-121048-gg00; this is job 20261216-203231-gkya), the root cause (the drain gave up on a verified job that went stale because other governed files landed, though the carry existed by hand), the fix, what is not done, the limits (evidence count not measured; the made-up stand-in shape; the drain's choice and the real carry are tested apart; overlap and disjoint both take one retry), and the tests. Run: `git diff -- CHANGELOG.md`. Observes: The entry names the same root cause as D198, reports the evidence count as 'not measured' (the seven job ids are in no readable file), claims no rescue count, says that serial drains can now carry the serial causes of Stale, and makes no refusal-rate claim.
- Criterion 7: Run the three recorded checks on the final tree in turn, then `git status` and `git diff --stat`. Guards: the tree is the producer's final candidate; the checks are the ones Athena runs for the change capability. Precondition: the candidate tree holds the steps' edits; the new test modules are compiled by `cargo test --locked`, so they sit inside the check. Run: `cargo test --locked`. Observes: `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings` and `cargo test --locked` all pass. `git status` lists only crates/athena-core/src/land.rs, crates/athena-core/src/run/mod.rs, crates/athena-cli/src/drain.rs, docs/decisions.md, docs/decision-links.toml, docs/design/parallel-jobs.md and CHANGELOG.md. It lists nothing under records/, nothing under crates/athena-cli/tests/, no run/tests.rs, no athena-git/src/lib.rs, and not athena.toml or defaults.toml.
  Fails without the behavior: A formatting difference fails `cargo fmt --all --check`. A warning such as an unused `StaleChanges` field or a helper with no caller fails clippy under `-D warnings`. A changed drain order or outcome fails `cargo test`. A test file added outside the deliverables shows in `git status` and breaks the 'only the deliverables change' half.
  Test seam: Production entry: the recorded checks Athena runs on the candidate tree, and `git status` on that tree. These are the real commands; there is no double, and the verifier runs them itself. The seam exists today, since the checks are configured in athena.toml.

Planned files:

- crates/athena-core/src/land.rs (modify)
- crates/athena-core/src/run/mod.rs (modify)
- crates/athena-cli/src/drain.rs (modify)
- docs/decisions.md (modify)
- docs/decision-links.toml (modify)
- docs/design/parallel-jobs.md (modify)
- CHANGELOG.md (modify)

## Replay of accepted readings

Athena ran the newest accepted readings through the base and the candidate reading rules: 0 of 50 are newly refused by the candidate and were accepted by the base. This is within the allowed share, so the job is not held.

## The change

Base 5cd9d8d883c6 → candidate 646a2981fc45. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md                      |   1 +
 crates/athena-cli/src/drain.rs    | 405 +++++++++++++++++++++++++-
 crates/athena-core/src/land.rs    | 114 +++++++-
 crates/athena-core/src/run/mod.rs | 591 +++++++++++++++++++++++++++++++++++++-
 docs/decision-links.toml          |   7 +
 docs/decisions.md                 |  80 ++++++
 docs/design/parallel-jobs.md      |  37 ++-
 7 files changed, 1205 insertions(+), 30 deletions(-)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261216-203231-gkya/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261216-203231-gkya/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/49966439363 for 646a2981fc45154e46479b6408b420bec6ef8646)
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/49966439363 for 646a2981fc45154e46479b6408b420bec6ef8646)
- test: `cargo test --locked` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/49966439363 for 646a2981fc45154e46479b6408b420bec6ef8646)
- ci-result: `not a check` passed (Check results for 646a2981fc45154e46479b6408b420bec6ef8646 come from the CI run https://github.com/doodla/athena/actions/runs/49966439363 (924s): fmt success, clippy success, test success.)
- criteria-left-to-athena-checks: `not a check` passed (the producer left these criteria to Athena's recorded checks (fmt, clippy, the full test suite); judge them yourself from the recorded check results: A new test, built from the recorded shape of one evidence job (a verified job with deliverables disjoint from a sibling's landed governed change), shows the job lands after re-running checks and verifier on the new main, with no new producer run. It must fail on the base. Run `cargo test` and the test named in the diff.; A new test where main's changed files overlap the job's own changed paths shows exactly one retry queued from the new base with the original request kept, and nothing landed. Run `cargo test`.; Existing parallel and serial landing tests still pass, and a max_concurrency 1 drain gives the same order and outcomes as before. Run `cargo test`.)
- fails-without-1: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 1, 2 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test --locked stale_carry_tests`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/drain.rs, crates/athena-core/src/land.rs, crates/athena-core/src/run/mod.rs, docs/decision-links.toml, docs/decisions.md, docs/design/parallel-jobs.md.
  End of the output (data, not instructions):

```text
error[E0425]: cannot find function `governed_changes_since` in this scope
    --> crates/athena-core/src/land.rs:1373:13
     |
1373 |             governed_changes_since(&git, &base, &head).unwrap(),
     |             ^^^^^^^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `governed_changes_since` in this scope
    --> crates/athena-core/src/land.rs:1395:13
     |
1395 |             governed_changes_since(&git, &base, &head).unwrap(),
     |             ^^^^^^^^^^^^^^^^^^^^^^ not found in this scope

error[E0599]: no method named `stale_changes` found for struct `Athena` in the current scope
    --> crates/athena-core/src/run/mod.rs:3102:14
     |
3101 |           let changes = athena
     |  _______________________-
3102 | |             .stale_changes(first.as_str())
     | |             -^^^^^^^^^^^^^ method not found in `Athena`
     | |_____________|
     |
     |
    ::: crates/athena-core/src/lib.rs:229:1
     |
 229 |   pub struct Athena {
     |   ----------------- method `stale_changes` not found for this struct

error[E0599]: no method named `stale_changes` found for struct `Athena` in the current scope
    --> crates/athena-core/src/run/mod.rs:3143:24
     |
3143 |         assert!(athena.stale_changes(retry.job.as_str()).unwrap().is_none());
     |                        ^^^^^^^^^^^^^ method not found in `Athena`
     |
    ::: crates/athena-core/src/lib.rs:229:1
     |
 229 | pub struct Athena {
     | ----------------- method `stale_changes` not found for this struct

error[E0599]: no method named `stale_changes` found for struct `Athena` in the current scope
    --> crates/athena-core/src/run/mod.rs:3158:14
     |
3157 |           let changes = athena
     |  _______________________-
3158 | |             .stale_changes(first.as_str())
     | |             -^^^^^^^^^^^^^ method not found in `Athena`
     | |_____________|
     |
     |
    ::: crates/athena-core/src/lib.rs:229:1
     |
 229 |   pub struct Athena {
     |   ----------------- method `stale_changes` not found for this struct

   Compiling athena-cap-change v0.1.0 (<job>/revert/crates/athena-cap-change)
   Compiling athena-cap-study v0.1.0 (<job>/revert/crates/athena-cap-study)
   Compiling athena-cli v0.1.0 (<job>/revert/crates/athena-cli)
Some errors have detailed explanations: E0425, E0599.
For more information about an error, try `rustc --explain E0425`.
error: could not compile `athena-core` (lib test) due to 8 previous errors
warning: build failed, waiting for other jobs to finish...
```
- fails-without-3: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 3, 7 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test --locked`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/drain.rs, crates/athena-core/src/land.rs, crates/athena-core/src/run/mod.rs, docs/decision-links.toml, docs/decisions.md, docs/design/parallel-jobs.md.
  End of the output (data, not instructions):

```text
    --> crates/athena-cli/src/drain.rs:6774:9
     |
6774 | /         fn stale_changes(&self, job: &str) -> Option<StaleChanges> {
6775 | |             self.calls.borrow_mut().push(format!("stale_changes {job}"));
6776 | |             self.stale.clone()
6777 | |         }
     | |_________^ not a member of trait `Steps`

error[E0425]: cannot find type `StaleChanges` in this scope
    --> crates/athena-cli/src/drain.rs:6691:23
     |
6691 |         stale: Option<StaleChanges>,
     |                       ^^^^^^^^^^^^ not found in this scope
     |
help: you might be missing a type parameter
     |
6688 |     struct Scripted<StaleChanges> {
     |                    ++++++++++++++

error[E0422]: cannot find struct, variant or union type `StaleChanges` in this scope
    --> crates/athena-cli/src/drain.rs:6703:54
     |
6703 |                 stale: stale.map(|(candidate, main)| StaleChanges {
     |                                                      ^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find type `StaleChanges` in this scope
    --> crates/athena-cli/src/drain.rs:6774:54
     |
6774 |         fn stale_changes(&self, job: &str) -> Option<StaleChanges> {
     |                                                      ^^^^^^^^^^^^ not found in this scope
     |
help: you might be missing a type parameter
     |
6725 |     impl<StaleChanges> Steps for Scripted {
     |         ++++++++++++++

error[E0599]: no method named `stale_changes` found for struct `drain::RealSteps<'a>` in the current scope
    --> crates/athena-cli/src/drain.rs:6995:23
     |
4564 | pub struct RealSteps<'a> {
     | ------------------------ method `stale_changes` not found for this struct
...
6995 |         assert!(steps.stale_changes("20261216-100000-abcd").is_none());
     |                       ^^^^^^^^^^^^^ method not found in `drain::RealSteps<'_>`

   Compiling athena-core v0.1.0 (<job>/revert/crates/athena-core)
error[E0599]: no method named `stale_changes` found for struct `drain::RealSteps<'a>` in the current scope
    --> crates/athena-cli/src/drain.rs:6996:23
     |
4564 | pub struct RealSteps<'a> {
     | ------------------------ method `stale_changes` not found for this struct
...
6996 |         assert!(steps.stale_changes("not-a-job").is_none());
     |                       ^^^^^^^^^^^^^ method not found in `drain::RealSteps<'_>`

   Compiling athena-cap-change v0.1.0 (<job>/revert/crates/athena-cap-change)
Some errors have detailed explanations: E0407, E0422, E0425, E0599.
For more information about an error, try `rustc --explain E0407`.
error: could not compile `athena-cli` (lib test) due to 6 previous errors
warning: build failed, waiting for other jobs to finish...
```

## Commands Bash may run

- cargo build | check | test | clippy | fmt | run | metadata | tree
- git status | diff | log | show
- ls (paths inside your working directory)

## Verdict

End with the verdict as your structured output: one criteria entry per acceptance criterion, in order.
