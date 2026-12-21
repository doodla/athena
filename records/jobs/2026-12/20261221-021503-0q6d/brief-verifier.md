# Job 20261221-021503-0q6d: verify "Update behind-base green PRs in the end sweep so they merge"

## Request (verbatim)

> try again on 20261219-085152-gm3f

## Reading (accepted by the user)

Retry of job 20261219-085152-gm3f (dispatched, never verified, no candidate, no findings): keeps the reading of 20261218-225320-4p14. A verified job's green PR behind its base is never updated, so no drain sweep can merge it. Add the update step to the sweep/land path and test it on the recorded shape.

Assumptions:
- Goal and audience: the person running Athena drains wants verified jobs with green PRs merged by the end sweep even when main moved ahead; the verifier judges this by tests.
- Job 20261219-085152-gm3f had no candidate and no findings, so nothing is kept or dropped. Its scope is reused unchanged: the 8 deliverables below, and its out_of_scope list. Earlier landed work from jobs 20261216-121029-kr5f, 20261217-162035-bhbx and 20261218-085718-q11n is left as landed.
- Code survey: read crates/athena-cli/src/drain.rs (Drain::land at ~2239, sweep_blocked at ~2310, sweep_unmerged at ~2355, the Lander trait at ~4321), crates/athena-cli/tests/drain.rs (Fixture and SweepLander style) and crates/athena-core/src/gh/landing.rs and gh/tests.rs. A grep for update-branch or update_branch under crates/ finds nothing, so no update path exists today. The entry point is the drain run; the end sweep runs after the loop and lands each listed job, but notes a PR behind base without updating it.
- Existing code: extend Drain::sweep_unmerged and Drain::land in crates/athena-cli/src/drain.rs and the landing function in crates/athena-core/src/gh/landing.rs; reuse the unmerged::Fixture in crates/athena-cli/tests/drain.rs.
- Environment: the update uses the GitHub update-branch call that landing already reaches through the gh runner. It needs write permission on the PR branch and needs no producer login. Tests use fakes and make no network calls.
- Assumption stated in the new decision: disk holds on later items do not block the end sweep, and the update happens before merge, so only the branch updates and the after-merge state is unchanged.
- No new refusal rule is added. The change gives the sweep the missing step, update the branch, instead of refusing work.

## Acceptance criteria

1. [behavior] A new unconditional test in crates/athena-cli/tests/drain.rs runs the real drain on the recorded shape (a verified job with a green PR behind main, later items held for low disk, using unmerged::Fixture and SweepLander style). It asserts the PR is updated and landed by the end sweep and the held items are still reported held. Run `cargo test -p athena-cli`; the test fails on the base code, where the PR is only noted.
2. [behavior] Tests show that when the update is refused or conflicts, the job is not landed, a note names the job id and the reason, the drain does not fail, and the next run lists it again. Run `cargo test -p athena-cli`.
3. [behavior] A test shows a job in `owing` is not landed without its re-check after the update, and a requested stop still blocks the sweep. Run `cargo test -p athena-cli`.
4. [behavior] A test in crates/athena-core/src/gh/tests.rs or crates/athena-core/src/gh/landing.rs shows the update step on a PR behind its base needs no producer login and issues only the update call. Run `cargo test -p athena-core`.
5. [content] CHANGELOG.md has a new entry naming the root cause: a green verified PR behind its base was never updated, so no sweep could merge it, whichever drain run it was. docs/decisions.md gets a new appended decision with a Provenance bullet that amends D207 and states the disk and after-merge assumption; no existing entry is edited. docs/decision-links.toml gets an amends link if the change touches a [[governs]] path.
6. [content] The doc comments on Drain::sweep_unmerged, Drain::land and the changed landing function describe the update step and match the code (check with `git diff`).
7. [behavior] Outcome-check: `cargo fmt --check`, `cargo clippy` and `cargo test` pass as recorded by Athena on the final tree (D115).

## Expected deliverables

- crates/athena-cli/src/drain.rs (modify)
- crates/athena-cli/tests/drain.rs (modify)
- crates/athena-core/src/gh/landing.rs (modify)
- crates/athena-core/src/gh/tests.rs (modify)
- CHANGELOG.md (modify)
- docs/decisions.md (modify)
- crates/athena-core/src/steward.rs (modify)
- docs/decision-links.toml (modify)

## Out of scope

- Treating a disk hold as Stop::Environment, or changing sweep_blocked's stop list
- Editing existing entries of docs/decisions.md or anything under records/
- Changing athena.toml, defaults.toml or .github/workflows
- Changing disk-hold thresholds or what counts as an environment reason
- Adding a new refusal rule
- Files changed by earlier candidates of jobs 20261216-121029-kr5f, 20261217-162035-bhbx and 20261218-085718-q11n: left as landed

## User defaults that apply

- outcome-check: The outcome is the check behind the work, not the activity done. For audience-facing quality, a fresh model reader that took no part in the work rates the live result as a newcomer, and a rating below 4 of 5 blocks completion. Prose-only: no loop code computes the rating yet. Here: Final criterion names fmt, clippy and test recorded on the final tree.
- root-cause: Fix the root cause, not the symptom or the one instance that surfaced. The fault is fixed where it originates; when that lies outside the job's scope, name it and propose the fix rather than working around it. The change description names the root cause and why the change addresses it. The root-cause fix is the one focused change. Here: The fix adds the missing update step in the sweep/land path, not a per-job workaround.
- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: New tests in athena-cli and athena-core cover the update step.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.


## Planned demonstrations (round 5)

A critic accepted these demonstrations before the change was made. Judge the request and the criteria first, and run each demonstration that applies to a behavior criterion. A changed file that was not planned, or a planned file that did not change, is a finding only when it leaves a criterion unshown or adds scope.

- Criterion 1: Four drain-level tests in `mod unmerged` (tests/drain.rs:12806) plus one real-git test, with the update phase chosen on purpose (decision 8). All four drain tests run the real `drain::drain` over real records and link files and fake only the host (SweepLander). Common set-up for (A) and (A1): `let fx = disk_fixture();` (tests/drain.rs:3395, min_free_gb 10); `let mut athena = fx.athena(numbered(scenario.script())); athena.state = athena.state.clone().with_free_space(simulated_free);` (as at tests/drain.rs:3920-3921); `Lines::default()` as ui; `work_everything()` limits; requests queued with queue_steward_request in age order. For A: `lander.script(&a, &[Waiting, Landed])`, `lander.moves_main_after(&a)`, `lander.fills_disk_after(&a, 3_000_000_000)`, `lander.allow_update(&a, &["src/a.rs"], &["src/other.rs"])`. (A) `a_behind_green_pull_request_is_updated_in_the_between_sweep_and_landed_by_the_end_sweep_while_later_items_stay_held`: queue A, B, C (the recorded three-item shape); one `drain::drain`. Derivation (drain.rs:2360-2375, 3819, 4004-4005, 4021-4022): wave 1 is A, whose own landing answers Waiting and then moves main and fills the disk; the between sweep before B's wave skips A (wave_from 0); B is held at dispatch; the between sweep before C's wave sweeps A (wave_from 1): Look::Once, update a (Moved), land_once a, which the fresh rule answers Waiting, A enters unwaited; C is held; the end sweep waits for A (unwaited, Look::Wait), update answers Current (not logged), the full `land` pops Landed. Assert: (a) `SweepLander::how_and_job(&lander.take())` equals `[land a, update a, land_once a, land a]`; (b) in `ui.all()`: position of `drain      sweep (between)` < position of `fake host: update <a>` < position of `drain      <a> its pull request's branch was updated onto main` < position of `drain      sweep (end)`, and exactly one `fake host: update` line (helper `position`, tests/drain.rs:3408); (c) report.landed == 1 and A's job line landing == `landed`; (d) the B and C job lines have outcome `environment: low disk`, report.stop == Stop::QueueEmpty, and display::drain(&report) contains `environment: low disk`, `3.0 GB` and `10.0 GB`; (e) every call's producer-run count equals the first call's (no producer ran after A); (f) `landable(&fx, &athena)` (tests/drain.rs:12945) is empty; (g) report.rebases is total 1, rechecked 0 (the touched path is disjoint). (A1) `a_behind_green_pull_request_is_updated_and_landed_by_the_end_sweep_while_the_later_item_stays_held`: same set-up with only A and B queued. Derivation: the only between sweep runs before B's wave and skips A, so it prints no line; B is held; the end sweep has A with its own landing in this run ('waiting to merge', not in unwaited), so it gets Look::OnceUnlessUpdated; the update moves it, so the look becomes the full wait and the `land` pops Landed. Assert: calls equal `[land a, update a, land a]` (no land_once after the update); no ui line starts with `drain      sweep (between)`; position of `drain      sweep (end)` < position of `fake host: update <a>` < position of the 'updated onto main' line; landed 1; B held with `environment: low disk`; stop QueueEmpty; display figures; landable empty; rebases {1, 0}. (A2) `a_behind_green_pull_request_updated_at_the_start_is_waited_for_by_the_end_sweep`: a first drain with `script(&a, &[Waiting, Waiting])` leaves A open (calls `[land a, land_once a]`); then `behind(&a)`, `allow_update`, `script(&a, &[Landed])` and a second drain with no new items: calls equal `[update a, land_once a, land a]` (the start sweep updates and looks once and gets Waiting; the end sweep waits), report.landed == 1. (A3) `a_behind_green_pull_request_after_a_full_wait_that_ended_pending_gets_one_look_for_the_next`: one first drain with two queued requests and scripts `[Waiting, Waiting]` for each leaves two open jobs; let `[x, y]` be the ids `landable(&fx, &athena)` returns (oldest first, steward.rs:636) and assert there are two. Then `behind` and `allow_update` for both, `script(&x, &[Waiting])`, `script(&y, &[Waiting])` and a drain with no new items. Derivation: the start sweep (Look::Once) updates x and looks once (fresh, Waiting), then y the same, both in unwaited; no wave runs; in the end sweep x is in unwaited so it gets the full wait, which pops Waiting and sets waited; y then gets Look::Once because waited is set, and its look answers Waiting because it is still fresh. Assert the exact list `[update x, land_once x, update y, land_once y, land x, land_once y]`, exactly one `land` call and it is x's, report.landed == 0, no failure. (B) Real git, in landing.rs beside `rebase_tests`: `update_open_pr_real_git_a_sibling_governed_landing_is_updated_and_landed`, run with `cargo test -p athena-core update_open_pr_real_git_a_sibling_governed_landing_is_updated_and_landed`. Run: `cargo test -p athena-cli --test drain unmerged::a_behind_green_pull_request`. Observes: The real drain over real records and real link files runs the production Drain::land, update_before_landing, the Look rule, sweep_unmerged and RealSteps::update_branch. In the three-item recorded shape the between sweep before the third item updates the behind PR and looks once; the end sweep then waits for the checks on the new head with the full-wait landing and lands it. In the two-item shape the end sweep updates, waits and lands. In both, the later items are still reported held for low disk with no environment stop. A job updated at the start sweep is waited for by the end sweep; one full wait that ends pending leaves the next job one look. The real-git test shows the production update and merge gate accepting a PR behind a sibling's governed landing and ending Landed.
  Fails without the behavior: If Drain::land never calls Steps::update_branch (the base code, where a behind PR is only noted), the fake host keeps the PR behind: the landing answers NotLanded, report.landed is 0, no `update` call or ui line exists, and assertions (a)-(c) and (f) fail in A and A1. If the end sweep used land_once after the update (the round-3 behavior), the fake answers Waiting to it, A is not landed in this run, and the final `land` is missing from (a); likewise A2 fails if `unwaited` were not kept, and A3 fails if every updated job got a full wait or none did. If the held items were not held, (d) fails. In the real-git test: if the gate still required the original verified fingerprint, update_open_pr would refuse the sibling's governed move and no merge would be requested; if the expected fingerprint were not the recorded one, the link would end MergedUnverified, not Landed.
  Test seam: (A, A1, A2, A3) Entry point: `drain::drain` over `RealSteps { athena, ui, page: &StubPage, lander: &SweepLander }` (the `steps()` helper at tests/drain.rs:12936; exists). Fake: SweepLander (exists, tests/drain.rs:12827), injected as the `lander` field; plan step 9 adds its behind, moves_main_after, fills_disk_after, refuse_update and allow_update events, the fresh-after-update rule (land_once answers Waiting without consuming the script, a full land pops it and clears fresh), the `Lander::update` override that writes `fake host: update <job>` to the ui and logs the call only for a behind or refusing job, and the refusal in `answer`; plan step 4 adds `Lander::update`, `Steps::update_branch`, `Updated`, `Look`, `unwaited` and `Drain::update_before_landing`. `disk_fixture` (3395), `simulated_free` (3383), `set_free` (3907), `position` (3408) and `landable` (12945) exist. (B) Entry points: `update_open_pr` and `land_pr` (plan steps 1-3), real `GitUpdateJudge`, real `GitContent` (pr.rs:390) and real git from `fixtures` (land.rs:737) and the `rebase_tests` and `job_landing` helpers (landing.rs:1558); only the host client (a recording runner/FakeHost modelled on gh/tests.rs:64-101 and 1210) and the remote's head move are scripted; plan step 8 adds the test.
- Criterion 2: New tests in `mod unmerged`, looped over three reasons: a host refusal (`403 Resource not accessible by integration`), a conflict (the real wording of update_open_pr exit 8: `main gained changes that conflict with the job ...; re-verify it on the new tip with athena retry <job>`) and a host head that is not the replay (`the host's update is not the replay Athena checked`). Job A is verified with a pending PR from a first drain (`script(&a, &[Waiting, Waiting])`); then `lander.behind(&a)` and `lander.refuse_update(&a, reason)`. Second `drain::drain(...).unwrap()` (the drain must not fail). Assert: calls are `[update a]` only (no land or land_once: the start sweep's NotLanded sets the line to `not landed: ...`, and the end sweep skips a job already 'not landed' this run, drain.rs:2414); report.stop == Stop::QueueEmpty; the job line's landing starts with `not landed: the pull request's branch could not be updated`; exactly one note contains both the job id and the reason (note_once per run, text after the first ': ' of the landing, drain.rs:2447-2451, 2473-2476), and for the conflict also `athena retry`; `landable(&fx,&athena)` still lists A. A third drain asks `update` again (calls `[update a]`) and lands nothing. Then `lander.allow_update(...)` and `script(&a, &[Landed])` and a fourth drain gives exactly `[update a, land_once a, land a]` (start sweep: update moved the branch, land_once answers Waiting for a freshly updated job and A enters unwaited; end sweep: full-wait `land` pops Landed) and report.landed == 1. A Stub-level twin (`late_unmerged` job `j-late` with `updates` scripted `Refused(...)`) asserts the log has no `land j-late` and a note names `j-late` and the reason. The gh tests of criterion 4 show the real wording is produced by update_open_pr. Run: `cargo test -p athena-cli --test drain unmerged::an_update_the_host_refuses`. Observes: A refused or conflicting update leaves the job unlanded, with a note naming the job id and the reason; the drain ends normally; the next run lists the job and asks again; once the host accepts, the job lands.
  Fails without the behavior: If a refused update fell through to the landing, the fake host would be asked to land a behind job: a land or land_once call would appear and the call list would differ. If Refused were an Err or a panic, `drain::drain(...).unwrap()` would fail. If the note lacked the job id, the reason or `athena retry` for the conflict, the note assertion fails. If the job left the work list, the second and third drains would not ask again.
  Test seam: Entry point: `drain::drain` over RealSteps with SweepLander (both exist) and over Stub (tests/drain.rs:41, exists). Plan step 9 adds `refuse_update` and `allow_update` and the Stub `updates` field; `Updated::Refused` and its mapping in `Drain::update_before_landing` to NotLanded come from plan step 4. The fake returns canned refusal text; the NotLanded mapping, the note and the re-listing are production code.
- Criterion 3: New tests in `mod rebase_recheck` (tests/drain.rs:11105) on the `Rebasing` fake, which gains `updates` and an `update_branch` that logs `update <job>` only when an answer was scripted. (a) For `a`: updates = Moved{candidate ["src/a.rs"], touched ["src/a.rs"]} (an overlap, so the job is owing): the log order is `update a`, `rerun a`, `land a`, and report.rebases is {total: 1, rechecked: 1}. (a2) touched = ["src/other.rs"] (disjoint): no `rerun a`, `land a` follows `update a`, rebases {total: 1, rechecked: 0}. (a3) a job already owing from a scripted local rebase is re-checked after the update as well. (b) As (a) with `checks("a", Check::fail("tests red"))`: the log has `rerun a` and no `land a`, report.landed == 0, and a's landing text says `checks failed after rebase`. (c) updates = Refused("x"): the log is `update a` only. At the top level next to env_stop_sweep_* (tests/drain.rs:1326-1484) on `Stub`, which gains `updates` and `stop_when_updating: Option<&'static str>`: (d) a requested stop (`stop_when_running: Some("a")`, `late_unmerged: [("j-late", false)]`, updates scripted) leaves no `update j-late` and no `land j-late` and report.stop == Stop::Requested. (e) `stop_when_updating: Some("j-first")` with j-first and j-second: the log has `update j-first` and `land j-first` but no `update j-second`. (f) with `environment_stopped(...)` and a scripted Moved update for `j-green`, the sweep after the environment stop updates and lands it (stop stays Environment). The tests show the drain's ordering rule (update, then the owing re-check, then the landing). In production `RealSteps::rerun_checks` is the default `Check::pass` (drain.rs:947-952), so the real re-check is a no-op; the rule is what any Steps with a real re-check gets, and the User question and D216 say so. Also run `cargo test -p athena-cli --test drain env_stop_sweep_an_update`. Run: `cargo test -p athena-cli --test drain rebase_recheck::an_update_`. Observes: The production order in Drain::land is update, then the owing re-check, then the landing; a failed re-check blocks the landing; a refused update ends the attempt before any re-check; a requested stop blocks the sweep before any update, and a stop typed during an update lets the job in hand land and starts no later update.
  Fails without the behavior: If a Moved update with an overlapping path were not followed by the re-check, `land a` would come without `rerun a` before it and the order assertion would fail. If the re-check ran after the landing the order would differ. If a failed re-check still landed, `land a` would be in the log. If a disjoint move still re-ran the checks, the disjoint case fails. If the sweep updated after a requested stop, `update j-late` would be in the log. If Refused fell through, `rebase a` or `land a` would appear.
  Test seam: Entry point: `drain::drain(&fake, limits(5.0), &ui)` as the existing tests call it. Fakes: `Rebasing` (exists, tests/drain.rs:11118, with scripted `rebase` at 11243 and `rerun_checks` at 11252) and `Stub` (exists, tests/drain.rs:41), each passed as the `Steps` argument. Plan step 9 adds `updates` to both, `stop_when_updating` to Stub and the `update_branch` overrides; `Steps::update_branch`, `Updated` and the `count_rebase` split of recheck_after_rebase come from plan step 4. The fakes return scripted answers only; owing, ordering, the stop gate and the re-check call are production code in Drain.
- Criterion 4: New tests in crates/athena-core/src/gh/tests.rs, every name containing `update_open_pr`, using a recording `UpdateRunner` (modelled on FakeRunner, tests.rs:64-101; answers `GET repos/example/project/pulls/7` with a scripted `mergeable_state` and the update path with `{"message":"Updating pull request branch."}`), the existing `FakeRemote` (tests.rs:1210) scripted to report an old head then a new one, a scripted `FakeJudge` (preview and made answers) and `FakeContent` (tests.rs:1467). They need only a GhClient, a runner, a remote and a judge: no producer login, no agent, no token. (1) `update_branch(&client, 7, "abc")` makes exactly one call, args `api --method PUT repos/example/project/pulls/7/update-branch -f expected_head_sha=abc -f update_method=rebase`; no arg holds `pr`, `--auto`, `auth`, `login`, a token or a producer, and each arg passes the shape checks of `the_client_runs_only_gh_api_with_rest_paths` (tests.rs:131-136). (2) Behind, replay clean, head moves, made() equal to the replay: exactly two calls `[GET pulls/7, PUT .../update-branch]`, returns Some((candidate, touched)), `pr-update.json` holds updated, fingerprint and no pending. (3) clean, blocked and unknown: one call, no PUT, None. (4) dirty: no PUT, Err naming the conflict and `athena retry`. (5) PUT answers a 422 GhFailure: Err holds the host's words, pending cleared. (6) Head never moves in the looks: Err, pending kept, the sleeps are the injected ones. (7) replay Conflict (including an earlier commit's code dropped): calls are `[GET]` only, Err says to re-verify, nothing written. (8) host head's tree differs from the replay: Err, `updated` not recorded, and the follow-up `land_pr` on the Rig makes no merge call (`host.merges == 0`) and bails with the refusal text. (9) made() says rebased=false (a merge commit): Err, not recorded. (10) the remote head is the early head (load_early mark) and the state is behind: zero PUT; also a foreign head: zero PUT. (11) late adoption: pending from X, head now Y, tree equals pending: Some with no HTTP call; not rebased (a push on top) or tree differs: Err, not adopted. (12) the `land_pr` guard and merge check on `Rig` (tests.rs:1474-1550): a recorded head whose fingerprint is the recorded one proceeds to the checks, merges that head and ends Landed (control: the same merged fingerprint with no mark ends MergedUnverified); a recorded head whose fingerprint changed is refused with no merge; a mark for another landing commit is ignored; an unrecorded head with extra commits keeps the existing refusal text; a recorded head then a newer foreign push is refused. (13) `update_open_pr_client_keeps_no_host_error_log`: `update_client(..).log.is_none()`. (14) `update_open_pr_confirm_existing_merge_uses_the_mark_only_for_the_linked_head`: with a mark whose `updated` equals the stored link's head, a merged commit holding the recorded fingerprint reads Landed; with a mark whose `updated` differs from link.head (an older landing), the same merged commit reads MergedUnverified; with no mark the verified fingerprint is used as today. In landing.rs, a new real-git module beside `rebase_tests` (names `update_open_pr_real_git_*`): the real `GitUpdateJudge` over a repo whose base holds a `.gitattributes` excluding an owner path and `records/.gitattributes` (`* athena-exclude`, as land.rs:1655), a stack with a records-only-marker commit under the job landing (built with `job_landing`, landing.rs:1558), and main moved by a sibling's governed landing (replay Rebased; touched lists the sibling's paths; the fingerprint differs from the verified one and equals the fingerprint of the replayed tip), an owner-path commit, a records-only commit, and a conflicting edit (Conflict); `made` on a rebased head (rebased true, tree equal) and on a merge commit (rebased false); the pinning tests `update_open_pr_real_git_pr_head_*` of decision 12 (check_pr_head reports one offence for the sibling-governed head, passes for the owner-path and records-only heads; GitLandingRecords::commits accepts all three); and the criterion-1 end-to-end test. Run: `cargo test -p athena-core update_open_pr`. Observes: The update step issues only the update call (plus one read of the pull request's state, and one read of the branch head per look), through the gh runner, with no producer or agent in reach; it never merges a head that is not Athena's own replay, and it merges one that is. The recorded fingerprint is used only for the head it was recorded for. The pr-head check's current result on an updated head is pinned.
  Fails without the behavior: If the step also issued a merge, a checks read or a repository read, the exact call-list assertions fail. If it needed a login or an agent it could not be built from a GhClient and a runner alone. If a non-behind state still sent a PUT, (3) fails. If the replay gate were missing, (7) and (8) would send a PUT or merge a head that is not the replay. If the early head were updated, (10) fails. If the guard accepted any head or any recorded head without the fingerprint, (12) fails. If expected_fingerprint ignored the mark, (12) leaves the link MergedUnverified. If confirm_existing_merge used any mark regardless of link.head, (14) reads Landed where it must read MergedUnverified. If pr_check changed to accept the replay, the pinning test fails and shows the edit.
  Test seam: Entry points: `update_branch`, `update_open_pr`, `update_client`, `confirm_existing_merge` and `land_pr` in landing.rs (new items from plan steps 1-3, declared pub(super); `land_pr` and `confirm_existing_merge` exist), reached from gh/tests.rs through `super::landing`. Fakes: `UpdateRunner` (new, plan step 7) injected as the Runner of `GhClient::new(&runner, repo)` (exists, client.rs:622); `FakeJudge` (new, plan step 7) injected as `&dyn UpdateJudge`; `FakeRemote`, `FakeHost`, `FakeContent` and `Rig` (exist). The doubles return canned replies and record argument lists; eligibility, the tree and fingerprint comparisons, expected_fingerprint, the link.head keying and the file writes are production code. The real-git module (plan step 8) uses `fixtures` (land.rs:737), `job_landing` (landing.rs:1558), `Git::isolated` and the real `crate::pr_check::check_pr_head`, with no double for the judge.
- Criterion 5: Plan step 10 edits CHANGELOG.md, docs/decisions.md and docs/decision-links.toml. (a) CHANGELOG.md: a new bullet at the top of `### Added` under [Unreleased], headed by job 20261221-021503-0q6d (a retry of 20261219-085152-gm3f), naming D216 and the tests and the root cause: a green verified pull request behind its base was never updated, so no sweep could merge it, whichever drain run it was (the real drain does not rebase, and rebase_job_branch refuses a published branch, landing.rs:783-790). It says the update is taken when Athena's own replay is clean and the host's head equals it, that the merge is gated by host CI on the new head (the drain's re-check is wired but RealSteps::rerun_checks is a pass), that the verifier is not re-run (D10 amended for a host-updated head), that the sweep which first reaches the job after main moved takes the update (the between sweep when a later wave follows, else the end sweep) and the end sweep waits for the new head's checks (up to 10 minutes per wait), and that an updated head over a sibling's governed landing fails the not-yet-required `pr-head` check (pr_check.rs:112-137) until check_pr_head accepts a recorded replay (follow-up, outside this change); no refusal rule is added. (b) docs/decisions.md: a new `## D216 · ...` appended after D215 (no existing entry is edited), built like D214 (Status, Case, Decision, Alternatives, Tradeoff, Reversal cost, Provenance). Its Provenance bullet says `Amends D207` and states the disk and after-merge assumption of decision 7; the text states the amendment of D10 for a host-updated head with the production gate worded as in the User question, the relation to D198 and per-job-landing-branches.md section 2.5, the ReadPr limit of decision 6, the phase that updates and the wait bound of decisions 8 and 11 and the pr-head, history and attribution findings of decision 12 with the follow-up. (c) docs/decision-links.toml: append `[[link]] older = "D207" newer = "D216" status = "amended"` and `[[link]] older = "D10" newer = "D216" status = "amended"` with comments like D214's (lines 248-254); links are keyed on (older, newer) pairs (decision_links.rs:74-103), so a second D10 link beside D198's is allowed. The only `[[governs]]` table is D08 over snapshot.rs and candidate.rs (decision-links.toml:259-264), which the change does not touch, so no governs edit. The verifier reads `git diff -- CHANGELOG.md docs/decisions.md docs/decision-links.toml` and runs `cargo test -p athena-cli the_decision_log_is_well_formed_and_only_appended_to`. Run: `cargo test -p athena-cli the_real_list_and_log_leave_no_link_unresolved`. Observes: git diff shows one appended decision, one new changelog bullet and the new links; the link check over the real list and log passes with D216, and the log guard accepts the append.
  Fails without the behavior: Content criterion. With no CHANGELOG entry or no D216 the diff reading fails. A malformed decision, a missing Provenance bullet, an edited older entry or an unresolved link fails `the_decision_log_is_well_formed_and_only_appended_to` or `the_real_list_and_log_leave_no_link_unresolved` (crates/athena-cli/src/decisions.rs:250 and 589).
- Criterion 6: The verifier reads the diff and checks that each doc comment matches the code. `Drain::sweep_unmerged` (drain.rs:2321-2354): a paragraph saying each job goes through Drain::land, which first updates a behind pull request's branch (the host rebases it, when Athena's replay is clean and the host's head equals it), counts it as a rebase, re-checks an owing job, treats a refused update as a note with the job id and the reason and not a failure, and, in the end sweep, waits for the checks on a branch it just updated (the Look rule, `unwaited`, the 10-minute bound), where the start and between sweeps look once; it names which sweep takes the update (the first that reaches the job after main moved: the between sweep when a later wave follows, else the end sweep). `Drain::land` (drain.rs:2237-2238): under the landing lock it asks Steps::update_branch, then recheck_after_rebase, then lands with the look the Look value and the update decide, and returns whether it waited. `update_before_landing`, `count_rebase`, `Look`, `Updated`, `Steps::update_branch`, `Lander::update` and `RebaseTally` get docs naming the exits. In landing.rs the `land_pr` doc (landing.rs:170-179) says a head equal to the recorded updated head with the recorded fingerprint is the job's own and that the merge check expects the recorded fingerprint; `confirm_existing_merge` (landing.rs:475-478) says it uses the recorded fingerprint only for the head the link holds; `update_open_pr`, `update_branch` (with the ReadPr limit), `UpdateJudge`, `GitUpdateJudge`, `expected_fingerprint`, the mark helpers and `Athena::update_pr` are documented with their exits. The stale sentences at drain.rs:933-936 ('The real steps keep the default ...') and in sweep_unmerged saying a behind pull request 'shows as a note' are corrected. steward.rs `Athena::landable_work` (steward.rs:640-645) says the listed jobs are those the sweep updates and lands. The module docs near drain.rs:120-135 and 241-247 get one sentence each. Run: `git diff -- crates/athena-cli/src/drain.rs crates/athena-core/src/gh/landing.rs crates/athena-core/src/steward.rs`. Observes: Each doc comment names the behavior the code has; no doc says the real steps do not rebase without also naming the update and the amended content gate, and none says the end sweep looks once after an update or that the end sweep always makes the update.
  Fails without the behavior: Content criterion. A missing or stale doc comment is found by reading the diff against the code.
- Criterion 7: Athena runs the three configured checks on the final tree (D115). The verifier runs the same three commands, each as its own simple command: `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings` and `cargo test --locked` (athena.toml:93-109). No double is involved: the real cargo runs over the real final tree. Existing fakes compile unchanged because the new trait methods have defaults; PrLink and LandPr gain no field, so no struct literal in other files is touched (tests/external_calls.rs, run_pin_tests.rs, test_support.rs, trailer_stop.rs through land_through_pr); `Drain::land` is private with two callers (drain.rs:2446, 2617), both edited; the update functions take a request struct, so clippy's argument-count lint is not hit. No prompt or system-facts text changes, so `system_facts_budgets_match_computed` stays green, and no new email or brand word is added, so the xtask policy scans pass. Run: `cargo test --locked`. Observes: All three commands exit 0 on the final tree, matching what Athena records in the check runs of the verification stage.
  Fails without the behavior: A formatting drift in any touched file fails fmt. A clippy warning (an unused field in `Updated` or in the new fake fields, a needless clone, too many arguments) fails clippy. A new trait method without a default that breaks an existing fake, a broken existing test or a failing new test fails `cargo test --locked`.
  Test seam: Production entry point: the verification run's routed check call `crate::routing::run_routed_with_record` (routing.rs:256), called at run/mod.rs:2272-2281 over a `SnapExec` built at run/mod.rs:2243; it reaches `run_check` (checks.rs:603) for the specs fmt, clippy and test of `[[capabilities.change.checks]]` in athena.toml:93-109. Guards: fmt and clippy skip a change of only docs/ or .md files (athena.toml:97, 102), which this change is not; the test check never skips; each job builds in its own CARGO_TARGET_DIR (athena.toml:88-91). Fixture: the final tree itself with the real cargo, injected by Athena running the check stage. No fake is used. The seam exists today (read); no plan step adds it.

Planned files:

- crates/athena-core/src/gh/landing.rs (modify)
- crates/athena-core/src/gh/tests.rs (modify)
- crates/athena-cli/src/drain.rs (modify)
- crates/athena-cli/tests/drain.rs (modify)
- crates/athena-core/src/steward.rs (modify)
- CHANGELOG.md (modify)
- docs/decisions.md (modify)
- docs/decision-links.toml (modify)

## Replay of accepted readings

Athena ran the newest accepted readings through the base and the candidate reading rules: 0 of 50 are newly refused by the candidate and were accepted by the base. This is within the allowed share, so the job is not held.

## The change

Base 1bfec800e506 → candidate eefdf76e4819. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md                         |   1 +
 crates/athena-cli/src/drain.rs       | 225 ++++++++--
 crates/athena-cli/tests/drain.rs     | 684 +++++++++++++++++++++++++++-
 crates/athena-core/src/gh/landing.rs | 490 +++++++++++++++++++-
 crates/athena-core/src/gh/tests.rs   | 843 +++++++++++++++++++++++++++++++++++
 crates/athena-core/src/steward.rs    |   4 +
 docs/decision-links.toml             |  15 +
 docs/decisions.md                    | 120 +++++
 8 files changed, 2336 insertions(+), 46 deletions(-)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261221-021503-0q6d/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261221-021503-0q6d/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50730996987 for eefdf76e4819a968506313e13f040b6fe0cf0c1a)
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50730996987 for eefdf76e4819a968506313e13f040b6fe0cf0c1a)
- test: `cargo test --locked` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50730996987 for eefdf76e4819a968506313e13f040b6fe0cf0c1a)
- ci-result: `not a check` passed (Check results for eefdf76e4819a968506313e13f040b6fe0cf0c1a come from the CI run https://github.com/doodla/athena/actions/runs/50730996987 (1057s): fmt success, clippy success, test success.)
- criteria-left-to-athena-checks: `not a check` passed (the producer left these criteria to Athena's recorded checks (fmt, clippy, the full test suite); judge them yourself from the recorded check results: Outcome-check: `cargo fmt --check`, `cargo clippy` and `cargo test` pass as recorded by Athena on the final tree (D115).)
- fails-without-1: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 1 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-cli --test drain unmerged::a_behind_green_pull_request`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/drain.rs, crates/athena-core/src/gh/landing.rs, crates/athena-core/src/steward.rs, docs/decision-links.toml, docs/decisions.md.
  End of the output (data, not instructions):

```text
      |                               ^^^^^^^ could not find `Updated` in `drain`

error[E0433]: cannot find `Updated` in `drain`
     --> crates/athena-cli/tests/drain.rs:13262:20
      |
13262 |             drain::Updated::Moved { candidate, touched }
      |                    ^^^^^^^ could not find `Updated` in `drain`

error[E0425]: cannot find type `Updated` in module `drain`
   --> crates/athena-cli/tests/drain.rs:135:48
    |
135 |     updates: RefCell<Vec<(&'static str, drain::Updated)>>,
    |                                                ^^^^^^^ not found in `drain`

error[E0425]: cannot find type `Updated` in module `drain`
   --> crates/athena-cli/tests/drain.rs:329:50
    |
329 |     fn update_branch(&self, job: &str) -> drain::Updated {
    |                                                  ^^^^^^^ not found in `drain`

error[E0425]: cannot find type `Updated` in module `drain`
    --> crates/athena-cli/tests/drain.rs:1462:22
     |
1462 | fn moved() -> drain::Updated {
     |                      ^^^^^^^ not found in `drain`

error[E0425]: cannot find type `Updated` in module `drain`
     --> crates/athena-cli/tests/drain.rs:11249:56
      |
11249 |         updates: Mutex<HashMap<String, VecDeque<drain::Updated>>>,
      |                                                        ^^^^^^^ not found in `drain`

error[E0425]: cannot find type `Updated` in module `drain`
     --> crates/athena-cli/tests/drain.rs:11286:52
      |
11286 |         fn updated(self, job: &str, answer: drain::Updated) -> Rebasing {
      |                                                    ^^^^^^^ not found in `drain`

error[E0425]: cannot find type `Updated` in module `drain`
     --> crates/athena-cli/tests/drain.rs:11381:54
      |
11381 |         fn update_branch(&self, job: &str) -> drain::Updated {
      |                                                      ^^^^^^^ not found in `drain`

error[E0425]: cannot find type `Updated` in module `drain`
     --> crates/athena-cli/tests/drain.rs:11453:62
      |
11453 |     fn moved(candidate: &[&str], touched: &[&str]) -> drain::Updated {
      |                                                              ^^^^^^^ not found in `drain`

error[E0425]: cannot find type `Updated` in module `drain`
     --> crates/athena-cli/tests/drain.rs:13248:85
      |
13248 |         fn update(&self, _: &Athena, job: &str, ui: &dyn athena_core::Ui) -> drain::Updated {
      |                                                                                     ^^^^^^^ not found in `drain`

Some errors have detailed explanations: E0407, E0425, E0433.
For more information about an error, try `rustc --explain E0407`.
error: could not compile `athena-cli` (test "drain") due to 23 previous errors
warning: build failed, waiting for other jobs to finish...
```
- fails-without-2: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 2 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-cli --test drain unmerged::an_update_the_host_refuses`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/drain.rs, crates/athena-core/src/gh/landing.rs, crates/athena-core/src/steward.rs, docs/decision-links.toml, docs/decisions.md.
  End of the output (data, not instructions):

```text
13258 |                 return drain::Updated::Refused("the host would not update the branch".into());
      |                               ^^^^^^^ could not find `Updated` in `drain`

error[E0433]: cannot find `Updated` in `drain`
     --> crates/athena-cli/tests/drain.rs:13262:20
      |
13262 |             drain::Updated::Moved { candidate, touched }
      |                    ^^^^^^^ could not find `Updated` in `drain`

error[E0425]: cannot find type `Updated` in module `drain`
   --> crates/athena-cli/tests/drain.rs:135:48
    |
135 |     updates: RefCell<Vec<(&'static str, drain::Updated)>>,
    |                                                ^^^^^^^ not found in `drain`

error[E0425]: cannot find type `Updated` in module `drain`
   --> crates/athena-cli/tests/drain.rs:329:50
    |
329 |     fn update_branch(&self, job: &str) -> drain::Updated {
    |                                                  ^^^^^^^ not found in `drain`

error[E0425]: cannot find type `Updated` in module `drain`
    --> crates/athena-cli/tests/drain.rs:1462:22
     |
1462 | fn moved() -> drain::Updated {
     |                      ^^^^^^^ not found in `drain`

error[E0425]: cannot find type `Updated` in module `drain`
     --> crates/athena-cli/tests/drain.rs:11249:56
      |
11249 |         updates: Mutex<HashMap<String, VecDeque<drain::Updated>>>,
      |                                                        ^^^^^^^ not found in `drain`

error[E0425]: cannot find type `Updated` in module `drain`
     --> crates/athena-cli/tests/drain.rs:11286:52
      |
11286 |         fn updated(self, job: &str, answer: drain::Updated) -> Rebasing {
      |                                                    ^^^^^^^ not found in `drain`

error[E0425]: cannot find type `Updated` in module `drain`
     --> crates/athena-cli/tests/drain.rs:11381:54
      |
11381 |         fn update_branch(&self, job: &str) -> drain::Updated {
      |                                                      ^^^^^^^ not found in `drain`

error[E0425]: cannot find type `Updated` in module `drain`
     --> crates/athena-cli/tests/drain.rs:11453:62
      |
11453 |     fn moved(candidate: &[&str], touched: &[&str]) -> drain::Updated {
      |                                                              ^^^^^^^ not found in `drain`

error[E0425]: cannot find type `Updated` in module `drain`
     --> crates/athena-cli/tests/drain.rs:13248:85
      |
13248 |         fn update(&self, _: &Athena, job: &str, ui: &dyn athena_core::Ui) -> drain::Updated {
      |                                                                                     ^^^^^^^ not found in `drain`

Some errors have detailed explanations: E0407, E0425, E0433.
For more information about an error, try `rustc --explain E0407`.
error: could not compile `athena-cli` (test "drain") due to 23 previous errors
```
- fails-without-3: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 3 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-cli --test drain rebase_recheck::an_update_`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/drain.rs, crates/athena-core/src/gh/landing.rs, crates/athena-core/src/steward.rs, docs/decision-links.toml, docs/decisions.md.
  End of the output (data, not instructions):

```text
13258 |                 return drain::Updated::Refused("the host would not update the branch".into());
      |                               ^^^^^^^ could not find `Updated` in `drain`

error[E0433]: cannot find `Updated` in `drain`
     --> crates/athena-cli/tests/drain.rs:13262:20
      |
13262 |             drain::Updated::Moved { candidate, touched }
      |                    ^^^^^^^ could not find `Updated` in `drain`

error[E0425]: cannot find type `Updated` in module `drain`
   --> crates/athena-cli/tests/drain.rs:135:48
    |
135 |     updates: RefCell<Vec<(&'static str, drain::Updated)>>,
    |                                                ^^^^^^^ not found in `drain`

error[E0425]: cannot find type `Updated` in module `drain`
   --> crates/athena-cli/tests/drain.rs:329:50
    |
329 |     fn update_branch(&self, job: &str) -> drain::Updated {
    |                                                  ^^^^^^^ not found in `drain`

error[E0425]: cannot find type `Updated` in module `drain`
    --> crates/athena-cli/tests/drain.rs:1462:22
     |
1462 | fn moved() -> drain::Updated {
     |                      ^^^^^^^ not found in `drain`

error[E0425]: cannot find type `Updated` in module `drain`
     --> crates/athena-cli/tests/drain.rs:11249:56
      |
11249 |         updates: Mutex<HashMap<String, VecDeque<drain::Updated>>>,
      |                                                        ^^^^^^^ not found in `drain`

error[E0425]: cannot find type `Updated` in module `drain`
     --> crates/athena-cli/tests/drain.rs:11286:52
      |
11286 |         fn updated(self, job: &str, answer: drain::Updated) -> Rebasing {
      |                                                    ^^^^^^^ not found in `drain`

error[E0425]: cannot find type `Updated` in module `drain`
     --> crates/athena-cli/tests/drain.rs:11381:54
      |
11381 |         fn update_branch(&self, job: &str) -> drain::Updated {
      |                                                      ^^^^^^^ not found in `drain`

error[E0425]: cannot find type `Updated` in module `drain`
     --> crates/athena-cli/tests/drain.rs:11453:62
      |
11453 |     fn moved(candidate: &[&str], touched: &[&str]) -> drain::Updated {
      |                                                              ^^^^^^^ not found in `drain`

error[E0425]: cannot find type `Updated` in module `drain`
     --> crates/athena-cli/tests/drain.rs:13248:85
      |
13248 |         fn update(&self, _: &Athena, job: &str, ui: &dyn athena_core::Ui) -> drain::Updated {
      |                                                                                     ^^^^^^^ not found in `drain`

Some errors have detailed explanations: E0407, E0425, E0433.
For more information about an error, try `rustc --explain E0407`.
error: could not compile `athena-cli` (test "drain") due to 23 previous errors
```
- fails-without-4: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 4 (`cargo test -p athena-core update_open_pr`). Result: not run: only the first few distinct commands are run.
- fails-without-5: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 5 (`cargo test -p athena-cli the_real_list_and_log_leave_no_link_unresolved`). Result: not run: only the first few distinct commands are run.
- fails-without-6: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 6 (`git diff -- crates/athena-cli/src/drain.rs crates/athena-core/src/gh/landing.rs crates/athena-core/src/steward.rs`). Result: not run: not a plain cargo test command.
- fails-without-7: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 7 (`cargo test --locked`). Result: not run: only the first few distinct commands are run.

## Commands Bash may run

- cargo build | check | test | clippy | fmt | run | metadata | tree
- git status | diff | log | show
- ls (paths inside your working directory)

## Verdict

End with the verdict as your structured output: one criteria entry per acceptance criterion, in order.
