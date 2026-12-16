# Job 20261216-124855-1ebq: verify "Keep the pushed work-branch head an ancestor when landing rebuilds"

## Request (verbatim)

> try again on 20261216-121001-n2d5

## Reading (accepted by the user)

Retry of job 20261216-121001-n2d5, which died in planning (structured-output retries exhausted), so no code was written. Same goal: the post-merge rebuild of the local branch is given the remote work-branch head and keeps it as an ancestor, so the next push is a fast-forward, with no new refusal rule. The plan is kept small to avoid another oversized plan.

Assumptions:
- Goal and audience: the person running Athena, who today must merge by hand when a landing push is rejected as non-fast-forward after the local branch was rebuilt onto main's merge commit; the verifier judges the result.
- Code survey: crates/athena-core/src/gh/landing.rs (Athena::land_pr ~835-961 calls after_merge at 959; after_merge 966-991 calls resync_onto_merge), crates/athena-core/src/land.rs (resync_onto_merge 340-368 takes the repository lock, calls resync_tip(git, head, landed, merged, sign), then reset_keep; resync_tip builds the new tip), crates/athena-gate/src/landing_tests.rs (landing tests), existing rebase_tests fixtures in landing.rs (repo(), job_commit, outside) and crates/athena-core/src/land.rs fixtures. No record or data file is added under crates/, so check_record_file/AnyRecord are not affected.
- Environment: the push goes to the repository's origin on the hosting site with the user's credential (write to the work branch); tests use local bare repositories as origin only, no network, no CI workflow change. Records are not read or written beyond existing fixtures.
- Job 20261216-121001-n2d5 findings addressed: the planning-stage error is not repeated by this reading's scope (the planner schema fix is a separate job and out of scope here); round-2 critic findings are fixed by design: (a) gh/mod.rs is not touched; (b) any keep of the pushed head is made only when the gate's own cutover state is Shown with c0 an ancestor of head (athena_gate::attribution::cutover_state), otherwise nothing is kept and nothing is pushed, with a test for config-names-cutover-but-no-manifest; (c) a hand-merged side branch is covered by a test or by accepting a first-parent merge only when it has the keep shape; (d) the no-origin test commits the same cutover athena.toml so only the missing origin skips remote work; (e) the error text on a refused rebuild says the merge is done, which branch was refused, and that `athena land <job>` reruns the rebuild, asserted in the failed-push test; (f) the claim about the repository lock is corrected, or the head is read under the lock; (g) no job-id filter on rebuild_after_merge.
- Root cause to name in the change: the remote work-branch head is not an input to the post-merge rebuild, and the push is treated as the last step, so the local branch moves before the push and diverges from the remote.
- Jobs 20261215-072127-qat6, 20261109-152932-vcpz and 20261216-034340-6mrx are references only; their landed work stays untouched.
- Defaults applied: tested (cargo fmt/clippy/test), mechanism (the behavior is enforced by code and tests, not prose), outcome-check; no refusal rule is added so no refusal-rate figure applies.

## Acceptance criteria

1. [behavior] A new test in crates/athena-core/src/gh/landing.rs builds a bare origin with a pushed work-branch head, runs the post-merge rebuild with a cutover config and shown records state, and asserts the pushed head is an ancestor of the local branch and that pushing is a fast-forward; also asserts the next pull request head passes the CI head check (check_pr_head or its first-parent fingerprint comparison) with no offence. Run `cargo test -p athena-core landing`. It fails when the ancestor logic is reverted.
2. [behavior] A second test covers a rejected push: the local branch stays where it was before the rebuild, the error says the merge is done, names the refused branch and says `athena land <job>` reruns the rebuild, and the next attempt succeeds. Run `cargo test -p athena-core landing`.
3. [behavior] A test covers a repository with no origin (fixture commits the same cutover athena.toml and shown state, so only the missing origin skips remote work): the rebuild completes locally as before and pushes nothing. Run `cargo test -p athena-core landing`.
4. [behavior] A test covers a config that names a cutover job but has no shown manifest: no keep is made and nothing is pushed. Run `cargo test -p athena-core landing`.
5. [content] The diff in crates/athena-core/src/gh/landing.rs and crates/athena-core/src/land.rs gives the rebuild the remote work-branch head as an input, and the local branch moves only after the push succeeds. The diff adds no new check that refuses or holds a landing on a permission probe, and does not touch crates/athena-core/src/gh/mod.rs.
6. [content] A new appended entry in docs/decisions.md with a Provenance bullet names the root cause (remote head not an input to the rebuild; push treated as the last step), and CHANGELOG.md records the change. No existing decision entry and no file under records/ is edited.
7. [behavior] `cargo fmt --check`, `cargo clippy` and `cargo test` pass (Athena's recorded checks on the final tree).

## Expected deliverables

- crates/athena-core/src/gh/landing.rs (modify)
- crates/athena-core/src/land.rs (modify)
- crates/athena-gate/src/landing_tests.rs (modify)
- CHANGELOG.md (modify)
- docs/decisions.md (modify)

## Out of scope

- New refusal or preflight rules that hold landing on a permission probe
- Fixing the planner's structured-output retry handling (separate job; the cause of the earlier failure)
- Changes to crates/athena-core/src/gh/mod.rs
- Changes to docs/design/restart-tolerance.md, docs/design/async-drain.md and docs/decision-links.toml from job 20261215-072127-qat6 (kept as landed)
- Changes to crates/athena-core/src/introspect.rs from job 20261109-152932-vcpz (kept as landed)
- Changes to crates/athena-core/src/reading.rs, reading/surveys.rs, reading/terms.rs and tests/refusal_corpus.rs from job 20261216-034340-6mrx (kept as landed)
- Edits to existing entries of docs/decisions.md, anything under records/, athena.toml, defaults.toml and workflows
- Prompt files
- The earlier job 20261216-121001-n2d5 candidate: it recorded no changed files, so nothing is kept or dropped

## User defaults that apply

- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: fmt, clippy and test criterion plus new tests for each exit
- outcome-check: The outcome is the check behind the work, not the activity done. For audience-facing quality, a fresh model reader that took no part in the work rates the live result as a newcomer, and a rating below 4 of 5 blocks completion. Prose-only: no loop code computes the rating yet. Here: criteria assert the pushed head is an ancestor and the push is a fast-forward, not that wiring exists
- mechanism: Rules that matter are enforced by mechanism, or explicitly marked prose-only. Here: behavior enforced by code and tests
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.


## Planned demonstrations (round 2)

A critic accepted these demonstrations before the change was made. Judge the request and the criteria first, and run each demonstration that applies to a behavior criterion. A changed file that was not planned, or a planned file that did not change, is a finding only when it leaves a criterion unshown or adds scope.

- Criterion 1: New test gh::landing::keep_tests::a_rebuild_keeps_the_pushed_head_of_a_stacked_job_so_its_next_landing_is_a_fast_forward. It builds a cutover world: bare origin, work repository, job C0 landed through GitLandingRecords::for_remote with a host squash c0 and import_at_cutover (pattern of reconcile.rs:874-922), and athena.toml with [history] cutover_job committed at c0. Job B and job C landing commits are built with the pr_check.rs helpers (reading, dispatch, amend-in the real fingerprint, pr_check.rs:209-265 and 362-387), plus a records-only commit R and an intervention commit I, giving c0>H_B>X>R>I. C is published only (land_pr with merge_via_rest false, a copy of land_through_pr, test_support.rs:620-669), so athena/C=X with an Open link. B is landed with land_through_pr, so origin/main=M. The test asserts cutover_state is Shown, then calls Athena::rebuild_after_merge(B, H_B, M, Quiet). Run: `cargo test -p athena-core landing`. Observes: Asserts: is_ancestor(X, local head) and is_ancestor(M, head); bare athena/C is a commit X' with is_ancestor(X, X'), accepted by a plain git push, and check_push(remote X, local X') is Ok; R' and I' are absent from the bare repository; bare athena/B is still H_B; landed_commit_for(head, C) equals X'; check_pr_head(git, M, X') passes with no offence, its last JobLanding is job C, and pr_commits lists JobLanding for B and C and RecordsOnly for K; finally land_through_pr(C, X', base M) returns Landed with a merged commit, which runs the real land_pr head check, GitLandingRecords.intent and landing on the kept range.
  Fails without the behavior: With the keep removed (empty published map), X is no ancestor of the head, athena/C stays X, landed_commit_for gives X2 which differs from the remote head, and land_through_pr bails with 'is not the job's landing commit' (landing.rs:229-237).
  Test seam: Production entry Athena::rebuild_after_merge (added by step 3), the only caller path of after_merge (landing.rs:966). Guards and preconditions built for real: cutover_job_for Some, cutover_state Shown{c0}, c0 an ancestor, origin passes own_origin_url, athena/C on the remote with an Open link. Fixtures: local bare repositories, Git::isolated, an Athena from make_athena (test_support.rs:893, exists) over the state root passed to land_through_pr, FakeHost (test_support.rs:188, exists). No double. The cutover world, the job-landing helper and publish_only are new test code in step 6.
- Criterion 2: Same world. Before the first attempt the test creates the file refs/heads/athena/<C>.lock inside the bare origin, so git's ref lock fails inside GitRemote::push. It calls rebuild_after_merge and asserts an Err. It then removes the lock file and calls it again. Run: `cargo test -p athena-core landing`. Observes: The error text contains 'merged', 'athena/<C>' and 'athena land <B>'. The local head equals the head read before the call and the working tree is unchanged. Bare athena/C is still X and origin/main is still M. The second attempt returns Ok, the head descends from X and M, and athena/C equals the X' on the local head's first-parent chain. A hang would show a deadlock if the repository lock were held across the push.
  Fails without the behavior: If reset_keep ran before the push, the head would differ from the pre-call head; if the error lacked the branch or the `athena land` hint, the substring assertions fail.
  Test seam: Production entry Athena::rebuild_after_merge with the real GitRemote against a bare origin. The rejection is created by a lock file in the bare repository (real git behavior), so there is no double. The fixture is the step 6 world builder.
- Criterion 3: New test a_repository_with_no_origin_is_rebuilt_locally_and_pushes_nothing. The same Shown world (same cutover athena.toml committed, c0 an ancestor of the head), then `git remote remove origin` in the work repository. The test asserts cutover_state is still Shown after the removal, so only the missing origin skips remote work, then calls rebuild_after_merge. Run: `cargo test -p athena-core landing`. Observes: Ok. The new head has the same tree as resync_tip(git, head, H_B, M, false) computes before the call (trees compared, not hashes, because commit times differ); there is no merge commit in M..head; H_B is not an ancestor; the bare repository still has athena/C=X, athena/B=H_B and main=M.
  Fails without the behavior: If own_origin_url's Err were propagated the test returns Err; if a push were tried the bare athena/C would move.
  Test seam: Production entry Athena::rebuild_after_merge; its own_origin_url(OWN_REMOTE) check yields no remote. Fixture: real git remove. resync_tip (land.rs:247) is the oracle and exists. The existing after_merge_tests (no origin, job j1) also run unchanged.
- Criterion 4: New test a_config_naming_a_cutover_job_without_a_shown_manifest_keeps_and_pushes_nothing. The same world but import_at_cutover is not run: athena.toml names the cutover job and the landing record exists, so cutover_state is Pending{c0}, asserted as a precondition. rebuild_after_merge runs with a real origin and athena/C=X present. Run: `cargo test -p athena-core landing`. Observes: Ok. No commit with two parents in M..head, X is not an ancestor, the tree equals resync_tip's, and bare athena/C is still X.
  Fails without the behavior: If the gate trusted the config key alone, a keep commit would be made and athena/C would move.
  Test seam: Production entry Athena::rebuild_after_merge guarded by athena_gate::attribution::cutover_state (exists). Fixture: the world builder with the import step skipped (step 6). No double.
- Criterion 5: Read the diff. land.rs gains resync_tip_keeping (takes a map of replayed commit to the remote branch and head that holds it), rebuild_after_merge and the private rebuild; landing.rs changes one call in after_merge plus tests. The only new bail! sites are the push-refused, head-moved and reset-after-push errors inside the rebuild. No permission probe or hold is added. Run: `git diff --stat`. Observes: The stat lists only landing.rs, land.rs, the gate's landing_tests.rs, CHANGELOG.md and docs/decisions.md. `git diff -- crates/athena-core/src/gh/mod.rs` is empty. In the diff the rebuild reads remote heads before it plans and reset_keep comes after the pushes. cargo test -p athena-gate landing_tests also passes the new gate test a_keep_merge_with_the_first_parents_tree_is_accepted, which shows the existing gate accepts K with no gate source edit.
- Criterion 6: Read the new last entry of docs/decisions.md (the number after the highest, D195 at line 5840 at the base; confirm with grep -n '^## D' docs/decisions.md) and the new bullet at the top of ### Changed under [Unreleased] in CHANGELOG.md. Run: `git diff --stat`. Observes: The decisions entry has decision, alternatives, tradeoff, reversal cost and a Provenance bullet naming the root cause (the remote work-branch head was not an input to the post-merge rebuild, and the push was treated as the last step). decisions.md shows only added lines at the end, CHANGELOG.md one added bullet, and no path under records/ appears.
- Criterion 7: Run Athena's recorded checks on the final tree: cargo fmt --all --check, cargo clippy --all-targets --locked -- -D warnings, cargo test --locked. The new tests live in existing modules (land.rs tests, gh/landing.rs keep_tests, the gate's landing_tests.rs), so no new test target is added. Run: `cargo test --locked`. Observes: All three pass, including the existing callers of resync_onto_merge and resync_tip (trailer_stop.rs:134, run/tests.rs:8549, 8611, 8652) and after_merge_tests.
  Fails without the behavior: If the wrappers changed behavior, those existing tests would fail; a lock taken twice without release would hang the new tests.
  Test seam: Existing suites; callers listed in dependents.

Planned files:

- crates/athena-core/src/land.rs (modify)
- crates/athena-core/src/gh/landing.rs (modify)
- crates/athena-gate/src/landing_tests.rs (modify)
- CHANGELOG.md (modify)
- docs/decisions.md (modify)

## Replay of accepted readings

Athena ran the newest accepted readings through the base and the candidate reading rules: 0 of 50 are newly refused by the candidate and were accepted by the base. This is within the allowed share, so the job is not held.

## The change

Base e8976764ac8a → candidate c95a1259c3ba. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md                            |   1 +
 crates/athena-core/src/gh/landing.rs    | 716 +++++++++++++++++++++++++++++++-
 crates/athena-core/src/land.rs          | 493 +++++++++++++++++++++-
 crates/athena-gate/src/landing_tests.rs |  51 +++
 docs/decisions.md                       |  49 +++
 5 files changed, 1290 insertions(+), 20 deletions(-)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261216-124855-1ebq/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261216-124855-1ebq/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/49826935382 for c95a1259c3baa96a5a147f8c183f0d73747460fb)
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/49826935382 for c95a1259c3baa96a5a147f8c183f0d73747460fb)
- test: `cargo test --locked` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/49826935382 for c95a1259c3baa96a5a147f8c183f0d73747460fb)
- ci-result: `not a check` passed (Check results for c95a1259c3baa96a5a147f8c183f0d73747460fb come from the CI run https://github.com/doodla/athena/actions/runs/49826935382 (1316s): fmt success, clippy success, test success.)
- criteria-left-to-athena-checks: `not a check` passed (the producer left these criteria to Athena's recorded checks (fmt, clippy, the full test suite); judge them yourself from the recorded check results: `cargo fmt --check`, `cargo clippy` and `cargo test` pass (Athena's recorded checks on the final tree).)
- fails-without-1: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 1, 2, 3, 4 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-core landing`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-core/src/gh/landing.rs, crates/athena-core/src/land.rs, docs/decisions.md.
  End of the output (data, not instructions):

```text
     |   ----------------- method `rebuild_after_merge` not found for this struct
     |
help: there is a method `after_merge` with a similar name, but with different arguments
    --> crates/athena-core/src/gh/landing.rs:966:5
     |
 966 | /     pub(crate) fn after_merge(
 967 | |         &self,
 968 | |         report: &PrReport,
 969 | |         landed: Option<&str>,
...    |
 972 | |         ui: &dyn Ui,
 973 | |     ) -> Result<()> {
     | |___________________^

error[E0425]: cannot find function `resync_tip_keeping` in this scope
   --> crates/athena-core/src/land.rs:716:20
    |
716 |         let kept = resync_tip_keeping(&git, &head, &landed, &squash, &BTreeMap::new(), false)
    |                    ^^^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `resync_tip_keeping` in this scope
   --> crates/athena-core/src/land.rs:723:20
    |
723 |         let kept = resync_tip_keeping(&git, &head, &landed, &squash, &elsewhere, false)
    |                    ^^^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `resync_tip_keeping` in this scope
   --> crates/athena-core/src/land.rs:734:13
    |
734 |             resync_tip_keeping(&git, &plain, &landed, &squash, &BTreeMap::new(), false).unwrap(),
    |             ^^^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `resync_tip_keeping` in this scope
   --> crates/athena-core/src/land.rs:745:20
    |
745 |         let kept = resync_tip_keeping(&git, &head, &landed, &squash, &published_at(&pushed), false)
    |                    ^^^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `resync_tip_keeping` in this scope
   --> crates/athena-core/src/land.rs:791:13
    |
791 |             resync_tip_keeping(&git, &head, &landed, &squash, &published_at(&pushed), false)
    |             ^^^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `resync_tip_keeping` in this scope
   --> crates/athena-core/src/land.rs:798:22
    |
798 |         let second = resync_tip_keeping(&git, &head, &landed, &squash, &after, false)
    |                      ^^^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `resync_tip_keeping` in this scope
   --> crates/athena-core/src/land.rs:813:21
    |
813 |         let third = resync_tip_keeping(&git, &head, &landed, &squash, &after, false)
    |                     ^^^^^^^^^^^^^^^^^^ not found in this scope

Some errors have detailed explanations: E0422, E0425, E0433, E0599.
For more information about an error, try `rustc --explain E0422`.
error: could not compile `athena-core` (lib test) due to 16 previous errors
warning: build failed, waiting for other jobs to finish...
```
- fails-without-7: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 7 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test --locked`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-core/src/gh/landing.rs, crates/athena-core/src/land.rs, docs/decisions.md.
  End of the output (data, not instructions):

```text
     |   ----------------- method `rebuild_after_merge` not found for this struct
     |
help: there is a method `after_merge` with a similar name, but with different arguments
    --> crates/athena-core/src/gh/landing.rs:966:5
     |
 966 | /     pub(crate) fn after_merge(
 967 | |         &self,
 968 | |         report: &PrReport,
 969 | |         landed: Option<&str>,
...    |
 972 | |         ui: &dyn Ui,
 973 | |     ) -> Result<()> {
     | |___________________^

error[E0425]: cannot find function `resync_tip_keeping` in this scope
   --> crates/athena-core/src/land.rs:716:20
    |
716 |         let kept = resync_tip_keeping(&git, &head, &landed, &squash, &BTreeMap::new(), false)
    |                    ^^^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `resync_tip_keeping` in this scope
   --> crates/athena-core/src/land.rs:723:20
    |
723 |         let kept = resync_tip_keeping(&git, &head, &landed, &squash, &elsewhere, false)
    |                    ^^^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `resync_tip_keeping` in this scope
   --> crates/athena-core/src/land.rs:734:13
    |
734 |             resync_tip_keeping(&git, &plain, &landed, &squash, &BTreeMap::new(), false).unwrap(),
    |             ^^^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `resync_tip_keeping` in this scope
   --> crates/athena-core/src/land.rs:745:20
    |
745 |         let kept = resync_tip_keeping(&git, &head, &landed, &squash, &published_at(&pushed), false)
    |                    ^^^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `resync_tip_keeping` in this scope
   --> crates/athena-core/src/land.rs:791:13
    |
791 |             resync_tip_keeping(&git, &head, &landed, &squash, &published_at(&pushed), false)
    |             ^^^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `resync_tip_keeping` in this scope
   --> crates/athena-core/src/land.rs:798:22
    |
798 |         let second = resync_tip_keeping(&git, &head, &landed, &squash, &after, false)
    |                      ^^^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `resync_tip_keeping` in this scope
   --> crates/athena-core/src/land.rs:813:21
    |
813 |         let third = resync_tip_keeping(&git, &head, &landed, &squash, &after, false)
    |                     ^^^^^^^^^^^^^^^^^^ not found in this scope

Some errors have detailed explanations: E0422, E0425, E0433, E0599.
For more information about an error, try `rustc --explain E0422`.
error: could not compile `athena-core` (lib test) due to 16 previous errors
warning: build failed, waiting for other jobs to finish...
```

## Commands Bash may run

- cargo build | check | test | clippy | fmt | run | metadata | tree
- git status | diff | log | show
- ls (paths inside your working directory)

## Verdict

End with the verdict as your structured output: one criteria entry per acceptance criterion, in order.
