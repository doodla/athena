# Job 20261216-154309-22ad: verify "Give landing the push permission and pushed heads before it rebuilds"

## Request (verbatim)

> Priority: high
> 
> Fix the root cause of a repeated failure: The landing combines two defects that the earlier cases showed separately. It rebuilds or resets the
> 
> The same cause has produced failures in more than one job. Find the cause where it originates and fix it there, so the whole class is prevented; do not work around one instance.
> 
> First ask what information the failing stage lacked, and change the code so that information is given to it: in its brief, in the system facts it is shown, or in the inputs its reader receives. Prefer this over any rule that refuses work.
> 
> A refusal rule is allowed only when giving the stage that information cannot prevent the failure. A request that adds one must state the expected share of past accepted readings the rule would refuse.
> 
> Failure class: landing-push-403-after-branch-rebuild-leaves-local-diverged-from-remote-the person running Athena-merges-by-hand (20261215-153722-ye9n)
> Cause: The landing combines two defects that the earlier cases showed separately. It rebuilds or resets the local branch onto main's merge commit without keeping the pushed history as an ancestor. It also treats the push as a final step with no pr...
> Seen 6 time(s) in 6 jobs. The introspections that record it:
> Introspection 20261215-153708-4ptf (job 20261215-072127-qat6); prevention it proposed: Make landing safe to push in three steps. First, before landing, check that the credential can write to the working branch and delete the CI branch, and stop with a clear permission message if it cannot. Second, when finishing, rebuild the ...
> Introspection 20261215-205351-b1xx (job 20261109-152932-vcpz); prevention it proposed: Change landing so that it (1) checks push permission to the working branch before landing and holds the batch with a clear permission message after a repeated 403; (2) moves the local branch onto the merged commit only after the push succee...
> Introspection 20261216-054159-6nfs (job 20261216-034340-6mrx); prevention it proposed: Make the landing push recoverable, in four parts. (1) Before landing, preflight that the credential can write to the working branch, and stop with a clear permission message if it cannot. (2) Rebuild the local branch only after the push suc...
> Introspection 20261216-074248-acjz (job 20261213-143714-p3ma); prevention it proposed: Make the landing push a checked step. Before landing, preflight that the credential can push to the working branch and refuse to start if it cannot. Keep a pending-push state. Rebuild the local branch only after the push succeeds. If the pu...
> Introspection 20261216-120943-5w12 (job 20261216-095326-fn2z); prevention it proposed: Change landing so the push is checked and sequenced before any local rewrite. Before landing, probe write access to the working branch and hold the landing with a clear permission message if the probe fails. Push first, and rebuild or reset...
> Introspection 20261216-154250-j0wq (job 20261216-124855-1ebq); prevention it proposed: Make landing push-safe in three parts. First, check before landing that the credential can write to the working branch, and refuse early with a clear permission message if it cannot. Second, rebuild or move the local branch only after the p...
> 
> Acceptance:
> - The root cause is named in the change description and fixed where it originates, not at one instance
> - A test fails without the change and passes with it, for the cause and not only for one job
> - fmt, clippy and test pass
> 
> Files: crates/

## Reading (accepted by the user)

Root cause: landing lacked two inputs, whether the credential can write the work branch and what origin holds, and treated the push as the last step. `rebuild_after_merge` already reads origin heads and pushes before it moves the local branch; this job adds the missing permission input, so a 403 is found before the merge and the local branch never diverges. It also covers the earlier jobs 20261215-072127-qat6, 20261109-152932-vcpz and 20261216-034340-6mrx.

Assumptions:
- Goal and audience: the person running Athena, who today merges by hand after a landing push gets a 403 and the local branch has diverged from origin; the checker is the verifier running cargo tests.
- Code survey: read crates/athena-core/src/land.rs (rebuild_after_merge, rebuild, resync_tip_keeping, check_push, published_heads) and grep of crates/athena-core/src/gh/ (landing.rs land_pr; early.rs push_ci_branch). rebuild_after_merge already reads origin heads, pushes first and moves the local branch last; no code probes write permission before the merge (grep for 403, preflight and can_push finds only tests in gh/tests.rs). No record or data file is added, so check_record_file, AnyRecord and the round-trip test are unaffected. Behavior is measured directly by tests that drive rebuild_after_merge and land_pr against a fake Remote (see crates/athena-core/src/test_support.rs) and a local bare origin.
- Environment: the landing runs on the maintainer's machine as the Athena process, using the credential Athena already has for origin. Its existing reach is read of origin work-branch heads, push (write) of work branches, and merging the pull request through the GitHub API. The new probe adds no write beyond what landing already does. It uses a non-destructive check, such as a dry-run push or a read of the branch permission. It reaches only the working branch and the CI branch named for the job, and it never touches records/. Tests use a fake Remote and a local bare repository and make no network call. With no origin the probe is skipped and the rebuild runs as before with nothing pushed. With a non-GitHub origin the probe is skipped, because there is no pull request, and any push refusal is reported by the existing refused() message with the local branch unchanged. With a GitHub origin the probe runs before the merge and a refusal holds the landing with a permission message.
- Information gap: the stage lacked the push permission of the credential and the remote heads. Heads were fixed by the earlier landing change, which D-entries record. This job gives landing the permission fact, as a pre-merge input rather than a refusal rule. A hold applies only when the probe shows the credential cannot write, a case where more information cannot help.
- Job 20261215-072127-qat6 was a design doc (docs/design/restart-tolerance.md) on restart tolerance. It landed with pass; its four minor findings concern that doc's line counts and citations and are unrelated to landing. They are not addressed here, and its five changed files (CHANGELOG.md, docs/decision-links.toml, docs/decisions.md, docs/design/async-drain.md, docs/design/restart-tolerance.md) are kept as they landed. Of these, only CHANGELOG.md and docs/decisions.md are appended to here.
- Job 20261109-152932-vcpz added the producer report to the failed-job introspection event. It landed with pass. Its findings (stale docs/design/defaults-loop.md section 3.3, a reworded doc comment, and config needed when building the event) do not touch landing and are not addressed here. Its changes to crates/athena-core/src/introspect.rs and CHANGELOG.md are kept; introspect.rs is not changed again.
- Job 20261216-034340-6mrx relaxed check_code_survey and check_defined_terms. It landed with pass. Its changes to reading.rs, reading/surveys.rs, reading/terms.rs, tests/refusal_corpus.rs, docs/decisions.md and CHANGELOG.md are kept and not modified. Its minor findings about the loose term definition and a long error line are out of scope.
- No refusal rule that rejects readings is added. The only new hold is in landing, and it applies when the probe shows the credential cannot write. The share of past accepted readings it would refuse is 0%, because it does not look at readings.
- Term ladder is not used by this request, so no structural term needs defining.

## Acceptance criteria

1. [content] A new appended entry in docs/decisions.md, with a Provenance bullet, names the root cause: landing did not know whether the credential could write the working branch, and treated the push as the last step. CHANGELOG.md has a matching entry. No existing entry of docs/decisions.md is edited.
2. [content] The diff to crates/athena-core/src/land.rs and crates/athena-core/src/gh/landing.rs adds a check, run before the pull request is merged, that the credential can write the working branch. A refusal returns a message that names the branch and says permission is missing. The check uses no destructive write.
3. [behavior] Run `cargo test -p athena-core`. A new test drives landing with a fake Remote that answers 403 and shows the merge is not attempted, the local branch head is unchanged, and the message names the permission. The test fails when the new check is reverted (the verifier can confirm with git diff and a revert run). A second test shows a fast-forward push refused after the merge leaves the local branch on its old head, and `athena land <job>` then rebuilds with the pushes already made adopted.
4. [behavior] Run `cargo test -p athena-core`. A test with no origin and a test with a non-GitHub origin show landing proceeds as before: the probe is skipped and nothing is pushed. A test with a writable GitHub-style origin shows the probe passes and the landing completes.
5. [behavior] Run `cargo fmt --check`, `cargo clippy --workspace --all-targets` and `cargo test --locked` (or the Athena-recorded passes of fmt, clippy and test on the same final tree); all pass.
6. [content] No prompt file, athena.toml, defaults.toml or workflow file is changed, and no file under records/ is changed.

## Expected deliverables

- crates/athena-core/src/land.rs (modify)
- crates/athena-core/src/gh/landing.rs (modify)
- crates/athena-core/src/gh/tests.rs (modify)
- crates/athena-core/src/test_support.rs (modify)
- docs/decisions.md (modify)
- CHANGELOG.md (modify)

## Out of scope

- Retrying or redoing the jobs named in the six introspections
- Any refusal rule on readings, and any change to the reader, planner, critic or verifier prompts
- athena.toml, defaults.toml, .github/workflows and files under records/
- Existing entries of docs/decisions.md
- Files changed by jobs 20261215-072127-qat6, 20261109-152932-vcpz and 20261216-034340-6mrx, which stay as they landed (docs/design/restart-tolerance.md, docs/design/async-drain.md, docs/decision-links.toml, crates/athena-core/src/introspect.rs, reading.rs, reading/surveys.rs, reading/terms.rs, tests/refusal_corpus.rs)
- Changing granted permissions or credentials on the host

## User defaults that apply

- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: New tests plus fmt, clippy and test criteria.
- root-cause: Fix the root cause, not the symptom or the one instance that surfaced. The fault is fixed where it originates; when that lies outside the job's scope, name it and propose the fix rather than working around it. The change description names the root cause and why the change addresses it. The root-cause fix is the one focused change. Here: The cause is named in a decision and fixed in the landing path.
- behavior-evidence: Acceptance criteria must check the requested behavior happening, not that types, files or wiring exist. A protection or denial test first shows the action succeeds without the protection, as the same user and in the same environment the real component runs as (root), then shows the action is refused. It fails, not skips or passes silently, if the environment cannot enforce the protection; a file mode that root bypasses is not proof. Worked examples are in docs/design/defaults-loop.md section 3.7. Here: Behavior criteria run cargo test and show the effect: the merge is not attempted and the branch is unchanged.
- mechanism: Rules that matter are enforced by mechanism, or explicitly marked prose-only. Here: The check runs in code, before the merge.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.


## Planned demonstrations (round 3)

A critic accepted these demonstrations before the change was made. Judge the request and the criteria first, and run each demonstration that applies to a behavior criterion. A changed file that was not planned, or a planned file that did not change, is a finding only when it leaves a criterion unshown or adds scope.

- Criterion 1: Read the diff of the two docs. docs/decisions.md has only added lines, after D197 (the last entry, starting at line 5934 in the base). The new `## D198 ·` entry has Case, Decision, Alternatives, Tradeoff, Reversal cost and a Provenance bullet that starts `Root cause:`. CHANGELOG.md gains one item under [Unreleased] / Fixed. `cargo test -p athena-cli the_decision_log_is_well_formed_and_only_appended_to` checks the log's shape and that the pinned prefix is unchanged. Run: `git diff -- docs/decisions.md CHANGELOG.md`. Observes: The diff of docs/decisions.md has no removed or changed line. The D198 Provenance bullet says landing did not know whether the credential could write the working branches and treated the push as the last step, and says what the probe shows and does not show (credential-level write access at landing time; not branch rules, the workflow scope, non-fast-forwards or locks). The CHANGELOG item states the same cause, names the three earlier jobs as needing no redo, gives the limits and says 0% of past accepted readings are refused.
- Criterion 2: Read the diff of land.rs and gh/landing.rs. Check: (a) `check_work_pushes`, `stacked_heads`, `dry_run_push` and `is_permission_refusal` are in land.rs, and `published_heads` now calls `stacked_heads` after its merged guard; (b) in landing.rs the call `warnings.extend(before_merge()?)` sits in `land_pr_checked`, inside the second Open block, after the head check (landing.rs:229-237) and before `wait_for_checks` (:240), which is above `job.host.merge` (:264); (c) the hold text contains the branch and `write permission is missing`; (d) `dry_run_push` runs `own_origin_url(OWN_REMOTE)` first and then only `git push --dry-run`; (e) `Athena::land_pr` changes only at the call in `attempt` (landing.rs:903), and nothing is added before the records sink is built; (f) gh/mod.rs, gh/remote.rs and the `Remote` trait are not in the diff. Run: `git diff -- crates/athena-core/src/land.rs crates/athena-core/src/gh/landing.rs`. Observes: The call precedes the merge in source order. The only git write-shaped call added is a push with `--dry-run`. The hold message names the branch and says write permission is missing. The tests of criteria 3 and 4 assert the message text.
- Criterion 3: Two groups of tests. (1) Order, with `Rig` and the gh/tests.rs `FakeHost`: `Rig::run_with` now delegates to a new `Rig::run_with_check` (callers unchanged), and `Rig::run_checked(host, merge_via_rest, before_merge)` calls `super::landing::land_pr_checked` with `Anc(true)` and commit `cand1`. a_work_push_check_that_refuses_stops_land_pr_before_the_merge first runs a control with a check that returns Ok (merge requested, `host.merges` is 1), then a check that bails with the hold text: Err, `host.merges` is 0, the stored link is Open, and the only push is the publish. a_work_push_check_is_not_run_for_a_landed_pull_request_and_its_warnings_are_reported publishes once, sets `host.merged` to merged1 as at gh/tests.rs:1946, and shows a counting check is not called and the report is Landed; with an open pull request a check that returns a note puts it in `PrReport.warnings`. (2) Behavior on the realistic World (landing.rs rebuild_tests). In a_credential_that_cannot_write_a_stacked_branch_holds_the_landing_before_the_merge, `World::unmerged()` has job B published and open and job C published as `athena/<C>`. Control as the same user: `check_work_pushes(JOB_B, &w.h_b, &Said)` is Ok with no warnings and origin's refs are unchanged. Then `deny_pushes` installs the stand-in, and `land_checked` lands B with `|| w.athena.check_work_pushes(..)` as the check. Asserts: Err; the text names `athena/<C>` and contains `write permission is missing`; merge calls are 0; `w.head()` equals its earlier value; `git status --porcelain` is empty; origin's main, athena/<B>, athena/<C> and athena/records are unchanged; B's stored link is Open; the marker file has exactly one line (one dry run, for the stacked branch the rebuild will push). Then `allow_pushes` and the same landing returns Landed with 1 merge call, and `w.rebuild_onto(&report.link.merged_commit)` moves the branch onto the merge (finding 2). In a_permission_refused_push_after_the_merge_leaves_the_branch_and_the_next_run_succeeds (World::new, B merged), with the stand-in installed, `w.rebuild()` (production `Athena::rebuild_after_merge`, the call `after_merge` makes at landing.rs:985) returns Err whose text names `athena/<C>`, `athena land <JOB_B>` and `write permission is missing`; the head, the tree and origin are unchanged. After `allow_pushes`, `w.rebuild()` succeeds, the pushed head descends from x and the local head has moved onto the merge, so `athena land <job>` rebuilds with the earlier pushes adopted. Regression guard: a_push_already_made_is_adopted_while_pushing_is_refused hand-pushes the replayed landing as in landing.rs:2000-2011, installs the stand-in, and shows `w.rebuild()` succeeds, pushes nothing (no marker file) and moves the branch. Run: `cargo test -p athena-core -- a_work_push_check_that_refuses a_work_push_check_is_not_run a_credential_that_cannot_write_a_stacked_branch a_permission_refused_push_after_the_merge a_push_already_made_is_adopted_while_pushing_is_refused`. Observes: On a permission refusal the merge is not attempted, and the local head, the work tree and origin are unchanged. The message names the branch and the missing permission. A push refused after the merge leaves the local branch on its old head. After permission is granted, `athena land <job>` (the rebuild) moves the branch with pushes already made adopted. The marker file shows which calls reached receive-pack.
  Fails without the behavior: Without the `warnings.extend(before_merge()?)` line in `land_pr_checked`: a_work_push_check_that_refuses_stops_land_pr_before_the_merge fails (the result is Ok and `host.merges` is 1), and the World hold test fails the same way (`unwrap_err` on an Ok Landed result, merge calls 1, link moved to Landed). Without the permission note in the `refused` closure, the post-merge test fails on the missing `write permission is missing`. If `Athena::land_pr` stopped passing `check_work_pushes`, land_pr_passes_the_work_push_check_only_after_the_checked_origin_read (criterion 4) fails. The verifier can revert the one line in landing.rs with git diff and rerun the command. The adoption guard passes with or without the change, by design.
  Test seam: Production entry points: `land_pr_checked` (landing.rs, added in step 2), `Athena::check_work_pushes` (land.rs, step 1) and `Athena::rebuild_after_merge` (land.rs:469, exists). Fixtures: `Rig`, the gh/tests.rs `FakeRemote` and `FakeHost` (gh/tests.rs:1209-1251, 1253 and 1474; exist), with the check closure returning the refusal, and `Rig::run_with_check` and `Rig::run_checked` added in step 5. For the behavior tests: `World` (landing.rs:1645, exists), whose `build`, `unmerged`, `rebuild_onto`, `stand_in`, `deny_pushes`, `fail_first_push` and `allow_pushes` are added in step 6, the private `land_checked` helper (step 6, same file, no re-export needed), and the merge counter on test_support.rs `FakeHost` (step 4). The stand-in receive-pack is the only double, injected through `git config remote.origin.receivepack`. `check_work_pushes`, `stacked_heads`, the dry run and the matcher are production code in no double.
- Criterion 4: No origin and a non-GitHub origin are unchanged by construction: `Athena::land_pr` refuses a missing or non-GitHub origin at `own_origin_repository` (landing.rs:872; gh/remote.rs:23-29), before the check is built, so the check is never reached. The existing `origin_repository_reads_only_the_parsed_owner_and_repo` (gh/tests.rs:5173) shows that no origin, a local path and other hosts are refused with `https github.com` in the error. The new text test land_pr_passes_the_work_push_check_only_after_the_checked_origin_read reads landing.rs from `pub fn land_pr(\n        &self,` (as gh/tests.rs:5346 does) and asserts `own_origin_repository(&self.git)` comes before `check_work_pushes`, and that `check_work_pushes` appears inside the `land_pr_checked(` call. a_repository_with_no_origin_checks_nothing removes origin from `World::new(Import::Shown)` and calls `check_work_pushes`: Ok, no warnings, no `Said` line, and the bare origin's refs unchanged. Unknown failure: a_check_that_cannot_tell_is_a_warning_and_the_landing_goes_on installs `fail_first_push` (the first call prints a network error and exits 1, later calls pass through to git's own receive-pack); `land_checked` with the real check returns Landed with 1 merge call, `PrReport.warnings` holds one warning naming `athena/<C>` and saying write permission could not be checked, and the marker has 2 lines (the probe and the host's merge push). Writable origin: a_writable_origin_passes_the_work_push_check_and_the_landing_completes (World::unmerged, local bare origin): `check_work_pushes` returns Ok with no warnings and origin's refs are identical before and after; `land_checked` returns Landed with 1 merge call; `w.rebuild_onto(&merged)` completes. The World origin is a local path, so it stands for a writable origin and is not a GitHub one. Matcher: permission_refusals_are_told_from_other_push_failures runs every positive and negative form of decision 3; gits_own_error_for_a_missing_receive_pack_is_not_a_permission_refusal sets `remote.origin.receivepack` to a path that does not exist, runs the dry run with `Git::exit`, captures git's own stderr and asserts a non-zero exit and `is_permission_refusal` false. Then run `cargo test -p athena-core --test refusal_corpus` once to show the reading-gate corpus is unchanged. Run: `cargo test -p athena-core -- a_repository_with_no_origin_checks_nothing a_check_that_cannot_tell_is_a_warning a_writable_origin_passes_the_work_push_check permission_refusals_are_told_from_other_push_failures gits_own_error_for_a_missing_receive_pack land_pr_passes_the_work_push_check_only_after origin_repository_reads_only_the_parsed_owner_and_repo`. Observes: With no origin nothing is read, dry-run or pushed. A non-GitHub origin is refused before the check exists, as before. A probe that cannot tell is a warning and the landing completes. A writable origin passes, the dry run changes no ref, and the landing completes. The matcher separates permission refusals from the other push failures, including a real git stderr.
  Fails without the behavior: If the origin guard in `check_work_pushes` were removed, a_repository_with_no_origin_checks_nothing fails: the ls-remote of `athena/<C>` fails and `stacked_heads` says a line, so `Said` is not empty. If any dry-run error held the landing, a_check_that_cannot_tell_is_a_warning_and_the_landing_goes_on sees Err and no merge. If the dry run wrote to origin, the refs comparison in the writable test differs. If `Athena::land_pr` built or passed the check before `own_origin_repository`, the source-order test fails. If the matcher accepted a bare `403` substring or missed a listed form, permission_refusals_are_told_from_other_push_failures fails. The non-GitHub case is refused at `own_origin_repository` before the check exists, so the existing test (gh/tests.rs:5173) cannot fail if the check is reverted; that case is unchanged by construction, and the plan says so.
  Test seam: Production entry points: `Athena::check_work_pushes` and `is_permission_refusal` (land.rs, step 1), `land_pr_checked` (step 2), and `Athena::land_pr` (landing.rs:835, exists) checked as source text like gh/tests.rs:5346. Fixtures: `World` (exists) with `unmerged`, `fail_first_push`, `allow_pushes`, `Said` and `land_checked` (step 6, same file as the production function, so no re-export). The text-order and matcher tests are in gh/tests.rs (step 5). The doubles supply only a refusal, a first-call network error or a missing program; the classification and the dry run are production code.
- Criterion 5: Run each of the three Athena checks as its own command on the final tree: `cargo fmt --all --check`, then `cargo clippy --all-targets --locked -- -D warnings`, then `cargo test --locked`. The test run covers the new tests above; the unchanged source-order test (gh/tests.rs:5346); the OLY-B-BND-01 tests (gh/tests.rs:5058 and :5367); the testkit scan `no_in_process_exec_writes`, which allows only `write_executable`; the athena-cli tests that use `land_through_pr` (trailer_stop.rs:122 and :316); the xtask policy tests and the decision-log test (crates/athena-cli/src/decisions.rs:250) over the changed docs. The verifier may instead use the Athena-recorded passes of fmt, clippy and test for the same final tree. Run: `cargo test --locked`. Observes: All three commands exit 0 on the same final tree.
  Fails without the behavior: fmt fails on unformatted new code. Clippy with -D warnings fails on dead code if `check_work_pushes` is never called, which removing the call in `Athena::land_pr` gives, and on an ignored Result or a needless clone. `cargo test --locked` fails if the check is reverted (the criterion 3 tests fail), if `land_pr` callers break, if the `published_heads` split changes behavior (the five existing rebuild tests, landing.rs:1842-2078), or if D198 or the CHANGELOG item break the decision-log structure test or the boundary scan. I read these guards and did not run them.
  Test seam: Production entry points: all production code of the workspace, built and tested by cargo. Nothing is injected. The guards named above exist today; the new tests are added by steps 4 to 7.
- Criterion 6: List the changed paths and compare with the deliverables: crates/athena-core/src/land.rs, crates/athena-core/src/gh/landing.rs, crates/athena-core/src/gh/tests.rs, crates/athena-core/src/test_support.rs, docs/decisions.md and CHANGELOG.md. No file is created or deleted. `git diff --stat` shows the same six paths. Run: `git status`. Observes: No prompt file, athena.toml, defaults.toml, workflow file or file under records/ appears in the change, and neither do crates/athena-core/src/gh/mod.rs nor crates/athena-core/src/gh/remote.rs.

Planned files:

- crates/athena-core/src/land.rs (modify)
- crates/athena-core/src/gh/landing.rs (modify)
- crates/athena-core/src/gh/tests.rs (modify)
- crates/athena-core/src/test_support.rs (modify)
- docs/decisions.md (modify)
- CHANGELOG.md (modify)

## Replay of accepted readings

Athena ran the newest accepted readings through the base and the candidate reading rules: 0 of 50 are newly refused by the candidate and were accepted by the base. This is within the allowed share, so the job is not held.

## The change

Base fdf27e9c7fc5 → candidate 530f0d4f6ef5. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md                           |   1 +
 crates/athena-core/src/gh/landing.rs   | 450 +++++++++++++++++++++++++++++++--
 crates/athena-core/src/gh/tests.rs     | 190 ++++++++++++--
 crates/athena-core/src/land.rs         | 162 +++++++++++-
 crates/athena-core/src/test_support.rs |  10 +-
 docs/decisions.md                      |  62 +++++
 6 files changed, 816 insertions(+), 59 deletions(-)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261216-154309-22ad/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261216-154309-22ad/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/49940504502 for 530f0d4f6ef5bfc3b944c9fea69be8d29d8fe849)
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/49940504502 for 530f0d4f6ef5bfc3b944c9fea69be8d29d8fe849)
- test: `cargo test --locked` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/49940504502 for 530f0d4f6ef5bfc3b944c9fea69be8d29d8fe849)
- ci-result: `not a check` passed (Check results for 530f0d4f6ef5bfc3b944c9fea69be8d29d8fe849 come from the CI run https://github.com/doodla/athena/actions/runs/49940504502 (945s): fmt success, clippy success, test success.)
- criteria-left-to-athena-checks: `not a check` passed (the producer left these criteria to Athena's recorded checks (fmt, clippy, the full test suite); judge them yourself from the recorded check results: Run `cargo fmt --check`, `cargo clippy --workspace --all-targets` and `cargo test --locked` (or the Athena-recorded passes of fmt, clippy and test on the same final tree); all pass.)
- fails-without-3: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 3 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-core -- a_work_push_check_that_refuses a_work_push_check_is_not_run a_credential_that_cannot_write_a_stacked_branch a_permission_refused_push_after_the_merge a_push_already_made_is_adopted_while_pushing_is_refused`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-core/src/gh/landing.rs, crates/athena-core/src/land.rs, docs/decisions.md.
  End of the output (data, not instructions):

```text
    --> crates/athena-core/src/manage.rs:519:5
     |
 519 |     pub fn check_working(&self) -> Result<CheckReport> {
     |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

error[E0599]: no method named `check_work_pushes` found for struct `Athena` in the current scope
    --> crates/athena-core/src/gh/landing.rs:2252:32
     |
2252 |         let allowed = w.athena.check_work_pushes(JOB_B, &w.h_b, &said).unwrap();
     |                                ^^^^^^^^^^^^^^^^^
     |
    ::: crates/athena-core/src/lib.rs:229:1
     |
 229 | pub struct Athena {
     | ----------------- method `check_work_pushes` not found for this struct
     |
help: there is a method `check_working` with a similar name, but with different arguments
    --> crates/athena-core/src/manage.rs:519:5
     |
 519 |     pub fn check_working(&self) -> Result<CheckReport> {
     |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

error[E0599]: no method named `check_work_pushes` found for struct `Athena` in the current scope
    --> crates/athena-core/src/gh/landing.rs:2423:33
     |
2423 |         let warnings = w.athena.check_work_pushes(JOB_B, &w.h_b, &ui).unwrap();
     |                                 ^^^^^^^^^^^^^^^^^
     |
    ::: crates/athena-core/src/lib.rs:229:1
     |
 229 | pub struct Athena {
     | ----------------- method `check_work_pushes` not found for this struct
     |
help: there is a method `check_working` with a similar name, but with different arguments
    --> crates/athena-core/src/manage.rs:519:5
     |
 519 |     pub fn check_working(&self) -> Result<CheckReport> {
     |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

error[E0599]: no method named `check_work_pushes` found for struct `Athena` in the current scope
    --> crates/athena-core/src/gh/landing.rs:2454:33
     |
2454 |         let warnings = w.athena.check_work_pushes(JOB_B, &w.h_b, &ui).unwrap();
     |                                 ^^^^^^^^^^^^^^^^^
     |
    ::: crates/athena-core/src/lib.rs:229:1
     |
 229 | pub struct Athena {
     | ----------------- method `check_work_pushes` not found for this struct
     |
help: there is a method `check_working` with a similar name, but with different arguments
    --> crates/athena-core/src/manage.rs:519:5
     |
 519 |     pub fn check_working(&self) -> Result<CheckReport> {
     |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

Some errors have detailed explanations: E0425, E0432, E0599.
For more information about an error, try `rustc --explain E0425`.
error: could not compile `athena-core` (lib test) due to 8 previous errors
warning: build failed, waiting for other jobs to finish...
```
- fails-without-4: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 4 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-core -- a_repository_with_no_origin_checks_nothing a_check_that_cannot_tell_is_a_warning a_writable_origin_passes_the_work_push_check permission_refusals_are_told_from_other_push_failures gits_own_error_for_a_missing_receive_pack land_pr_passes_the_work_push_check_only_after origin_repository_reads_only_the_parsed_owner_and_repo`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-core/src/gh/landing.rs, crates/athena-core/src/land.rs, docs/decisions.md.
  End of the output (data, not instructions):

```text
help: there is a method `check_working` with a similar name, but with different arguments
    --> crates/athena-core/src/manage.rs:519:5
     |
 519 |     pub fn check_working(&self) -> Result<CheckReport> {
     |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

error[E0599]: no method named `check_work_pushes` found for struct `Athena` in the current scope
    --> crates/athena-core/src/gh/landing.rs:2252:32
     |
2252 |         let allowed = w.athena.check_work_pushes(JOB_B, &w.h_b, &said).unwrap();
     |                                ^^^^^^^^^^^^^^^^^
     |
    ::: crates/athena-core/src/lib.rs:229:1
     |
 229 | pub struct Athena {
     | ----------------- method `check_work_pushes` not found for this struct
     |
help: there is a method `check_working` with a similar name, but with different arguments
    --> crates/athena-core/src/manage.rs:519:5
     |
 519 |     pub fn check_working(&self) -> Result<CheckReport> {
     |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

error[E0599]: no method named `check_work_pushes` found for struct `Athena` in the current scope
    --> crates/athena-core/src/gh/landing.rs:2423:33
     |
2423 |         let warnings = w.athena.check_work_pushes(JOB_B, &w.h_b, &ui).unwrap();
     |                                 ^^^^^^^^^^^^^^^^^
     |
    ::: crates/athena-core/src/lib.rs:229:1
     |
 229 | pub struct Athena {
     | ----------------- method `check_work_pushes` not found for this struct
     |
help: there is a method `check_working` with a similar name, but with different arguments
    --> crates/athena-core/src/manage.rs:519:5
     |
 519 |     pub fn check_working(&self) -> Result<CheckReport> {
     |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

error[E0599]: no method named `check_work_pushes` found for struct `Athena` in the current scope
    --> crates/athena-core/src/gh/landing.rs:2454:33
     |
2454 |         let warnings = w.athena.check_work_pushes(JOB_B, &w.h_b, &ui).unwrap();
     |                                 ^^^^^^^^^^^^^^^^^
     |
    ::: crates/athena-core/src/lib.rs:229:1
     |
 229 | pub struct Athena {
     | ----------------- method `check_work_pushes` not found for this struct
     |
help: there is a method `check_working` with a similar name, but with different arguments
    --> crates/athena-core/src/manage.rs:519:5
     |
 519 |     pub fn check_working(&self) -> Result<CheckReport> {
     |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

Some errors have detailed explanations: E0425, E0432, E0599.
For more information about an error, try `rustc --explain E0425`.
error: could not compile `athena-core` (lib test) due to 8 previous errors
```
- fails-without-5: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 5 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test --locked`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-core/src/gh/landing.rs, crates/athena-core/src/land.rs, docs/decisions.md.
  End of the output (data, not instructions):

```text
     |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

error[E0599]: no method named `check_work_pushes` found for struct `Athena` in the current scope
    --> crates/athena-core/src/gh/landing.rs:2252:32
     |
2252 |         let allowed = w.athena.check_work_pushes(JOB_B, &w.h_b, &said).unwrap();
     |                                ^^^^^^^^^^^^^^^^^
     |
    ::: crates/athena-core/src/lib.rs:229:1
     |
 229 | pub struct Athena {
     | ----------------- method `check_work_pushes` not found for this struct
     |
help: there is a method `check_working` with a similar name, but with different arguments
    --> crates/athena-core/src/manage.rs:519:5
     |
 519 |     pub fn check_working(&self) -> Result<CheckReport> {
     |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

error[E0599]: no method named `check_work_pushes` found for struct `Athena` in the current scope
    --> crates/athena-core/src/gh/landing.rs:2423:33
     |
2423 |         let warnings = w.athena.check_work_pushes(JOB_B, &w.h_b, &ui).unwrap();
     |                                 ^^^^^^^^^^^^^^^^^
     |
    ::: crates/athena-core/src/lib.rs:229:1
     |
 229 | pub struct Athena {
     | ----------------- method `check_work_pushes` not found for this struct
     |
help: there is a method `check_working` with a similar name, but with different arguments
    --> crates/athena-core/src/manage.rs:519:5
     |
 519 |     pub fn check_working(&self) -> Result<CheckReport> {
     |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

error[E0599]: no method named `check_work_pushes` found for struct `Athena` in the current scope
    --> crates/athena-core/src/gh/landing.rs:2454:33
     |
2454 |         let warnings = w.athena.check_work_pushes(JOB_B, &w.h_b, &ui).unwrap();
     |                                 ^^^^^^^^^^^^^^^^^
     |
    ::: crates/athena-core/src/lib.rs:229:1
     |
 229 | pub struct Athena {
     | ----------------- method `check_work_pushes` not found for this struct
     |
help: there is a method `check_working` with a similar name, but with different arguments
    --> crates/athena-core/src/manage.rs:519:5
     |
 519 |     pub fn check_working(&self) -> Result<CheckReport> {
     |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

   Compiling athena-cap-change v0.1.0 (<job>/revert/crates/athena-cap-change)
   Compiling athena-cap-study v0.1.0 (<job>/revert/crates/athena-cap-study)
   Compiling athena-cli v0.1.0 (<job>/revert/crates/athena-cli)
Some errors have detailed explanations: E0425, E0432, E0599.
For more information about an error, try `rustc --explain E0425`.
error: could not compile `athena-core` (lib test) due to 8 previous errors
warning: build failed, waiting for other jobs to finish...
```

## Commands Bash may run

- cargo build | check | test | clippy | fmt | run | metadata | tree
- git status | diff | log | show
- ls (paths inside your working directory)

## Verdict

End with the verdict as your structured output: one criteria entry per acceptance criterion, in order.
