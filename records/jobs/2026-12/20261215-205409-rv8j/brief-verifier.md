# Job 20261215-205409-rv8j: verify "Keep pushed history an ancestor when landing resyncs the local branch"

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
> Seen 2 time(s) in 2 jobs. The introspections that record it:
> Introspection 20261215-153708-4ptf (job 20261215-072127-qat6); prevention it proposed: Make landing safe to push in three steps. First, before landing, check that the credential can write to the working branch and delete the CI branch, and stop with a clear permission message if it cannot. Second, when finishing, rebuild the ...
> Introspection 20261215-205351-b1xx (job 20261109-152932-vcpz); prevention it proposed: Change landing so that it (1) checks push permission to the working branch before landing and holds the batch with a clear permission message after a repeated 403; (2) moves the local branch onto the merged commit only after the push succee...
> 
> Acceptance:
> - The root cause is named in the change description and fixed where it originates, not at one instance
> - A test fails without the change and passes with it, for the cause and not only for one job
> - fmt, clippy and test pass
> 
> Files: crates/

## Reading (accepted by the user)

Root cause: resync_tip in crates/athena-core/src/land.rs replays the branch onto the host's merge commit with reset_keep, so the previously pushed head stops being an ancestor of the local branch. A later push then fails or diverges, and the person running Athena has to merge by hand. Fix: give the resync the pushed head as history it must keep, so the rebuilt tip descends from both the merge commit and the pushed head. This adds no refusal rule. It is a follow-up to jobs 20261215-072127-qat6 and 20261109-152932-vcpz, which are cited only as evidence.

Assumptions:
- Goal and audience: the person running Athena, who today must merge by hand after a landing push fails with HTTP 403 and leaves the local branch diverged from the remote. They should never need that. The two introspections (20261215-153708-4ptf, 20261215-205351-b1xx) propose the same prevention.
- Information the stage lacked: the landing step in land.rs resync_onto_merge/resync_tip knew only `landed`, `merged` and `head`. It did not know which commit was already pushed, so it rebuilt the branch with reset_keep onto a replay on `merged` and dropped the pushed head from the ancestry. The fix passes that pushed head (the remote head of the work branch) into the resync and keeps it as an ancestor.
- Code survey: read crates/athena-core/src/land.rs (resync_onto_merge at 340-368, resync_tip at 247-258), crates/athena-git/src/lib.rs (reset_keep 858, merge_ff_only 844), crates/athena-core/src/gh/landing.rs (land_pr 180, publish 548 with check_push and remote.push, reset_keep caller near 814), crates/athena-core/src/gh/remote.rs (Remote::push, remote_head) and crates/athena-core/src/gh/early.rs (publish_ci_branch, delete_ci_branch). Entry point is gh::landing::land_pr, which publishes the branch and then merges, followed by resync_onto_merge. No record or data file is added under crates/, so check_record_file and AnyRecord are not touched. Not verified: the exact call site of resync_onto_merge and whether the gh/landing.rs reset_keep at about line 814 is the same step. The producer must confirm both.
- Existing code: extend crates/athena-core/src/land.rs resync_tip/resync_onto_merge and crates/athena-git/src/lib.rs (replay, reset_keep). The existing tests in crates/athena-core/src/land.rs (for example a_job_lands_after_a_squash_rebuild_leaves_its_base_with_an_equal_tree) and crates/athena-core/src/gh/tests.rs must keep passing.
- Environment: the landing pushes to a GitHub origin with a token. The push can be refused with HTTP 403 for a missing scope, and the CI branch delete needs write permission as well. Reads and writes: the work branch and CI branch on the remote, and the local checkout. The change is exercised in tests only, with a fake Remote and local temporary git repositories. It makes no network call.
- Where the 403 itself comes from is outside the code: it is the credential's scope. The change fixes the local divergence. It also makes the landing report the push refusal clearly and leaves the local branch untouched until the push has succeeded, so the failure cannot strand the branch.
- No refusal rule is added. The expected share of newly refused past accepted readings is 0%, because the change gives the landing information and does not refuse any work.
- Previous job 20261215-072127-qat6 (a docs-only restart-tolerance design, landed, pass). Its minor findings are about docs/design/restart-tolerance.md. They do not touch landing code, so they do not apply here. Its five changed files are all dropped from this change and named in out_of_scope.
- Previous job 20261109-152932-vcpz (introspect.rs producer-report block, landed, pass). Its nits concern docs/design/defaults-loop.md staleness and a comment reword. They do not apply to landing, so they are not addressed here. Its two changed files, introspect.rs and CHANGELOG.md, are not kept as deliverables of this change; the CHANGELOG entry for this job is new, not a continuation.

## Acceptance criteria

1. [content] The change description names the root cause: the resync after a merge rebuilds the local branch onto the host's merge commit without keeping the already pushed head as an ancestor. A new CHANGELOG.md entry says so.
2. [content] In crates/athena-core/src/land.rs, resync_tip or resync_onto_merge takes the pushed head into account. Check the diff: the rebuilt tip is built so that both `merged` and the pushed head are ancestors of it.
3. [behavior] A new test in crates/athena-core/src/land.rs (or gh/tests.rs) sets up a local branch that has pushed a head, then a squash merge on the remote. After the resync it asserts the pushed head is an ancestor of the local tip, `merged` is an ancestor too, and the tree equals the replayed tree. Run `cargo test -p athena-core`. The test fails when the change is reverted. It covers the whole class (any squash or rebase merge), not one job's fixture.
4. [behavior] A new test using the fake Remote in crates/athena-core/src/gh/tests.rs makes the push return a 403-style error. It asserts the landing returns an error that names the permission problem and that the local branch tip is unchanged. Run `cargo test -p athena-core`. It fails without the change.
5. [behavior] After the resync, a plain fast-forward push of the local branch to the remote work branch is accepted. The test asserts remote_head is an ancestor of the new local tip. This is the outcome the person running Athena checks: no manual merge is needed.
6. [content] No new check or gate refuses a landing: the diff adds no path that refuses a reading that was accepted before. The expected share of newly refused past accepted readings is 0%.
7. [behavior] fmt, clippy and test pass. Evidence: the recorded Athena checks on the final tree, or `cargo fmt --check`, `cargo clippy`, `cargo test`.

## Expected deliverables

- crates/athena-core/src/land.rs (modify)
- crates/athena-core/src/gh/landing.rs (modify)
- crates/athena-core/src/gh/tests.rs (modify)
- crates/athena-git/src/lib.rs (modify)
- CHANGELOG.md (modify)

## Out of scope

- docs/design/restart-tolerance.md, docs/decisions.md, docs/design/async-drain.md and docs/decision-links.toml from job 20261215-072127-qat6: that docs work is dropped here, and its landed result is not reopened.
- crates/athena-core/src/introspect.rs from job 20261109-152932-vcpz: that work is dropped here and not reopened. docs/design/defaults-loop.md staleness is also left alone.
- A pre-landing permission probe or a new refusal rule that holds batches after a repeated 403. Giving the stage the pushed-history information is enough, so none is added.
- Changing the credential's scopes, athena.toml, defaults.toml, workflows or prompt files.
- Edits to existing entries of docs/decisions.md or anything under records/.

## User defaults that apply

- root-cause: Fix the root cause, not the symptom or the one instance that surfaced. The fault is fixed where it originates; when that lies outside the job's scope, name it and propose the fix rather than working around it. The change description names the root cause and why the change addresses it. The root-cause fix is the one focused change. Here: The fix goes in resync_tip/resync_onto_merge, where the history is dropped, and not in a per-job workaround.
- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: New tests that fail without the change; fmt, clippy and test are required.
- behavior-evidence: Acceptance criteria must check the requested behavior happening, not that types, files or wiring exist. A protection or denial test first shows the action succeeds without the protection, as the same user and in the same environment the real component runs as (root), then shows the action is refused. It fails, not skips or passes silently, if the environment cannot enforce the protection; a file mode that root bypasses is not proof. Worked examples are in docs/design/defaults-loop.md section 3.7. Here: Criteria check ancestry and unchanged branch state by running tests.
- mechanism: Rules that matter are enforced by mechanism, or explicitly marked prose-only. Here: The rule is enforced by the code path and the tests, not by prose.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.


## Planned demonstrations (round 2)

A critic accepted these demonstrations before the change was made. Judge the request and the criteria first, and run each demonstration that applies to a behavior criterion. A changed file that was not planned, or a planned file that did not change, is a finding only when it leaves a criterion unshown or adds scope.

- Criterion 1: Read the diff of CHANGELOG.md and the doc comments the change adds on `resync_tip_keeping`, `Git::keep_ancestor` and `Athena::resync_onto_merge`. Run: `git diff -- CHANGELOG.md`. Observes: A new bullet under `## [Unreleased]` `### Fixed` names the root cause: the resync after a merge rebuilds the local branch onto the host's merge commit without keeping the already pushed head as an ancestor. It names the fix, the readers adjusted, the push-error message, the 0% newly refused share and the test names. It lists the limits: a push from another clone or to another name than the tracking ref is not seen; the CI-branch publish and delete (early.rs:353, 422) and the records pushes (athena-git lib.rs:497, 530) still show raw 403 text; `rebase_job_branch` (landing.rs:762, no production caller) is unchanged; the credential's scope is not fixed; docs/decisions.md D88 is not updated.
- Criterion 2: Read `git diff -- crates/athena-core/src/land.rs crates/athena-git/src/lib.rs` and run the wiring test. It calls the production `Athena::after_merge` (landing.rs:966, pub(crate)) on a real repository from `crate::code_health::tests::set_up` (no remote). The test adds a bare `origin`, pushes the branch (`git push -u origin work`) with a records commit and a hand edit after `landed`, makes a hand squash commit as `merged` (as land.rs:593-607 does), and passes a `PrReport` built like `report()` in after_merge_tests.rs:29 with state Landed and `merged_commit` Some. It uses a local copy of the `PagesHost` fake with no runs and the gh/tests.rs `Lines` Ui (3504). Run: `cargo test -p athena-core gh::tests::after_a_merge_the_landing_keeps_the_pushed_history`. Observes: `resync_tip_keeping` returns `keep_ancestor(replayed tip, pushed)`, a commit with parents [replayed tip, pushed] and the replayed tip's tree, and `Athena::resync_onto_merge` passes `published_tip` into it. After `after_merge`, `merged` and the pushed tip (the tracking ref's commit) are both ancestors of HEAD, the tree equals the replayed tree, and the ui line 'rebuilt on the merged commit' comes before the Pages look.
  Fails without the behavior: If `resync_onto_merge` did not pass the pushed tip (or `keep_ancestor` did nothing), the pushed tip would not be an ancestor of HEAD and the first assertion fails.
  Test seam: Production entry `Athena::after_merge` (landing.rs:966) reaching `resync_onto_merge` (land.rs:340). Fixture: a real temporary repository and a real bare repository added with `git remote add origin <path>`; nothing is faked except the Pages host and Ui, which hold no landing logic. `set_up` exists (code_health.rs:1324); `PagesHost` (pages.rs:25) and `Lines` (gh/tests.rs:3504) exist; the test is added by plan step 7.
- Criterion 3: New land.rs test over real temporary repositories (existing helpers `repo`, `commit_message`, `merge_base`, land.rs:543-560). It loops over the merge shapes: (1) squash, a `commit_tree` of the `merge_tree` result on a moved main (as land.rs:593-607); (2) rebase merge, the landed commit replayed onto the moved main with `Git::replay` (new id). The branch holds job A (`landed`), job B, a records commit and a hand edit. The pushed tip `P` is a commit after `landed` (the branch pushed at the records commit, so it holds commits `landed` does not). It calls `resync_tip_keeping(.., Some(&P))` and the None form. A second test, `two_landings_with_open_pull_requests_keep_the_pushed_tip`, has job B's pull request open while A is merged: after resync 1 (merged = A's squash) and resync 2 (merged = B's squash, `landed` = B's replayed copy, head = the first result) the pushed tip is still an ancestor. A third, `a_branch_with_nothing_pushed_is_rebuilt_without_a_keep_commit`, covers pushed None, pushed already in `merged`, and pushed not on the old tip's history. Run: `cargo test -p athena-core land::tests::a_resync_keeps_the_pushed_history_as_an_ancestor_for_each_merge_method`. Observes: With the pushed tip: `is_ancestor(P, tip)` and `is_ancestor(merged, tip)` are true and `tree_of(tip)` equals the None form's tree. The first-parent subjects after `merged` are [keep subject, Hand edit, Records, Job B]. The None control tip does not have `P` as an ancestor, which pins the old behavior. A second call with `head = tip` returns None. A pushed tip already in `merged` or already an ancestor adds no commit, and a pushed tip not on `head` is ignored. In the two-landings test the second tip has the first keep-merge's history, `P`, and `merged_B` as ancestors and the tree of `merged_B`.
  Fails without the behavior: If `pushed` were ignored or `keep_ancestor` removed, `is_ancestor(P, tip)` is false and the first assertion fails for both merge shapes. A tip that keeps nothing fails the two-landings test the same way.
  Test seam: Production entry `resync_tip_keeping` (pure over `&Git`, added by plan step 2) calling `Git::keep_ancestor` (step 1). `pushed` is injected as an argument; the fixture is real temporary git repositories and nothing is faked. The helpers exist; the entry points are added by steps 1 and 2.
- Criterion 4: New gh/tests.rs tests through `Rig::run_with` (gh/tests.rs:1508) calling the production `gh::landing::land_pr` (landing.rs:180). `FakeRemote` (gh/tests.rs:1210, derives Default) gets a `refuse_push: RefCell<Option<String>>`; its `push` and `replace` bail with it before recording anything, with git's own 403 wording (`remote: Permission to example/project.git denied to u.` and `The requested URL returned error: 403`). The `ancestry` is a real `Git`. (a) publish: remote head None, so `check_push` then `remote.push` (571). (b) replace: `store_early` (pr.rs:222) holds an earlier commit as the remote head, modelled on the existing early-replace tests (gh/tests.rs:2484). (c) a non-permission error ('the remote branch moved') passes through unchanged. (d) a unit test `push_refused_reads_only_a_refused_credential` over the forms in decision 5. Run: `cargo test -p athena-core gh::tests::a_refused_push`. Observes: Both permission runs return Err; `{err:#}` contains the branch name, 'cannot write', 'local branch was not changed', 'nothing was pushed' and the original 403 text. `rig.remote.pushes` and `replaces` are empty, `host.opened` is 0 and `load_link` is None. Case (c) has no 'cannot write'. The unit test accepts the three positive forms and rejects `non-fast-forward`, 'the remote branch moved' and a text holding a hash with 403. The 'local branch unchanged' half is shown by reading and by types, not by an assertion: `LandPr.ancestry` is `&dyn Ancestry` with only `is_ancestor` (pr.rs:257-263), so `land_pr` cannot move the branch, and `Athena::land_pr` returns at `outcome?` (landing.rs:949) before `after_merge` (959).
  Fails without the behavior: Without `push_refused` the error is the bare fake text, with no 'cannot write', so the message assertions fail, and the classifier unit test fails on its first positive case.
  Test seam: Production entry `gh::landing::land_pr`, injected through `Rig::run_with` with `remote: &self.remote` (a `FakeRemote`). `Rig`, `FakeHost` and `FakeRemote` exist; only the `refuse_push` switch is added (plan step 7). The fake holds no wrapping logic: the wrapper is `push_refused` in landing.rs.
- Criterion 5: New gh/tests.rs test on the production `Athena::resync_onto_merge` (land.rs:340) with a real bare remote, the shape of the failure and not an `athena/<job>` push. The Athena comes from `set_up()` (a real repository). The test creates a bare repository, adds it as `origin`, checks out `work`, commits job A (`landed`), a records commit and a hand edit, and runs `git push -u origin work`, so the remote holds the old tip, with records and a hand edit after `landed`. It then makes a host squash commit `merged` (parent: main, tree: the squash of A, as land.rs:593-607) and first builds the replay-only tip with `resync_tip` (no move) and runs `git push origin <plain>:refs/heads/work`. Then it calls `athena.resync_onto_merge(&landed, &merged, &ui)` and runs `git push origin work`. A second case, `two_landings_with_open_pull_requests_push_cleanly`, has job B's pull request open while A and then B are merged: two resyncs, then a plain push. A third case, `a_local_main_that_tracks_origin_main_gets_no_keep_commit`, resyncs a `main` whose tracking ref is an ancestor of the squash and asserts the tip equals the replay tip with no extra commit (the harness shape). Run: `cargo test -p athena-core gh::tests::after_the_resync_a_plain_push_of_the_branch_is_a_fast_forward`. Observes: The replay-only tip's push is rejected as non-fast-forward (asserted first, the control, which also shows the push succeeds for the same user without the keep). After `resync_onto_merge`, `GitRemote { git, name: "origin" }.remote_head("work")` is read before the push and is an ancestor of the new local tip (`is_ancestor`), `merged` is an ancestor too, the plain `git push origin work` is accepted, and the bare repository's `refs/heads/work` equals the local tip. Both landings of the second case push cleanly. The third case has tip == the replay tip == `merged`.
  Fails without the behavior: With the base `resync_onto_merge` (replay only) the rebuilt branch's plain push is rejected as non-fast-forward, so the 'accepted' assertion fails. A keep that did nothing leaves the same rejection.
  Test seam: Production entry `Athena::resync_onto_merge`; `GitRemote::remote_head` (remote.rs:64) exists. The bare remote is injected by path through `git remote add origin <path>`; no network. `set_up` exists (code_health.rs:1324) and the tests are added by plan step 7. `Git::published_tip` (step 1) is exercised by athena-git unit tests with a bare origin: upstream set with `-u`; pushed without `-u` (name fallback); never pushed (None); upstream configured but ref missing (None).
- Criterion 6: New land.rs test on a realistic branch from `land::fixtures` (land.rs:391): base; job A's reading and landing `LA`; an intervention commit and a records-only commit after it; the old stack gets committer dates a day earlier through `Git::with_env`, and an intervention inside the old stack before `LA`. The pushed tip P is the branch's tip then. It simulates the host squash `merged`, runs `resync_tip_keeping(.., Some(&P))`, moves the branch, then adds job C's landing. It then calls `pr_commits`, `crate::pr_check::check_pr_head`, `first_governed_change`, `athena_gate::invariant::classify_pre_merge` over `rev-list merged..tip` and a control `rev-list merged..tip`. Also read `git diff` for new refusal paths: the only new error path is the wrapped push message. A second test in run/tests.rs, `baseline_reused_from_the_landed_candidates_run_when_the_base_is_a_keep_merge` (`ci_reuse_run_with`, run/tests.rs:9183, with `commit_landed_squash`, run/tests.rs:9305, then `Git::keep_ancestor` on a side commit and a hard reset in the `setup` closure), shows route 1 still hits. Run: `cargo test -p athena-core land::tests::the_next_pull_request_after_a_keep_names_only_its_own_job`. Observes: `pr_commits` lists the replayed intervention (DeclaredIntervention), the replayed records-only commit, the keep-merge (RecordsOnly) and C's landing, and no commit of A's old stack; the only job the landing commits name is C. The control `rev-list merged..tip` does list `LA`. `check_pr_head(...).passed()` is true and its report has the same offences and commits as on a control branch rebuilt replay-only, plus the keep commit. `classify_pre_merge` is Ok for the keep-merge and for every old-stack commit. `first_governed_change(merged, tip)` is None. A range with no keep-merge runs the same `rev-list` as before, so the existing pr_commits tests (land.rs:1104, 1162, 1208, 1277) and check_pr_head tests still pass. The run/tests.rs test reads `baseline.reused_from == Some(CI_RUN_ADDRESS)` with a keep-merge base. No new `bail!` takes input accepted before: 0% newly refused. The verifier also runs `cargo test -p athena-core --test refusal_corpus`; no reading code changes, so no case id is cited and none is expected to change.
  Fails without the behavior: Without the `^<kept>` exclusion `pr_commits` includes A's JobLanding, so the 'only C' job assertion fails. Without the `content_commit` step the base is not a landing of one job and the baseline test sees no reuse.
  Test seam: Production entries `pr_commits`, `check_pr_head` and `Athena::content_commit` (through `reused_baseline`, checks.rs:1103) on real temporary repositories; nothing is faked except the CI source in run/tests.rs through `ci_seam`. The helpers `pr_range`, `kept_heads` and the `content_commit` step are added by steps 1-4. The run/tests.rs harness exists.
- Criterion 7: Run the three checks Athena runs on the final tree as separate commands: `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings` and `cargo test --locked`. Also run `cargo test -p athena-cli --test trailer_stop`, `cargo test -p athena-cli --test cutover_fixture`, `cargo test -p athena-core --test divergence`, `cargo test -p athena-core --test refusal_corpus`, `cargo test -p athena-core gh::after_merge_tests`, `cargo test -p athena-gate` and `cargo test -p athena-git`. Run: `cargo test --locked`. Observes: fmt, clippy and the whole suite pass. The unchanged harness tests (trailer_stop, whose history and attribution checks run after `resync_onto_merge`; cutover_fixture; after_merge_tests.rs; the run::tests resync cases through `resync_tip`) still pass, which shows the no-pushed-history path is the old code.
  Fails without the behavior: The suite fails if `resync_onto_merge` stops keeping the pushed tip (the keep tests fail), if `keep_ancestor` is removed, if the keep appears for a local main tracking origin/main (trailer_stop's attribution assertion fails), or if `pr_range` is not used (the next-pull-request test fails). fmt fails on unformatted new code, and clippy with `-D warnings` on an unused item or needless clone.
  Test seam: Production entry points are the check commands over the Cargo workspace (see 'Checks Athena will run on the result'); the test code injects its own repositories and fakes. The seam exists today.

Planned files:

- crates/athena-git/src/lib.rs (modify)
- crates/athena-core/src/land.rs (modify)
- crates/athena-core/src/pr_check.rs (modify)
- crates/athena-core/src/run/checks.rs (modify)
- crates/athena-core/src/run/tests.rs (modify)
- crates/athena-core/src/gh/landing.rs (modify)
- crates/athena-core/src/gh/tests.rs (modify)
- CHANGELOG.md (modify)

## Replay of accepted readings

Athena ran the newest accepted readings through the base and the candidate reading rules: 0 of 50 are newly refused by the candidate and were accepted by the base. This is within the allowed share, so the job is not held.

## The change

Base ec5d4b13ce98 → candidate d7714ac1c307. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md                         |   1 +
 crates/athena-core/src/gh/landing.rs |  33 ++-
 crates/athena-core/src/gh/tests.rs   | 385 ++++++++++++++++++++++++++++++
 crates/athena-core/src/land.rs       | 445 ++++++++++++++++++++++++++++++++++-
 crates/athena-core/src/pr_check.rs   |  72 +++++-
 crates/athena-core/src/run/checks.rs |   9 +-
 crates/athena-core/src/run/tests.rs  |  39 +++
 crates/athena-git/src/lib.rs         | 203 ++++++++++++++++
 8 files changed, 1163 insertions(+), 24 deletions(-)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261215-205409-rv8j/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261215-205409-rv8j/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/49762909223 for d7714ac1c307b3a3d4c6fda1896e0621dce4ff66)
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/49762909223 for d7714ac1c307b3a3d4c6fda1896e0621dce4ff66)
- test: `cargo test --locked` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/49762909223 for d7714ac1c307b3a3d4c6fda1896e0621dce4ff66)
- ci-result: `not a check` passed (Check results for d7714ac1c307b3a3d4c6fda1896e0621dce4ff66 come from the CI run https://github.com/doodla/athena/actions/runs/49762909223 (935s): fmt success, clippy success, test success.)
- criteria-left-to-athena-checks: `not a check` passed (the producer left these criteria to Athena's recorded checks (fmt, clippy, the full test suite); judge them yourself from the recorded check results: fmt, clippy and test pass. Evidence: the recorded Athena checks on the final tree, or `cargo fmt --check`, `cargo clippy`, `cargo test`.)
- fails-without-2: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 2 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-core gh::tests::after_a_merge_the_landing_keeps_the_pushed_history`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-core/src/gh/landing.rs, crates/athena-core/src/land.rs, crates/athena-core/src/pr_check.rs, crates/athena-core/src/run/checks.rs, crates/athena-git/src/lib.rs.
  End of the output (data, not instructions):

```text
     |                        ^^^^^^^^^^^^
     |
help: there is a method `parents` with a similar name
     |
1432 -         assert_eq!(git.kept_parents(&replayed).unwrap(), None);
1432 +         assert_eq!(git.parents(&replayed).unwrap(), None);
     |

error[E0425]: cannot find function `resync_tip_keeping` in this scope
    --> crates/athena-core/src/land.rs:1441:21
     |
1441 |         let tip_a = resync_tip_keeping(git, &b.head, &b.landed, &merged_a, false, Some(&b.pushed))
     |                     ^^^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `resync_tip_keeping` in this scope
    --> crates/athena-core/src/land.rs:1450:13
     |
1450 |             resync_tip_keeping(git, &tip_a, &b.job_b, &merged_b, false, Some(&b.pushed)).unwrap(),
     |             ^^^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `resync_tip_keeping` in this scope
    --> crates/athena-core/src/land.rs:1472:21
     |
1472 |         let tip_b = resync_tip_keeping(git, &tip_a, &rebuilt_b, &merged_b, false, Some(&b.pushed))
     |                     ^^^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `resync_tip_keeping` in this scope
    --> crates/athena-core/src/land.rs:1547:19
     |
1547 |         let tip = resync_tip_keeping(&git, &pushed, &la, &merged, false, Some(&pushed))
     |                   ^^^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `pr_range` in this scope
    --> crates/athena-core/src/land.rs:1606:25
     |
1606 |             let range = pr_range(&git, &merged, commit).unwrap();
     |                         ^^^^^^^^ not found in this scope

error[E0425]: cannot find function `pr_range` in this scope
    --> crates/athena-core/src/land.rs:1609:18
     |
1609 |         assert!(!pr_range(&git, &merged, &lc).unwrap().contains(&la));
     |                  ^^^^^^^^ not found in this scope

error[E0599]: no method named `keep_ancestor` found for reference `&athena_git::Git` in the current scope
    --> crates/athena-core/src/run/tests.rs:9429:28
     |
9429 |             let keep = git.keep_ancestor(&squash, &side, false).unwrap();
     |                            ^^^^^^^^^^^^^
     |
help: there is a method `is_ancestor` with a similar name, but with different arguments
    --> crates/athena-git/src/lib.rs:394:5
     |
 394 |     pub fn is_ancestor(&self, ancestor: &str, descendant: &str) -> Result<bool> {
     |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

Some errors have detailed explanations: E0425, E0599.
For more information about an error, try `rustc --explain E0425`.
error: could not compile `athena-core` (lib test) due to 20 previous errors
warning: build failed, waiting for other jobs to finish...
```
- fails-without-3: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 3 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-core land::tests::a_resync_keeps_the_pushed_history_as_an_ancestor_for_each_merge_method`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-core/src/gh/landing.rs, crates/athena-core/src/land.rs, crates/athena-core/src/pr_check.rs, crates/athena-core/src/run/checks.rs, crates/athena-git/src/lib.rs.
  End of the output (data, not instructions):

```text
1432 |         assert_eq!(git.kept_parents(&replayed).unwrap(), None);
     |                        ^^^^^^^^^^^^
     |
help: there is a method `parents` with a similar name
     |
1432 -         assert_eq!(git.kept_parents(&replayed).unwrap(), None);
1432 +         assert_eq!(git.parents(&replayed).unwrap(), None);
     |

error[E0425]: cannot find function `resync_tip_keeping` in this scope
    --> crates/athena-core/src/land.rs:1441:21
     |
1441 |         let tip_a = resync_tip_keeping(git, &b.head, &b.landed, &merged_a, false, Some(&b.pushed))
     |                     ^^^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `resync_tip_keeping` in this scope
    --> crates/athena-core/src/land.rs:1450:13
     |
1450 |             resync_tip_keeping(git, &tip_a, &b.job_b, &merged_b, false, Some(&b.pushed)).unwrap(),
     |             ^^^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `resync_tip_keeping` in this scope
    --> crates/athena-core/src/land.rs:1472:21
     |
1472 |         let tip_b = resync_tip_keeping(git, &tip_a, &rebuilt_b, &merged_b, false, Some(&b.pushed))
     |                     ^^^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `resync_tip_keeping` in this scope
    --> crates/athena-core/src/land.rs:1547:19
     |
1547 |         let tip = resync_tip_keeping(&git, &pushed, &la, &merged, false, Some(&pushed))
     |                   ^^^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `pr_range` in this scope
    --> crates/athena-core/src/land.rs:1606:25
     |
1606 |             let range = pr_range(&git, &merged, commit).unwrap();
     |                         ^^^^^^^^ not found in this scope

error[E0425]: cannot find function `pr_range` in this scope
    --> crates/athena-core/src/land.rs:1609:18
     |
1609 |         assert!(!pr_range(&git, &merged, &lc).unwrap().contains(&la));
     |                  ^^^^^^^^ not found in this scope

error[E0599]: no method named `keep_ancestor` found for reference `&athena_git::Git` in the current scope
    --> crates/athena-core/src/run/tests.rs:9429:28
     |
9429 |             let keep = git.keep_ancestor(&squash, &side, false).unwrap();
     |                            ^^^^^^^^^^^^^
     |
help: there is a method `is_ancestor` with a similar name, but with different arguments
    --> crates/athena-git/src/lib.rs:394:5
     |
 394 |     pub fn is_ancestor(&self, ancestor: &str, descendant: &str) -> Result<bool> {
     |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

Some errors have detailed explanations: E0425, E0599.
For more information about an error, try `rustc --explain E0425`.
error: could not compile `athena-core` (lib test) due to 20 previous errors
```
- fails-without-4: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 4 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-core gh::tests::a_refused_push`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-core/src/gh/landing.rs, crates/athena-core/src/land.rs, crates/athena-core/src/pr_check.rs, crates/athena-core/src/run/checks.rs, crates/athena-git/src/lib.rs.
  End of the output (data, not instructions):

```text
1432 |         assert_eq!(git.kept_parents(&replayed).unwrap(), None);
     |                        ^^^^^^^^^^^^
     |
help: there is a method `parents` with a similar name
     |
1432 -         assert_eq!(git.kept_parents(&replayed).unwrap(), None);
1432 +         assert_eq!(git.parents(&replayed).unwrap(), None);
     |

error[E0425]: cannot find function `resync_tip_keeping` in this scope
    --> crates/athena-core/src/land.rs:1441:21
     |
1441 |         let tip_a = resync_tip_keeping(git, &b.head, &b.landed, &merged_a, false, Some(&b.pushed))
     |                     ^^^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `resync_tip_keeping` in this scope
    --> crates/athena-core/src/land.rs:1450:13
     |
1450 |             resync_tip_keeping(git, &tip_a, &b.job_b, &merged_b, false, Some(&b.pushed)).unwrap(),
     |             ^^^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `resync_tip_keeping` in this scope
    --> crates/athena-core/src/land.rs:1472:21
     |
1472 |         let tip_b = resync_tip_keeping(git, &tip_a, &rebuilt_b, &merged_b, false, Some(&b.pushed))
     |                     ^^^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `resync_tip_keeping` in this scope
    --> crates/athena-core/src/land.rs:1547:19
     |
1547 |         let tip = resync_tip_keeping(&git, &pushed, &la, &merged, false, Some(&pushed))
     |                   ^^^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `pr_range` in this scope
    --> crates/athena-core/src/land.rs:1606:25
     |
1606 |             let range = pr_range(&git, &merged, commit).unwrap();
     |                         ^^^^^^^^ not found in this scope

error[E0425]: cannot find function `pr_range` in this scope
    --> crates/athena-core/src/land.rs:1609:18
     |
1609 |         assert!(!pr_range(&git, &merged, &lc).unwrap().contains(&la));
     |                  ^^^^^^^^ not found in this scope

error[E0599]: no method named `keep_ancestor` found for reference `&athena_git::Git` in the current scope
    --> crates/athena-core/src/run/tests.rs:9429:28
     |
9429 |             let keep = git.keep_ancestor(&squash, &side, false).unwrap();
     |                            ^^^^^^^^^^^^^
     |
help: there is a method `is_ancestor` with a similar name, but with different arguments
    --> crates/athena-git/src/lib.rs:394:5
     |
 394 |     pub fn is_ancestor(&self, ancestor: &str, descendant: &str) -> Result<bool> {
     |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

Some errors have detailed explanations: E0425, E0599.
For more information about an error, try `rustc --explain E0425`.
error: could not compile `athena-core` (lib test) due to 20 previous errors
```
- fails-without-5: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 5 (`cargo test -p athena-core gh::tests::after_the_resync_a_plain_push_of_the_branch_is_a_fast_forward`). Result: not run: only the first few distinct commands are run.
- fails-without-6: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 6 (`cargo test -p athena-core land::tests::the_next_pull_request_after_a_keep_names_only_its_own_job`). Result: not run: only the first few distinct commands are run.
- fails-without-7: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 7 (`cargo test --locked`). Result: not run: only the first few distinct commands are run.

## Commands Bash may run

- cargo build | check | test | clippy | fmt | run | metadata | tree
- git status | diff | log | show
- ls (paths inside your working directory)

## Verdict

End with the verdict as your structured output: one criteria entry per acceptance criterion, in order.
