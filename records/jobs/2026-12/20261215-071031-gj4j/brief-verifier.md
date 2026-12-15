# Job 20261215-071031-gj4j: verify "Keep jobs fresh across post-landing resync with equivalent-tree base"

## Request (verbatim)

> try again on 20261108-164918-yakx

## Reading (accepted by the user)

Retry of job 20261108-164918-yakx (rejected, never verified, no findings, no candidate kept): after a landing rebuild replaces the branch tip, a passed job goes stale though no governed content moved. Dispatch waits out a rebuild; land::plan and stale_seed accept a branch commit with the base's tree. Audience: Athena operators who watch jobs pass then go stale.

Assumptions:
- Code survey: read crates/athena-core/src/land.rs (plan at line 132 returns Stale 'no longer an ancestor' at ~161; resync_tip at 218; resync_onto_merge at 311), crates/athena-core/src/run/mod.rs (stale_seed at 589, dispatch/base comment near 1147) and crates/athena-core/src/run/tests.rs (stale_seed tests ~8417-8478). No record or data file is added, so no records validation change is needed.
- Previous job 20261108-164918-yakx: it ended dispatched, was never verified, recorded no findings and kept no candidate, so nothing is carried over. Its deliverables (land.rs, run/mod.rs, run/tests.rs, CHANGELOG.md, athena-git lib.rs) are all kept as deliverables here; its out_of_scope items are retained.
- The equivalent-tree lookup may need a small git helper in crates/athena-git/src/lib.rs; if existing helpers suffice, that file stays unchanged.
- Tests use the existing land.rs and run/tests.rs fixtures.

## Acceptance criteria

1. [behavior] A land.rs test dispatches a job, rebuilds the branch via resync_tip/resync_onto_merge on a merged commit with an identical tree, and shows plan returns a landing result (not Plan::Stale) with no producer rerun; run `cargo test -p athena-core land`.
2. [behavior] A land.rs test shows a real governed-content change on the rebuilt branch still yields Plan::Stale; run `cargo test -p athena-core land`.
3. [behavior] A test shows dispatch while a landing rebuild holds the repository lock waits until the rebuild finishes and then reads the new tip; run `cargo test -p athena-core run`.
4. [behavior] A run/tests.rs test shows stale_seed still merges the kept candidate when the base is not an ancestor but an equivalent-tree commit is on the branch; run `cargo test -p athena-core stale_seed`.
5. [content] In crates/athena-core/src/land.rs, plan searches the branch for a commit with the same tree as the base before returning the 'no longer an ancestor' Stale, then continues the records-only and governed-fingerprint checks from it.
6. [content] In crates/athena-core/src/run/mod.rs, stale_seed uses the same equivalent-base lookup as plan, and dispatch takes the repository lock before reading the branch tip.
7. [content] CHANGELOG.md has a new entry for the fix; no existing entry changes. athena.toml, defaults.toml, workflows, records/ and docs/decisions.md are unchanged.
8. [behavior] Existing tests pass with no unrelated behavior change: `cargo test`, `cargo clippy --all-targets` and `cargo fmt --check` pass (or Athena's recorded checks on the final tree).

## Expected deliverables

- crates/athena-core/src/land.rs (modify)
- crates/athena-core/src/run/mod.rs (modify)
- crates/athena-core/src/run/tests.rs (modify)
- CHANGELOG.md (modify)
- crates/athena-git/src/lib.rs (modify)

## Out of scope

- Changing how resync_tip rebuilds the branch
- Changing governed-content fingerprint or exclusion rules
- Changes to athena.toml, defaults.toml or workflows
- Edits to records/ or docs/decisions.md

## User defaults that apply

- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: New tests for each behavior; cargo test and clippy must pass.
- outcome-check: The outcome is the check behind the work, not the activity done. For audience-facing quality, a fresh model reader that took no part in the work rates the live result as a newcomer, and a rating below 4 of 5 blocks completion. Prose-only: no loop code computes the rating yet. Here: Criteria check jobs landing without rerun, not wiring.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.


## Planned demonstrations (round 2)

A critic accepted these demonstrations before the change was made. Judge the request and the criteria first, and run each demonstration that applies to a behavior criterion. A changed file that was not planned, or a planned file that did not change, is a finding only when it leaves a criterion unshown or adds scope.

- Criterion 1: Three tests, the first on a real job. (1) New run/tests.rs test `a_job_lands_without_a_rerun_after_the_branch_is_rebuilt_on_an_equal_tree_squash`. Build `repo()`, a shared `Arc<Counts>` and a `Script` closure that wraps `counting(counts, None)`. Take `start = athena.head()`, land job 1 with `finished_job(&athena)` (asks and runs `go`: a real prediction commit with records and a real landing commit L1), then take `landed = athena.head()`. Arm the closure by putting `(start, landed)` in a shared `Mutex<Option<..>>`; ask job 2 with different request text. In job 2's producer turn the closure takes the pair once and does the real rebuild: `M = git.commit_tree(&git.tree_of(&landed), &[&start], 'Squash of job 1', false)`, `tip = land::resync_tip(&git, &git.head(), &landed, &M, false)` expecting Some, and `git.reset_keep(&tip)`. It also replaces the producer's `turn.edits` with a different README text, so job 2 has a change of its own (base_script's README text is already in the tree after job 1). Then run `athena.go(job2)`. Assertions: `Finished.state == Landed`; `counts.all()` producer and verifier grew by exactly 1 each since job 1; job 2's `candidate.base_commit` (the prediction commit P2) is not an ancestor of the final head; `git log --first-parent --format=%T <head>` holds `tree_of(P2)`; README at HEAD holds job 2's text. (2) New land.rs test `a_job_lands_after_a_squash_rebuild_leaves_its_base_with_an_equal_tree` (T1): `repo()`, L (a.txt edit), P (PRIVATE.md commit on L), Q (another PRIVATE.md commit), candidate C on a side branch from P with `f = fingerprint(C; P)`, `M = commit_tree(tree_of(L), [base0])`, real `resync_tip(&git, &Q, &L, &M, false)`, `reset --hard`, assert `!is_ancestor(P, tip)`, then `plan(&git, &pass(&P, &C, &f), &tip, &Dispatched::Branch('main'))` is `Plan::Tree(t)` with `fingerprint(t; P) == f`, PRIVATE.md kept and a.txt changed. (3) land.rs T4 `a_job_lands_after_plan_rebase_moves_its_base_onto_an_equal_tree`: `onto = commit_tree(tree_of(base0), [base0])`, `plan_rebase(&git, &onto, &P, &L, false)` is `Rebase::Moved`, `reset_keep(tip)`, then `plan` is `Plan::Tree`; with an `onto` that adds `other.txt` it is `Plan::Stale` containing 'no longer an ancestor'. Run: `cargo test -p athena-core land`. Observes: Job 2 ends Landed with one producer run and one verifier run, and the landing commit holds the candidate's change, though its prediction commit is no longer on the branch. `plan` gives `Plan::Tree` for a base that is not an ancestor, found through the equal-tree commit, after a squash rebuild and after a `plan_rebase` rebuild.
  Fails without the behavior: Without `equivalent_base`, `plan` returns `Plan::Stale('the job's base commit is no longer an ancestor of the branch')` at land.rs:160; the go-level job ends Stale, so the Landed assertion fails, and the two unit tests fail on the `Plan::Tree` pattern.
  Test seam: Entry points: `Athena::go` (run/mod.rs:417), which reaches `land::plan` through `land_or_block` (close.rs:277), and `land::plan` / `land::resync_tip` / `plan_rebase` called directly. Fixture: real temporary git repositories from `repo()` (run/tests.rs:289, land.rs:470); `athena_with(.., script)` (run/tests.rs:192) takes the `Script` closure at construction, and the closure calls only the production rebuild steps; it holds no landing logic. `Counts` and `counting` exist (run/tests.rs:3698, 3731), as do `finished_job` (3055) and `Git::commit_tree` / `reset_keep`. `equivalent_base` and `Git::commit_with_tree` are added by steps 1-2.
- Criterion 2: New land.rs tests on real git, using the T1 fixture. T2 `a_governed_change_after_the_rebuilt_base_still_makes_the_job_stale`: after the real `resync_tip` + `reset --hard`, commit a governed a.txt edit on the rebuilt branch; `plan` is `Plan::Stale(reason)` and `reason` contains 'governed content changed' and the edit's subject. Revert variant in the same test: edit a.txt, then revert it (the base's tree recurs at the head): `plan` is `Plan::Tree` (S7); with only the edit it is Stale. T3 `a_squash_with_a_different_tree_or_one_that_holds_the_base_leaves_the_job_stale`: (a) M2 is a commit on base0 that edits a.txt differently (as land.rs:642): `resync_tip` replays P onto it, P' has a different tree, `plan` is `Plan::Stale` containing 'no longer an ancestor' (S6); (b) P is placed before the landed commit and the squash holds both (S5): no commit has P's tree, `plan` is Stale with the same text. Existing `a_base_that_is_no_longer_an_ancestor_makes_the_job_stale` (land.rs:821) stays green. Run: `cargo test -p athena-core land`. Observes: A real governed change on the rebuilt branch still gives Stale 'governed content changed'; a rebuild with no equal-tree commit still gives Stale 'no longer an ancestor'.
  Fails without the behavior: If the lookup returned the equivalent commit but `plan` skipped the governed-fingerprint check, T2 would get `Plan::Tree` and fail. If the lookup were missing, T2's reason would be 'no longer an ancestor' and the 'governed content changed' assertion would fail.
  Test seam: Entry points `land::plan` and `land::resync_tip` called directly, as land.rs:586 and 654 do. Fixture: `repo()`, `commit_message` and `pass` (land.rs:470-531), real git, nothing faked. Exists; `equivalent_base` is added by step 2.
- Criterion 3: Two new run/tests.rs tests using `std::thread::scope` as run/tests.rs:11972 does. (a) `tip_after_rebuild_waits_for_the_repository_lock`: inside the scope closure the test thread takes `athena.state.lock_repository()` (declared inside the closure so a failed assertion drops it before the scope joins the worker; the same applies to (b)). A scoped worker calls `athena.tip_after_rebuild()`. After 300 ms assert `!worker.is_finished()`. While holding the lock, move the branch with `commit_file(&repo, ...)`; drop the lock; join; the worker's tip equals `athena.head()` after the move. (b) `go_waits_for_the_repository_lock_and_reads_the_tip_after_the_rebuild`: `ask` a job; assert `!evidence_dir(&athena.state, &job).exists()` first (`crate::snapshot::evidence_dir` is `job_dir/evidence`, snapshot.rs:34; `evidence_dir` is used only after dispatch, at run/mod.rs:1188, verification.rs:199, producer.rs:721, records_criteria.rs:735; reading.rs:428 only names the path, which step 5 confirms before relying on the check). Take the lock; run `athena.go(job)` in a scoped worker; sleep 300 ms; assert the worker has not finished and the evidence directory still does not exist. Move the branch with `commit_file`, drop the lock, join. Assert `Landed`, and (finding 5) that the job record's `base_commit` (`records.jobs[job].job.base_commit`, written at run/mod.rs:1289 from the head `go_job` read) equals the moved tip. Landing on the moved tip alone is not the discriminator, because `commit_records_in` re-reads the head (commits.rs:263). Run: `cargo test -p athena-core run`. Observes: The tip read blocks while the repository lock is held and returns the post-rebuild tip once it is released. A full `go` writes no evidence snapshot while the lock is held, then records the moved tip as its base and lands.
  Fails without the behavior: If `go_job` read the head without the lock, `go` would pass run/mod.rs:455, write the evidence directory at run/mod.rs:1189 and record the old tip as `base_commit`; both the evidence assertion and the `base_commit` assertion fail, and (a) returns the old tip.
  Test seam: Entry points `Athena::go` (run/mod.rs:417) and `Athena::tip_after_rebuild` (added by step 4). The holder is the real `StateDir::lock_repository` (state.rs:138), the same lock `resync_onto_merge` takes at land.rs:312, taken through `athena.state` on the test thread. The branch move uses `commit_file` (run/tests.rs:359) and the `athena(&repo,&state)` helper (run/tests.rs:180). `Athena` is shared across scoped threads in existing tests (run/tests.rs:11972-11979). Nothing is faked.
- Criterion 4: New run/tests.rs tests next to `stale_seed_merges_a_candidate_the_tip_does_not_conflict_with` (line 8417). `stale_seed_merges_when_the_branch_was_rebuilt_on_an_equal_tree_base`: `start = athena.head()`, then `stale_records(&athena)` (line 8396: a job landed through `go`, outcome turned to stale in memory) gives `(first, records, head)`. `M = git.commit_tree(&git.tree_of(&start), &[], ..)`, a parentless commit with the bootstrap tree, and `tip = land::resync_tip(&git, &head, &start, &M, false)` (Some: reading, prediction and landing commits are replayed with their trees), then `git.reset_keep(&tip)`. Assert `!is_ancestor(candidate.base_commit, tip)`. `stale_seed(&records, 'try again on <job>', &test_redactor(), &tip)` is `Some(StaleSeed::Merge(seed))` with `seed.merge`, `seed.mark.candidate == *candidate`, `seed.mark.base_commit` different from the recorded base, an ancestor of `tip` and with the same tree as it. Companion `stale_seed_is_none_when_the_base_was_squashed_into_the_branch`: `M2 = commit_tree(tree_of(&head), &[], ..)` holds the whole job, so the replay skips every commit and the tip is M2; no commit has the base's tree; the result is None. Existing tests at 8417, 8440 and 8478 stay green. At 8522 the base is the candidate commit, whose tree (base plus the README edit, without closing records, candidate.rs:132-135) differs from the landing commit's tree, so the result is still None. Run: `cargo test -p athena-core stale_seed`. Observes: The kept candidate is still merged (a clean seed on an equal-tree base commit that is on the branch) when its recorded base is off the branch; with no equal-tree commit the result is None.
  Fails without the behavior: Without the lookup, `stale_seed` returns None at the `is_ancestor` guard (run/mod.rs:614), so the `Some(StaleSeed::Merge)` assertion fails.
  Test seam: Entry point `Athena::stale_seed` (run/mod.rs:589), called directly as the tests at 8425 do. Fixture: `repo()`, `athena(&repo,&state)`, `stale_records` (run/tests.rs:8396), `test_redactor` (8412) and the real `resync_tip`. Nothing is faked. Exists, except `equivalent_base` (step 2).
- Criterion 5: Read `git diff crates/athena-core/src/land.rs`: `plan` calls `equivalent_base(git, p, head)?` where `is_ancestor` stood (land.rs:159), before the Stale 'no longer an ancestor', and rebinds `p` to the returned commit. The classification, `head == p`, `merge_tree` and `fingerprint(git, head, p)` code below is unchanged. `Grep equivalent_base` in land.rs shows its definition, its one call in `plan` and the tests. Then run the criterion 1 and 2 tests. Run: `cargo test -p athena-core land`. Observes: The lookup sits before the 'no longer an ancestor' Stale, and the records-only and governed-fingerprint checks use its commit.
  Fails without the behavior: If `plan` still returned Stale at the ancestor check, the criterion 1 unit tests fail; if the later checks used the old `p`, they would see a base that is not on the branch and the criterion 2 tests would not match.
- Criterion 6: Read `git diff crates/athena-core/src/run/mod.rs`: `stale_seed` calls `crate::land::equivalent_base` in place of `is_ancestor(&base, head)` (run/mod.rs:614) and uses its commit for `merge_tree_report` and `mark.base_commit`. `go_job` and the dispatch re-read call `tip_after_rebuild`, which takes `self.state.lock_repository()` before `self.head()`. `Grep 'self.head()' run/mod.rs` shows it only inside that helper and at the unchanged status reads (2345, 2417 before the edit). Then run the criterion 3 and 4 tests. Run: `cargo test -p athena-core stale_seed`. Observes: Both sites use the one lookup and the lock precedes the tip read.
  Fails without the behavior: Without the shared call the criterion 4 test fails; without the lock the criterion 3 tests fail.
- Criterion 7: `git diff --stat` lists only crates/athena-core/src/land.rs, crates/athena-core/src/run/mod.rs, crates/athena-core/src/run/tests.rs, CHANGELOG.md and crates/athena-git/src/lib.rs. No athena.toml, defaults.toml, workflow, records/ or docs/decisions.md. `git diff CHANGELOG.md` shows only added lines: one new bullet as the first item under `### Fixed` in `## [Unreleased]` (CHANGELOG.md:31-33), in the style of the entries there (root cause, fix with function names, limits, tests). It says the lookup is first-parent only, bounded by `^base`, needs an equal tree, and that the lock orders only the read. It says D10 (docs/decisions.md:283), docs/design/parallel-jobs.md:97 and docs/design/athena-v0.md:209 and :880 still state the old rule and are not edited here. Run: `git diff --stat`. Observes: One added CHANGELOG entry and no change to the governed files.
  Fails without the behavior: A missing entry, an edit to an existing entry or to a governance file shows in the stat and the diff.
- Criterion 8: Run the three checks Athena records: `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked`. Also run `cargo test -p athena-git` (new unit test `commit_with_tree_finds_the_newest_match_outside_the_excluded_history`: real repo with `repo_with` and `commit_all`; a base chain R, A, B and a rebuilt chain S (tree of A), T, U (tree of A again) with a merge commit whose second parent has a unique tree. It checks the newest match from the tip, None for an absent tree, None for a tree only in the excluded history (this fails without `^excluding`), and None for a tree only on a second parent), `cargo test -p athena-core --test refusal_corpus` (regression), and `cargo test -p athena-cli` (it calls `go`, `resync_onto_merge` and `retry`; its Stale tests, lifecycle.rs:1891, 2165, 2328 and retry.rs:461, build their staleness from a branch that gains commits, so their bases stay ancestors). Run: `cargo test --locked`. Observes: All three checks are green and the crates that call `plan`, `stale_seed`, `resync_onto_merge` and `go` pass.
  Fails without the behavior: A changed ancestor or lock behavior shows in the existing land, run, close, retry and drain tests (for example run/tests.rs:8478 and 11511-11741, land.rs:710 and 821, the cli drain and retry tests).
  Test seam: Whole-workspace checks. The new athena-git test uses `testutil::repo_with` and `commit_all` (athena-git/src/lib.rs:1230-1252), which exist, and `Git::commit_tree` (lib.rs:689).

Planned files:

- crates/athena-git/src/lib.rs (modify)
- crates/athena-core/src/land.rs (modify)
- crates/athena-core/src/run/mod.rs (modify)
- crates/athena-core/src/run/tests.rs (modify)
- CHANGELOG.md (modify)

## Replay of accepted readings

Athena ran the newest accepted readings through the base and the candidate reading rules: 0 of 50 are newly refused by the candidate and were accepted by the base. This is within the allowed share, so the job is not held.

## The change

Base 628626671033 → candidate 83d2ce2602de. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md                        |   1 +
 crates/athena-core/src/land.rs      | 234 ++++++++++++++++++++++++++++++++++-
 crates/athena-core/src/run/mod.rs   |  38 ++++--
 crates/athena-core/src/run/tests.rs | 235 ++++++++++++++++++++++++++++++++++++
 crates/athena-git/src/lib.rs        |  89 ++++++++++++++
 5 files changed, 584 insertions(+), 13 deletions(-)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261215-071031-gj4j/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261215-071031-gj4j/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/49501288947 for 83d2ce2602de80a62cb58a4ffd9a627044eb7e2c)
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/49501288947 for 83d2ce2602de80a62cb58a4ffd9a627044eb7e2c)
- test: `cargo test --locked` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/49501288947 for 83d2ce2602de80a62cb58a4ffd9a627044eb7e2c)
- ci-result: `not a check` passed (Check results for 83d2ce2602de80a62cb58a4ffd9a627044eb7e2c come from the CI run https://github.com/doodla/athena/actions/runs/49501288947 (773s): fmt success, clippy success, test success.)
- criteria-left-to-athena-checks: `not a check` passed (the producer left these criteria to Athena's recorded checks (fmt, clippy, the full test suite); judge them yourself from the recorded check results: Existing tests pass with no unrelated behavior change: `cargo test`, `cargo clippy --all-targets` and `cargo fmt --check` pass (or Athena's recorded checks on the final tree).)
- fails-without-1: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 1, 2, 5 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-core land`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-core/src/land.rs, crates/athena-core/src/run/mod.rs, crates/athena-git/src/lib.rs.
  End of the output (data, not instructions):

```text
   Compiling anyhow v1.0.104
   Compiling hashbrown v0.17.1
   Compiling dyn-clone v1.0.20
   Compiling schemars v1.2.2
   Compiling indexmap v2.14.2
   Compiling regex v1.13.1
   Compiling athena-git v0.1.0 (<job>/revert/crates/athena-git)
   Compiling syn v2.0.119
   Compiling toml_edit v0.23.10+spec-1.0.0
   Compiling athena-score v0.1.0 (<job>/revert/crates/athena-score)
   Compiling athena-gate v0.1.0 (<job>/revert/crates/athena-gate)
   Compiling athena-agent v0.1.0 (<job>/revert/crates/athena-agent)
   Compiling athena-context v0.1.0 (<job>/revert/crates/athena-context)
   Compiling athena-testkit v0.1.0 (<job>/revert/crates/athena-testkit)
   Compiling athena-core v0.1.0 (<job>/revert/crates/athena-core)
error[E0425]: cannot find function `equivalent_base` in this scope
   --> crates/athena-core/src/land.rs:865:24
    |
865 |         let stand_in = equivalent_base(&git, &p, &tip).unwrap().unwrap();
    |                        ^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `equivalent_base` in this scope
   --> crates/athena-core/src/land.rs:870:13
    |
870 |             equivalent_base(&git, &stand_in, &tip).unwrap(),
    |             ^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `equivalent_base` in this scope
   --> crates/athena-core/src/land.rs:918:13
    |
918 |             equivalent_base(&git, &p, &head).unwrap(),
    |             ^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `equivalent_base` in this scope
   --> crates/athena-core/src/land.rs:961:20
    |
961 |         assert_eq!(equivalent_base(&git, &p, &tip).unwrap(), None);
    |                    ^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `equivalent_base` in this scope
   --> crates/athena-core/src/land.rs:984:20
    |
984 |         assert_eq!(equivalent_base(&git, &p, &tip).unwrap(), None);
    |                    ^^^^^^^^^^^^^^^ not found in this scope

error[E0599]: no method named `tip_after_rebuild` found for struct `Athena` in the current scope
    --> crates/athena-core/src/run/tests.rs:8722:48
     |
8722 |             let worker = scope.spawn(|| athena.tip_after_rebuild().unwrap());
     |                                                ^^^^^^^^^^^^^^^^^ method not found in `Athena`
     |
    ::: crates/athena-core/src/lib.rs:229:1
     |
 229 | pub struct Athena {
     | ----------------- method `tip_after_rebuild` not found for this struct

Some errors have detailed explanations: E0425, E0599.
For more information about an error, try `rustc --explain E0425`.
error: could not compile `athena-core` (lib test) due to 6 previous errors
warning: build failed, waiting for other jobs to finish...
```
- fails-without-3: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 3 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-core run`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-core/src/land.rs, crates/athena-core/src/run/mod.rs, crates/athena-git/src/lib.rs.
  End of the output (data, not instructions):

```text
   Compiling athena-core v0.1.0 (<job>/revert/crates/athena-core)
error[E0425]: cannot find function `equivalent_base` in this scope
   --> crates/athena-core/src/land.rs:865:24
    |
865 |         let stand_in = equivalent_base(&git, &p, &tip).unwrap().unwrap();
    |                        ^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `equivalent_base` in this scope
   --> crates/athena-core/src/land.rs:870:13
    |
870 |             equivalent_base(&git, &stand_in, &tip).unwrap(),
    |             ^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `equivalent_base` in this scope
   --> crates/athena-core/src/land.rs:918:13
    |
918 |             equivalent_base(&git, &p, &head).unwrap(),
    |             ^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `equivalent_base` in this scope
   --> crates/athena-core/src/land.rs:961:20
    |
961 |         assert_eq!(equivalent_base(&git, &p, &tip).unwrap(), None);
    |                    ^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `equivalent_base` in this scope
   --> crates/athena-core/src/land.rs:984:20
    |
984 |         assert_eq!(equivalent_base(&git, &p, &tip).unwrap(), None);
    |                    ^^^^^^^^^^^^^^^ not found in this scope

error[E0599]: no method named `tip_after_rebuild` found for struct `Athena` in the current scope
    --> crates/athena-core/src/run/tests.rs:8722:48
     |
8722 |             let worker = scope.spawn(|| athena.tip_after_rebuild().unwrap());
     |                                                ^^^^^^^^^^^^^^^^^ method not found in `Athena`
     |
    ::: crates/athena-core/src/lib.rs:229:1
     |
 229 | pub struct Athena {
     | ----------------- method `tip_after_rebuild` not found for this struct

Some errors have detailed explanations: E0425, E0599.
For more information about an error, try `rustc --explain E0425`.
error: could not compile `athena-core` (lib test) due to 6 previous errors
```
- fails-without-4: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 4, 6 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-core stale_seed`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-core/src/land.rs, crates/athena-core/src/run/mod.rs, crates/athena-git/src/lib.rs.
  End of the output (data, not instructions):

```text
   Compiling athena-core v0.1.0 (<job>/revert/crates/athena-core)
error[E0425]: cannot find function `equivalent_base` in this scope
   --> crates/athena-core/src/land.rs:865:24
    |
865 |         let stand_in = equivalent_base(&git, &p, &tip).unwrap().unwrap();
    |                        ^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `equivalent_base` in this scope
   --> crates/athena-core/src/land.rs:870:13
    |
870 |             equivalent_base(&git, &stand_in, &tip).unwrap(),
    |             ^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `equivalent_base` in this scope
   --> crates/athena-core/src/land.rs:918:13
    |
918 |             equivalent_base(&git, &p, &head).unwrap(),
    |             ^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `equivalent_base` in this scope
   --> crates/athena-core/src/land.rs:961:20
    |
961 |         assert_eq!(equivalent_base(&git, &p, &tip).unwrap(), None);
    |                    ^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `equivalent_base` in this scope
   --> crates/athena-core/src/land.rs:984:20
    |
984 |         assert_eq!(equivalent_base(&git, &p, &tip).unwrap(), None);
    |                    ^^^^^^^^^^^^^^^ not found in this scope

error[E0599]: no method named `tip_after_rebuild` found for struct `Athena` in the current scope
    --> crates/athena-core/src/run/tests.rs:8722:48
     |
8722 |             let worker = scope.spawn(|| athena.tip_after_rebuild().unwrap());
     |                                                ^^^^^^^^^^^^^^^^^ method not found in `Athena`
     |
    ::: crates/athena-core/src/lib.rs:229:1
     |
 229 | pub struct Athena {
     | ----------------- method `tip_after_rebuild` not found for this struct

Some errors have detailed explanations: E0425, E0599.
For more information about an error, try `rustc --explain E0425`.
error: could not compile `athena-core` (lib test) due to 6 previous errors
```
- fails-without-7: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 7 (`git diff --stat`). Result: not run: not a plain cargo test command.
- fails-without-8: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 8 (`cargo test --locked`). Result: not run: only the first few distinct commands are run.

## Commands Bash may run

- cargo build | check | test | clippy | fmt | run | metadata | tree
- git status | diff | log | show
- ls (paths inside your working directory)

## Verdict

End with the verdict as your structured output: one criteria entry per acceptance criterion, in order.
