# Job 20261219-070243-0nmx: verify "Fix plan ordering and add a frontier view of ready/blocked work"

## Request (verbatim)

> Priority: urgent
> 
> From Sri, the owner, word for word, after asking for a way to manage task dependency to understand the frontier and seeing the plan: "There's a lot that looks wrong there".
> 
> Relay note from the person running Athena, what the plan showed on 19 December: 223 open requests, 180 of them from October and November; 44 are 'Give requirement X a mechanism' items and 19 are root-cause requests that Athena filed itself; about 8 come from Sri. Only 18 name a dependency; the rest are ordered by priority and by touched paths, some guessed from the words ('facts/framing' from Sri's sentence, a web address, './setup.sh'). Items sit held for weeks: async-drain build step A9 waits on a step rejected on 31 October with no retry; 11 more are 'awaiting diagnosis' or 'needs rewording' since October. Most of the one-in-three improvement turns go to old requirement items. A new request does not appear in the order until it is read. Sri wants to see the frontier: what is ready, what is blocked and on what, and what finishing each item unlocks, tied to what Sri asked for. Make the plan correct and make that view, and clear or finish what no longer earns a place.

## Reading (accepted by the user)

Make the drain plan's dependency handling correct (no guessed dependencies from prose, held items retried or closed, new requests visible before reading) and add a frontier view showing ready, blocked-on-what, and what each item unlocks, tied to Sri's requests. Audience: Sri, who reads the plan. setup.sh is only cited as a bad guessed dependency; this job does not change it.

Assumptions:
- Code survey: read-only grep found plan/hold logic and 'awaiting diagnosis'/'needs rewording' in crates/athena-core/src/status.rs, steward.rs, reading.rs, crates/athena-cli/src/drain.rs, display.rs and main.rs, with tests in crates/athena-cli/tests/drain.rs. The producer must read the entry point in main.rs, the order in which dependency resolution, path overlap and priority run in drain.rs, and what records validation accepts. If a new record or data file is added under crates/, it must be covered by check_record_file, AnyRecord or the round-trip test. Dependencies are measured directly from the plan output, not through a stand-in.
- Existing code: the job extends crates/athena-cli/src/drain.rs, crates/athena-cli/src/display.rs, crates/athena-core/src/status.rs and crates/athena-core/src/steward.rs, and creates no parallel planner.
- Goal and audience: Sri, the owner, wants to see the frontier from the plan. Each item is shown as ready or blocked, blocked on what, and what finishing it unlocks, tied to the originating request.
- Term: 'frontier' means the set of open items whose declared dependencies are all done (ready), with the blocked items and their blockers listed beside it.
- Dependencies come only from declared links. Paths or tokens guessed from prose, such as a web address, 'facts/framing' or './setup.sh', must not become dependencies or touched paths. This is a reading of the root cause in the relay note, not a change to setup.sh.
- Held items need an exit: a step blocked on a rejected step either retries it, or the dependent is closed or reworded. Items awaiting diagnosis or needing rewording since October are cleared or finished by this change's mechanism. Records stay append-only, so closing means appending a new record.
- A new request appears in the plan order (as unread or pending) before it is read.
- Improvement turns no longer favour old requirement items; the selection rule is changed and tested.
- Environment: none. The job reads local plan and records data only, with no CI workflow, push or PR. No athena.toml, defaults.toml or workflow change is expected. Consumers: none found, because no config key is added.

## Acceptance criteria

1. [behavior] Run `cargo test` for athena-cli and athena-core: a new drain test builds a fixture with requests that mention a URL, 'facts/framing' and './setup.sh' and no declared dependency. It asserts none of them gets a guessed dependency or touched path. The test fails on the old code.
2. [behavior] Run `cargo test`: a new test runs the frontier view on a fixture. It asserts the output lists ready items, blocked items with the blocking item id, and for each item what finishing it unlocks, with the originating request, including a request from Sri.
3. [behavior] Run `cargo test`: a fixture where step A9 depends on a step rejected earlier with no retry. It asserts the dependent is not held indefinitely: it is retried, or closed with an appended record and a reason.
4. [behavior] Run `cargo test`: a fixture with an item 'awaiting diagnosis' or 'needs rewording' past a staleness limit is cleared, finished or closed by a rule, not left held. The test fails without the rule.
5. [behavior] Run `cargo test`: a newly filed, unread request appears in the plan order and in the frontier view before it is read.
6. [behavior] Run `cargo test`: the improvement-turn selection test shows old requirement-mechanism and self-filed root-cause items do not take most turns when newer or owner requests are ready.
7. [content] A new decision is appended to docs/decisions.md with a Provenance bullet that records the dependency, hold and frontier rules. No existing entry or file under records/ is edited.
8. [content] setup.sh, athena.toml, defaults.toml and .github/workflows/ do not appear in `git diff`. CHANGELOG.md records the change.
9. [behavior] `cargo fmt --check` and `cargo clippy` pass, and `cargo test` passes on the final tree.

## Expected deliverables

- crates/athena-cli/src/drain.rs (modify)
- crates/athena-cli/src/display.rs (modify)
- crates/athena-cli/src/main.rs (modify)
- crates/athena-core/src/status.rs (modify)
- crates/athena-core/src/steward.rs (modify)
- crates/athena-cli/tests/drain.rs (modify)
- docs/decisions.md (modify)
- CHANGELOG.md (modify)

## Out of scope

- Changing setup.sh, athena.toml, defaults.toml or .github/workflows/
- Editing or deleting existing records/ entries or docs/decisions.md entries
- Rewriting Sri's requests in BRIEF.md

## User defaults that apply

- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: New unit and integration tests; cargo test and clippy must pass.
- behavior-evidence: Acceptance criteria must check the requested behavior happening, not that types, files or wiring exist. A protection or denial test first shows the action succeeds without the protection, as the same user and in the same environment the real component runs as (root), then shows the action is refused. It fails, not skips or passes silently, if the environment cannot enforce the protection; a file mode that root bypasses is not proof. Worked examples are in docs/design/defaults-loop.md section 3.7. Here: Criteria run the plan and frontier command on fixtures.
- mechanism: Rules that matter are enforced by mechanism, or explicitly marked prose-only. Here: Dependency and hold rules are enforced in code, not prose.
- root-cause: Fix the root cause, not the symptom or the one instance that surfaced. The fault is fixed where it originates; when that lies outside the job's scope, name it and propose the fix rather than working around it. The change description names the root cause and why the change addresses it. The root-cause fix is the one focused change. Here: The change fixes how dependencies are derived, not just the 223 items.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.


## Planned demonstrations (round 3)

A critic accepted these demonstrations before the change was made. Judge the request and the criteria first, and run each demonstration that applies to a behavior criterion. A changed file that was not planned, or a planned file that did not change, is a finding only when it leaves a criterion unshown or adds scope.

- Criterion 1: One `cargo test` with two filters runs three tests: the new integration test in tests/drain.rs, the new unit table in reading.rs named `unread_touches_are_declared_files_only`, and the corpus test `unread_touch_cases_get_the_expected_paths`. The verifier also runs `cargo test --locked -p athena-core --test refusal_corpus` on its own to show the new table passes beside the unchanged bullet and citing cases. Run: `cargo test --locked -- prose_words_never_become_touched_paths_or_dependencies unread_touch`. Observes: Through the real `athena.queue` (channel `cli`) the test queues four unread requests, each with acceptance bullets and no `Depends on` line: one mentions `https://example.org/a/b`, one `facts/framing`, one `./setup.sh`, one a prose mention of `docs/decisions.md`. A fifth declares `Files: records/jobs, crates/x/src/a.rs`. `drain::plan(&real_steps, 0.0, &Quiet)` returns entries where the four prose requests have empty `touches` and empty `depends_on`, no open question 'touched path ... does not exist', no `shared_path` between any two, and nothing held for a dependency; the fifth keeps exactly its two declared paths. The unit table covers the same forms through `unread_touches` and `plan_entry` (helper `entry_of_text`, reading.rs:3778). The corpus test shows the eight ids of decision 10.
  Fails without the behavior: On the old code `touches` for the first four is ['https://example.org/a/b'], ['facts/framing'], ['./setup.sh'] and ['docs/decisions.md'], so the empty-touches assertion fails, and the corpus cases `url-in-prose`, `slash-word-in-prose`, `dot-slash-path-in-prose` and `existing-file-mentioned-as-evidence` fail. The no-guessed-dependency half holds on old and new code (dependencies come only from `Depends on` lines and the retry link, topics.rs:25-60); the test asserts it so a regression is caught.
  Test seam: Production entry point `drain::plan(&dyn Steps, f64, &dyn Ui)` (drain.rs:4230) over `RealSteps::entry_of` (drain.rs:5332) into `reading::plan_entry` (topics.rs:367). Fixture: `Fixture::new()`, `real_steps(&athena, &lander)` and `athena.queue` in tests/drain.rs (the pattern of tests/focus.rs:145-168), injected as the `&dyn Steps` argument with budget 0.0 and a quiet `Ui`. The seam exists today; `unread_touches` is added by step 2; no double holds any logic.
- Criterion 2: The filter runs every test whose name contains `frontier`: `frontier_*` unit tests in plan.rs and steward.rs, `the_frontier_text_*` in display.rs, and in tests/drain.rs `the_frontier_lists_ready_blocked_unlocks_and_origin`, `the_frontier_origin_follows_record_links_not_the_channel` and `athena_frontier_prints_ready_blocked_and_unlocks`. Names are fixed by step 12. Run: `cargo test --locked frontier`. Observes: Stub fixture: A is a `cli` request; B depends on A; C depends on B; D depends on a job X that `history` shows rejected with no landed retry; G is unread. The report's `frontier` and the `display::frontier` text show: A ready, 'unlocks B (+1 downstream)', origin 'person (cli)'; B blocked on A (queued); D blocked on X ('rejected, no landed retry'); G 'needs reading' and not under ready. Real-records origin test (finding 6), every request filed through `Athena::queue`, so channel `cli`, except the steward one: a person request P; a request with the line `Spec requirement: R-7`; a root-cause request that the drain backfill queues from introspections about P's job (new helper `seed_cause_about` beside `seed_repeated_cause`, tests/drain.rs:5727, which commits introspections of two jobs; the real `athena_core` backfill queues the request as in tests/drain.rs:5794-5821); a retry of P made by `queue_retry`; and a steward-channel request (helper `queue_steward_request`, tests/drain.rs:3000) that cites P's id. `RealSteps::frontier_facts` gives: P is 'person (cli)' with person request P; the Spec request is 'requirement R-7' and not 'person (cli)'; the root-cause request is kind RootCause, 'root cause of job P', person request P; the retry has P's kind and person request and a label ending 'retry of P'; the steward request has person request P. `athena frontier` run through the binary helper (`athena_cli_run`) against the same fixture prints the same text and lists each item's unlocks.
  Fails without the behavior: No `Frontier`, `PlanReport.frontier`, `display::frontier` or `athena frontier` exists today, so the tests do not compile. A builder that only listed `plan.order` fails the blocker-id, unlock and origin assertions. An origin rule that reads the channel labels the Spec, root-cause and retry requests 'person (cli)', and the real-records test fails.
  Test seam: Production entry points `drain::plan` (drain.rs:4230), `display::frontier` (step 10) and the `athena frontier` command in main.rs (step 11). Fixture: `Stub` (tests/drain.rs:129-143: `plan`, `history`, `items`) with a new `frontier_facts` override that returns data only; `Frontier::build` is production code (step 5), and so is the defaulted `Steps::frontier_facts` (step 8) that the stub overrides. The real-records test uses `real_steps` (exists) and `RealSteps::frontier_facts` (step 8) over `steward::frontier_facts` (step 6); the seed helper is added by step 12.
- Criterion 3: The filter runs the pure `stale_holds_*` tests in steward.rs and these integration tests in tests/drain.rs: `stale_holds_retry_a_rejected_dependency_at_once`, `stale_holds_do_not_requeue_a_retry_a_person_closed`, `stale_holds_close_dependents_after_the_limit_when_no_retry_is_possible` and `stale_holds_take_no_action_on_an_unmerged_verified_job`. The clock is passed as an argument. Run: `cargo test --locked stale_holds`. Observes: (a) X is a job rejected once (helper `rejected_line`, tests/drain.rs near 11867) and D is queued with a line `Depends on <X>`. `settle_stale(now)` queues exactly one request 'try again on <X>' at once, with no 14-day wait; the note names X and D; a second call queues nothing more (a chain job is open). (a2, finding 7) The test then closes that retry with `athena.close` (a Dropped outcome) and calls `settle_stale` again: no new request is queued, however often it is called; at `now + 3 days` nothing is closed; at `now + 15 days` D is closed with a reason that names X and says its retry was closed, and the records tree differs only by added files. (b) X has 4 failed attempts in its chain: at `now + 3 days` nothing is closed; at `now + 15 days` D and a request E that depends on D are closed with outcome reasons starting `closed: deemed impossible` that name X, and `deemed_impossible_jobs` lists D and E. (c) X deemed impossible by the ladder: no retry is queued; D is closed after 14 days. (d) A verified job whose pull request the host has not merged: no action. The plan-level release stays covered by plan.rs tests at 1286 (`a_dependency_on_a_rejected_job_with_no_landed_retry_holds_the_item_and_its_dependents`) and 1336 (`a_dependency_is_met_once_a_retry_of_it_landed_and_the_item_is_ordered_after_it`).
  Fails without the behavior: Without the rule `settle_lines` leaves D held (plan.rs:432-436: 'depends on X, which was rejected and has no landed retry'), no retry or close record appears, and every assertion in (a)-(c) fails. A rule that counted only failed jobs would queue a second retry after the person's close, so (a2) fails.
  Test seam: Production entry point `RealSteps::settle_stale(&self, now: Timestamp)` (step 8; `RealSteps::settle`, drain.rs:5580, calls it with `athena_core::now()` after `settle_lines`), over real records written by the real `queue`, `queue_retry`, `close` and `close_with` paths. Fixture: `Fixture`, `rejected_line` and `real_steps`, all existing in tests/drain.rs; the clock is a plain argument (jiff is a dependency of athena-cli, Cargo.toml:24), so no double holds the rule. The pure rule `steward::stale_holds(records, now)` is added by step 6.
- Criterion 4: Two integration tests in tests/drain.rs on real records, using the refused-read ladder fixture (tests/drain.rs:4869-5002; `a_request_refused_by_one_rule_gets_one_seeded_read_then_a_recorded_close`, 4898). The change description and D213 say criterion 4 is met by read-first ordering, the existing third-refusal close and the 14-day close of dependents, not by a timer on a request that has not had its promised read. Run: `cargo test --locked -- a_request_owing_a_diagnosed_read_is_read_first stale_holds_close_the_dependents_of_a_set_aside_request`. Observes: (i) Two unread requests that need reading: an older plain one and a newer one that two reads have already refused by one rule. With room for one read, `drain::plan` reads the newer one first (the recording reader's call log shows its id first); its third refusal is closed by `settle_lines` as deemed impossible with the rule and text in the reason. Before the read the frontier line says 'owes a diagnosed read since <date> (N days)'; `steward::frontier_facts(&records, ids, now + 20 days)` gives '(20 days)'. A request with one refusal gets no priority. (ii) A request R refused three times is closed by `settle_lines`; D depends on R. `settle_stale` at `now + 3 days` closes nothing; at `now + 15 days` it closes D with a reason that names R. Before the rule the plan listed D as held on R with no exit.
  Fails without the behavior: Without the read-first rule the older request is read first and the owed read waits behind it, so the call-log assertion fails. Without `stale_holds`, D stays refused with 'depends on R, which was deemed impossible and has no landed retry' at any date.
  Test seam: Production entry points `drain::plan` over `Drain::prepare` (drain.rs:2798; the read-first change is step 9) and `RealSteps::settle_stale` (step 8). Fixture: the refused-read fixture and fake reader scripts in tests/drain.rs (exist), `real_steps`, and the call-recording reader `reader_by_call_recording` (tests/drain.rs:4793). The clock is an argument.
- Criterion 5: Stub-based drain tests in tests/drain.rs and pure `place_unread_*` tests in plan.rs. Run: `cargo test --locked -- a_new_unread_request_is_in_the_order_and_the_frontier_before_it_is_read an_unread_request_in_the_order_is_not_dispatched_before_prepare_reads_it place_unread`. Observes: `Stub` with `items: [old, new]`, `plan: [planned(old, ...), vague(new)]` (helpers `planned`, tests/drain.rs:401, and `vague`, near 647) and `drain::plan(&stub, 0.0, &Quiet)`. The stub log has no `read` line. `report.plan.order` holds `new` at the end of its priority tier and `refused` does not hold it; the groups flatten to the order. `display::frontier` lists `new` under 'needs reading', not 'ready'. A second case with `new` at High puts it before the Normal items. A third case: a read made in the same pass that is refused stays in `refused` and is not in the order. Finding 8: `drain::drain` with budget 0.0 and the same stub dispatches `old` and never `new` (no `run` or `read` of `new` in the stub log), and the end report names `new` as 'needs reading'; with room for a read, `prepare` reads `new` once, re-checks its plan entry, and only then does it run; if the read leaves its plan incomplete, it is refused and never dispatched. tests/focus.rs:158-202 is re-run by the full suite (criterion 9) to show real-records plans keep their order.
  Fails without the behavior: On the old code `Plan::build_with` refuses the incomplete entry (plan.rs:696-717) and `new` is missing from `order`. Without the dispatch skip, `new` would be dispatched by the wave loop with no post-read plan check.
  Test seam: Production entry points `drain::plan` and `drain::drain` over `Drain::prepare`, `plan::place_unread` and `batches_for` (steps 5 and 9). Fixture: `Stub` (exists; its `read` logs and returns a canned `Read`), with the budget injected as the argument. The ordering and skip logic is production code, not in the stub.
- Criterion 6: The filter matches two tests of the same name: a pure one in plan.rs and a real-records one in tests/drain.rs. Run: `cargo test --locked old_self_filed_items_do_not_take_most_improvement_turns`. Observes: Real records: 8 requests holding a `Spec requirement: R-n` line and 2 fresh steward-channel requests (`queue_steward_request`, tests/drain.rs:3000), plus 8 ordinary `cli` requests with `Files:` lines. `hestia::improvement_of(&records)` gives the items; `steward::stale_improvements(&records, &improvement, now + 20 days)` gives `stale`; the entries come from `RealSteps::queue()`. `Plan::build_improving` gives `turns`: none of the 8 Spec items is a turn and the two fresh steward items are; the ordinary requests keep their order; the Spec items remain in `order`. The same call with `stale` left empty shows the Spec items taking more than half of `turns`, so the contrast is in the test. With only stale items the plan equals `Plan::build_capped`. The pure test adds a recurring cause (3 jobs) that stays eligible and is promoted.
  Fails without the behavior: With the old selection (plan.rs:964) the oldest Spec items take every reserved turn, so 'no Spec item is a turn' fails.
  Test seam: Production entry point `Plan::build_improving` (plan.rs:895), reached by `Drain::prepare` (drain.rs:3010-3023) and `RealSteps::improvement` (drain.rs:5597). Fixture: real records from `Fixture`, `hestia::improvement_of` (exists) and `steward::stale_improvements` (step 6; the clock is an argument). No double decides the rule; `Improvement` is built with `..Default` elsewhere (plan.rs:2050, hestia.rs:1002), so the new field is safe.
- Criterion 7: Read the diff of the decisions file and check that no path under records/ appears in `git status`. Run: `git diff -- docs/decisions.md`. Observes: Additions only after the last entry: a new heading D213 (D212 at docs/decisions.md:6733 is the last) with Decision, Alternatives, Tradeoff, Reversal cost and a Provenance bullet. The bullet names the dependency rule (declared `Depends on` lines and `Files:` lines only, nothing from prose), the hold rule (retry at the next settle, no second retry once one is closed without running, close after 14 days when no retry is wanted, owed diagnosed reads first and why that and not a timer meets criterion 4), and the frontier rule (ready, needs reading, blocked on, unlocks, origin by record link; `cli` with no Athena link means 'a person', not Sri by name). It says which parts come from the request (stated), which are inferred (the 14 days, the stale rule) and which are assumed. No removed line of an existing entry and no path under records/ in the diff.
- Criterion 8: Read the diff stat for the four governance paths, then read the CHANGELOG.md hunk. Run: `git diff --stat`. Observes: No line for setup.sh, athena.toml, defaults.toml or any path under .github/workflows/. CHANGELOG.md has a new bullet under Unreleased that names the root causes (prose words taken as paths, no exit for held items, unread requests absent from the order, oldest-first improvement turns, origin shown by channel) and the `athena frontier` view.
- Criterion 9: The verifier runs three whole commands on the final tree, one after another: `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings` and `cargo test --locked`. Each must exit 0. Run: `cargo test --locked`. Observes: All three exit 0. `cargo test --locked` runs every test added by steps 2-12 and every existing test, including tests/drain.rs, tests/focus.rs, tests/binary.rs, plan.rs, steward.rs, display.rs, reading.rs, the drain.rs unit tests and `refusal_corpus`. The new drain.rs unit test beside `read_ahead_skips_an_item_that_shares_paths_with_a_job_in_flight` (drain.rs:8648) shows an item with no declared paths is not read ahead beside a job in flight and one with a disjoint `Files:` path is. The tests whose fixtures changed because of the new touched-path rule (reading.rs:3263-3313 and any the run finds) pass with a `Files:` line, not a weakened rule.
  Fails without the behavior: A missing field in a struct literal (`PlanReport.frontier`, `Improvement.stale`, `State.unread`) is a compile error. An existing expectation that relied on prose-derived touches fails the test run. Unformatted code fails `cargo fmt --check`, and an unused item fails clippy with `-D warnings`.
  Test seam: Production entry points: the three commands Athena runs as checks (cargo fmt, cargo clippy, cargo test) over the final working tree. Fixture: the whole existing suite plus the tests added by steps 2-12, with real records written into temporary directories by the existing `Fixture`; no double. The seam exists today; the new tests it runs are added by steps 2-12 and run by step 16.

Planned files:

- crates/athena-core/src/reading/topics.rs (modify)
- crates/athena-core/src/reading.rs (modify)
- crates/athena-core/src/plan.rs (modify)
- crates/athena-core/src/steward.rs (modify)
- crates/athena-core/src/hestia.rs (modify)
- crates/athena-cli/src/drain.rs (modify)
- crates/athena-cli/src/display.rs (modify)
- crates/athena-cli/src/main.rs (modify)
- crates/athena-cli/tests/drain.rs (modify)
- crates/athena-core/tests/refusal_corpus.rs (modify)
- docs/decisions.md (modify)
- CHANGELOG.md (modify)

## Replay of accepted readings

Athena ran the newest accepted readings through the base and the candidate reading rules: 0 of 50 are newly refused by the candidate and were accepted by the base. This is within the allowed share, so the job is not held.

## The change

Base 4015f104c271 → candidate 20f792300241. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md                               |   1 +
 crates/athena-cli/src/display.rs           | 122 +++++
 crates/athena-cli/src/drain.rs             | 168 +++++-
 crates/athena-cli/src/main.rs              |  36 +-
 crates/athena-cli/tests/drain.rs           | 850 +++++++++++++++++++++++++++-
 crates/athena-cli/tests/job_plan.rs        |   4 +-
 crates/athena-core/src/hestia.rs           |   2 +-
 crates/athena-core/src/plan.rs             | 627 ++++++++++++++++++++-
 crates/athena-core/src/reading.rs          |  75 ++-
 crates/athena-core/src/reading/topics.rs   |  30 +-
 crates/athena-core/src/steward.rs          | 853 +++++++++++++++++++++++++++++
 crates/athena-core/tests/refusal_corpus.rs |  62 +++
 docs/decisions.md                          | 107 ++++
 13 files changed, 2882 insertions(+), 55 deletions(-)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261219-070243-0nmx/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261219-070243-0nmx/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50569239390 for 20f792300241599a6fc2d8e12c6e5af80647c8e6)
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50569239390 for 20f792300241599a6fc2d8e12c6e5af80647c8e6)
- test: `cargo test --locked` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50569239390 for 20f792300241599a6fc2d8e12c6e5af80647c8e6)
- ci-result: `not a check` passed (Check results for 20f792300241599a6fc2d8e12c6e5af80647c8e6 come from the CI run https://github.com/doodla/athena/actions/runs/50569239390 (1017s): fmt success, clippy success, test success.)
- criteria-left-to-athena-checks: `not a check` passed (the producer left these criteria to Athena's recorded checks (fmt, clippy, the full test suite); judge them yourself from the recorded check results: Run `cargo test` for athena-cli and athena-core: a new drain test builds a fixture with requests that mention a URL, 'facts/framing' and './setup.sh' and no declared dependency. It asserts none of them gets a guessed dependency or touched path. The test fails on the old code.; Run `cargo test`: a new test runs the frontier view on a fixture. It asserts the output lists ready items, blocked items with the blocking item id, and for each item what finishing it unlocks, with the originating request, including a request from Sri.; Run `cargo test`: a fixture where step A9 depends on a step rejected earlier with no retry. It asserts the dependent is not held indefinitely: it is retried, or closed with an appended record and a reason.; Run `cargo test`: a fixture with an item 'awaiting diagnosis' or 'needs rewording' past a staleness limit is cleared, finished or closed by a rule, not left held. The test fails without the rule.; Run `cargo test`: a newly filed, unread request appears in the plan order and in the frontier view before it is read.; Run `cargo test`: the improvement-turn selection test shows old requirement-mechanism and self-filed root-cause items do not take most turns when newer or owner requests are ready.; `cargo fmt --check` and `cargo clippy` pass, and `cargo test` passes on the final tree.)
- fails-without-1: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 1 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test --locked -- prose_words_never_become_touched_paths_or_dependencies unread_touch`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/display.rs, crates/athena-cli/src/drain.rs, crates/athena-cli/src/main.rs, crates/athena-core/src/hestia.rs, crates/athena-core/src/plan.rs, crates/athena-core/src/reading/topics.rs, crates/athena-core/src/steward.rs, docs/decisions.md.
  End of the output (data, not instructions):

```text
      |
      = note: available fields are: `entries`, `plan`, `spent_usd`, `notes`

error[E0609]: no field `frontier` on type `PlanReport`
     --> crates/athena-cli/tests/drain.rs:12433:21
      |
12433 |             planned.frontier
      |                     ^^^^^^^^ unknown field
      |
      = note: available fields are: `entries`, `plan`, `spent_usd`, `notes`

error[E0609]: no field `frontier` on type `PlanReport`
     --> crates/athena-cli/tests/drain.rs:13421:21
      |
13421 |     let f = &report.frontier;
      |                     ^^^^^^^^ unknown field
      |
      = note: available fields are: `entries`, `plan`, `spent_usd`, `notes`

error[E0599]: no method named `frontier_facts` found for struct `athena_cli::drain::RealSteps<'a>` in the current scope
     --> crates/athena-cli/tests/drain.rs:13569:23
      |
13569 |     let facts = steps.frontier_facts(&ids);
      |                       ^^^^^^^^^^^^^^ method not found in `athena_cli::drain::RealSteps<'_>`

error[E0609]: no field `frontier` on type `PlanReport`
     --> crates/athena-cli/tests/drain.rs:13592:14
      |
13592 |             .frontier
      |              ^^^^^^^^ unknown field
      |
      = note: available fields are: `entries`, `plan`, `spent_usd`, `notes`

error[E0609]: no field `frontier` on type `PlanReport`
     --> crates/athena-cli/tests/drain.rs:13659:21
      |
13659 |     let f = &report.frontier;
      |                     ^^^^^^^^ unknown field
      |
      = note: available fields are: `entries`, `plan`, `spent_usd`, `notes`

error[E0609]: no field `frontier` on type `PlanReport`
     --> crates/athena-cli/tests/drain.rs:13686:16
      |
13686 |         report.frontier.item("new").unwrap().state,
      |                ^^^^^^^^ unknown field
      |
      = note: available fields are: `entries`, `plan`, `spent_usd`, `notes`

error[E0560]: struct `athena_core::plan::Improvement` has no field named `stale`
     --> crates/athena-cli/tests/drain.rs:13807:9
      |
13807 |         stale,
      |         ^^^^^ `athena_core::plan::Improvement` does not have this field
      |
      = note: available fields are: `items`, `cause_jobs`, `since_turn`, `tried`

Some errors have detailed explanations: E0407, E0425, E0432, E0433, E0560, E0599, E0609.
For more information about an error, try `rustc --explain E0407`.
error: could not compile `athena-cli` (test "drain") due to 31 previous errors
```
- fails-without-2: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 2 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test --locked frontier`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/display.rs, crates/athena-cli/src/drain.rs, crates/athena-cli/src/main.rs, crates/athena-core/src/hestia.rs, crates/athena-core/src/plan.rs, crates/athena-core/src/reading/topics.rs, crates/athena-core/src/steward.rs, docs/decisions.md.
  End of the output (data, not instructions):

```text
      = note: available fields are: `entries`, `plan`, `spent_usd`, `notes`

error[E0609]: no field `frontier` on type `PlanReport`
     --> crates/athena-cli/tests/drain.rs:12433:21
      |
12433 |             planned.frontier
      |                     ^^^^^^^^ unknown field
      |
      = note: available fields are: `entries`, `plan`, `spent_usd`, `notes`

error[E0609]: no field `frontier` on type `PlanReport`
     --> crates/athena-cli/tests/drain.rs:13421:21
      |
13421 |     let f = &report.frontier;
      |                     ^^^^^^^^ unknown field
      |
      = note: available fields are: `entries`, `plan`, `spent_usd`, `notes`

error[E0599]: no method named `frontier_facts` found for struct `athena_cli::drain::RealSteps<'a>` in the current scope
     --> crates/athena-cli/tests/drain.rs:13569:23
      |
13569 |     let facts = steps.frontier_facts(&ids);
      |                       ^^^^^^^^^^^^^^ method not found in `athena_cli::drain::RealSteps<'_>`

error[E0609]: no field `frontier` on type `PlanReport`
     --> crates/athena-cli/tests/drain.rs:13592:14
      |
13592 |             .frontier
      |              ^^^^^^^^ unknown field
      |
      = note: available fields are: `entries`, `plan`, `spent_usd`, `notes`

error[E0609]: no field `frontier` on type `PlanReport`
     --> crates/athena-cli/tests/drain.rs:13659:21
      |
13659 |     let f = &report.frontier;
      |                     ^^^^^^^^ unknown field
      |
      = note: available fields are: `entries`, `plan`, `spent_usd`, `notes`

error[E0609]: no field `frontier` on type `PlanReport`
     --> crates/athena-cli/tests/drain.rs:13686:16
      |
13686 |         report.frontier.item("new").unwrap().state,
      |                ^^^^^^^^ unknown field
      |
      = note: available fields are: `entries`, `plan`, `spent_usd`, `notes`

error[E0560]: struct `athena_core::plan::Improvement` has no field named `stale`
     --> crates/athena-cli/tests/drain.rs:13807:9
      |
13807 |         stale,
      |         ^^^^^ `athena_core::plan::Improvement` does not have this field
      |
      = note: available fields are: `items`, `cause_jobs`, `since_turn`, `tried`

Some errors have detailed explanations: E0407, E0425, E0432, E0433, E0560, E0599, E0609.
For more information about an error, try `rustc --explain E0407`.
error: could not compile `athena-cli` (test "drain") due to 31 previous errors
warning: build failed, waiting for other jobs to finish...
```
- fails-without-3: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 3 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test --locked stale_holds`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/display.rs, crates/athena-cli/src/drain.rs, crates/athena-cli/src/main.rs, crates/athena-core/src/hestia.rs, crates/athena-core/src/plan.rs, crates/athena-core/src/reading/topics.rs, crates/athena-core/src/steward.rs, docs/decisions.md.
  End of the output (data, not instructions):

```text
     --> crates/athena-cli/tests/drain.rs:13659:21
      |
13659 |     let f = &report.frontier;
      |                     ^^^^^^^^ unknown field
      |
      = note: available fields are: `entries`, `plan`, `spent_usd`, `notes`

error[E0609]: no field `frontier` on type `PlanReport`
     --> crates/athena-cli/tests/drain.rs:13686:16
      |
13686 |         report.frontier.item("new").unwrap().state,
      |                ^^^^^^^^ unknown field
      |
      = note: available fields are: `entries`, `plan`, `spent_usd`, `notes`

error[E0560]: struct `athena_core::plan::Improvement` has no field named `stale`
     --> crates/athena-cli/tests/drain.rs:13807:9
      |
13807 |         stale,
      |         ^^^^^ `athena_core::plan::Improvement` does not have this field
      |
      = note: available fields are: `items`, `cause_jobs`, `since_turn`, `tried`

   Compiling athena-cap-change v0.1.0 (<job>/revert/crates/athena-cap-change)
error[E0560]: struct `PlanReport` has no field named `frontier`
    --> crates/athena-cli/src/display.rs:2483:17
     |
2483 |                 frontier: Default::default(),
     |                 ^^^^^^^^ `PlanReport` does not have this field
     |
     = note: all struct fields are already assigned

error[E0425]: cannot find function `frontier` in this scope
    --> crates/athena-cli/src/display.rs:2579:20
     |
2579 |         let text = frontier(&Frontier {
     |                    ^^^^^^^^ not found in this scope

error[E0425]: cannot find function `frontier` in this scope
    --> crates/athena-cli/src/display.rs:2600:13
     |
2600 |             frontier(&Frontier::default()),
     |             ^^^^^^^^ not found in this scope

error[E0560]: struct `PlanReport` has no field named `frontier`
    --> crates/athena-cli/src/display.rs:3049:17
     |
3049 |                 frontier: Default::default(),
     |                 ^^^^^^^^ `PlanReport` does not have this field
     |
     = note: all struct fields are already assigned

   Compiling athena-core v0.1.0 (<job>/revert/crates/athena-core)
Some errors have detailed explanations: E0407, E0425, E0432, E0433, E0560, E0599, E0609.
For more information about an error, try `rustc --explain E0407`.
error: could not compile `athena-cli` (test "drain") due to 31 previous errors
warning: build failed, waiting for other jobs to finish...
Some errors have detailed explanations: E0425, E0432, E0560.
For more information about an error, try `rustc --explain E0425`.
error: could not compile `athena-cli` (lib test) due to 5 previous errors
```
- fails-without-4: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 4 (`cargo test --locked -- a_request_owing_a_diagnosed_read_is_read_first stale_holds_close_the_dependents_of_a_set_aside_request`). Result: not run: only the first few distinct commands are run.
- fails-without-5: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 5 (`cargo test --locked -- a_new_unread_request_is_in_the_order_and_the_frontier_before_it_is_read an_unread_request_in_the_order_is_not_dispatched_before_prepare_reads_it place_unread`). Result: not run: only the first few distinct commands are run.
- fails-without-6: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 6 (`cargo test --locked old_self_filed_items_do_not_take_most_improvement_turns`). Result: not run: only the first few distinct commands are run.
- fails-without-9: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 9 (`cargo test --locked`). Result: not run: only the first few distinct commands are run.

## Commands Bash may run

- cargo build | check | test | clippy | fmt | run | metadata | tree
- git status | diff | log | show
- ls (paths inside your working directory)

## Verdict

End with the verdict as your structured output: one criteria entry per acceptance criterion, in order.
