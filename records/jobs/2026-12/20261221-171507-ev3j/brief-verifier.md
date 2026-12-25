# Job 20261221-171507-ev3j: verify "Add a weekly design review pass to the Steward that queues requests"

## Request (verbatim)

> Priority: high
> 
> The Steward also reviews Athena's week, and turns what keeps getting patched into design changes that Athena builds itself.
> 
> Sri, the person Athena works for, on 21 December: "build all five"; about this one, "Can this be part of one of the named agents?"; and then: "Don't send it to me. It should feed into Athena". So: no new role, this is a pass the Steward runs, and its proposals go into Athena's own queue as the Steward's requests, built like any other. Sri is not asked to decide them.
> 
> What we see: from 14 to 21 December, 51 jobs ran; 21 failed or were rejected, which is $149 of $430. The person running Athena stepped in by hand about 90 times, 35 of them to merge job records back after a landing. The same areas were patched again and again, one failure at a time: restart recovery got seven separate patches; flaky tests sank about five jobs; the same failure cause was filed 9 times. Design notes describing the deeper fix existed for several of these and were never built. Athena's own code-health and design review saw none of it: it looks for a commit tag that squash merges drop, and found 0 commits on main since 14 December. The person running Athena found all this by reading the week's history by hand.
> 
> Wanted: once a week, and also when one area keeps getting patched, the Steward reads the week's changes to main, the job outcomes, the interventions and the design notes, names the areas that keep getting patched and the design fact underneath each, and queues at most three design-level requests for Athena to build, each with the evidence. Judge it by whether repeat patching in those areas falls afterwards. Before naming files, find where the Steward's instructions actually live.

## Reading (accepted by the user)

The Steward's instructions live in code: STEWARD_PROMPT and steward() in crates/athena-data/src/roles.rs, and brief(), SOURCES, validate_items and run in crates/athena-core/src/steward.rs. I read the request as adding a review pass to that role, with no new role. It runs weekly and when one area keeps getting patched, reads the week's changes to main, job outcomes, interventions and design notes, and queues at most three design-level requests with evidence into Athena's own queue. Sri is not asked to decide them; the audience is Sri, who judges whether repeat patching in the named areas falls.

Assumptions:
- Goal and audience: repeat patching in the named areas falls after the review's requests are built. Sri judges this; the reader of a week's history no longer has to find the pattern by hand.
- Code survey: I read crates/athena-core/src/steward.rs (tick and the steward-count file for cadence; SOURCES, GIT_LOG_FILE, GIT_LOG_COMMITS; REQUEST_CHANNEL; MAX_ITEMS, MIN_EVIDENCE, validate_items, validate_item; brief(); consult and run as the entry point, which builds the read-only workspace, calls the driver, validates items, then applies decide), and grepped crates/athena-data/src/roles.rs (STEWARD_PROMPT, steward(), tests asserting the role path at version 3), crates/athena-data/src/records.rs (the AnyRecord::Role round-trip test of steward()) and crates/athena-core/src/code_health.rs (its landing count greps for the `Athena-Job:` trailer). No new record type is assumed, so check_record_file and AnyRecord need no new variant; the role record is covered by the existing round-trip test. The property is measured directly by running `run` with a fake driver and counting queued requests, and by calling the trigger function with a temporary state directory.
- The version-4 role record file does not exist at the base commit and this job does not create it: records/ is absent from the producer snapshot and Athena writes the role record at run time. Only the version number in steward() and the path strings in tests change.
- Existing code: the pass extends crates/athena-core/src/steward.rs (brief, SOURCES, validate_items, run, tick) and crates/athena-data/src/roles.rs (STEWARD_PROMPT, steward); it reuses the existing request queue and docs/design/roles-and-ladder.md. No new role, record type or prompt file under crates/athena-context/prompts is added, so no prompt-set budget is spent.
- Environment: the Steward runs on the machine where Athena runs, in a read-only workspace with the code, a copy of records/ (jobs, interventions, restarts) and GIT-LOG.txt. It has read access only; it writes nothing itself, and Athena writes the queued requests and the last-review timestamp. The git log file today holds commit subjects for the last 200 commits; the review needs changed file names per commit, which the job adds to that file. Squash merges drop the commit tag, so the review counts commits on main by the log itself, not by the trailer.
- Term ladder: the requirements ladder in docs/design/roles-and-ladder.md, an ordered list of rungs a role may change; the Steward may change the lowest two. A design-level request from the review is queued at the Implementation rung, which is within that limit, so it runs as a normal job and Sri is not asked.
- Field meaning: REQUEST_CHANNEL (crates/athena-core/src/steward.rs:335, value `steward`) is the channel the Steward's queued requests carry and one of DRAINED_CHANNELS; review requests reuse it because the request says they go into Athena's own queue as the Steward's requests. The weekly trigger uses a new last-review timestamp file in the state directory beside the existing steward-count file.
- Triggers and the cap are code constants (7 days; a patch-count threshold for one area in the window; at most 3 review requests per pass), not new keys in athena.toml or defaults.toml. The exact threshold and the way an area is derived from changed paths are the producer's design choice, recorded in the new decision.
- Fixing the code-health review's landing count (the dropped commit tag) is the cause of the blind spot named in the request, but it is a separate mechanism; the review pass does not depend on it. It is a likely first request the Steward queues.
- Sri's 21 December words are quoted from the request; I did not check BRIEF.md for them.

## Acceptance criteria

1. [content] crates/athena-data/src/roles.rs: STEWARD_PROMPT tells the Steward to review the week's changes to main, job outcomes, interventions and design notes. It names the repeatedly patched areas and the design fact under each, and queues at most three design-level requests with evidence. steward() is version 4, and the tests in crates/athena-data/src/roles.rs and crates/athena-data/src/records.rs that assert the role's record path assert the version-4 name. grep for `steward-3` in those two files finds nothing. No file under records/ is created or changed by this job.
2. [content] crates/athena-core/src/steward.rs: the review section of brief() lists the sources, including the git log with changed file names, job outcomes, interventions, restarts and docs/design. It states that Sri is not asked. No review item carries a brief for the owner.
3. [behavior] Run `cargo test -p athena-core steward`. A new test runs the review pass through `run` with a fake driver that reports four review items, each citing at least 2 job references. Exactly three queue as requests on REQUEST_CHANNEL and the fourth is rejected with a reason. A second test checks that an item citing one instance is rejected. The cap test fails if the cap check is removed.
4. [behavior] Run `cargo test -p athena-core steward`. A new test uses a temporary state directory to check both triggers. A review starts when 7 days have passed since the recorded last review, and not before. It also starts when the log shows one area patched at least the threshold number of times in the window. Each trigger fails the test when the other is removed. After a review the last-review timestamp is written, so a call before 7 days does not start another.
5. [behavior] Run `cargo test`, `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` on the final tree. All pass, and the existing steward tests (cadence, validation, blind spots) behave as before. The existing round-trip test in crates/athena-data/src/records.rs that builds AnyRecord::Role from steward() passes with the version-4 definition.
6. [content] docs/decisions.md has a new appended decision with a Provenance bullet quoting Sri's 21 December words 'Don't send it to me. It should feed into Athena'. It records the choices: no new role, the Implementation rung, the cap of 3 and the two triggers. docs/design/roles-and-ladder.md says where the Steward's instructions live and describes the review pass. No existing decisions entry is edited.
7. [content] CHANGELOG.md has an Unreleased entry for the Steward's review pass. Only the deliverables change. athena.toml, defaults.toml and .github/workflows are untouched.
8. [content] Outcome check for Sri: the review section of brief() in crates/athena-core/src/steward.rs tells the Steward to count, for each area an earlier review request named, the patches to that area since that request, and to report whether the count fell. docs/design/roles-and-ladder.md states that the pass is judged by that count falling, not by the number of requests queued.

## Expected deliverables

- crates/athena-core/src/steward.rs (modify)
- crates/athena-data/src/roles.rs (modify)
- crates/athena-data/src/records.rs (modify)
- CHANGELOG.md (modify)
- docs/decisions.md (modify)
- docs/design/roles-and-ladder.md (modify)
- crates/athena-cli/tests/steward.rs (modify)
- crates/athena-context/src/outputs.rs (modify)
- crates/athena-cli/src/drain.rs (modify)
- crates/athena-core/src/run/mod.rs (modify)
- crates/athena-agent/src/fake.rs (modify)
- crates/athena-cli/tests/drain.rs (modify)
- docs/decision-links.toml (modify)

## Revisions to the reading (each recorded with its reason)

- producer: Two files outside the expected deliverables changed: athena-git lib.rs (HistoryCommit gains committed_at) and snapshot.rs (new visible_history shared by HISTORY.txt and GIT-LOG.txt).. Reason: GIT-LOG.txt must list commit time and changed file names without exposing paths hidden from agents (records/, athena-exclude). Reusing the filter that writes HISTORY.txt keeps hidden paths hidden and avoids a second copy of it.. Evidence: The plan's Decision 8 adds committed_at to athena_git::HistoryCommit (%cI in the log_history format) and adds athena_git::snapshot::visible_history, which history_text now calls. cargo test -p athena-git (72 passed) shows the HISTORY.txt tests unchanged and passing, and the new visible_history test passes.. Paths: crates/athena-git/src/lib.rs, crates/athena-git/src/snapshot.rs.
- producer: docs/decision-links.toml gains two [[link]] entries (D08 to D227, D169 to D227).. Reason: Touching a D08-governed path requires a reconciling entry and link in the same change.. Evidence: docs/decision-links.toml has a [[governs]] entry for D08 on crates/athena-git/src/snapshot.rs, which this change touches. D227 carries 'Amends D08 in prose only' with a link older D08 newer D227.. Paths: docs/decision-links.toml.
- producer: crates/athena-cli/tests/drain.rs: one line changed (steward.version = 3 became steward.version += 1).. Reason: The plan listed tests/drain.rs as unchanged, but a test there hard-coded version 3 and broke with the version bump.. Evidence: After steward() moved to version 4, the drain test the_plan_lists_an_approved_proposal_in_its_ordered_place_with_priority_from_the_record_or_its_role failed at tests/drain.rs:8494 because it wrote a version-3 role over a recorded version-4 one. It passes with `steward.version += 1`.. Paths: crates/athena-cli/tests/drain.rs.

## Out of scope

- A new role or a new prompt file under crates/athena-context/prompts.
- Asking Sri to decide review requests, or attaching an owner brief to them.
- Building the design changes the review will propose (restart recovery, flaky tests, merging job records back after a landing); those arrive as the Steward's queued requests.
- Fixing the code-health review's landing count that relies on a commit tag squash merges drop.
- athena.toml, defaults.toml and .github/workflows: untouched, because triggers and the cap are code constants.
- Any file under records/, and edits to existing entries of docs/decisions.md.

## User defaults that apply

- outcome-check: The outcome is the check behind the work, not the activity done. For audience-facing quality, a fresh model reader that took no part in the work rates the live result as a newcomer, and a rating below 4 of 5 blocks completion. Prose-only: no loop code computes the rating yet. Here: A criterion makes the pass report whether repeat patching fell in areas earlier review requests named.
- behavior-evidence: Acceptance criteria must check the requested behavior happening, not that types, files or wiring exist. A protection or denial test first shows the action succeeds without the protection, as the same user and in the same environment the real component runs as (root), then shows the action is refused. It fails, not skips or passes silently, if the environment cannot enforce the protection; a file mode that root bypasses is not proof. Worked examples are in docs/design/defaults-loop.md section 3.7. Here: Behavior criteria run the pass through `run` and check requests queued and the fourth refused, with tests that fail when the cap or a trigger is removed.
- mechanism: Rules that matter are enforced by mechanism, or explicitly marked prose-only. Here: The cap of three, the minimum evidence and both triggers are enforced in code and tested, not left to the prompt.
- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: cargo test, clippy and fmt --check are a criterion.
- small: Prefer one focused change; size is a design choice, not a wish list. Here: One pass added to the existing role; no new role, record type or config key.
- evidence: Claims cite their sources, and numbers are measured or labeled as estimates. Here: Each queued request must cite at least two job or commit references; the decision carries a Provenance bullet.
- lazy-requests: Requests are short; recover hidden requirements from the repository before asking. Here: Found where the Steward's instructions live before naming files, as the request asked.
- root-cause: Fix the root cause, not the symptom or the one instance that surfaced. The fault is fixed where it originates; when that lies outside the job's scope, name it and propose the fix rather than working around it. The change description names the root cause and why the change addresses it. The root-cause fix is the one focused change. Here: The pass names the design fact under each repeatedly patched area and queues a design-level request, not another patch.
- designed: Significant designs are written down with alternatives and reviewed before they are built. Here: The design is written in docs/design/roles-and-ladder.md and a new appended decision.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list and the revisions above are the one statement of scope. A changed file that is on neither is the scope finding, judged against them and not against the wording of a criterion. Judge each revision against the user's words: a revision whose evidence does not support its reason is a finding.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.


## Planned demonstrations (round 3)

A critic accepted these demonstrations before the change was made. Judge the request and the criteria first, and run each demonstration that applies to a behavior criterion. A changed file that was not planned, or a planned file that did not change, is a finding only when it leaves a criterion unshown or adds scope.

- Criterion 1: Static check of the final tree, then the role tests. The grep must print nothing. A second command, `grep -n "version: 4\|steward-4\|at most three" crates/athena-data/src/roles.rs crates/athena-data/src/records.rs`, must show the version-4 definition, both path assertions and the prompt wording. `cargo test -p athena-data` runs `the_steward_is_valid_and_limited_to_the_lowest_two_rungs` (roles.rs:326-337, with its prompt-length bound raised) and `roles_and_work_items_have_paths_schemas_and_round_trip` (records.rs:2757-2760). `git status --short` must show no path under records/. Run: `grep -n "steward-3" crates/athena-data/src/roles.rs crates/athena-data/src/records.rs`. Observes: No `steward-3` in either file. `steward()` has `version: 4`. Both assertions read `records/roles/steward-4.json`. STEWARD_PROMPT names the week's changes to main, job outcomes, interventions and design notes, the repeatedly patched areas with the design fact under each, and at most three design-level requests with evidence. No records/ path changes.
- Criterion 2: Unit tests `the_review_brief_lists_sources_says_the_owner_is_not_asked_and_names_hestias_requests` and `a_review_item_with_a_brief_is_rejected`, plus a grep of the final text. The first calls `brief(.., Some(&ReviewBrief{..}))` and asserts the section names GIT-LOG.txt with changed file names and committer times, `records/jobs`, `records/interventions`, `records/restarts` and `docs/design`, and says the owner is not asked and the requests are built like any other. It also asserts that `brief(.., None)` has no 'Weekly review' heading, and that the section lists a `RepeatedCause` literal's cause and request job and tells the Steward not to repeat it. The second passes `review:` and `review-outcome:` items that carry a brief to `validate_items_for(.., true)` and asserts both are rejected with a reason that the review asks no owner. A scripted driver (criterion 3) captures `AgentInvocation::user_prompt` and a test asserts the same section reaches the model. Static check: `grep -n "GIT-LOG.txt\|records/interventions\|records/restarts\|docs/design\|is not asked" crates/athena-core/src/steward.rs`. Run: `cargo test -p athena-core steward`. Observes: The review section lists every source and says Sri is not asked. A review item with a brief is rejected, so none reaches an owner surface.
  Fails without the behavior: Remove the 'is not asked' text or a source line and the brief test fails. Remove the brief check in `validate_item` and the second test fails.
  Test seam: Production entries: `steward::brief` and `steward::validate_items_for`. Fixtures: in-memory `RepeatedCause` and `Records` literals, and the existing helpers `records_with_jobs`, `item`, `brief_output` (steward.rs:2251-2293, :1968). `brief` gains its last parameter `review: Option<&ReviewBrief>` in step 6 and `validate_items_for` is added in step 5; the helpers exist today.
- Criterion 3: Core tests that go through `steward::run` with the real `GitView`. (1) `a_review_run_queues_three_of_four_requests_and_rejects_the_fourth`. `code_health::tests::athena_in` (code_health.rs:1247) makes a scratch repository and the test sets `athena.driver = Arc::new(FakeAgentDriver::new(script))` (fake.rs:60). The script returns `FakeTurn::output(json!({"items": [...]}))` for `Role::Steward` and captures `user_prompt`. Four items: kind repeated-failure, rung implementation, keys `review:a` to `review:d`, two cited real jobs each (the test commits two Request records with `Committer::commit_records`, the API `run` uses at steward.rs:1688-1700), and a request with bullets. The stamp is seeded 8 days before `now` with `set_last_review`. Then it calls `run(&athena, &GitView{git:&athena.git}, &RequestQueue, &steward(now), now)`. (2) `a_review_item_citing_one_instance_is_rejected`. (3) `a_review_item_of_kind_proposal_is_rejected_and_records_no_proposal`: after `run`, `work_decisions::open_proposals` and `split_open` are empty and the number of steward-channel jobs equals the number of queued requests. (4) `a_review_request_that_follows_up_or_depends_on_a_job_is_rejected`: 'Follow up on job <id>' and a 'Depends on <id>' line are rejected; a request with only an `Evidence:` citation is accepted. (5) `a_review_key_outside_a_review_run_is_rejected`: the same item through `validate_items_for(.., false)`. (6) `an_outcome_report_is_recorded_above_the_limit_and_queues_nothing`, and the same item at an in-limit rung is rejected. (7) `a_routine_run_is_not_capped_at_three`: four non-`review:` items with the stamp 1 day old all queue. (8) `a_review_request_is_checked_for_length_after_the_evidence_line` (finding 3): a request of 3995 characters with two cited jobs is rejected with the 4000-character reason; one of 3500 characters is accepted and its final text is at most 4000 characters and ends with the Evidence line. (9) `a_known_review_key_takes_no_cap_slot` (finding 4): records already hold a work item keyed `review:a`; a report with `review:a`, `review:b`, `review:c`, `review:d` queues exactly b, c and d, and `review:a` is rejected as already recorded. (10) `a_later_outcome_report_for_the_same_request_is_recorded` (finding 2): records hold `review-outcome:restart:2026-12-24:2026-12-31`; a report with the same key is skipped as known, and one with `...:2027-01-07` is recorded. A cli integration test `a_due_review_reads_changed_paths_and_queues_three_requests` (tests/steward.rs) repeats test 1 over `Fixture` and `after_two_failures` (:146) with real rejected jobs. Run: `cargo test -p athena-core steward`. Observes: Test 1: `Report.applied` has 3 jobs and `Report.rejected` has exactly one entry naming `review:d` and 'at most 3'. After `Records::load`, there are 3 jobs on channel `steward` and 3 work items of kind repeated-failure. Each queued request text holds `Evidence:` with both job ids. The captured prompt holds the review section. Test 2 gives 'one instance is not a general weakness'. Test 3 gives a rejection naming the duplicate-job reason, with no Proposal work item recorded. Tests 4 to 6 reject as described. Test 7 queues 4. Test 8 rejects the 3995-character request and accepts the 3500-character one. Test 9 queues 3 requests (b, c, d). Test 10 records one new outcome and skips the repeat. The cli test sees 3 requests queued and a GIT-LOG.txt with an ISO time and a path under its commit.
  Fails without the behavior: Delete the `> MAX_REVIEW_REQUESTS` check and test 1 sees 4 applied and no rejection. Delete the kind check and test 3 finds a recorded Proposal that `open_proposals` lists. Delete the key-prefix check and test 5 fails. Delete the follow-up check and test 4 fails. Move the Evidence append after the length check and test 8 accepts an over-long request. Count a known key before skipping it and test 9 queues only 2. Drop the review date from the outcome key and test 10 has no new record.
  Test seam: Production entry point: `athena_core::steward::run`. Guards: not nested, `view.records()` Ok, `claim_review` due (stamp 8 days old), `validate_items_for(.., true)`. Fixtures: `athena_in` (code_health.rs:1247, exists) and `FakeAgentDriver::new` (fake.rs:60, exists), injected by assigning the `driver` field of the returned `Athena` (struct at steward.rs:127-137). The real `GitView` supplies records and workspace, so no `View` double is needed. `validate_items_for`, `set_last_review` and `claim_review` are added in steps 4-5; `athena_in`, `Committer`, `RequestQueue` and the fake driver exist. The cli test uses the existing `Fixture`, `steward_scenario` and `after_two_failures` helpers (tests/steward.rs:123, :146).
- Criterion 4: Core tests on `claim_review` with a temporary state directory built as the existing tick test does (`StateDir::new(dir.path().join("repo"))`, steward.rs:3532-3541), and on the pure `review_due`. `the_weekly_trigger_fires_after_seven_days_and_not_before`: history None; stamp now-8d gives Some(Week) and rewrites the stamp to `now`; a second call gives None; stamp now-6d gives None and leaves the stamp alone. `the_area_trigger_fires_on_a_burst_and_not_on_steady_churn`: stamp 1 day old, so the weekly trigger cannot help; the history has 100 older commits and a window of 16. Burst: 8 window commits touch `crates/x/src/a.rs` and 5 older ones do, so it fires. Steady: 8 window and 50 older do not fire. Floor: 7 window commits do not fire. Before the stamp: 8 touches where one is before the stamp do not fire. Baseline: fewer than 40 older commits do not fire. Other paths: tests.rs, `*_tests.rs`, docs/ and CHANGELOG.md touches are not counted. Module directory: 8 touches over three files of `crates/x/src/m/` fire for `crates/x/src/m/`. `the_drain_rs_counts_of_18_to_24_december_do_not_fire_the_area_trigger`: 11 of 33 window commits and 29 of 167 older ones do not fire; 14 of 33 would. `a_first_look_seeds_the_stamp_and_starts_nothing`. Finding 1: `the_git_log_and_history_leave_out_hidden_paths` builds a scratch repository with `secret/.gitattributes` = `* athena-exclude`, one commit changing `src/a.rs` and `secret/plan.md`, one changing only `secret/x.md`, and one changing only `records/jobs/x.json`. It asserts that `GitView::workspace`'s GIT-LOG.txt and `GitView::history()` hold `src/a.rs`, hold no 'secret' or 'records' path, omit the two hidden-only commits, and that each `committed_at` parses as a jiff Timestamp. `cargo test -p athena-git visible_history` also runs `visible_history_drops_hidden_paths_and_carries_committer_time` over the existing `user_repo()` fixture (private/, FRONT.md, records/). Run: `cargo test -p athena-core steward`. Observes: Weekly: due at 8 days, not at 6, the stamp is rewritten after a start, and the next call starts nothing. Area: due on a burst at 8 and not at 7, not on steady churn, counted only after the stamp and only for production files or their module directory. Seed: nothing starts and the stamp is written. Hidden paths: no `secret`, `private`, `FRONT.md` or `records/` name appears in GIT-LOG.txt or in `history()`, and HISTORY.txt tests (snapshot.rs:840-905) still pass unchanged.
  Fails without the behavior: Disable the weekly branch and the weekly test fails while the area test still passes. Disable the area branch and the area tests fail while the weekly test passes. Drop the rise test and the steady-churn and drain.rs cases fail. Skip the stamp write and 'the second call starts nothing' fails. Remove the `classify` filter from `visible_history` and the hidden-path tests fail.
  Test seam: Production entries: `steward::claim_review`, `steward::review_due` (step 4), `GitView::history` and `GitView::workspace` (step 3) and `athena_git::snapshot::visible_history` (step 2). Fixtures: a temporary `StateDir` (exists, steward.rs:3532-3541); a test helper that builds `athena_git::HistoryCommit` values with explicit `committed_at`; the existing `scratch_repo` (steward.rs:3545) for the real-git test, so the helper cannot drift from the real `%cI` format; `user_repo()` (athena-git snapshot.rs:497) for the athena-git test. `View::history` is added in step 3.
- Criterion 5: Run `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings` and `cargo test --locked` on the final tree, plus `cargo test -p athena-core --test refusal_corpus`, `cargo test -p athena-git` and `cargo test -p athena-cli --test steward`. The existing steward tests use fresh state directories, so `claim_review` only seeds the stamp. `the_fifth_finished_task_starts_the_steward_and_the_fourth_does_not` (cli tests/steward.rs:184) still sees no line on the fourth task and one on the fifth. `note_finished_checks_code_health_after_a_landing_and_only_then` (steward.rs:1745) still sees an empty Ui after the Rejected and Failed calls. `roles_and_work_items_have_paths_schemas_and_round_trip` (records.rs:2757) passes with version 4. The athena-git snapshot tests (snapshot.rs:840-905) still pass, which shows HISTORY.txt is unchanged. Refusal corpus ids I read and rely on: `follow-up-on-a-job-the-reading-ignores` (refuse), `root-cause-cites-two-jobs-without-relying` (accept), `d103-cited-without-depends` (accept) and `structural-term-blind-spot-request-is-accepted`. Run: `cargo test --locked`. Observes: All pass. The existing cadence, validation, blind-spot and queued-request tests behave as before; `scripted_output_with_a_real_gap_commits_the_work_items_and_a_queued_request` (cli tests/steward.rs:224) still sees its work items and one queued request. The version-4 role round-trips through AnyRecord::Role.
  Fails without the behavior: A regression check: the existing steward, role, records and HISTORY.txt tests assert the unchanged cadence, validation, blind-spot, queued-request and history behavior, and the round trip of the version-4 role. A refactor of `history_text` that changed HISTORY.txt fails snapshot.rs:840-905.
  Test seam: The whole test suite. Existing fixtures: `Fixture`, `Scenario` and `steward_scenario` in crates/athena-cli/tests (common/mod.rs, steward.rs:123), `set_up` in code_health tests, and `user_repo` in athena-git snapshot.rs tests. The new cli test is described under criterion 3.
- Criterion 6: Static checks. `git diff docs/decisions.md` shows only appended lines after D226 and none removed or edited. `grep -n "Where the Steward's instructions live\|count falling" docs/design/roles-and-ladder.md` finds the new text. `grep -in "amends\|supersedes\|superseded by" docs/decisions.md` shows no hit inside D227, so the decision gate needs no link. Run: `grep -n "^## D227\|Don't send it to me. It should feed into Athena" docs/decisions.md`. Observes: D227 has a Provenance bullet quoting 'Don't send it to me. It should feed into Athena' and records: no new role; the Implementation rung and the kind choice, with the duplicate-job hazard from an in-limit proposal; the cap of 3; the two triggers, the rise rule with the drain.rs counterexample and the stamp; the history source reusing `visible_history` so private paths stay hidden; the exits; the prose-only comparison and the prose-only Hestia overlap. roles-and-ladder.md says the Steward's instructions live in roles.rs `STEWARD_PROMPT` and steward.rs `brief`, `validate_items_for`, `run` and `note_finished`, and describes the pass.
- Criterion 7: Static check. `git diff --stat` lists only the planned files: steward.rs, roles.rs, records.rs, cli tests/steward.rs, CHANGELOG.md, docs/decisions.md, docs/design/roles-and-ladder.md and the two athena-git files (lib.rs, snapshot.rs) named in the producer's revision. `grep -n "review" CHANGELOG.md | head -5` finds the Unreleased entry. Run: `git status --short`. Observes: CHANGELOG.md has an Unreleased entry for the Steward's review pass. athena.toml, defaults.toml, .github/workflows and records/ show no change.
- Criterion 8: Unit test `the_review_brief_asks_for_the_patch_count_since_each_earlier_request`: it builds `Records` with a work item keyed `review:restart-recovery:2026-12-24` and one keyed `review-outcome:restart-recovery:2026-12-24:2026-12-31`, builds the `ReviewBrief` lists exactly as `run_pass` does, calls `brief(.., Some(&review))`, and asserts the section lists both keys with dates, tells the Steward to count the patches to that area since that request and to report whether the count fell, to use key `review-outcome:<area>:<request-date>:<review-date>`, and to say 'not built yet' when the job has not landed. `an_outcome_report_is_recorded_above_the_limit_and_queues_nothing` and `a_later_outcome_report_for_the_same_request_is_recorded` (criterion 3 tests 6 and 10) check the report's path. Static check: `grep -n "count falling\|not by the number of requests" docs/design/roles-and-ladder.md`. Run: `cargo test -p athena-core steward`. Observes: The brief lists each earlier review request and outcome and asks for the per-area count and whether it fell. The design note states that the pass is judged by that count falling, not by requests queued. The comparison is prose-only and is marked so in D227. Athena enforces the lists, the distinct key per review date, and that the outcome record is recorded above the limit with no brief.
  Fails without the behavior: Remove the earlier-requests lines from `brief` and the test fails. Remove the roles-and-ladder.md sentence and the grep finds nothing. Drop the review date from the key and criterion-3 test 10 fails.
  Test seam: Production entry: `steward::brief` with `Option<&ReviewBrief>` (step 6). Fixture: an in-memory `Records` with `WorkItem` values through the helpers at steward.rs:2251-2293. Both exist apart from the new parameter.

Planned files:

- crates/athena-core/src/steward.rs (modify)
- crates/athena-git/src/lib.rs (modify)
- crates/athena-git/src/snapshot.rs (modify)
- crates/athena-data/src/roles.rs (modify)
- crates/athena-data/src/records.rs (modify)
- crates/athena-cli/tests/steward.rs (modify)
- CHANGELOG.md (modify)
- docs/decisions.md (modify)
- docs/design/roles-and-ladder.md (modify)

## Replay of accepted readings

Athena ran the newest accepted readings through the base and the candidate reading rules: 0 of 50 are newly refused by the candidate and were accepted by the base. This is within the allowed share, so the job is not held.

## The change

Base 799a8c600cab → candidate 68819b99e4c4. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md                       |    6 +
 crates/athena-cli/tests/drain.rs   |    3 +-
 crates/athena-cli/tests/steward.rs |   80 ++
 crates/athena-core/src/steward.rs  | 1555 +++++++++++++++++++++++++++++++++++-
 crates/athena-data/src/records.rs  |    2 +-
 crates/athena-data/src/roles.rs    |   46 +-
 crates/athena-git/src/lib.rs       |   11 +-
 crates/athena-git/src/snapshot.rs  |   94 ++-
 docs/decision-links.toml           |   13 +
 docs/decisions.md                  |   79 ++
 docs/design/roles-and-ladder.md    |   58 +-
 11 files changed, 1879 insertions(+), 68 deletions(-)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261221-171507-ev3j/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261221-171507-ev3j/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/51667201401 for 68819b99e4c498e821b7425a90e1753f894a6add)
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/51667201401 for 68819b99e4c498e821b7425a90e1753f894a6add)
- test: `cargo test --locked` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/51667201401 for 68819b99e4c498e821b7425a90e1753f894a6add)
- ci-result: `not a check` passed (Check results for 68819b99e4c498e821b7425a90e1753f894a6add come from the CI run https://github.com/doodla/athena/actions/runs/51667201401 (933s): fmt success, clippy success, test success.)
- criteria-left-to-athena-checks: `not a check` passed (the producer left these criteria to Athena's recorded checks (fmt, clippy, the full test suite); judge them yourself from the recorded check results: Run `cargo test`, `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` on the final tree. All pass, and the existing steward tests (cadence, validation, blind spots) behave as before. The existing round-trip test in crates/athena-data/src/records.rs that builds AnyRecord::Role from steward() passes with the version-4 definition.)
- fails-without-2: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 2, 3, 4, 8 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-core steward`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-core/src/steward.rs, crates/athena-data/src/roles.rs, crates/athena-git/src/lib.rs, crates/athena-git/src/snapshot.rs, docs/decision-links.toml, docs/decisions.md, docs/design/roles-and-ladder.md.
  End of the output (data, not instructions):

```text
     |
4197 -         let valid = validate_items_for(
4197 +         let valid = validate_items(
     |

error[E0425]: cannot find function `set_last_review` in this scope
    --> crates/athena-core/src/steward.rs:4284:9
     |
4284 |         set_last_review(&athena.state, days_before(now, last_review_days)).unwrap();
     |         ^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `last_review` in this scope
    --> crates/athena-core/src/steward.rs:4341:21
     |
4341 |         let stamp = last_review(&athena.state).unwrap();
     |                     ^^^^^^^^^^^ not found in this scope

error[E0433]: cannot find type `ReviewWhy` in this scope
    --> crates/athena-core/src/steward.rs:4440:18
     |
4440 |             why: ReviewWhy::Week,
     |                  ^^^^^^^^^ use of undeclared type `ReviewWhy`

error[E0425]: cannot find function `cause_lines` in this scope
    --> crates/athena-core/src/steward.rs:4459:21
     |
4459 |             causes: cause_lines(&causes),
     |                     ^^^^^^^^^^^ not found in this scope

error[E0061]: this function takes 6 arguments but 7 arguments were supplied
    --> crates/athena-core/src/steward.rs:4465:9
     |
4465 |         brief(
     |         ^^^^^
...
4472 |             review,
     |             ------ unexpected argument #7
     |
note: function defined here
    --> crates/athena-core/src/steward.rs:1335:8
     |
1335 | pub fn brief(
     |        ^^^^^
help: remove the extra argument
     |
4471 -             None,
4472 -             review,
4471 +             None,
     |

error[E0433]: cannot find type `ReviewWhy` in this scope
    --> crates/athena-core/src/steward.rs:3682:22
     |
3682 |                 why: ReviewWhy::Area(_),
     |                      ^^^^^^^^^ use of undeclared type `ReviewWhy`

Some errors have detailed explanations: E0061, E0407, E0422, E0425, E0433, E0599.
For more information about an error, try `rustc --explain E0061`.
error: could not compile `athena-core` (lib test) due to 63 previous errors
warning: build failed, waiting for other jobs to finish...
```
- fails-without-5: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 5 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test --locked`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-core/src/steward.rs, crates/athena-data/src/roles.rs, crates/athena-git/src/lib.rs, crates/athena-git/src/snapshot.rs, docs/decision-links.toml, docs/decisions.md, docs/design/roles-and-ladder.md.
  End of the output (data, not instructions):

```text
   Compiling athena-data v0.1.0 (<job>/revert/crates/athena-data)
   Compiling athena-git v0.1.0 (<job>/revert/crates/athena-git)
   Compiling athena-testkit v0.1.0 (<job>/revert/crates/athena-testkit)
error[E0425]: cannot find function `visible_history` in this scope
   --> crates/athena-git/src/snapshot.rs:918:23
    |
918 |         let commits = visible_history(&git, &head, &head, 100, 100).unwrap();
    |                       ^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `visible_history` in this scope
   --> crates/athena-git/src/snapshot.rs:935:13
    |
935 |             visible_history(&git, &head, &head, 100, 1).unwrap().len(),
    |             ^^^^^^^^^^^^^^^ not found in this scope

error[E0609]: no field `committed_at` on type `HistoryCommit`
    --> crates/athena-git/src/lib.rs:1311:24
     |
1311 |         assert!(log[0].committed_at.contains('T'), "{}", log[0].committed_at);
     |                        ^^^^^^^^^^^^ unknown field
     |
     = note: available fields are: `hash`, `date`, `subject`, `paths`

error[E0609]: no field `committed_at` on type `HistoryCommit`
    --> crates/athena-git/src/lib.rs:1311:65
     |
1311 |         assert!(log[0].committed_at.contains('T'), "{}", log[0].committed_at);
     |                                                                 ^^^^^^^^^^^^ unknown field
     |
     = note: available fields are: `hash`, `date`, `subject`, `paths`

Some errors have detailed explanations: E0425, E0609.
For more information about an error, try `rustc --explain E0425`.
error: could not compile `athena-git` (lib test) due to 4 previous errors
warning: build failed, waiting for other jobs to finish...
```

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
