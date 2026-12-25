# Job 20261222-074302-h6at: verify "Write job records to athena/records so landings stop resetting them"

## Request (verbatim)

> Priority: high
> 
> Keep job records apart from the code, so landings stop resetting them.
> 
> Sri on 21 December: "build all five".
> 
> What we see: job records are committed on the same branch as code. Each landing resets that branch onto main, and the person running Athena merges the records back by hand: 35 times in the week to 21 December, each logged as a carried-state intervention. A merge left half-done by one such reset made a push fail. A move of records to their own branch was designed in November, paused for speed, and five more designs on this followed without being built.
> 
> Wanted: records live where a landing cannot reset them, written by Athena without hand merging, and still readable by every role that reads them today. Judge it by carried-state interventions falling to zero.
> 
> Sri on 18 December: "keep at it. No arbitrary job failures. If something fails, keep at it till it works, or is deemed impossible."
> 
> What happened to the first filing of this request: it was closed as deemed impossible before any work ran. Three readings were refused by the same reading rule (it asked for a test on a realistic-branch fixture), and the queue counted three refused readings as impossible.

## Reading (accepted by the user)

Finish the records move of docs/design/records-history.md (job 7 and step 7b): Athena writes every job record and intervention to the `athena/records` branch with the existing `RecordsWriter`, keeps the records worktree at the branch tip, and every reader reads it. A landing then rebuilds only code, so nobody merges records back by hand. Audience: Sri and the person running Athena, who judge it by carried-state interventions falling to zero.

Assumptions:
- Goal and audience: records live where a landing cannot reset them, are written by Athena without hand merging, and stay readable by every role. Sri and the person running Athena judge it by carried-state interventions falling to zero.
- Previous result: the first filing of this request was closed as deemed impossible before any work ran (three readings refused by the realistic-branch fixture rule, `check_history_fixture`). Its job id is not in the brief. It changed no file, so there is nothing to keep or exclude. This reading addresses it by naming the realistic-branch fixture, with an intervention commit, a records-only commit and the job landing, in the first behavior criterion. Reading 1 of this job is kept in substance and narrowed to checkable wording.
- 'Build all five' is read as: build the records move in full now, not another design. The five later designs are not identifiable in the copy I read (docs/design holds only records-history.md on this subject); the one design followed is docs/design/records-history.md, job 7 and step 7b. If the five designs differ from it, the planner should say so.
- Code survey: read crates/athena-core/src/commits.rs (`Committer::commit_records`, `commit_records_with`, `commit_records_in` commit records on the current work branch: the writer seam and entry point; `message_for_parent` already strips trailers after C0), crates/athena-git/src/records_branch.rs (`RecordsWriter::append`, `sync_from`, `append_to_remote`, compare-and-swap with retry), crates/athena-core/src/store.rs and crates/athena-gate/src/records.rs (`load_current` reads the worktree when the directory exists, else the treeish; resolution order is worktree first, then tree), crates/athena-data/src/paths.rs (`records_worktree`), crates/athena-core/src/land.rs (work-branch rebuild, `published_heads`, `cutover_state`), crates/athena-core/src/reading/surveys.rs (`check_history_fixture`), crates/athena-cli/tests/cutover_fixture.rs. Records validation: no new record type is added; existing types keep their `check_record_file` / `AnyRecord` coverage. The property is measured directly: tests inspect the tip of `athena/records` and the work branch's commits in a local bare remote, and the outcome by counting `carried-state` intervention records.
- Existing code: crates/athena-git/src/records_branch.rs (`RecordsWriter`), crates/athena-core/src/store.rs (`Records::load_current`), crates/athena-gate/src/records.rs (`RecordSet::load_current`), crates/athena-data/src/paths.rs (`records_worktree`), crates/athena-core/src/test_support.rs (the cutover fixture, D120), docs/design/records-history.md. The job extends these and creates no parallel writer, loader or fixture.
- Environment: tests run on the local machine against a temporary repository and a local bare remote, with no network; they read and write only that fixture's `athena/records` branch. In production Athena pushes to `athena/records` on origin with the push permission it already uses for landing records (D119); the verifier has read-only access to the snapshot and reaches no real records branch or history, so the outcome count on real records is checked later.
- Field meaning: `[history] cutover_job` (athena.toml:159-163: 'the id of the job whose landing is the cutover ... Commits up to and including C0 are judged by the old rules; later commits only by the attribution check'). It is reused unchanged as the switch for writing records to the branch, which fits because the trailer stop already keys on it (`message_for_parent`). Live value: "20261025-001232-vesh". The worktree path is the existing `records_worktree(state_dir)` = `<state>/records-worktree`; no new config key is expected.
- The cutover (C0) has already happened: athena.toml names the cutover job, landings and the import are on `athena/records`, and trailers are no longer written. What is left is the writer for per-job records and interventions, creation and refresh of the worktree, and the readers of section 14.2.
- `records/` stays on main, frozen; removing it is job 8 of the design, two weeks after this lands.
- The job is large for one producer run. The design allows a split inside job 7 (writer and worktree first, then readers); the planner may propose that split with evidence, but writing without the readers moved would hide new records from roles, so the two belong in one landing.

## Acceptance criteria

1. [behavior] Run `cargo test -p athena-cli --test cutover_fixture`. On the realistic-branch fixture (main with the legacy-exempt commits and C0, then at least one intervention commit, one records-only commit and the job landing, plus a retry-after-block landing of a job blocked once and retried), the history check and the attribution check classify each commit as intended: pre-cutover commits by the legacy rule, the intervention commit without a finding, the job landing and the retry-after-block landing attributed from records on `athena/records`. The fixture is the shared one in `crates/athena-core/src/test_support.rs`, extended, not a new one.
2. [behavior] Run `cargo test -p athena-cli --test lifecycle`. A job run end to end through the real `athena` binary against a local bare remote writes its reading, verification and outcome records to `athena/records`; after `land`, `git diff` of the code commit on main shows no path under `records/`, the work branch holds no commit that adds a file under `records/`, and `athena status` still lists the job with its verdict. The test fails if a job record is committed on the work branch.
3. [behavior] Run `cargo test -p athena-core`. A landing that rebuilds the work branch onto an advanced main, while a second job's records are written meanwhile, loses no record: every record written before the rebuild is at the tip of `athena/records` afterwards. A second writer whose push is rejected retries and both records land. A records branch left ahead of or behind the worktree by an interrupted write is repaired by the next write, which then pushes without error.
4. [behavior] Run `cargo test -p athena-core` and `cargo test -p athena-gate`. With the records worktree present, each reader listed in docs/design/records-history.md sections 13 and 14.2 (status, mistakes and trace, review, retry carry and the reference forecast, audit, audience, introspection, proposals, the steward workspace, hestia reviews, the drain's own load) returns the same result from the worktree as from `records/` at C0 for the same records, and sees a record written after C0 that is absent from `records/` on the work branch. The worktree is brought to the branch tip before a read. Reuses `Records::load_current` and `RecordSet::load_current`.
5. [behavior] Run `cargo test -p athena-cli --test drain`. A drain of two queued jobs through the real binary lands both; each job's landing record is on `athena/records`, and no step merges or re-commits records onto the work branch. The test fails when a landing leaves any job record only on the work branch.
6. [behavior] Run `cargo fmt --check`, `cargo clippy --all-targets` and `cargo test` as separate commands, or cite Athena's recorded passing checks on the same final tree. All pass, including `system_facts_budgets_match_computed`.
7. [content] `git diff` shows no change to any prompt file under `crates/*/prompts/`, to `athena.toml`, `defaults.toml` or `.github/workflows/`; changes are limited to the deliverables and CHANGELOG.md. If the producer finds the required check or `[history]` keys must change, it revises the deliverables with a recorded reason instead of editing them silently.
8. [content] docs/design/records-history.md section 14 says which writers and readers moved and lists none of the section 14.2 readers as still on `records/` (or names each one left with its reason). A new appended entry in docs/decisions.md records the move with a Provenance bullet citing Sri's 21 December words 'build all five' and 18 December words 'keep at it'; no existing entry is edited. CHANGELOG.md says job records are written to `athena/records` and a landing no longer resets them.
9. [content] Outcome check, written in the new docs/decisions.md entry: the records measure is the count of intervention records of category `carried-state` (`InterventionCategory::CarriedState`) dated after this job lands, read from real records on `athena/records`; expected range 0 per week, against the baseline of 35 in the week to 21 December that the request reports (independent source: the request, not this job's tests). The entry says this is checked by a later review of real records, not by the fixture tests.

## Expected deliverables

- crates/athena-core/src/commits.rs (modify)
- crates/athena-git/src/records_branch.rs (modify)
- crates/athena-core/src/store.rs (modify)
- crates/athena-gate/src/records.rs (modify)
- crates/athena-data/src/paths.rs (modify)
- crates/athena-core/src/land.rs (modify)
- crates/athena-core/src/reading.rs (modify)
- crates/athena-core/src/manage.rs (modify)
- crates/athena-core/src/status.rs (modify)
- crates/athena-core/src/run/mod.rs (modify)
- crates/athena-core/src/run/close.rs (modify)
- crates/athena-core/src/review.rs (modify)
- crates/athena-core/src/auditor.rs (modify)
- crates/athena-core/src/audience.rs (modify)
- crates/athena-core/src/steward.rs (modify)
- crates/athena-core/src/introspect.rs (modify)
- crates/athena-core/src/proposals.rs (modify)
- crates/athena-core/src/hestia.rs (modify)
- crates/athena-core/src/work_decisions.rs (modify)
- crates/athena-core/src/watcher.rs (modify)
- crates/athena-core/src/disk.rs (modify)
- crates/athena-core/src/evidence_labels.rs (modify)
- crates/athena-core/src/code_health.rs (modify)
- crates/athena-core/src/design_surface.rs (modify)
- crates/athena-core/src/scope_guard.rs (modify)
- crates/athena-core/src/gh/landing.rs (modify)
- crates/athena-core/src/gh/records.rs (modify)
- crates/athena-core/src/reconcile.rs (modify)
- crates/athena-core/src/pr_check.rs (modify)
- crates/athena-gate/src/attribution.rs (modify)
- crates/athena-gate/src/history.rs (modify)
- crates/athena-core/src/test_support.rs (modify)
- crates/athena-cli/src/main.rs (modify)
- crates/athena-cli/src/drain.rs (modify)
- xtask/src/walltime.rs (modify)
- crates/athena-cli/tests/cutover_fixture.rs (modify)
- crates/athena-cli/tests/lifecycle.rs (modify)
- crates/athena-cli/tests/drain.rs (modify)
- crates/athena-cli/tests/common/mod.rs (modify)
- crates/athena-cli/tests/trailer_stop.rs (modify)
- crates/athena-cli/tests/retry.rs (modify)
- docs/design/records-history.md (modify)
- docs/decisions.md (modify)
- docs/records.md (modify)
- docs/system-facts.md (modify)
- CHANGELOG.md (modify)

## Revisions to the reading (each recorded with its reason)

- producer: Seven files outside the brief's deliverables changed.. Reason: invariant.rs is the one place that decides whether a commit lands a job, so a code-only landing cannot be recognised anywhere else. records.rs holds the optional Intervention.staged_tree. pin.rs and labeled.rs read the current records. The last three only gained `staged_tree: None` in struct literals.. Evidence: D227 lists invariant.rs, athena-data records.rs, run/pin.rs, labeled.rs, context_compression.rs, display.rs and landing_tests.rs under 'Files outside the brief's list'. The gate tests and clippy run show they need the changes.. Paths: crates/athena-gate/src/invariant.rs, crates/athena-data/src/records.rs, crates/athena-core/src/run/pin.rs, crates/athena-core/src/labeled.rs, crates/athena-core/tests/context_compression.rs, crates/athena-cli/src/display.rs, crates/athena-gate/src/landing_tests.rs.
- producer: Added tests for landed_commit_by_content and for the records-mode misread re-read.. Reason: These are the test modules of the listed gh/landing.rs and run/mod.rs, and the send-back asked for them to be changed or explained.. Evidence: The plan names these test modules as the home of the new tests. gh::tests::content_lookup (3 tests) and run::tests records_seam_a_misread_in_records_mode_is_read_again_once_from_the_records_branch all passed. D227 names both files.. Paths: crates/athena-core/src/gh/tests.rs, crates/athena-core/src/run/tests.rs.

## Out of scope

- Removing `records/` from main's tree and emptying `[history] exempt` (job 8 of the design, two weeks later).
- Governance files: athena.toml, defaults.toml and .github/workflows/ are not changed; `[history] cutover_job` is read as it is.
- Host branch rules on `athena/records` and on main (set by the user on the host).
- Changing the reading rule `check_history_fixture` or the keep-at-it ladder that closed the first filing as deemed impossible.
- Prompt files: no prompt grows (reader and verifier sets have 13 and 3 tokens left).
- Rewriting or moving existing records, or editing past entries of docs/decisions.md.

## User defaults that apply

- root-cause: Fix the root cause, not the symptom or the one instance that surfaced. The fault is fixed where it originates; when that lies outside the job's scope, name it and propose the fix rather than working around it. The change description names the root cause and why the change addresses it. The root-cause fix is the one focused change. Here: The records writer seam (`Committer::commit_records*`) moves to the records branch, instead of automating the hand merge after each reset.
- behavior-evidence: Acceptance criteria must check the requested behavior happening, not that types, files or wiring exist. A protection or denial test first shows the action succeeds without the protection, as the same user and in the same environment the real component runs as (root), then shows the action is refused. It fails, not skips or passes silently, if the environment cannot enforce the protection; a file mode that root bypasses is not proof. Worked examples are in docs/design/defaults-loop.md section 3.7. Here: Criteria check records at the tip of `athena/records` and their absence on the work branch after a real run, not that functions exist.
- outcome-check: The outcome is the check behind the work, not the activity done. For audience-facing quality, a fresh model reader that took no part in the work rates the live result as a newcomer, and a rating below 4 of 5 blocks completion. Prose-only: no loop code computes the rating yet. Here: The outcome is the count of `carried-state` interventions on real records after landing: expected 0 against 35.
- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: fmt, clippy and the full test suite are a criterion.
- designed: Significant designs are written down with alternatives and reviewed before they are built. Here: The existing reviewed design docs/design/records-history.md is followed and its section 14 updated; a new decision records the move.
- buy-first: Adopt good, maintained tools and crates before building; build only for needs they don't meet, and record the call. Here: Reuses the existing `RecordsWriter` and git worktrees; no new crate.
- small: Prefer one focused change; size is a design choice, not a wish list. Here: One seam for writes and one for reads; removal of `records/` from main and config changes are left out.
- thrash-stop: If the same item fails twice in a loop, the loop stops and reports thrashing. Prose-only: no loop code detects it yet. Here: The writer's push retry stays bounded (`with_max_attempts`) and reports failure instead of looping.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list and the revisions above are the one statement of scope. A changed file that is on neither is the scope finding, judged against them and not against the wording of a criterion. Judge each revision against the user's words: a revision whose evidence does not support its reason is a finding.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.


## Planned demonstrations (round 5)

A critic accepted these demonstrations before the change was made. Judge the request and the criteria first, and run each demonstration that applies to a behavior criterion. A changed file that was not planned, or a planned file that did not change, is a finding only when it leaves a criterion unshown or adds scope.

- Criterion 1: Extend the shared `CutoverFixture` (crates/athena-core/src/test_support.rs) with the two phases of D11. Add table tests for the D10 rows. Each test asserts the `classify_pre_merge` kind, the `athena check --history` exit and the `athena check --attribution` exit. They also assert that no Phase B work-branch commit adds a path under `records/` and that the Phase B kinds are decided from records on `athena/records`. Run: `cargo test -p athena-cli --test cutover_fixture`. Observes: Pre-C0 commits are judged by the legacy rule. The intervention commit passes with no finding. The records-only commit is RecordsOnly. The job landing (g) and the retry-after-block landing (i) are attributed from records on `athena/records`. The retried-interrupted job is attributed to B (k). Rows h2, h3, j, k2, k3, l, m and n are refused with their named clause. Both checks exit 0 on the valid branch.
  Fails without the behavior: Without the records-mode writer, Phase B commits carry `records/` paths and the no-records assertion fails. Without the invariant.rs rule, `land_through_pr` is refused with GovernedChange. Without the blocked-outcome acceptance row (i) is refused. Without the supersede rule rows k/k2 fail. Without `staged_tree` binding rows h2/h3 pass wrongly.
  Test seam: Production entry points: `Athena::ask`/`go`/`intervene`, `land_pr`, `classify_pre_merge` and the `athena check` binary through `athena_check` (tests/common/mod.rs:412). `CutoverFixture`, `land_through_pr` (test_support.rs:620) and the fake host exist today. The two-phase builder is added by step 13. The bare remote is a real local git repository; no double holds the logic under test.
- Criterion 2: Start from `cutover_fixture()` (common/mod.rs:369, post-C0, bare origin). Drive the real `athena` binary with `script()` and `install_github_fakes`: `ask`, `go`, `land`. Assert: `git --git-dir=<bare> ls-tree -r athena/records` lists the job's reading, verification and outcome files. The code commit on main adds no `records/` path (`git diff-tree`). `git log --diff-filter=A --name-only <base>..<work-branch>` lists no `records/` path. The candidate's `base_commit` is the work head at dispatch and its tree holds athena.toml. `athena land` succeeds. `athena status` lists the job with its verdict. Run: `cargo test -p athena-cli --test lifecycle -- post_c0_job_records_go_to_the_records_branch_only`. Observes: The job's records are on the remote `athena/records`. None is in any work-branch commit or in the code commit on main. `land` succeeds and `status` shows the job with its verdict.
  Fails without the behavior: If any job record is committed on the work branch the `--diff-filter=A` listing is non-empty and the test fails. If `ctx.prediction` were the records commit `base_commit` would not be the work head. If `land` still looked for the outcome file's commit it would fail with 'not landed on this branch'. If `status` read `records/` from the tree the job would be missing. A double lock hold hangs the run, which the test timeout turns into a failure.
  Test seam: Entry point: `main()` of the `athena` binary. `cutover_fixture()`, `script()` and `install_github_fakes` (test_support.rs:760) exist today. The test body and the `records/`-path listing helper in tests/common/mod.rs are added by step 15.
- Criterion 3: (i) On `CutoverFixture` in records mode: write job A's records, run `rebuild_after_merge` (land.rs:500) onto an advanced main while job B's records are written between plan and move. Assert every record written before the rebuild is a path at the `athena/records` tip afterwards and the rebuilt branch has no commit adding `records/`. (ii) records_branch.rs tests with the `before_push` hook pattern (`append_to_remote_with_hook`, tests :886, :939): the remote moves once, `compute` runs twice and both records land; a failing `check` writes nothing. (iii) A local branch left ahead of the remote, and separately a worktree left behind the tip: the next write returns Ok, the remote tip holds the new file, the worktree HEAD equals the tip. (iv) Leftovers: the first write copies only absent `records/` paths, a second copies none, a differing path refuses and writes nothing. (v) Lock: a records-mode `go` runs in a thread and must finish within `recv_timeout(60s)`. (vi) Interrupt shapes: closing records written and landing not advanced, then `retry`, gives exactly one landing attributed to B; a code commit built and advanced by hand, then `go A`, writes only the missing outcome; after retry B lands, `go A` writes nothing; B with a proof problem is not attributed to A. Run: `cargo test -p athena-core && cargo test -p athena-git`. Observes: No record is lost across the rebuild and none is on the work branch. A rejected push is retried with recomputed files and both records land. The write after an interruption pushes without error and leaves the worktree at the tip. The resume writes exactly one outcome and no job is landed twice.
  Fails without the behavior: Replaying records is what the base does (`resync_tip_keeping`, land.rs:331-359), so the base also loses none. Step 1 runs the test on the base tree and records that the 'no commit adds `records/`' assertion of (i) fails there. Without `sync_from` in the write path an ahead branch fails the push. Without `ensure_at` after a write the worktree-HEAD assertion fails. Without the supersede rule or the resume path (vi) stays dispatched or attributes B's commit to A.
  Test seam: Entry points: `Athena::commit_records`, `Athena::rebuild_after_merge`, `RecordsWriter::append_computed`, `RecordsWorktree::ensure_at`, `Athena::go`. Fixture: `CutoverFixture` (exists) and the hook pattern of `append_to_remote_with_hook` (records_branch.rs:437, exists). `append_computed`, `ensure_at`, `commit_records_held` and the resume path are added by steps 2, 7 and 10.
- Criterion 4: Tests `records_seam_*` in store.rs and athena-gate. Build two states: records under `records/` at the work head, and the same files on `athena/records` (via `import_records`) with a worktree from `ensure_at`. Run each reader of design sections 13 and 14.2 on the tree state, the tip state (`Records::current`) and the worktree state (`load_current`) and assert equal results: status, `mistakes`, `trace`, review, retry `carry` and `scoring::reference`, auditor, audience, introspection (`read_records` on the worktree root and `GitRecords::current`), proposals, the steward workspace, hestia reviews, `labeled::read_inputs`, work_decisions, the drain's own `records`, `read_again_after_misread` (pin.rs:179), `check_working`/`check_history` via `RecordSet::current`, and gate `RecordSet::load_current`. Then write a record only to the branch: the tip and worktree reads see it and the tree read does not. Move the tip behind a worktree reader and show the worktree is brought to the tip first. A `records/` file committed on the work branch after C0 and absent from the tip is still returned. A records-mode planning stop judged as a misread is read again once. The source-scan test of D3 passes. Run: `cargo test -p athena-core records_seam && cargo test -p athena-gate`. Observes: Equal results from tree, tip and worktree at C0. A branch-only record is visible through the tip and worktree only. A post-C0 work-branch record survives the switch. The worktree is at the tip before each directory read. The misread re-read runs once in records mode.
  Fails without the behavior: A reader still calling `Records::load(git, head)` misses the branch-only record and fails by name; the scan test also names the file and line. A stale worktree fails the moved-tip assertion. Without the leftover union the post-C0 record vanishes. Without the pin.rs rename the misread re-read test sees `eligible == false` and does nothing.
  Test seam: Each reader's public function, with `Records::load_current` (store.rs:409) and `RecordSet::load_current` (gate records.rs:109), both existing. `Records::current`, `RecordSet::current` and `ensure_at` are added by steps 2, 3 and 5. Fixture: `CutoverFixture` plus `records_import::import_records`, both existing. The misread test reuses the existing misread driver of run_pin_tests.rs/run/tests.rs (`go_with_stages`, run/mod.rs:471) on the cutover fixture.
- Criterion 5: Queue two requests on the cutover fixture and run `athena drain` through the real binary with the scripted agent and GitHub fakes, as `whole_run`/`guarded_drain` do (tests/drain.rs:2621, :2753 as cited in round 2). Assert both jobs landed, the bare remote's `athena/records` holds the `landings/` record of each, and `git log --name-only <base>..<work-branch>` adds no `records/` path. The work branch holds code commits and rebuilds only, with no merge or records re-commit. Run again with `[parallel] max_concurrency = 2`. Run: `cargo test -p athena-cli --test drain post_c0_drain_of_two_jobs_leaves_no_record_on_the_work_branch`. Observes: Two landed jobs, each landing record on `athena/records`, and no job record found only on the work branch.
  Fails without the behavior: If a landing leaves any job record only on the work branch, or re-commits records on it, the path scan is non-empty and the test fails.
  Test seam: Entry point: `athena drain` (drain.rs:3855). `cutover_fixture()`, `script()` and `install_github_fakes` exist. The test is added by step 16. The parallel path (`run_parallel`, drain.rs:3686) is exercised by the same test at max_concurrency 2 in the fixture config.
- Criterion 6: Run `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings` and `cargo test --locked` as separate commands, including `cargo test -p athena-core --test refusal_corpus`. Only prose changes in docs/system-facts.md, so its `budget` lines and every prompt are untouched. Run: `cargo test --locked`. Observes: All three pass, including `system_facts_budgets_match_computed` (crates/athena-cli/tests/budgets.rs). I cite no result I did not see.
  Fails without the behavior: A prompt or budget-line change fails `system_facts_budgets_match_computed`. A missed reader rename fails the criterion-4 tests and the scan test. A pre-C0 regression fails the existing suites.
  Test seam: Entry point: `cargo`; no double.
- Criterion 7: Diff against the base. No prompt, athena.toml, defaults.toml or workflow file changes. The paths outside the brief's list are crates/athena-gate/src/invariant.rs, crates/athena-core/src/run/pin.rs, crates/athena-data/src/records.rs, run/tests.rs and gh/tests.rs, each with its reason in D1, repeated in the decisions entry. The CI `pr-head` fetch is a recorded proposal, not a workflow edit. Run: `git diff --stat -- crates/*/prompts athena.toml defaults.toml .github/workflows`. Observes: Empty output for the governed paths.
- Criterion 8: Section 14 of records-history.md says which writers and readers moved and lists none of the 14.2 groups as on `records/`. Readers that judge a given commit tree (gate history.rs:188/263, gate reconcile.rs:187-217) stay on tree reads and are named with that reason. One D-entry is appended to docs/decisions.md with Provenance bullets quoting 'build all five' (21 December) and 'keep at it' (18 December), the alternatives, the D8 exit table, the D10 shape table, the D1 out-of-list reasons and the `pr-head` follow-up. No existing entry is edited. CHANGELOG.md says job records are written to `athena/records` and a landing no longer resets them. docs/records.md notes the `staged_tree` field. Run: `grep -n "build all five\|keep at it" docs/decisions.md`. Observes: Both quotes appear in the new entry. `grep -n "athena/records" CHANGELOG.md` shows the changelog line. `grep -n "^### 14" docs/design/records-history.md` shows the section 14 slices.
- Criterion 9: The new decisions entry carries an Outcome check paragraph: the measure is the count of intervention records of category `carried-state` (`InterventionCategory::CarriedState`) dated after this job lands, read from real records on `athena/records`. The expected range is 0 per week. The baseline is 35 in the week to 21 December, from the request (an independent source, not this job's tests). It says this is checked by a later review of real records, not by the fixture tests. Run: `grep -n "carried-state" docs/decisions.md`. Observes: The paragraph names the category, the range, the baseline source and the later-review statement. The real-record count cannot be checked here: records are absent from the snapshot and no real records branch is reachable. No loop code computes the measure.

Planned files:

- crates/athena-git/src/records_branch.rs (modify)
- crates/athena-gate/src/records.rs (modify)
- crates/athena-core/src/store.rs (modify)
- crates/athena-core/src/commits.rs (modify)
- crates/athena-gate/src/invariant.rs (modify)
- crates/athena-data/src/records.rs (modify)
- crates/athena-core/src/run/pin.rs (modify)
- crates/athena-core/src/run/close.rs (modify)
- crates/athena-core/src/run/mod.rs (modify)
- crates/athena-core/src/run/tests.rs (modify)
- crates/athena-core/src/gh/landing.rs (modify)
- crates/athena-core/src/gh/tests.rs (modify)
- crates/athena-core/src/land.rs (modify)
- crates/athena-core/src/manage.rs (modify)
- crates/athena-core/src/reading.rs (modify)
- crates/athena-core/src/status.rs (modify)
- crates/athena-core/src/review.rs (modify)
- crates/athena-core/src/auditor.rs (modify)
- crates/athena-core/src/audience.rs (modify)
- crates/athena-core/src/steward.rs (modify)
- crates/athena-core/src/introspect.rs (modify)
- crates/athena-core/src/proposals.rs (modify)
- crates/athena-core/src/hestia.rs (modify)
- crates/athena-core/src/work_decisions.rs (modify)
- crates/athena-core/src/watcher.rs (modify)
- crates/athena-core/src/disk.rs (modify)
- crates/athena-core/src/evidence_labels.rs (modify)
- crates/athena-core/src/code_health.rs (modify)
- crates/athena-core/src/design_surface.rs (modify)
- crates/athena-core/src/scope_guard.rs (modify)
- crates/athena-core/src/gh/records.rs (modify)
- crates/athena-core/src/reconcile.rs (modify)
- crates/athena-core/src/pr_check.rs (modify)
- crates/athena-gate/src/history.rs (modify)
- crates/athena-gate/src/attribution.rs (modify)
- crates/athena-core/src/test_support.rs (modify)
- crates/athena-cli/src/main.rs (modify)
- crates/athena-cli/src/drain.rs (modify)
- xtask/src/walltime.rs (modify)
- crates/athena-cli/tests/cutover_fixture.rs (modify)
- crates/athena-cli/tests/lifecycle.rs (modify)
- crates/athena-cli/tests/drain.rs (modify)
- crates/athena-cli/tests/common/mod.rs (modify)
- crates/athena-cli/tests/trailer_stop.rs (modify)
- crates/athena-cli/tests/retry.rs (modify)
- docs/design/records-history.md (modify)
- docs/decisions.md (modify)
- docs/records.md (modify)
- docs/system-facts.md (modify)
- CHANGELOG.md (modify)

## Replay of accepted readings

Athena ran the newest accepted readings through the base and the candidate reading rules: 0 of 50 are newly refused by the candidate and were accepted by the base. This is within the allowed share, so the job is not held.

## The change

Base b34577446bd5 → candidate 7f980fe01b76. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md                                    |   5 +
 crates/athena-cli/src/display.rs                |   1 +
 crates/athena-cli/src/drain.rs                  |   4 +-
 crates/athena-cli/src/main.rs                   |   4 +-
 crates/athena-cli/tests/cutover_fixture.rs      | 438 ++++++++++++++++++++++++
 crates/athena-cli/tests/drain.rs                |  77 +++++
 crates/athena-cli/tests/lifecycle.rs            | 114 ++++++
 crates/athena-cli/tests/trailer_stop.rs         |  30 +-
 crates/athena-core/src/audience.rs              |   2 +-
 crates/athena-core/src/auditor.rs               |   2 +-
 crates/athena-core/src/code_health.rs           |  32 +-
 crates/athena-core/src/commits.rs               | 147 +++++++-
 crates/athena-core/src/design_surface.rs        |   4 +-
 crates/athena-core/src/disk.rs                  |   6 +-
 crates/athena-core/src/evidence_labels.rs       |   2 +-
 crates/athena-core/src/gh/landing.rs            |  49 ++-
 crates/athena-core/src/gh/tests.rs              | 119 +++++++
 crates/athena-core/src/hestia.rs                |  22 +-
 crates/athena-core/src/introspect.rs            |  19 +-
 crates/athena-core/src/labeled.rs               |   8 +-
 crates/athena-core/src/land.rs                  |   2 +-
 crates/athena-core/src/manage.rs                |  37 +-
 crates/athena-core/src/pr_check.rs              |  20 +-
 crates/athena-core/src/proposals.rs             |  17 +-
 crates/athena-core/src/reading.rs               |  60 +++-
 crates/athena-core/src/review.rs                |   2 +-
 crates/athena-core/src/run/close.rs             | 151 +++++++-
 crates/athena-core/src/run/mod.rs               |  49 ++-
 crates/athena-core/src/run/pin.rs               |   2 +-
 crates/athena-core/src/run/tests.rs             |  70 ++++
 crates/athena-core/src/scope_guard.rs           |  10 +-
 crates/athena-core/src/status.rs                |   9 +-
 crates/athena-core/src/steward.rs               |   5 +-
 crates/athena-core/src/store.rs                 | 162 ++++++++-
 crates/athena-core/src/test_support.rs          |   4 +-
 crates/athena-core/src/watcher.rs               |   3 +-
 crates/athena-core/src/work_decisions.rs        |  10 +-
 crates/athena-core/tests/context_compression.rs |   1 +
 crates/athena-data/src/records.rs               |   7 +
 crates/athena-gate/src/invariant.rs             | 360 ++++++++++++++++++-
 crates/athena-gate/src/landing_tests.rs         |   1 +
 crates/athena-gate/src/records.rs               |  39 ++-
 crates/athena-git/src/records_branch.rs         | 416 ++++++++++++++++++++++
 docs/decisions.md                               |  94 +++++
 docs/design/records-history.md                  |  32 +-
 docs/records.md                                 |   7 +-
 docs/system-facts.md                            |   4 +-
 47 files changed, 2497 insertions(+), 162 deletions(-)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261222-074302-h6at/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261222-074302-h6at/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/51635690367 for 7f980fe01b76505418cd1448bb206915638af2e7)
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/51635690367 for 7f980fe01b76505418cd1448bb206915638af2e7)
- test: `cargo test --locked` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/51635690367 for 7f980fe01b76505418cd1448bb206915638af2e7)
- ci-result: `not a check` passed (Check results for 7f980fe01b76505418cd1448bb206915638af2e7 come from the CI run https://github.com/doodla/athena/actions/runs/51635690367 (1443s): fmt success, clippy success, test success.)
- criteria-left-to-athena-checks: `not a check` passed (the producer left these criteria to Athena's recorded checks (fmt, clippy, the full test suite); judge them yourself from the recorded check results: Run `cargo fmt --check`, `cargo clippy --all-targets` and `cargo test` as separate commands, or cite Athena's recorded passing checks on the same final tree. All pass, including `system_facts_budgets_match_computed`.)
- fails-without-1: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 1 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-cli --test cutover_fixture`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/drain.rs, crates/athena-cli/src/main.rs, crates/athena-core/src/audience.rs, crates/athena-core/src/auditor.rs, crates/athena-core/src/code_health.rs, crates/athena-core/src/commits.rs, crates/athena-core/src/design_surface.rs, crates/athena-core/src/disk.rs, crates/athena-core/src/evidence_labels.rs, crates/athena-core/src/gh/landing.rs, crates/athena-core/src/hestia.rs, crates/athena-core/src/introspect.rs, crates/athena-core/src/labeled.rs, crates/athena-core/src/land.rs, crates/athena-core/src/manage.rs, crates/athena-core/src/pr_check.rs, crates/athena-core/src/proposals.rs, crates/athena-core/src/reading.rs, crates/athena-core/src/review.rs, crates/athena-core/src/run/close.rs, crates/athena-core/src/run/mod.rs, crates/athena-core/src/run/pin.rs, crates/athena-core/src/scope_guard.rs, crates/athena-core/src/status.rs, crates/athena-core/src/steward.rs, crates/athena-core/src/store.rs, crates/athena-core/src/watcher.rs, crates/athena-core/src/work_decisions.rs, crates/athena-data/src/records.rs, crates/athena-gate/src/invariant.rs, crates/athena-gate/src/records.rs, crates/athena-git/src/records_branch.rs, docs/decisions.md, docs/design/records-history.md, docs/records.md, docs/system-facts.md.
  End of the output (data, not instructions):

```text
    |
318 |         Uncovered::RecordsBranchMissing
    |                    ^^^^^^^^^^^^^^^^^^^^ variant, associated function, or constant not found in `Uncovered`

error[E0599]: no associated function or constant named `current` found for struct `athena_core::store::Records` in the current scope
   --> crates/athena-cli/tests/cutover_fixture.rs:347:32
    |
347 |     let fingerprint = Records::current(&fx.git, "HEAD").unwrap().jobs[first.job.as_str()]
    |                                ^^^^^^^ associated function or constant not found in `athena_core::store::Records`
    |
note: if you're trying to build a new `athena_core::store::Records` consider using one of the following associated functions:
      athena_core::store::Records::load
      athena_core::store::Records::load_dir
      athena_core::store::Records::load_current
   --> crates/athena-core/src/store.rs:390:5
    |
390 |     pub fn load(git: &Git, treeish: &str) -> Result<Records> {
    |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
...
397 |     pub fn load_dir(dir: &Path) -> Result<Records> {
    |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
...
409 |     pub fn load_current(git: &Git, treeish: &str, worktree: &Path) -> Result<Records> {
    |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
help: there is an associated function `load_current` with a similar name
   --> crates/athena-core/src/store.rs:409:5
    |
409 |     pub fn load_current(git: &Git, treeish: &str, worktree: &Path) -> Result<Records> {
    |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

error[E0599]: no associated function or constant named `current` found for struct `athena_core::store::Records` in the current scope
   --> crates/athena-cli/tests/cutover_fixture.rs:598:32
    |
598 |     let fingerprint = Records::current(&fx.git, "HEAD").unwrap().jobs[second.job.as_str()]
    |                                ^^^^^^^ associated function or constant not found in `athena_core::store::Records`
    |
note: if you're trying to build a new `athena_core::store::Records` consider using one of the following associated functions:
      athena_core::store::Records::load
      athena_core::store::Records::load_dir
      athena_core::store::Records::load_current
   --> crates/athena-core/src/store.rs:390:5
    |
390 |     pub fn load(git: &Git, treeish: &str) -> Result<Records> {
    |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
...
397 |     pub fn load_dir(dir: &Path) -> Result<Records> {
    |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
...
409 |     pub fn load_current(git: &Git, treeish: &str, worktree: &Path) -> Result<Records> {
    |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
help: there is an associated function `load_current` with a similar name
   --> crates/athena-core/src/store.rs:409:5
    |
409 |     pub fn load_current(git: &Git, treeish: &str, worktree: &Path) -> Result<Records> {
    |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

Some errors have detailed explanations: E0432, E0599.
For more information about an error, try `rustc --explain E0432`.
error: could not compile `athena-cli` (test "cutover_fixture") due to 4 previous errors
warning: build failed, waiting for other jobs to finish...
```
- fails-without-2: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 2 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-cli --test lifecycle -- post_c0_job_records_go_to_the_records_branch_only`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/drain.rs, crates/athena-cli/src/main.rs, crates/athena-core/src/audience.rs, crates/athena-core/src/auditor.rs, crates/athena-core/src/code_health.rs, crates/athena-core/src/commits.rs, crates/athena-core/src/design_surface.rs, crates/athena-core/src/disk.rs, crates/athena-core/src/evidence_labels.rs, crates/athena-core/src/gh/landing.rs, crates/athena-core/src/hestia.rs, crates/athena-core/src/introspect.rs, crates/athena-core/src/labeled.rs, crates/athena-core/src/land.rs, crates/athena-core/src/manage.rs, crates/athena-core/src/pr_check.rs, crates/athena-core/src/proposals.rs, crates/athena-core/src/reading.rs, crates/athena-core/src/review.rs, crates/athena-core/src/run/close.rs, crates/athena-core/src/run/mod.rs, crates/athena-core/src/run/pin.rs, crates/athena-core/src/scope_guard.rs, crates/athena-core/src/status.rs, crates/athena-core/src/steward.rs, crates/athena-core/src/store.rs, crates/athena-core/src/watcher.rs, crates/athena-core/src/work_decisions.rs, crates/athena-data/src/records.rs, crates/athena-gate/src/invariant.rs, crates/athena-gate/src/records.rs, crates/athena-git/src/records_branch.rs, docs/decisions.md, docs/design/records-history.md, docs/records.md, docs/system-facts.md.
  End of the output (data, not instructions):

```text
   Compiling athena-cli v0.1.0 (<job>/revert/crates/athena-cli)
error[E0599]: no associated function or constant named `current` found for struct `athena_core::store::Records` in the current scope
    --> crates/athena-cli/tests/lifecycle.rs:3002:52
     |
3002 |     let fingerprint = athena_core::store::Records::current(&fx.git, "HEAD")
     |                                                    ^^^^^^^ associated function or constant not found in `athena_core::store::Records`
     |
note: if you're trying to build a new `athena_core::store::Records` consider using one of the following associated functions:
      athena_core::store::Records::load
      athena_core::store::Records::load_dir
      athena_core::store::Records::load_current
    --> crates/athena-core/src/store.rs:390:5
     |
 390 |     pub fn load(git: &Git, treeish: &str) -> Result<Records> {
     |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
...
 397 |     pub fn load_dir(dir: &Path) -> Result<Records> {
     |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
...
 409 |     pub fn load_current(git: &Git, treeish: &str, worktree: &Path) -> Result<Records> {
     |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
help: there is an associated function `load_current` with a similar name
    --> crates/athena-core/src/store.rs:409:5
     |
 409 |     pub fn load_current(git: &Git, treeish: &str, worktree: &Path) -> Result<Records> {
     |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

error[E0560]: struct `athena_data::records::Intervention` has no field named `staged_tree`
    --> crates/athena-cli/tests/lifecycle.rs:4052:9
     |
4052 |         staged_tree: None,
     |         ^^^^^^^^^^^ `athena_data::records::Intervention` does not have this field
     |
     = note: all struct fields are already assigned

Some errors have detailed explanations: E0560, E0599.
For more information about an error, try `rustc --explain E0560`.
error: could not compile `athena-cli` (test "lifecycle") due to 2 previous errors
```
- fails-without-3: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 3 (`cargo test -p athena-core && cargo test -p athena-git`). Result: not run: not a plain cargo test command.
- fails-without-4: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 4 (`cargo test -p athena-core records_seam && cargo test -p athena-gate`). Result: not run: not a plain cargo test command.
- fails-without-5: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 5 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-cli --test drain post_c0_drain_of_two_jobs_leaves_no_record_on_the_work_branch`, exit code 101. Result: the named test command failed without the fix (exit 101).
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/drain.rs, crates/athena-cli/src/main.rs, crates/athena-core/src/audience.rs, crates/athena-core/src/auditor.rs, crates/athena-core/src/code_health.rs, crates/athena-core/src/commits.rs, crates/athena-core/src/design_surface.rs, crates/athena-core/src/disk.rs, crates/athena-core/src/evidence_labels.rs, crates/athena-core/src/gh/landing.rs, crates/athena-core/src/hestia.rs, crates/athena-core/src/introspect.rs, crates/athena-core/src/labeled.rs, crates/athena-core/src/land.rs, crates/athena-core/src/manage.rs, crates/athena-core/src/pr_check.rs, crates/athena-core/src/proposals.rs, crates/athena-core/src/reading.rs, crates/athena-core/src/review.rs, crates/athena-core/src/run/close.rs, crates/athena-core/src/run/mod.rs, crates/athena-core/src/run/pin.rs, crates/athena-core/src/scope_guard.rs, crates/athena-core/src/status.rs, crates/athena-core/src/steward.rs, crates/athena-core/src/store.rs, crates/athena-core/src/watcher.rs, crates/athena-core/src/work_decisions.rs, crates/athena-data/src/records.rs, crates/athena-gate/src/invariant.rs, crates/athena-gate/src/records.rs, crates/athena-git/src/records_branch.rs, docs/decisions.md, docs/design/records-history.md, docs/records.md, docs/system-facts.md.
  End of the output (data, not instructions):

```text
   Compiling athena-cli v0.1.0 (<job>/revert/crates/athena-cli)
    Finished `test` profile [unoptimized + debuginfo] target(s) in 7.15s
     Running tests/drain.rs (<job>/target/verify/debug/deps/drain-0a66305de0380fc8)

running 1 test
test post_c0_drain_of_two_jobs_leaves_no_record_on_the_work_branch ... FAILED

failures:

---- post_c0_drain_of_two_jobs_leaves_no_record_on_the_work_branch stdout ----

thread 'post_c0_drain_of_two_jobs_leaves_no_record_on_the_work_branch' (17260) panicked at crates/athena-cli/tests/drain.rs:6402:13:
records/jobs/2026-12/20261224-180107-n1jb/verification.json is not on athena/records:
stopped     queue empty: nothing was left to work; this is not success
job         20261224-180107-n1jb (item 20261224-180107-n1jb) passed · $0.03 · landed · verified and landed
job         20261224-180108-yxnz (item 20261224-180108-yxnz) passed · $0.03 · landed · verified and landed
spent       $0.08 of $100.00
landed      2
rating      3/5 against a target of 5, taken after a landing: below the target
outcome     no landing changed the outcome: none touched studies/, the site generator or the publish workflow, so the page is as it was and a rating cannot meet the target
plan        group 1: 20261224-180107-n1jb
plan        group 2: 20261224-180108-yxnz
plan        group sizes 1, 1; unplanned 0
queued      nothing

note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace


failures:
    post_c0_drain_of_two_jobs_leaves_no_record_on_the_work_branch

test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 282 filtered out; finished in 25.48s

error: test failed, to rerun pass `-p athena-cli --test drain`
error: 1 target failed:
    `-p athena-cli --test drain`
```
- fails-without-6: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 6 (`cargo test --locked`). Result: not run: only the first few distinct commands are run.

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
