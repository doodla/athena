# Job 20261221-162315-mpdr: verify "Make the reading a draft; move reader to claude-fable-5-2 at medium"

## Request (verbatim)

> Priority: high
> 
> Let later agents correct the reader's first take, and move the reader to the newest model at medium effort.
> 
> Sri on 21 December: "build all five". On roles and the model, earlier: "always keep the bitter lesson in mind. Models will only get better. Don't let out harness hobble Athena. The roles are kinda just there to make sure we're thinking of stuff", and "Too many questions should be tunable. It is just a prompt after all."
> 
> What we see: the reader writes the job's contract in one pass, including a guess at which files will change, and later agents must keep to it even when evidence shows a guess is wrong; jobs then fail on the guess. On 21 December a fix was rejected because "the reading misread the request". When the contract was designed, a person approved each reading; unattended runs removed that person but kept the contract as binding. In a replay of 30 past requests, the newest model at medium effort with a tuned reader prompt kept Sri's goal on all 30, avoided all 5 recorded misreads, guessed cost right on average and asked one question per three jobs; the current reader scored lower. The tuned prompt: split work only on evidence, treat file lists as guesses, record exceptions, send follow-up questions to Sri.
> 
> Wanted: the reading is a draft. Later agents may revise scope, file lists and checks when they show evidence, and the revision is recorded with its reason. The verifier judges against Sri's words and the final revised reading. The reader runs on the newest model at medium effort with the tuned prompt. Judge it by misread rejections and by readings later revised.

## Reading (accepted by the user)

The reading becomes a draft: planner, producer and verifier may revise scope, deliverables and criteria with evidence, each revision recorded with a reason. The verifier judges against Sri's words and the final revised reading. The reader gets the tuned prompt and moves from claude-sonnet-5-5 to claude-fable-5-2 at medium effort (Sri's reply). The audience is Sri, who judges by misread rejections and readings later revised.

Assumptions:
- Code survey: read crates/athena-core/src/reading.rs (reading build and validation, reader model use at line ~707), crates/athena-core/src/verify.rs and admission.rs (deliverable and unlisted-path checks), crates/athena-core/src/introspect.rs and crates/athena-core/tests/model_roster.rs (reader model and effort read from config.models; roster test), crates/athena-cli/tests/budgets.rs and crates/athena-core/src/run_pin_tests.rs (budget line check). The exact diff-versus-deliverables code is to be found by the producer with Grep. Revision records must pass the records validation allow-list: a new record or field needs the AnyRecord/check_record_file round-trip test to cover it.
- Existing code: crates/athena-core/src/reading.rs, crates/athena-core/src/verify.rs, crates/athena-context/prompts/reader.md, crates/athena-cap-change/prompts/producer.md, crates/athena-cap-change/prompts/verifier.md, docs/decisions.md. The criteria extend these and create no parallel mechanism.
- Field meaning: athena.toml:12 models.reader = reader model; athena.toml:20 reader_effort = "medium" (already medium). producer_allowed (athena.toml:15) limits producers only, so claude-fable-5-2 is not added to it. Live value of reader is claude-sonnet-5-5 and changes to claude-fable-5-2.
- Consumers: models.reader is read in crates/athena-core/src/reading.rs:707, crates/athena-core/src/introspect.rs:2403 and crates/athena-core/tests/model_roster.rs:22; the roster test may need claude-fable-5-2 accepted, so the producer must check it.
- Prompt budgets are tight: reader.md has 2 tokens left, producer.md (change) 157, verifier.md (change) 59, planner 12. The tuned reader prompt must replace text, not add to it. If claude-fable-5-2 cannot be run by the installed Claude Code, the job states that in its output and does not silently keep the old model.
- A revision record has fields: what changed, reason, evidence, agent. Existing readings have none and keep today's rules. The revision refusal (empty reason) is new.
- Term ladder: none used. 'Revision' means a recorded change to the reading's scope, deliverables or criteria by a later agent.

## Acceptance criteria

1. [content] crates/athena-context/prompts/reader.md holds the tuned guidance (split work only on evidence, treat file lists as guesses, record exceptions, send follow-up questions to Sri); the diff shows it, and the reader set stays within 2000 tokens with the 'budget reader' line in the system facts doc updated so system_facts_budgets_match_computed passes.
2. [content] crates/athena-cap-change/prompts/producer.md and crates/athena-cap-change/prompts/verifier.md say the reading is a draft: later agents may revise scope, file lists and checks with evidence and a recorded reason; the verifier judges against Sri's words and the final revised reading. The diff shows these lines and the matching budget lines.
3. [content] A revision record (what changed, reason, evidence, agent) is added to the records types and stored with the reading. The diff-versus-deliverables check in crates/athena-core/src accepts a changed path outside the deliverables only when a revision with a non-empty reason covers it, and still refuses it otherwise. The diff shows the new type and the branch.
4. [behavior] New tests run by cargo test show: a revision round-trips with the final reading; an unlisted changed path passes with a covering revision and fails without one; a revision with an empty reason is refused. The unlisted-path test fails on the base commit. Evidence: cargo test output.
5. [behavior] The change refuses more readings in one case (a revision without a reason) and fewer in another (a covered unlisted path); the higher refusal in the first case is intended. Expected 2% of newly refused readings, because existing readings carry no revisions and keep today's rules. Evidence: cargo test output for the refusal tests.
6. [content] athena.toml models.reader is claude-fable-5-2 and models.reader_effort stays "medium"; producer_allowed is unchanged. A new appended entry in docs/decisions.md with a Provenance bullet records the model call and the draft-reading rule, without editing an existing entry. If the installed Claude Code cannot run the model, the job output says so instead of keeping the old model silently.
7. [behavior] Sri can check the reader model: a test in crates/athena-core/tests (the model_roster test or a new one) run by cargo test asserts the effective config has reader claude-fable-5-2 at effort medium and passes; it fails on the base commit.
8. [content] A doc under docs/ tells Sri how to judge the change by two measures, misread rejections and readings later revised, and names the records fields that count each. Sri can read it in the diff.
9. [behavior] cargo fmt --check, cargo clippy --all-targets and cargo test all pass on the final tree (recorded Athena checks on the same tree count).
10. [content] CHANGELOG.md has an Unreleased entry for the draft reading and the reader prompt and model change; the deliverables are the only changed paths.

## Expected deliverables

- crates/athena-context/prompts/reader.md (modify)
- crates/athena-cap-change/prompts/producer.md (modify)
- crates/athena-cap-change/prompts/verifier.md (modify)
- crates/athena-core/src/reading.rs (modify)
- crates/athena-core/src/verify.rs (modify)
- crates/athena-core/src/run_pin_tests.rs (modify)
- crates/athena-core/tests/model_roster.rs (modify)
- crates/athena-data/src/lib.rs (modify)
- docs/system-facts.md (modify)
- athena.toml (modify) (a governance file: allowed because the reading lists it)
- docs/decisions.md (modify)
- docs/design/draft-reading.md (create)
- CHANGELOG.md (modify)

## Out of scope

- Adding claude-fable-5-2 to producer_allowed or changing the producer or verifier models.
- Editing existing entries in docs/decisions.md or anything under records/.
- Changing reader effort away from medium.
- Building automatic revision by agents beyond the record, the check and the prompt wording.

## User defaults that apply

- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: Added cargo fmt, clippy and test criteria and new tests for revisions.
- outcome-check: The outcome is the check behind the work, not the activity done. For audience-facing quality, a fresh model reader that took no part in the work rates the live result as a newcomer, and a rating below 4 of 5 blocks completion. Prose-only: no loop code computes the rating yet. Here: Added a doc criterion for Sri's two measures, misread rejections and readings later revised.
- mechanism: Rules that matter are enforced by mechanism, or explicitly marked prose-only. Here: The revision rule is enforced in the deliverable check with tests, not prose only.
- behavior-evidence: Acceptance criteria must check the requested behavior happening, not that types, files or wiring exist. A protection or denial test first shows the action succeeds without the protection, as the same user and in the same environment the real component runs as (root), then shows the action is refused. It fails, not skips or passes silently, if the environment cannot enforce the protection; a file mode that root bypasses is not proof. Worked examples are in docs/design/defaults-loop.md section 3.7. Here: Behavior criteria name cargo test runs that fail on the base commit.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.


## Planned demonstrations (round 2)

A critic accepted these demonstrations before the change was made. Judge the request and the criteria first, and run each demonstration that applies to a behavior criterion. A changed file that was not planned, or a planned file that did not change, is a finding only when it leaves a criterion unshown or adds scope.

- Criterion 1: Content check by reading the reader.md diff, plus the two existing tests that guard the file. `every_role_set_is_within_its_budget` (budgets.rs:355) enforces the 2000-token cap and `system_facts_budgets_match_computed` (budgets.rs:84-120) compares each `- budget <set>:` line of docs/system-facts.md with the computed value, so a stale 'budget reader' line fails. The lib.rs:619-640 test keeps the three governance wordings. Run: `cargo test -p athena-cli --test budgets && cargo test -p athena-context reader_checks_for_governance_files_and_producer_stops_on_unlisted_ones && wc -c crates/athena-context/prompts/reader.md && grep -n -i "evidence\|guess\|exception\|question" crates/athena-context/prompts/reader.md`. Observes: reader.md holds the four tuned points: split work only on evidence, file lists are guesses later agents may revise, record exceptions in assumptions, follow-up questions go to the user through `question`. `wc -c` is at most 2815 (2809 now; the set has 2 tokens spare). The budgets tests pass with the recomputed lines. The governance wording test passes.
- Criterion 2: Content check by reading the diff, and by running the existing verifier-prompt screen and budget tests. The producer.md sentence says the reading is a draft and tells the producer to list in `revisions` (what, reason, evidence, paths) any file, scope or check it must change beyond the listed ones; a revision with no reason counts for nothing. The cap-change verifier.md sentence says: judge against the user's words and the final revised reading, whose revisions the brief lists with their reasons. The generic verifier.md line 8 adds 'and its recorded revisions' to the scope finding. The wording avoids the shapes `check_verifier_prompt` (verify.rs:1550) refuses. A new verify.rs test runs the shipped change fragment and the generic frame through `check_verifier_prompt` and asserts the draft-reading sentence is present. Run: `git diff -- crates/athena-cap-change/prompts/producer.md crates/athena-cap-change/prompts/verifier.md crates/athena-context/prompts/verifier.md docs/system-facts.md && cargo test -p athena-cli --test budgets && cargo test -p athena-core --lib verifier_prompt`. Observes: Each of the three prompt diffs shows its draft-reading line; the budget lines for producer, verifier (and planner and critic, if they move) are updated and `system_facts_budgets_match_computed` passes; the prompt screen passes.
- Criterion 3: Content check by reading the diff. It shows the `Revision` type (what, reason, evidence, agent, paths) and `Revision::validate` in records.rs; `ProducerReport.revisions` with serde default and skip-if-empty; the `AnyRecord::parse` arm; `RevisionOutput` and `ProducerOutput.revisions` in outputs.rs; `take_in_revisions`, `scope_outside` and `revision_lines` in reading.rs; and `redact_report` building the stored revisions. The grep shows producer.rs and mod.rs now call `scope_outside` and no longer call `outside_allowed_paths` directly, so the branch sits on the real path. Run: `git diff -- crates/athena-data/src/records.rs crates/athena-context/src/outputs.rs crates/athena-core/src/reading.rs crates/athena-core/src/run/mod.rs crates/athena-core/src/run/producer.rs && grep -n "scope_outside\|outside_allowed_paths" crates/athena-core/src/run/mod.rs crates/athena-core/src/run/producer.rs crates/athena-core/src/reading.rs`. Observes: One `Revision` type stored with the job's candidate report; one branch that admits an outside path only when a revision with a non-blank reason covers it, called from both production sites.
- Criterion 4: New cargo tests, all with `revision` in the name. records.rs: `a_revision_round_trips_inside_the_candidate_report` builds a Candidate2 whose `producer_report.revisions` holds one revision, serializes it with `AnyRecord::to_json`, and calls the production `check_record_file(&record.canonical_path(), bytes)` (records.rs:1474), asserting the record equals the original (the records allow-list accepts the field); `a_candidate_with_a_revision_without_a_reason_is_refused` expects `RecordError::Invalid`; `a_report_without_revisions_is_written_without_the_key` checks no 'revisions' key and that an old report text parses with an empty list. outputs.rs: `the_producer_schema_asks_for_revisions`. briefs.rs: `a_verifier_brief_lists_revisions_and_widens_the_scope_sentence` (revisions listed with their reasons; with none, the golden brief is unchanged). run_pin_tests.rs beside `outside_allowed_paths_returns_a_path_outside...` (line 1291): `a_path_outside_the_deliverables_passes_with_a_covering_revision` (changed `crates/a.rs`, `src/extra.rs`, revision paths [`src/extra.rs`] gives empty), `a_path_outside_the_deliverables_fails_without_a_revision` (gives [`src/extra.rs`]), `a_revision_with_a_blank_reason_covers_nothing` (built in memory), `a_revision_covers_a_directory_and_a_dot_slash_path`, `a_revision_with_a_blank_reason_is_refused_at_intake` (calls `take_in_revisions` with '', spaces and a tab-newline reason: all dropped; a non-blank one kept). run/tests.rs, through the real producer loop and close-time check, in the style of `scope_send_back_*` (tests.rs:5686-5901): `scope_revision_a_covered_path_lands_and_the_verifier_brief_lists_it` runs a job whose reading carries the LIMIT criterion, the fake producer adds NOTES.md and reports `revisions: [{what, reason, evidence, paths:["NOTES.md"]}]`, and asserts state Landed, (producer, verifier) = (1, 1), no '## Sent back' in the prompt, the verifier prompt contains '## Revisions to the reading', the reason and NOTES.md, and the stored candidate's `producer_report.revisions` has one entry; `scope_revision_without_a_reason_is_dropped_and_the_path_is_sent_back` uses a blank reason and asserts the send-back names NOTES.md, the job ends Failed with SCOPE_REASON_PREFIX, and the UI said a revision was dropped. The existing `scope_send_back_*` tests are the unchanged-behavior contrast. Run: `cargo test -p athena-data --lib revision && cargo test -p athena-context --lib revision && cargo test -p athena-core --lib revision`. Observes: All new tests pass on the final tree. The unlisted-path tests fail on the base as described.
  Fails without the behavior: Base commit: the unit tests do not compile (`Revision`, `scope_outside` and `take_in_revisions` do not exist). The end-to-end test `scope_revision_a_covered_path_lands_and_the_verifier_brief_lists_it` fails on base at run time: the fake producer's report carries `revisions`, `ProducerOutput` denies unknown fields (producer.rs:448-457), so the job fails with 'the producer returned no valid report'. If only the non-test code is reverted: the covered-path tests report the path as outside and fail, the blank-reason intake test finds the revision kept and fails, and the records round-trip test fails to parse the field.
  Test seam: Production entry points, all existing: `check_record_file` and `AnyRecord::parse` (records.rs:1474, 1235); `Athena::go` through `run_job` (run/tests.rs:5653), which reaches `producer_loop` (producer.rs:298) and `check_and_verify` (mod.rs:2122) with fake agents. Fakes: the `scoped` script (run/tests.rs:5597, exists) is wrapped by a new closure in the test that adds `out["revisions"]` to the Producer turn's `structured` output and records Verifier `user_prompt`s, the same way tests.rs:5632 and :5467 edit `turn.structured`; it is injected as the `script` argument of `run_job`. New production functions `take_in_revisions` and `scope_outside` are added by plan steps 4 and 5, and the unit tests call them directly with a Reading-free fixture (`paths(..)` helper, run_pin_tests.rs). The logic under test sits in the production code, not in the fake: the fake only supplies a structured report.
- Criterion 5: The same new tests as criterion 4 show both directions: refused more (a revision without a reason is dropped and the record refuses it) and refused fewer (a path covered by a revision with a reason is admitted). The newly refused share of existing readings is argued from the code and tests, not measured on real records: the only new refusal needs a revision, no existing candidate carries one (`a_report_without_revisions_is_written_without_the_key` shows an old report parses and is written back unchanged), so the expected share of existing records is 0%, below the brief's 2% estimate. I measured no replay; `records/` is absent from my snapshot. The `refusal_corpus` run is a regression guard only; I read its input-form ids and cite no result. Run: `cargo test -p athena-data --lib revision && cargo test -p athena-core --lib revision && cargo test -p athena-core --test refusal_corpus`. Observes: The blank-reason refusal tests pass, the covered-path tests pass, and the corpus and `scope_send_back_*` tests show no change for readings without revisions.
  Fails without the behavior: Without the intake rule, `a_revision_with_a_blank_reason_is_refused_at_intake` and `scope_revision_without_a_reason_is_dropped_and_the_path_is_sent_back` fail (the refusal does not happen: more refused is the intended direction). Without `scope_outside` widening, `scope_revision_a_covered_path_lands_and_the_verifier_brief_lists_it` fails (the covered path is still refused: fewer refused is the intended direction).
  Test seam: Same as criterion 4. The corpus runner `run(c)` and `refusing_check` (refusal_corpus.rs:3451-3455) exist and are untouched.
- Criterion 6: Content check. The athena.toml diff changes only line 12 to `reader = "claude-fable-5-2"`; lines 15 (producer_allowed) and 20 (reader_effort) are unchanged. The decisions.md diff only appends `## D224 · ...` after D223 (docs/decisions.md:7350) in D223's shape, with a Provenance bullet naming request 20261221-162315-mpdr, the files read, the commands run and what was not measured. The entry records the model call (reader to claude-fable-5-2 at medium, introspection moving with it), the draft-reading rule, the intake refusal, that revisions live on the candidate report, and that criterion 10 was revised by the plan's file list. The producer cannot call a model, so its report must say that it could not run `claude-fable-5-2` under the pinned Claude Code (athena.toml:60) and that the first reader run after landing is the check; it must not restore the old model. Run: `git diff -- athena.toml docs/decisions.md && grep -n "^reader\|^producer_allowed\|^reader_effort" athena.toml && grep -n "^## D224" docs/decisions.md`. Observes: One changed config line, one appended entry with a Provenance bullet, no earlier entry edited.
- Criterion 7: New test `the_reader_runs_claude_fable_5_2_at_medium_effort` in crates/athena-core/tests/model_roster.rs. It loads the repository's athena.toml with the existing `repo_file("athena.toml")` and `Config::parse` (model_roster.rs:11-22), the same parser as production, and asserts `models.reader == "claude-fable-5-2"`, `models.reader_effort == "medium"` and `producer_allowed == ["claude-haiku-5-5", "claude-sonnet-5-5"]`. The existing `the_repository_roles_cover_opus_sonnet_and_haiku` must still pass. `roles_without_sonnet_are_refused` (config.rs:1688-1708), with its `reader` edit removed, still expects `ConfigError::ModelFamily("sonnet")`. Run: `cargo test -p athena-core --test model_roster && cargo test -p athena-data --lib roles_without`. Observes: The new test and the existing roster and config tests pass.
  Fails without the behavior: On the base commit `models.reader` is claude-sonnet-5-5, so the new assertion `reader == "claude-fable-5-2"` fails.
  Test seam: Production entry `athena_data::Config::parse` on the real repository file; `repo_file` exists (model_roster.rs:11). Nothing is doubled.
- Criterion 8: Content check. The new doc says how Sri judges the change by two measures, each with the record field that counts it. (1) Misread rejections: jobs that stopped as a misread, `stopped_as_misread` (reading/retry.rs:626) over a critique's `request_reading_mismatch` (records/plan.rs:171), plus the verifier's own `request_misread` flag on the verification record. (2) Readings later revised: the candidates whose `producer_report.revisions` is non-empty, counted per job, split by each revision's `agent` and `reason`. It says how to read the two together, that only the producer writes revisions today, that criteria and check revisions are text only, that the share is zero until a producer reports one, that I measured neither base figure, and that this job's own plan revised criterion 10's list. It avoids the banned boundary words (xtask/tests/policy.rs:88-117). Run: `ls docs/design/draft-reading.md && grep -n "request_reading_mismatch\|stopped_as_misread\|revisions\|reason\|agent\|producer_report" docs/design/draft-reading.md`. Observes: The doc exists, names both measures and the fields that count them, and every field it names exists in the code. `cargo test -p xtask --test policy` passes with it.
- Criterion 9: The three recorded Athena checks on the final tree (fmt, clippy, test), cited from their recorded results, not rerun in full by the verifier. The producer runs `cargo check --all-targets --locked` after adding the fields, so the compiler lists every literal. Run: `cargo fmt --all --check && cargo clippy --all-targets --locked -- -D warnings && cargo test --locked`. Observes: All three pass on the same tree.
  Fails without the behavior: A missed `revisions` field in a `ProducerReport` literal, or a missed `revisions` field in an `AcceptedReading` literal, is a compile error, so the whole run fails; a stale budget line fails `system_facts_budgets_match_computed`; the config test panics if its stale `reader` edit stays.
  Test seam: Production entry: Athena's recorded checks. No seam is needed.
- Criterion 10: Content check. CHANGELOG.md gets one bullet at the top of Unreleased > Changed (shape of CHANGELOG.md:8-12: root cause, fix, limits, tests) for the draft reading, the producer `revisions` channel, the reader prompt and the model change, and it names the introspection side effect. The criterion's 'deliverables are the only changed paths' cannot hold literally: `git diff --stat` shows the 13 deliverables plus 12 named extra paths, each required for a compile or the mechanism, and the plan's file list says why for each. The producer's report lists each extra path with its reason (the draft-reading rule applied to this job), and draft-reading.md and D224 say so. Run: `git diff --stat && grep -n -m1 "Unreleased" CHANGELOG.md`. Observes: A changelog bullet is present; the changed path set equals the plan's file list, deliverables plus the 12 listed extras, with no other path.

Planned files:

- crates/athena-context/prompts/reader.md (modify)
- crates/athena-cap-change/prompts/producer.md (modify)
- crates/athena-cap-change/prompts/verifier.md (modify)
- crates/athena-core/src/reading.rs (modify)
- crates/athena-core/src/verify.rs (modify)
- crates/athena-core/src/run_pin_tests.rs (modify)
- crates/athena-core/tests/model_roster.rs (modify)
- crates/athena-data/src/lib.rs (modify)
- docs/system-facts.md (modify)
- athena.toml (modify)
- docs/decisions.md (modify)
- docs/design/draft-reading.md (create)
- CHANGELOG.md (modify)
- crates/athena-data/src/records.rs (modify)
- crates/athena-data/src/config.rs (modify)
- crates/athena-context/src/outputs.rs (modify)
- crates/athena-context/src/briefs.rs (modify)
- crates/athena-context/prompts/verifier.md (modify)
- crates/athena-core/src/run/mod.rs (modify)
- crates/athena-core/src/run/producer.rs (modify)
- crates/athena-core/src/run/verification.rs (modify)
- crates/athena-core/src/run/send_back.rs (modify)
- crates/athena-core/src/run/records_criteria.rs (modify)
- crates/athena-core/src/run/tests.rs (modify)
- crates/athena-core/src/introspect.rs (modify)

## Replay of accepted readings

Athena ran the newest accepted readings through the base and the candidate reading rules: 0 of 50 are newly refused by the candidate and were accepted by the base. This is within 5 points of the declared share, so the job is not held.

Declared share: 2% of newly refused readings (the job is held above the declared share plus 5 points).
Reason given for the declared share (judge whether it explains why past readings should be refused): The change refuses more readings in one case (a revision without a reason) and fewer in another (a covered unlisted path); the higher refusal in the first case is intended. Expected 2% of newly refused readings, because existing readings carry no revisions and keep today's rules. Evidence: cargo tes

## The change

Base 0d2436027a6a → candidate 5bfdee11b3aa. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md                                   |   5 ++
 athena.toml                                    |   2 +-
 crates/athena-cap-change/prompts/producer.md   |   2 +-
 crates/athena-cap-change/prompts/verifier.md   |   2 +
 crates/athena-context/prompts/reader.md        |  10 +--
 crates/athena-context/prompts/verifier.md      |   2 +-
 crates/athena-context/src/briefs.rs            |  71 ++++++++++++++--
 crates/athena-context/src/outputs.rs           |  43 ++++++++++
 crates/athena-core/src/introspect.rs           |   1 +
 crates/athena-core/src/reading.rs              |  54 +++++++++++-
 crates/athena-core/src/run/mod.rs              |  31 ++++++-
 crates/athena-core/src/run/producer.rs         |  20 +++--
 crates/athena-core/src/run/records_criteria.rs |   1 +
 crates/athena-core/src/run/send_back.rs        |   1 +
 crates/athena-core/src/run/tests.rs            | 112 +++++++++++++++++++++++++
 crates/athena-core/src/run/verification.rs     |  12 ++-
 crates/athena-core/src/run_pin_tests.rs        |  86 +++++++++++++++++++
 crates/athena-core/src/verify.rs               |  13 +++
 crates/athena-core/tests/model_roster.rs       |  14 ++++
 crates/athena-data/src/config.rs               |   4 -
 crates/athena-data/src/lib.rs                  |   2 +-
 crates/athena-data/src/records.rs              | 104 +++++++++++++++++++++++
 docs/decisions.md                              |  64 ++++++++++++++
 docs/design/draft-reading.md                   |  79 +++++++++++++++++
 docs/system-facts.md                           |   6 +-
 25 files changed, 711 insertions(+), 30 deletions(-)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261221-162315-mpdr/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261221-162315-mpdr/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/51526935563 for 5bfdee11b3aa9b8c80f6b2f8695a7ef64fa81979)
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/51526935563 for 5bfdee11b3aa9b8c80f6b2f8695a7ef64fa81979)
- test: `cargo test --locked` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/51526935563 for 5bfdee11b3aa9b8c80f6b2f8695a7ef64fa81979)
- ci-result: `not a check` passed (Check results for 5bfdee11b3aa9b8c80f6b2f8695a7ef64fa81979 come from the CI run https://github.com/doodla/athena/actions/runs/51526935563 (990s): fmt success, clippy success, test success.)
- producer-report-gaps: `not a check` passed (the producer's report was still incomplete after its send-back, so these were not confirmed by it; judge them yourself from the candidate and the recorded check results: acceptance criteria not met or not reported: "CHANGELOG.md has an Unreleased entry for the draft reading and the reader prompt and model change; the deliverables are the only changed paths.")
- criteria-left-to-athena-checks: `not a check` passed (the producer left these criteria to Athena's recorded checks (fmt, clippy, the full test suite); judge them yourself from the recorded check results: New tests run by cargo test show: a revision round-trips with the final reading; an unlisted changed path passes with a covering revision and fails without one; a revision with an empty reason is refused. The unlisted-path test fails on the base commit. Evidence: cargo test output.; The change refuses more readings in one case (a revision without a reason) and fewer in another (a covered unlisted path); the higher refusal in the first case is intended. Expected 2% of newly refused readings, because existing readings carry no revisions and keep today's rules. Evidence: cargo test output for the refusal tests.; Sri can check the reader model: a test in crates/athena-core/tests (the model_roster test or a new one) run by cargo test asserts the effective config has reader claude-fable-5-2 at effort medium and passes; it fails on the base commit.; cargo fmt --check, cargo clippy --all-targets and cargo test all pass on the final tree (recorded Athena checks on the same tree count).)
- fails-without-4: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 4 (`cargo test -p athena-data --lib revision && cargo test -p athena-context --lib revision && cargo test -p athena-core --lib revision`). Result: not run: not a plain cargo test command.
- fails-without-5: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 5 (`cargo test -p athena-data --lib revision && cargo test -p athena-core --lib revision && cargo test -p athena-core --test refusal_corpus`). Result: not run: not a plain cargo test command.
- fails-without-7: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 7 (`cargo test -p athena-core --test model_roster && cargo test -p athena-data --lib roles_without`). Result: not run: not a plain cargo test command.
- fails-without-9: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 9 (`cargo fmt --all --check && cargo clippy --all-targets --locked -- -D warnings && cargo test --locked`). Result: not run: not a plain cargo test command.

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
