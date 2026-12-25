# Changelog

All notable changes to Athena are recorded in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project uses
[Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Changed

- `athena approve-work <id> --yes` now records the request as a queued job and the work item's approval, and then hands the job to a detached worker and returns at once; before, it read the request in the caller's process first, so a caller's command time limit during the reading ended the command with no job to resume. The help of `retry` and `approve-work` now says that a command time limit ends a run made in the caller's process and leaves the job interrupted, that `--yes` without `--foreground` or `--json` returns at once with a detached worker, and that `athena status` and the worker log show it and `athena drain` or `athena retry` resume it (job 20261225-085336-qd5e, a retry of 20261104-062100-0mm4; decision D230).
  - Root cause: `approve-work` made its detach decision after the reading (`Athena::approve_work` calls `ask`), while `ask --yes` and `retry --yes` already queued first.
  - Fix: `Athena::queue_approved_work` (`crates/athena-core/src/work_decisions.rs`) makes the same checks, records the job with `queue_to_run` and commits the same approval record; `commands::approve_work` calls it through `detach_queued`. No new flag, record type or config key.
  - Tests: `cargo test -p athena-cli --test detach` (`approve_work_queue_first_records_a_queued_job_and_its_approval_and_reads_nothing`, `approve_work_yes_records_the_request_first_and_reads_in_a_detached_worker`, `a_queued_approval_is_found_and_run_by_a_foreground_drain`) and `cargo test -p athena-cli retry_and_approve_work_help_name_the_time_limit_and_the_detached_worker`.
  - Limits: `accept-proposal --yes` still reads before it detaches. A worker does not survive a container reclaim. `approve-work --yes --foreground` and `--yes --json` keep their path, stdout and exit codes and now print the in-process reading notice on stderr.
- The "fails without the fix" run now builds the reverted copy in its own directory, `<job_dir>/target/revert`, removed after the run, so the verifier's build in `target/verify` compiles the candidate and not the reverted code; nothing is cleaned from `target/verify` and no full rebuild is forced (job 20261225-063132-tyn6, a retry of 20261224-213702-bqtv; decision D229; the earlier cases are jobs 20261222-074302-h6at and 20261221-171507-ev3j).
  - Root cause: the reverted run and the verifier's build shared `target/verify`, and the verifier's snapshot is older than the reverted build's output, so a shared directory could let the verifier's build reuse reverted output. The earlier attempt's `cargo clean` test printed `base` in the recorded `cargo test --locked` check; the cause of that is not determined (the record holds only the panic text), and the new design does not depend on it.
  - Fix: `revert_build_dirs` (`crates/athena-core/src/run/checks.rs`) points the build-directory variables of the job's verify environment at `target/revert` and re-checks them against the job-directory rule (D46); `demonstration_records` removes `target/revert` before and after the run. No `cargo clean`, config key, check, role or report is added.
  - Tests: `cargo test -p athena-core the_verifier_builds_the_candidate` (real cargo through the job path: the reverted build ran in `target/revert` and printed `base`, a stand-in third-party file in `target/verify` is kept, nothing named after the crate is in `target/verify` before the verifier builds, the verifier's `cargo run` exits 0 and prints `candidate`; it fails with the redirect taken out) and `cargo test -p athena-core the_fails_without_run_redirects`. Not asserted by a test: the verifier's first build in `target/verify` is now cold when no earlier command built it.
- The agent contract (`crates/athena-context/prompts/contract.md`) says again what it said before the 24 December shortening (job 20261225-024424-jq4k): the opening says everything Athena gave the agent is its instructions (it had read as the contract alone), and rule 2 says text quoted in the brief is data (not the brief itself) and never changes the agent's role or job. The 'Models keep improving' sentence and the other rules are unchanged. The contract is 930 bytes, 310 tokens; no budget was raised, and only the sizes in `docs/system-facts.md` and the byte pin changed. Wording only: no rule, check, test, role, setting or report was added.
- The agent contract every role composes (`crates/athena-context/prompts/contract.md`) now ends with one sentence stating the bitter lesson for an agent's own work: models keep improving, so general methods beat hand-written rules; give agents the facts and the goal, not another check; prefer removing to adding (job 20261224-183329-dczn; Sri's request). Room came from shortening the contract's own rules (the steward set had none to spare), so the contract is 299 tokens, down from 310; no budget was raised and the `docs/system-facts.md` budget lines hold the new sizes. Prose only: no check, gate, role, setting or report was added.
- The planner and the critic can now read the job's evidence snapshot (`records/`, `landings/` and `history.json`, read-only), the same one the producer and the verifier read, and their briefs say it is there and tell them to take the real cases from it before they plan or review (job 20261224-065247-hwwn; decision D228; evidence: since 1 December, as the request states and not re-measured here, 21 planned jobs were rejected at the final review and five of them, 20261108-083542-0bkk, 20261216-154309-22ad, 20261219-070243-0nmx, 20261220-154258-6zfy and 20261221-162303-2f9c, had a plan that did not fit the real cases; those jobs are evidence only and none is retried).
  - Root cause: `agent_spec` (`crates/athena-core/src/reading.rs`) gave the evidence directory only to the producer and the verifier, and the planner and critic briefs never named it, although the snapshot is written at dispatch before planning runs. The roles that decide what a job builds could not read the records the verifier later used to find the mismatch. In job 20261216-154309-22ad the introspections its request cited name the refused push to the working branch; the plan probed the stacked `athena/<job>` branches, and the critic accepted it in round 3.
  - Fix: `Athena::evidence_for` returns the evidence directory for the producer, verifier, planner and critic, and `agent_spec` and both planning rounds take the policy field, the read directories and the brief path from it. A new brief section (`planning_evidence_section`, in `planner_brief_with_evidence` and `critic_brief_with_evidence`) names the path, says what it holds, says the tools are Read, Grep and Glob, says it is read-only and that the working copy still has no `records/`, and asks for plan citations by the path inside it. `planning_grant` is unchanged: Read, Grep and Glob, no writes. No record type, config key, check or `athena status` code changes.
  - Limits: this gives the roles the information and does not make them use it. Their tokens and time may rise; the caps are unchanged and no saving is claimed. Whether planned jobs are still rejected for not fitting the real cases, and what planning costs per landed job before and after, is for the person running Athena to read from the records; Sri's reply dropped a report, a rule that classes old rejections and any new check, gate or marker.
  - Tests: `cargo test -p athena-agent evidence` (`the_evidence_snapshot_may_be_read_by_the_planner_and_the_critic_and_never_written`), `cargo test -p athena-context evidence` (the planner and critic brief tests) and `cargo test -p athena-core planner_and_critic_get_the_evidence_snapshot_in_policy_and_brief` and `the_planner_and_critic_may_read_the_22ad_introspection_naming_the_refused_branch`, which fail with the old role filter.
- The steward now reviews Athena's week once every 7 days, and earlier when one area of the code keeps getting patched, and queues at most three design-level requests of its own, each with evidence (job 20261221-171507-ev3j; decision D227; the figures in the request, 51 jobs from 14 to 21 December with 21 failed or rejected, $149 of $430, are as Sri stated them and were not re-measured here).
  - Root cause: nothing read the week as a whole. The steward saw job records and commit subjects, never the files a commit changed, so it could not see one area patched again and again, and each failure got its own fix request, so the design fact under the pattern was never asked for.
  - Fix: the steward role is version 4 (`STEWARD_PROMPT`, `crates/athena-data/src/roles.rs`); no new role, record type or config key. `claim_review` (`crates/athena-core/src/steward.rs`) starts a review when 7 days have passed since the last one (the time is a file in the state directory, written when the review is claimed; the first look only writes it), or when one area (a production Rust file or its module directory) is in at least 8 commits in the window and at least twice its usual share of the 200-commit log. The brief gets a weekly review section: the log with commit times and changed files, job outcomes, interventions, restarts, `docs/design`, and the repeated causes the error review already files. `validate_items_for` enforces the cap of 3, the `review:` key, kind `repeated-failure`, the implementation rung, no brief (nobody is asked), at least two cited jobs, no "follow up" or "depends on" wording, and the length after Athena writes the `Evidence:` line. `GIT-LOG.txt` now lists commit time and changed paths from the first-parent chain through the same function as `HISTORY.txt` (`athena_git::snapshot::visible_history`), so hidden paths stay hidden.
  - How it is judged: by whether repeat patching in the named areas falls, not by how many requests are queued. Each review lists the earlier review requests and asks for the patch count since each and whether it fell, recorded as a `review-outcome:` item that queues nothing.
  - Limits: the area trigger is a proxy; on 18 to 24 December `drain.rs` was in 11 of 33 commits against 29 of 167 before and does not fire, so the first review on the real repository comes from the weekly trigger, 7 days after the first finished job on a state directory. That the model names the right area, counts the patches correctly and does not restate a cause the error review files is prose-only. The code-health review's landing count, which relies on a commit tag squash merges drop, is not changed.
  - Tests: `cargo test -p athena-core --lib steward` (`a_review_run_queues_three_of_four_requests_and_rejects_the_fourth`, `a_review_item_citing_one_instance_is_rejected`, `the_weekly_trigger_fires_after_seven_days_and_not_before`, `the_area_trigger_fires_on_a_burst_and_not_on_steady_churn`, `the_git_log_and_history_leave_out_hidden_paths`, `the_review_brief_*`), `cargo test -p athena-git`, `cargo test -p athena-data` and `cargo test -p athena-cli --test steward`.
- The error review now links each repeated cause to the job that fixed it, counts only the jobs that ran after that fix, and reports a recurrence as "the fix did not work"; a fixed cause with no later job is no longer filed again (job 20261224-010758-rknm, a retry of 20261221-162303-2f9c; evidence: request 20261221-021242-9tde repeated a cause that was already fixed; decision D226).
  - The case, as recorded: five introspections of one cause. No citing request had landed. Requests 20261110-124254-zegf and 20261110-151108-70nx were rejected, 20261110-163344-3gaa ("try again on" the second) was rejected, and the fix landed as retry job 20261219-220502-jmrc ("try again on" 3gaa) on 20 December; the citing request 20261110-174034-7xwj was then closed as superseded by it. Two of the five introspections, 20261214-205158-hn30 and 20261215-184528-xh9x, were written on 14 and 15 December about early-November jobs (20261108-083542-0bkk and 20261109-095039-c6ce). The review found no landed citing request and treated the write-ups as new, so it filed 20261221-021242-9tde.
  - Root cause: `addressing_request` (`crates/athena-core/src/hestia.rs`) looked for a landed request whose text held any one introspection id, never followed a "try again on" line or a superseded close to the job that landed, and compared the landing with the time an introspection was written, not the time of the job it describes. One cited id also made a request the fix of the whole cause.
  - Fix: `fixing_job` takes the latest landed job reached from a request filed for the cause (it cites at least one of the cause's ids, and they are a strict majority of the introspection ids it cites): the request, the jobs that retry it (`reading::retried_job`) or the job its superseded close names (`scope_guard::superseded_job`, which reads the text `superseded_why` writes). `RepeatedCause` gains `fixed_by` and `after_fix`; a sighting counts only if the job it describes ran after the landing (the job record's dispatch time, else the time in the job id). `REPEAT_JOBS` and `is_open` use those sightings once a fix exists. With fewer than two such jobs the review queues nothing and prints one `hestia` line naming the fixing job; with two or more it queues one request that names the fixing job and cites only the later introspections, and `athena status` prints "the fix did not work: job <fix> landed". A person's close still blocks filing until a newer sighting. The gate review keeps its old walk.
  - Limits: the records are read, nothing is built or run on the current code. An open retry job that is in flight is not an open request, so a filing is still possible while it runs. A job that ran across the landing counts as before it. The tests rebuild the 21 December shape from the recorded ids and outcome times, with request texts written for the test. One existing assertion changed by design: `a_landed_request_stops_addressing_a_cause_that_recurs_after_the_landing` now needs two jobs that ran after the landing to reopen the cause, where one newer write-up of an older job did before. No stage speed-up is claimed; the effect is fewer filed jobs.
  - Tests: `cargo test -p athena-core --lib hestia` (`the_december_case_*`, `the_fix_is_found_through_the_retry_line_alone`, `the_fix_is_found_through_the_superseded_close_alone`, `old_failures_written_up_after_the_fix_are_not_sightings_of_it`, `a_jobs_dispatch_time_decides_before_the_time_in_its_id`, `a_recurrence_after_the_fix_is_reported_as_the_fix_did_not_work_and_one_request_cites_the_fix`, `a_request_filed_for_another_cause_is_not_this_causes_fix`, `a_fixed_cause_with_no_later_job_queues_nothing_and_prints_one_line_naming_the_fix`), `cargo test -p athena-core --lib scope_guard`, `cargo test -p athena-core --test refusal_corpus` and `cargo test -p athena-cli display`.
- An approved request that is read again after a configuration change now keeps its approval when its capability, class of work and acceptance criteria are the same; the reader's guessed file list is ignored, and a held re-read says what differed (introspection 20261223-181918-z517; decision D225; the requests that showed it, 20261221-162257-84y5 and 20261221-162303-2f9c, waited for a hand-run `athena go` and are not redone here).
  - Root cause: `same_scope` (`crates/athena-core/src/reading.rs`) compared the deliverable paths and actions, which are the reader's guess and vary between two faithful readings, and never compared the criteria. A faithful re-read was held, and an unfaithful one that kept the same files went on.
  - Fix: `scope_differences` compares the capability, the class of work and the criteria (kind and text, whitespace collapsed, any order); `same_scope` is true when nothing differs. A limit criterion that code health writes is left out, since a measure replaces it on every reading. `dispatch` and the drain's list of work use it. When the drain holds a re-read it prints a line and the item's reason says "differs in: criteria" (or capability, class of work). The reader brief asks for the earlier criteria word for word unless the request, a reply or the rules now in force call for a change. The re-read after a misread verdict compares capability and class of work only, so it holds fewer re-reads than before.
  - Limits: the brief instruction is prose and a reader may still reword a criterion, in which case the re-read is held for a person as before; how often is not measured. Tests whose later reading differed only in its file list now differ in a criterion (`steward.rs`, `tests/drain.rs`) or in the class of work (`run/tests.rs`) and keep their assertions. No new record, config key or interactive carry-over.
  - Tests: `cargo test -p athena-cli --test drain` (`a_config_change_reread_with_only_a_different_file_list_runs_both_approved_requests`, `a_reread_with_a_changed_criterion_is_held_and_names_the_criteria`), `cargo test -p athena-core --lib same_scope_compares_capability_class_and_criteria_and_ignores_deliverables_and_limit_criteria`, `a_misread_reread_with_changed_criteria_and_deliverables_carries_on_under_flag`, `a_structural_pass_reread_whose_limit_numbers_moved_under_new_settings_is_listed_read`, and `cargo test -p athena-context --lib reader_brief_earlier_readings_tell_the_reader_to_reuse_the_criteria_verbatim`.
- The reading is now a draft, and the reader runs on `claude-fable-5-2` at medium effort with a tuned prompt (job 20261221-162315-mpdr; decision D224; evidence: a fix was rejected on 21 December because "the reading misread the request", and a replay of 30 past requests, the request's figure and not rerun here, kept the user's goal on all 30 and avoided all 5 recorded misreads).
  - Root cause: the reader wrote the job's contract in one pass, with a guess at which files would change, and later agents had to keep to it even when evidence showed the guess wrong. The contract was designed when a person approved each reading; unattended runs removed that person but kept it binding.
  - Fix: a `Revision` (what, reason, evidence, agent, paths) is stored in the candidate's `producer_report.revisions`; the producer reports them in `revisions`. `reading::scope_outside` accepts a changed path outside the deliverables only when a revision with a non-blank reason covers it, called by the producer loop and the check before verification, and still only for a reading with a limiting criterion. A revision with a blank reason is dropped when the report is taken in, and a stored candidate holding one is refused. The verifier's brief lists the revisions and counts them in its scope sentence; the change producer and verifier prompts say the reading is a draft. `models.reader` is `claude-fable-5-2` (effort stays `medium`, `producer_allowed` unchanged); the reader prompt is rewritten in place (split work only on evidence, file lists are guesses, record exceptions, follow-up questions to the user). `docs/design/draft-reading.md` says how to judge it: misread rejections and readings later revised.
  - Limits: only the producer can record a revision; a revision to a criterion or a check is text, and only `paths` is machine-checked. The error review runs on `models.reader`, so it moves to the new model too, and the `reader_usd` cap was set for the old one. The model was not run by this change; the first reader run after landing shows whether the installed Claude Code accepts it. Existing records carry no revisions, so no existing reading is newly refused (expected 0%).
  - Tests: `cargo test -p athena-data --lib revision`, `cargo test -p athena-context --lib revision`, `cargo test -p athena-core --lib revision` (`a_path_outside_the_deliverables_passes_with_a_covering_revision`, `a_path_outside_the_deliverables_fails_without_a_revision`, `a_revision_with_a_blank_reason_is_refused_at_intake`, `scope_revision_*`), `cargo test -p athena-core --test model_roster` (`the_reader_runs_claude_fable_5_2_at_medium_effort`) and `cargo test -p athena-cli --test budgets`.
- A failing test that also fails on the base commit, or fails again there when re-run, no longer counts against the job; each excused test is recorded with its reason (job 20261221-162257-84y5; evidence: about five otherwise sound jobs in the week to 21 December were rejected for a test that fails on the base too, an intermittent build-folder test among them; decision D222).
  - Root cause: `is_pre_existing` (`crates/athena-core/src/verify.rs`) excused a failed check only when every failing test was in the one baseline run's list, so a test that fails now and then on the base but passed that run was blamed on the change. Nothing recorded which tests were excused.
  - Fix: `CheckRun` gets an optional `excused_tests` list (test and reason; `docs/records.md`). After the candidate's checks, `Athena::base_rerun` re-runs only the newly failing, named tests of a failed plain `cargo test` check on a fresh snapshot of the base commit, at most 2 runs, 20 tests and 3600 s each, a red check reused from CI included; a test that fails there is excused with a reason naming the re-run, and one that passes in every re-run still blocks. The verdict reads the list (`is_pre_existing`), `judge` adds one Minor finding per check naming each excused test and its reason, and a rejected job whose only failed check is fully excused may retry from its candidate. `athena status` lists the tests excused in the most jobs, so an always-excused test shows up as its own problem.
  - Limits: no re-run for a check that is not a plain `cargo test`, that timed out, names no test, has a crash or CI marker or a doc test among its failures, or has more than 20 newly failing tests. A genuine failure pays up to 2 extra base builds, not measured. A red required `ci` check on the pull request still keeps it from merging; landing and CI are unchanged. The change refuses fewer jobs and adds no reading rule.
  - Tests: `cargo test -p athena-core --lib excused_test` (`excused_tests_verdict_*`, `excused_tests_finding_names_each_test_and_its_reason`, `excused_tests_rerun_*` including the end-to-end `excused_tests_rerun_wiring_*`, `excused_test_counts_*`) and `cargo test -p athena-data --lib excused`.
- The error review now receives the policy denials of a failed or rejected job (job 20261109-200532-2rxp; evidence: the review of job 20261031-043143-vbee blamed job size while the producer's report said the hook blocked its output file).
  - Root cause: `event_of_job` (`crates/athena-core/src/introspect.rs`) built the review input from the outcome, the verification and the producer's report, and never read an invocation's `policy_denials`, so a denied command could not be named as the cause.
  - Fix: `policy_denials_block` adds each producer and verifier invocation's denials (tool and detail) after the report, redacted in one pass and then clipped at `TEXT_CAP`, up to `DETAIL_CAP` per invocation with a more-line. Nothing is added when no invocation has a denial. How denials are recorded is unchanged.
  - Tests: `cargo test -p athena-core introspect` (`an_event_carries_the_policy_denials_of_producer_and_verifier_invocations`, for failed and rejected jobs, with redaction, clip and role filter).
- Governance file names are now matched only in a request's own words, not in the evidence an approved-work request copies in (job 20261223-114608-cxpx; it unblocks the queued homepage evidence fix, job 20261220-171405-hdva, which stays queued and is not retried here).
  - Root cause: the phrase loop over `GOVERNANCE_BY_NAMED_PATH` in `check_governance_coverage` matched the whole request, including the `## Source` and `## Evidence` sections that the steward request builder (`work_decisions::approve_request`) copies from records. A copied audience rating that quoted `./setup.sh` made the reading refuse for a file the request never asked to change, so the fix for the live homepage error was dropped as impossible.
  - Fix: `own_request_text` (`crates/athena-core/src/reading/terms.rs`) returns the text before the exact `## Source` line of a request that holds the approved-work anchor sentence, and the whole request otherwise; the check matches that text (`crates/athena-core/src/reading/checks.rs`). The deliverable-based checks, `plain_request_prose` and `check_defined_terms` are unchanged.
  - Limits: no other request changes; the check refuses fewer readings and none newly. The effect on real requests is not measured. Running the queued job is left to the drain.
  - Tests: `cargo test -p athena-core --lib a_steward_built_request` (`a_steward_built_request_whose_evidence_quotes_setup_sh_passes_the_governance_check`, with an anchorless control that is still refused, and `a_steward_built_request_whose_own_text_names_setup_sh_is_still_refused`).
- `athena priority` now accepts any open request that is not running: queued, read (proposed) or interrupted, so an urgent read request runs ahead of older high ones in plan and drain (job 20261223-074351-4dzw, a retry of 20261222-194513-16t4; decision D221, which amends D122 in its queued-only sentence and its alternative (f)).
  - Root cause: `Athena::set_priority` refused anything but a queued job, and D122 gave the reason that a read job is already planned and may be running. That does not hold: plan and drain rebuild the order from the records on every pass, `JobRecords::priority()` reads the latest priority record of a job in any state, and a running job is told apart by the process registry. The refusal text, the `priority` help text, `docs/records.md`, the priority record's doc comment and the Hestia message repeated the queued-only rule.
  - Fix at the guard (`crates/athena-core/src/reading.rs`): the job must be queued, read or interrupted, as for `athena hold`; the registry is cleaned (`reap`) so a job whose process died counts as interrupted, and a job that is still running is refused with "running now". A declined, blocked or closed job (landed included) is refused naming its state, and nothing is committed on a refusal. The five texts above now say "open request".
  - Limits: a record on a read request takes effect on the next plan or drain pass; the Hestia backfill still reprioritises only queued requests; `athena hold` is unchanged. The tier caps and the order within a tier are unchanged. Adds no refusal; it refuses fewer requests than before. The effect on real requests is not measured.
  - Tests: `cargo test -p athena-cli --test drain` (`a_priority_record_on_a_read_request_puts_it_ahead_of_older_high_ones`, `a_priority_is_set_on_an_interrupted_job_and_refused_while_a_process_works_on_it`, `a_priority_is_refused_for_a_rejected_and_for_a_landed_job`, `setting_a_priority_rejects_an_unknown_level_an_unknown_job_and_a_closed_job`) and `cargo test -p athena-core --lib a_priority` (`a_priority_record_on_a_read_job_shows_in_status_and_plan_order`, `a_priority_is_refused_for_a_declined_job_and_for_a_job_a_process_works_on`).
- A released build slot or lock now reads as free at once, even while a forked child holds a copy of its descriptor (job 20261223-032154-ewhm, a retry of 20261109-054532-zryy, 20261217-223501-6dka and 20261221-190641-h7a4). Job 20261223-054855-5t1g had polled in the `disk.rs` slot-wait test and moved the retry test off the in-loop check; the build-folder drop test still asserted right after the drop.
  - Root cause: a flock belongs to the open file description, and a child that another thread forks holds a copy of every open descriptor until it execs, so a lock its owner just closed still reads as held. Measured on the unfixed tree with 4 threads starting `sh -c :`: 1391 of 3000 slot takes and 849 of 3000 job-lock takes found a released lock busy (one run each); on the fixed tree both count 0.
  - Fix at the origin, not in one test: `Slot`, `Ticket` and `Lock` unlock explicitly on drop, and the `job_lock_held` probe unlocks the shared lock it takes (`slots.rs`, `state.rs`). `run/checks.rs` and `run/tests.rs` are unchanged; the existing polls stay valid. No refusal rule is added: 0% of past accepted readings are newly refused.
  - Information: the producer brief's shared-state section now says a new test must not share a lock file, slot directory, environment variable or marker, why a released flock can look held, and to unlock explicitly; the cli tests gain `Fixture::slot_queue` and `ForkChurn`.
  - Tests: `cargo test -p athena-core --lib while_a_copy` (five deterministic tests that hold a copy of the descriptor, which fail without the unlocks), `cargo test -p athena-core --lib fork_churn`, `cargo test -p athena-cli --test retry` (`an_in_loop_check_is_not_skipped_for_a_busy_slot_under_fork_churn`) and `cargo test -p athena-context producer_brief`.
- Two tests that failed only in the full parallel run no longer read the clock or a free slot (job 20261223-054855-5t1g, a retry of 20261223-015442-ce9j, which retried 20261222-171836-jcxr; test-only change, no production line). Root cause 1, `crates/athena-core/src/disk.rs:1441-1470` (`a_second_job_waits_for_the_build_folder_until_the_first_guard_drops` at the base): the fixed 100 ms sleep at line 1462 and the `waited` assert at line 1468 assume the waiter thread had already made its first failed try (`SlotQueue::acquire`, `crates/athena-core/src/slots.rs:195-207`: `waited` is set only after a failed try). A waiter paused longer than the sleep finds the slot free, `waited()` is false and the test fails. Forced, not observed in a parallel run: a copy of the old body whose waiter's first look sleeps 300 ms failed with `the second job waited its turn`. Root cause 2, `crates/athena-cli/tests/retry.rs:987-1011` (`a_failed_check_retries_from_the_base` at the base): the count of 3 producer runs needs the producer's advisory in-loop check run to fail so that the first attempt is sent back, and that run loses its send-back when no build slot is free (`checks.rs:179-183`), on any error (`checks.rs:432-440`) or on a timeout, which is dropped with no line (`checks.rs:518-523`). A slot held by another test's child process through an inherited descriptor is the most likely trigger of the busy slot; it was forced, not observed, and the error and timeout outcomes are from reading. Fix 1, in the `disk.rs` tests: the waiter's `stop` calls are counted and the test polls under a 30 s deadline (`wait_until`) until it has seen three, then asserts that the folder is not taken, drops the guard and asserts `waited`; each test has its own state directory. Fix 2, in `retry.rs`: the first attempt's send-back comes from an unmet criterion in the producer's own report, which does not read the in-loop run, so the count is 3 in all three outcomes; the asserts that the retry starts from the base (README.md is the base's, `greeting.txt` is absent, the send-back brief is present) are kept. This covers the class because each assertion now waits for an event it observed, or counts a step that does not depend on an advisory one. `slots.rs` and `checks.rs` are unchanged: they behave as documented. The working-copy marker (`state.rs`, `close.rs`, `land.rs`, `run/mod.rs`, `main.rs`, `lifecycle.rs`, `run/tests.rs`) is not rebuilt because D218 rejected it. New tests: `a_waiter_whose_first_look_is_slow_still_waits_for_the_guard`, `a_guard_dropped_before_the_waiters_first_look_leaves_it_with_no_wait`, `wait_until_panics_at_its_deadline` (`cargo test -p athena-core disk`); `a_failed_check_retries_from_the_base_when_the_in_loop_check_is_skipped` and the control `an_in_loop_check_send_back_is_lost_when_no_slot_is_free`, which use `SlotHoldingUi` in `crates/athena-cli/tests/common/mod.rs` to hold every build slot (`cargo test -p athena-cli --test retry`). The old retry body under that hold gave 2 producer runs and failed its count of 3.
- A read that gives no reading is now recorded as a failed invocation with the error in `detail`, and the agent's own closing words are kept when it ends without its structured output (job 20261222-112252-17b1, a retry of 20261103-015135-qhhy, which was dispatched, never verified and recorded no findings; its changes were dropped and redone). Root cause, as far as it can be shown: the stored error was always the fixed text `the reader returned no structured reading`, with no reason, and the invocation file kept outcome `success` and detail `null`, so a failed read could not be counted in the records. The stored errors themselves (the `The reader gave no usable reading:` commit bodies on the records branch) are not in the producer's copy, so no single cause of the missing reading can be named here. What was checked: `output_from_result` in `crates/athena-agent/src/claude.rs` already carries `<subtype>: <text>` for every result that did not succeed, and for a result that did succeed it dropped the closing text, which is the one place the reason was lost; the `--json-schema` argument and the stream parser (`stream.rs` keeps `text` and `structured`) hold the output as the agent sent it; the reader's cap and time limit (`reader_usd`, `reader_timeout_s` in `athena.toml`) are set to 2.00 USD and 86400 s, and a cap or time stop would show as an error or timed_out outcome with its own detail, not as a successful result without output; the reader prompt set is at its token budget and already says to end with the structured output, so it is not changed. Most likely cause, from the one shape the code leaves open (not shown from a stored error): the agent ends its turn with plain text, such as a question or a summary, and the CLI reports that as a successful result with no `structured_output`; nothing in the driver repaired it, and the text was dropped. Fix at that origin: `ClaudeCodeDriver::invoke` (`crates/athena-agent/src/claude.rs`) now calls the agent once more, with `NO_OUTPUT_NOTE` in front of the brief, when a call succeeded without its structured output (`retry_for_output`; the second call gets what the first left of the time and the budget, the two calls merge as one invocation as for the login retry, and there is no third call). Fix at the record: `fail_record` in `crates/athena-core/src/reading.rs`, called at both no-reading exits of `read_once`, sets the stored record's outcome to `error` (a record that already failed keeps its `error`, `timed_out` or `killed`) and its `detail` to the error text, so every stored read (first read, read after a correction, re-read) carries it and `athena status` prints it as `error`; and `output_from_result` now gives a successful result with no structured output the detail `no structured output after N turns: <first 300 characters of the closing text>`, with the outcome still `success` so the producer, verifier and planner paths are unchanged. The reader's error then reads `the reader returned no structured reading: <that detail>`. The next stored failure therefore names its cause; this change records the cause and does not claim to remove it, and the effect on the reader's failure rate is not measured. The detail is redacted with the other free text of the record. No reading rule is added: 0% of past accepted readings are newly refused. Tests: `cargo test -p athena-core no_structured` (a fake reader with no structured reading; the stored invocation has outcome `error` and the error text in `detail`, and keeps the agent's words) and `cargo test -p athena-agent no_structured` (the parser keeps the closing text; the detail text and its two controls; the second call runs with the note and the remaining budget, stops after one retry, and is skipped when no time is left).
- A job is now held as an environment stop when the agent login is expired and cannot renew itself, before any agent stage starts (job 20261222-080628-pyjp, a retry of 20261101-163757-483n, which was dispatched, never verified and recorded no findings; its changes were dropped and redone; decision D220). Root cause: nothing looked at the login before an agent stage, so the first sign was a 401 in the middle of a stage, after time and money were spent. Fix: `login_status_at`, `login_status_from` and `login_status` in `crates/athena-agent/src/claude.rs` read the stored login (`~/.claude/.credentials.json`) and answer `Valid` or `Expired`; `AgentDriver::login_status` has a default that answers `Valid`, and `ClaudeCodeDriver` and the deferred driver override it. `Athena::login_gate` (`crates/athena-core/src/disk.rs`) asks before the reader, at dispatch before the disk gate, and before the planner, the producer (before its baseline build) and the verifier (before the replay), the stages with their own time limits; an expired answer returns the new `LoginExpired` hold, `environment: login expired`, whose text says to re-authenticate (log in to Claude Code again). A hold at dispatch or at a reader leaves the job as it was; a hold at a later stage commits its records through `hold_for_login` (`crates/athena-core/src/run/close.rs`, built on the disk hold's `commit_hold`) with no candidate and no resume mark of its own, so the next drain retries it. `crates/athena-cli/src/drain.rs` counts it as held, labels it `environment: login expired`, and neither fails the item nor ends the run. The probe says `Expired` only when the login cannot renew itself: no non-empty refresh token and an access-token expiry inside the asked time; a refresh token, an `ANTHROPIC_API_KEY` or `CLAUDE_CODE_OAUTH_TOKEN`, a missing file or field and unreadable text all say `Valid`, so the mid-run 401 retry (unchanged) stays the fallback. Limits: the file location and field names are not verified against the pinned Claude Code, a revoked refresh token is not visible in the file, interactive `athena ask` and `athena retry`, the critic, later planning rounds, send-back passes and a second verifier run are not probed, and with the live 86400 s stage limits a login with no refresh token and under a day left is held at the first stage. The effect is not measured. No reading rule is added: 0% of past accepted readings are newly refused. Tests: `cargo test -p athena-agent login_status`, `cargo test -p athena-core login_` (the gate at dispatch, planner, producer, verifier and reader with a stub login, and a valid login that runs the producer once) and `cargo test -p athena-cli --lib login_`.
- The producer and verifier command lists now include the read-only filters `head`, `tail`, `wc` and `grep`, each `["*"]`, for both the change and the study capability (`producer_commands` and `verifier_commands` in `athena.toml`). Root cause: producers and verifiers piped output to head, tail or grep, which were on no list, so the calls were denied in most jobs of 2026-11-08 and 2026-11-09, although the brief listed the allowed commands. Fix, configuration only: four entries in each of four lists; the 'Commands Bash may run' section of the brief is generated from the lists, so it shows the new lines on its own. Limits: path confinement is unchanged, so every non-dash argument, including a grep pattern or a count, is confined to the snapshot and one that resolves outside it (such as `/etc/passwd` or `..`) is denied; a redirect after a filter is still checked, and the verifier cannot write. `sed` is not added because `sed -i` writes. No refusal rule is added, so 0% of past accepted readings are newly refused. Tests: `cargo test -p athena-agent read_only_filters`, `cargo test -p athena-agent sed_stays_denied` and `cargo test -p athena-agent shipped_lists_allow_read_only_filters_and_no_sed`.
- A new reading check, `reading::check_real_records_run` in `crates/athena-core/src/reading/surveys.rs`, refuses a behavior criterion that runs `athena status`, `athena plan` or `athena drain` against the real `records/` queue unless the request depends on job 20261030-070002-d103 (job 20261222-033257-wspy, a retry of 20261222-032142-957v, which was never verified and recorded no findings; its changes were dropped and redone). Root cause: a reader set criteria that the producer cannot run, such as "run `athena status` on the real records" (job e5sg) or `athena plan` against the real records/ queue (job sz3z), because the producer works in a copy of the repository that has no `records/`. Job 20261030-070002-d103 added the read-only evidence snapshot and `status --snapshot <evidence directory>`, which is the supported way. Fix, one `step!` line in `refusing_check` right after the timing check, and one entry in `READING_RULES` (now 16): a behavior criterion is refused when it holds an athena read command (`athena` or `athena-cli`, then at most one lone `--`, then `status`, `plan` or `drain`, as whole words) and a live-queue phrase (`real records`, `live records`, `real queue`, `live queue`, `records/ queue` or `records/ directory`). Two exemptions: a `status` command that gives `--snapshot` (the flag belongs to `status` alone, so `plan --snapshot` is still refused), and a line `Depends on 20261030-070002-d103` in the request, read with `dependency_ids_in`, which also counts the retry link of `try again on <job>`; a job id cited in prose or a `Depends on` line for another job exempts nothing. Whether that job has landed is left to the Depends-on hold at admission. A criterion that runs athena on a fixture or a temporary directory names no live-queue phrase and is accepted. The error names the criterion by number and text and gives the three repairs: depend on the job, use `status --snapshot`, or use a fixture or a temporary directory. This check refuses more readings; the higher refusal rate is intended: expected 3% of newly refused readings. That is an estimate, not measured: the records are not in the producer's copy, and the replay at verification measures the real share. Limits: the check is lexical with no reading of negation, so a criterion that names the real records and also a fixture (`on the real records, not a fixture`) is refused; a bare `athena status` with no stated live target is accepted although it reads `records/` when it runs, as are paraphrases (`the status command`, `live data`) and other subcommands; a `cargo test -p athena-cli -- status` filter written exactly that way reads as `athena status`; a content criterion runs nothing and is not looked at. The reader brief's own rule list is unchanged (the reader prompt has no room), so the reader learns the rule from the refusal text. Stored readings of queued requests with such a criterion leave the drain queue until a new read, as for any failing check. Tests: `cargo test -p athena-core real_records_run` (the e5sg and sz3z shapes refused without a Depends line and accepted with one, the exemptions, the error text, the accepted fixture, temporary directory, snapshot, job-records and content shapes, whole words, the step position and the declaration) and `cargo test -p athena-core --test refusal_corpus` (15 new cases and 14 new input forms).
- The producer brief now lists every decision whose log entry cites a file the plan expects to change (failure class behavior-change-leaves-contradicting-decision-record-caught-only-at-final-verdict, seen in six jobs: 20261010-225741-yvk0, 20261105-180339-w5h7, 20261102-223344-sqs9, 20261106-185252-bhjf, 20261108-004822-e16j and 20261215-091445-50y0; decision D219). Root cause: the only link from a decision to code was the hand-kept `[[governs]]` list of `docs/decision-links.toml`, which names one decision (D08), so the brief showed the producer almost no decisions about its files and nothing asked it to search the log for statements its change reverses; the reversal surfaced at the final verdict. Fix, information only: `citing_decisions` and `decisions_for` in `crates/athena-data/src/decision_links.rs` derive the link from the log, from each entry's backticked paths (an exact file, or a directory prefix of two or more segments; a trailing line number or `::item` is ignored; `CHANGELOG.md`, `docs/decisions.md` and `docs/decision-links.toml` are not matched), merged with the `[[governs]]` entries, each decision once, and the list's `superseded` links decide what is dropped. `Athena::governing_decisions` reads the base commit's list and log, and the section in `crates/athena-context/src/briefs.rs` prints one line per planned path with every id, with the rule: add nothing when no statement turns false; otherwise update what repeats it and append an entry with `Amends D<m>` or `Supersedes D<m>` and its `[[link]]`. The gate (`unreconciled`) still reads `[[governs]]` only, so no refusal is added and 0% of past accepted readings and jobs are newly refused. Limits: only a decision that cites the file by its full path is found, so a bare file name or a help text that no entry names by path is not covered, and the effect on producers is not measured. The earlier jobs' own changes are dropped and not redone. Tests: `cargo test -p athena-data decision_links`, `cargo test -p athena-context governing` and `cargo test -p athena-core --lib -- the_producer_prompt_names governed`.
- The producer brief now also lists the decisions whose log entries name a planned file by its file name or a trailing part of its path, such as `reading.rs` or `run/checks.rs` (job 20261223-052144-av7k; failure class behavior-change-leaves-contradicting-decision-record-caught-only-at-final-verdict, seen in seven jobs by the introspections 20261104-153423-esay, 20261106-012825-ay9k, 20261106-042756-h268, 20261106-191104-tvy1, 20261108-010633-1v8s, 20261217-223443-dqwx and 20261223-052117-bpj8; decision D223, which amends D219 in prose only).
  - Root cause: The producer's list of decisions about its files read only entries that cite a file by its full path, so a decision that names the file by its file name or a trailing part of its path was not shown, and a change that reverses it was found only at the final verdict. The log mostly names files by file name; 29 lines of it cite a bare `reading.rs`, and D122 names it no other way.
  - Fix at that origin, information only: `citing_decisions_in` and `decisions_for_in` (`crates/athena-data/src/decision_links.rs`) take the paths of the base commit's files, and a backticked token names a planned path when it is a trailing part of it, cut at a `/`, with a `.` in its last segment, that no other file of the tree and no other planned path ends with. The tree decides which names are ambiguous (`mod.rs`, `lib.rs`, `main.rs`, `checks.rs`), so no list of names is kept; `CHANGELOG.md`, `docs/decisions.md` and `docs/decision-links.toml` stay unmatched, and an empty tree gives the old behaviour. `Athena::governing_decisions` (`crates/athena-core/src/run/checks.rs`) reads the base tree with `ls_tree`; the section in `crates/athena-context/src/briefs.rs` says entries cite a path in full or by a file name or trailing part, and that a shared name is listed only for an entry that gives the full path, so the producer searches the log for it.
  - Limits: a shared name is still found only through a full path; directory names, help text no entry names, and renamed or deleted files are not matched; a heavily cited file gives a longer list; the effect on producers is not measured. The match is advice (`from_log` true); the gate (`unreconciled`) and the `[[governs]]` list are unchanged, so no refusal is added: expected share of past accepted readings newly refused, 0%.
  - Tests: `cargo test -p athena-data decision_links` (`a_decision_naming_a_planned_file_by_its_file_name_is_found`, the shared-name, always-cited, trailing-part and empty-tree cases, and `the_real_log_lists_d122_by_file_name_and_d152_for_the_planned_files`), `cargo test -p athena-context governing_decisions`, `cargo test -p athena-core --lib the_producer_prompt_names` and `cargo test -p athena-cli decisions`.
- The producer brief now tells the producer how to treat tests that touch process-wide or machine-wide state (failure class new-test-shares-global-state-order-dependent-fails-in-parallel-run; jobs 20261109-054532-zryy and 20261217-223501-6dka; decision D218). Root cause: the brief gave no guidance on such tests, so producers wrote tests for lock files, `flock`, environment variables, the current directory or inherited file descriptors that passed alone and failed in the parallel run. Fix, information only: `shared_state_tests_section` in `crates/athena-context/src/briefs.rs`, printed after the existing-tests section, says to isolate that state per test, or serialize or poll, to run the whole crate with `cargo test -p <crate>` in parallel and read the output, and to report a test criterion met only from output seen. Full-suite criteria stay left to Athena's checks. Limits: the effect on producers is not measured, and a producer can still skip the run. The working-copy marker guard of the first job and the decision links of the second are dropped and not redone. No refusal rule or check is added, so 0% of past accepted readings are newly refused. Test: `cargo test -p athena-context producer_brief`.
- The producer brief now carries the recorded shape of the jobs its request cites by id (job 20261221-134752-2kqy, a retry of 20261221-021242-9tde, whose stated cause was false). Root cause, checked against the code: the reader already received each cited job's deliverables, out-of-scope items and changed files (`prior_result_section`, test `a_follow_up_brief_carries_the_result_and_scope_of_each_named_job`), but the producer brief carried no record of cited jobs at all, so a producer that needed a fixture or a size or shape had only the request text and invented them. Fix, which is information given to the producer and no refusal rule: `ProducerInputs::cited_jobs` and `cited_jobs_section` in `crates/athena-context/src/briefs.rs` print, under `## Jobs your request cites`, one `### Job <id> (<end state>)` block per cited job with its recorded deliverables, out-of-scope items and changed files, and one sentence telling the producer to take fixtures and size or shape claims from them and not from assumption. `dispatch` in `crates/athena-core/src/run/mod.rs` fills the field with the existing `referenced_jobs` over the job's request, with the redactor and no skipped job, so a retried job (`try again on <id>`) is carried too; the retry blocks print findings only, so nothing is printed twice and the section prints no findings. Limits: at most 3 jobs (`MAX_REFERENCED_JOBS`), full ids only, a job with no recorded deliverables, out-of-scope items or changed files prints nothing, the changed-file list is capped and says how many are not listed, and all text is redacted. A brief whose request cites no job is unchanged. No refusal or matching rule is added, so 0% of past accepted readings are newly refused. Tests: `cargo test -p athena-context cited_job`, `cargo test -p athena-context a_retry_brief_lists` and `cargo test -p athena-cli --test lifecycle recorded_shape` (the stored `brief-producer.md` of a job that cites a landed job, and of a retry of a rejected one).
- The reader brief now prints how many deliverables each carried job recorded: `Allowed change scope, deliverables (N recorded):` for each retried or named job, and `Deliverables it listed (N recorded):` for the retried job's own reading. N is the length of the recorded list, and a job with none keeps its `none recorded for it` line, now with `(0 recorded)`. A plain clarity improvement in `prior_result_section` and the earlier-attempt section of `crates/athena-context/src/briefs/reader.rs`; no failure is claimed and no refusal rule is added. Tests: `cargo test -p athena-context recorded_deliverable_count` and `cargo test -p athena-context listed_deliverables_show_their_count`.
- The reader brief now carries the system facts (the shared section the planner and critic already had), so a reading no longer assumes a detached run survives a container reclaim (job 20261221-100029-2efj, a retry of 20261220-092414-8g1f; decision D217). Root cause of the failure class untracked-long-run-killed-by-container-reclaim: Athena has no supervised, automatically relaunched long runs (D213). This is a reader-brief addition and a partial mitigation for readings only; the class is not fixed and the effect on readings is not measured. No reading rule is added (0% of past accepted readings newly refused). Not built: automatic relaunch, proposed as the next request. Test: `cargo test -p athena-context the_reader_brief_carries_the_system_facts_whole`.

### Added

- An introspection that keeps an existing failure class while its own contradictions say the fit is weak is now asked the class question once more, and is flagged and left out of repeat counts if it keeps the class (job 20261221-021229-yfvy, from proposal 20261220-171034-1cbp; decision D216). Root cause: `Athena::introspect` in `crates/athena-core/src/introspect.rs` stored the model's first answer as it came, so a record such as 20261220-171014-0nm0 (class 20261017-075355-rwrh, contradiction "so the fit is weak") counted as a case of the class in every repeat count; six December records say so in their own contradictions (0nm0, x3m7, mckt, v17n, ps8v, hn30). Fix, at filing time: when the first answer is recorded with `new_class` false and a contradiction holds a weak-fit wording (`weak_fit_contradictions`: "the fit is weak", "fits weakly", "does not fit", "the match is uncertain" and six more; a contradiction that names only another registry class, by id, by the last segment of its id or by its registry name, is about that class and does not count), one more model call is made (`ask_again`), with the first prompt plus a `recheck` key that quotes the contradiction and the chosen class. No loop and no second call site. If the second answer names another class or `new`, it replaces the first and the record is not flagged. If it keeps the class, the record carries the flag `WEAK_FIT_FLAG`. If the second call or its answer cannot be used (an error, the kill switch, a failed call, no answer, an invalid or rejected answer), the first answer stands with `WEAK_FIT_FLAG` and `REASK_FAILED_FLAG` and the introspection does not fail. The second call's cost and tokens are added to the record's `evidence`. A flagged record is left out of the following until a person or a stronger model labels it with its own class (`weak_fit_pending`; an evidence-derived label never confirms, since it carries the record's own class unjudged): repeat detection and Hestia's error review (`cause_key` in `crates/athena-core/src/hestia.rs`, so also the repeated-cause section of `athena status`), the cases that proposals count and the earlier cases the model is shown (`read_records`), the `later similar task` line (`later_similar_task_line` in `crates/athena-core/src/status.rs`) and the producer brief's recurring failure classes (`counted_class_summaries`, one expression in `crates/athena-core/src/run/mod.rs`). A record without the flag, which is every stored record today, is read exactly as before. No record schema, prompt, `athena.toml` or `defaults.toml` changed; no reading rule is added (0% of past accepted readings newly refused). Limits: the weak fit is read from a fixed list of wordings, so a weak fit worded otherwise (the hn30 contradiction) is not caught; a short registry name that is also an ordinary phrase can suppress a re-ask but never causes a flag; the steward's own per-class counts are not filtered, because the steward counts failure classes itself from raw copies of the records and no code computes them (a code-counted section for it is the follow-up named in D216); a model that ignores the re-check keeps the class and the record is flagged. Tests: `cargo test -p athena-core weak_fit` (the re-ask with the shape of 0nm0 and its contradiction in the second prompt, a move to another class or a new class unflagged, one call and no flag without a weak-fit wording, five failed re-asks, the matcher over the December wordings, `read_records`, the class summaries, the later-similar-task line and the error-review test that queues one request for the control and none for the flagged pair).
- A mechanism for requirement OLY-10-03 (job 20261221-051743-t74w, a retry of 20261219-220436-8t5d, which was never verified and recorded no findings): `later_similar_task` in `crates/athena-data/src/records/introspection.rs` and a `later similar task:` line in `athena status` (`later_similar_task_line` and the `later_similar_task` field of `StatusView` in `crates/athena-core/src/status.rs`, printed by `crates/athena-cli/src/display.rs`). It counts the later landed jobs whose stored `class_of_work` is one the accepted proposal applies to. At least `MIN_LATER_SAME_CLASS_JOBS` (3, the proposal repeat threshold) of them with no recurrence on any accepted proposal gives `prevented`; a recurrence of the proposal's failure class at an earlier stage than the original (correction, then planning failure, later failure, rejection, other intervention) gives `detected earlier`; anything else gives `not shown`. Output over the real records, which hold no accepted proposal: `later similar task: not shown`. Examples from the tests: three later landed `code` jobs after an accepted `code` proposal print `later similar task: prevented`; the same three jobs with class `docs` print `later similar task: not shown` because the class differs; an accepted proposal with no later landed job prints `later similar task: not shown`. Not built: comparing the recurrence rate before and after acceptance against the class base rate. `docs/spec.toml` OLY-10-03 names the mechanism; no refusal rule is added. Tests: `cargo test -p athena-data introspection`, `cargo test -p athena-core status` and `cargo test -p athena-cli --test status_build_measurement`.
- A living critique ledger for OLY-B-S6-01 (job 20261220-184517-ztc8, a retry of 20261219-220454-h9d9, whose verifier found that a non-array `entry` reported a misleading `entry 0` and that no test covered it). `docs/critique-ledger.toml` holds `[[entry]]` tables of kind critique, improvement and open_question, one about Athena itself. `crates/athena-core/src/critique_ledger.rs` parses it strictly (unknown keys, kinds and statuses, blank fields and duplicate ids are refused) and `check_standard` needs every kind and an `athena` entry. A non-array `entry` gives the index-free `LedgerError::EntryNotArray`. The spec entry now names the mechanism, and requirements-map row S6-1 and the strategy view move to Partial. Not built: severity, impact, effort and strongest-defense fields, and any `athena status` line. Tests: `cargo test -p athena-core --test critique_ledger`, including `a_non_array_entry_is_refused_without_an_index`.
- The drain now merges a verified job's green pull request after a run that ended for low disk or an expired login (job 20261219-161326-gtjj, a follow-up on the failure class drain-ends-before-merging-green-pr-main-behind-base-later-jobs-held-for-disk; decision D214, amends D207). Root cause: a verified job's merge was decided by the run's stop reason and not by the job's state. `Drain::sweep_blocked` in `crates/athena-cli/src/drain.rs`, the gate of the start, between and end sweeps, listed `Stop::Environment`, so after an item failed twice for such a cause the end sweep returned at its first line and a green, unmerged pull request stayed unmerged exactly when a run ended early. Fix, at the gate and not for one job: `sweep_blocked` no longer blocks on an environment stop (a requested stop, a rebuild and a landed config this build cannot read still block, and an environment stop blocks while the landed config is unreadable); a blocked job's retry, which makes no model call, runs as after any other stop. `sweep_unmerged` now ends when a stop is asked for, because `set_stop` records nothing behind an environment stop. A landing the sweep makes after an environment stop (new `ItemEnd::LandedUnrated`) is rebuilt when due and not rated, and a note names the job. A landing that cannot write for lack of disk is a `not landed` note with the job id, not a failure, and the next run lists the job again. The drain module docs say the same. No refusal rule is added: 0% of past accepted readings are newly refused. Limits: the usage-limit stop was never in the gate and is unchanged; after a successful rebuild behind an environment stop the sweep goes on under the running binary. Tests: `cargo test -p athena-cli --test drain env_stop_sweep` (low disk and an expired login with different jobs, a requested stop lands nothing, a blocked job is retried and one whose retry fails is a note with its id, a stop asked for during the sweep ends it, an unreadable landed config ends it, an unrated landing is rebuilt and a failed rebuild gives `RebuildFailed`); with `Stop::Environment` back in the gate six of the seven fail.
- The planner and critic briefs now state which long runs survive a container reclaim (job 20261220-092434-q3mb, a retry of 20261219-161322-c6r8; decision D213). Root cause, failure class `untracked-long-run-killed-by-container-reclaim`: a long run killed when its container was reclaimed or restarted, whether detached or not, with nothing to relaunch it; the plans did not cause it. Fix, information only, with no refusal or admission rule: a new bullet in `docs/system-facts.md` says a long run goes through the tracked commands (`athena go`, `ask --yes`, `retry --yes`, `drain`), that `ask` and `retry` detach only with `--yes`, that a detached worker does NOT survive a reclaim, and that the run is resumed by running `athena retry <job>` or `athena drain` again. Test: `cargo test -p athena-context the_briefs_say_a_detached_worker`. Not built: automatic relaunch of the drain after a reclaim (the follow-up named in D213).
- The drain now keeps at a request that stops, and closes it with a recorded reason when it cannot be done (job 20261219-183740-48gz, a retry of 20261219-065123-x91d, which was rejected only because the unrelated test `a_failed_check_retries_from_the_base` failed in CI; that test is not edited; decision D212, amends D127). Root cause: the hold of D127 passed a line with two attempts that did not land over as "awaiting diagnosis (not built yet)", and a request whose last two reads were refused by one rule was set aside the same way, so neither had a retry, a limit or a recorded end. Fix, in the drain's stop rules: `Drain::settle` (`crates/athena-cli/src/drain.rs`) runs `Athena::settle_lines` (`crates/athena-core/src/scope_guard.rs`) in one serial step, before the queue is first listed, after each wave and once after the loop (a stop included). A line with 2 or 3 attempts that did not land gets a retry of its newest failed job queued, with the attempt number in the report; at 4 (`GIVE_UP_ATTEMPTS`) each open request of the line is closed as deemed impossible with the attempts and the last unmet criterion, or one closed request recording it is written in a single commit when none is open; with W workers a line overshoots 4 by at most W - 1. A request refused by one reading rule twice gets one more read told the rule and the refusal (`refusal_seed`, `read_seeded` in `crates/athena-core/src/reading.rs`); a third refusal closes it, naming the rule (`REFUSED_READS_GIVE_UP` = 3). Verified work waiting for the host is never retried or closed; a request on hold, a paused line and closed history are left alone; a request repeating work that landed is closed as superseded; what depends on a deemed-impossible job stays held. `athena status` shows a next step for each open request of a stopped line. Limits kept on purpose: a pull request closed unmerged keeps its line waiting; Hestia may queue a deemed-impossible cause again; a retry owed to a line with no open request is lost when the kill switch or the budget check refuses it after the drain ended, or the drain dies before settle runs (the report names `athena retry <job>`). No reading rule changed, so 0% of past accepted readings are newly refused. Tests: `cargo test -p athena-core scope_guard`, `cargo test -p athena-core reading::tests::the_refusal` and `cargo test -p athena-cli --test drain keep_at_it`, including a drain that ends in four attempts and a recorded reason, a three-worker drain bounded by 6 attempts, and a drain over old lines that leaves them alone. Not measured: how often real requests reach the limits.
- The drain now runs three jobs and two cargo commands at once, and a landed job's landing stage ends at its first landing record (job 20261219-063257-2pyh, decision D211). Request: find where a job's time goes from dispatch to main and change what limits how much work lands, judged by landed jobs per day and request-to-main time. Measured on the 20 newest landed jobs (landed 16 to 19 December): median request-to-main 511.5 minutes, of which 55.6% was the wait before the reader started, 29.9% the reader's start to the verifier's end and 14.6% the verifier's end to the host's commit on main; landed jobs were 5.8 a day over 14 to 18 December; only four pairs of those jobs ran at the same time. Change: `athena.toml` sets `[parallel] max_concurrency` to 3 (from 2) and adds `[drain.pipeline] max_check_slots = 2` (from the default 1), both inside their bounds (1 to 16, 1 to 8); the build-folder slot stays 1, so a third job reads and plans while one builds. The measurement fix: `landing_record_time` in `crates/athena-core/src/status/throughput.rs` took the newest landing record that lists a job, and later records list the same commit again, so `status --snapshot` printed `landing and rebuild` as 2845.2 minutes; it now takes the first record and prints 21.8 minutes on the same records. Checked against commit times: the first record is written 0.05 to 7.6 minutes after the host's commit on main in all 20 jobs, and the median from the verifier's end to that commit is 14.6 minutes (from `history.json` and the invocation files, not from `status`). Test helpers that copy the live `athena.toml` now leave out its `[drain.pipeline]` table (`crates/athena-core/src/run/tests.rs`, `crates/athena-cli/tests/common/mod.rs`), and `the_live_config_allows_two_jobs_at_once` asserts at least 2; the exact values are pinned by `the_live_config_raises_agent_and_build_slots`. `docs/design/agent-and-build-slots.md` is now `implemented` in part, with section 12 giving the figures: measured (the per-day counts, request-to-main for 20 jobs, the first-record lag, the stage medians), estimated (upper bounds of 21.6 landed jobs a day at one job per wave and 29.0 to 32.8 at three if landings overlap, 24.7 if serialized; the disk arithmetic of 20 to 28 GB against 17 GB usable) and inferred (a job that finishes first waits for its partner in a shared pull request). Not measured: landed jobs per day and request-to-main under the new limits, the build-folder wait, group sizes, slot directory size, and why the drain was not running a job; the container-restart, stale-build and base-failing-test incidents stay follow-up jobs. Rollback: `max_concurrency = 2`, `max_check_slots = 1`. The printed `idle between jobs` rises (16284.1 to 27774.9 minutes) because landing wait no longer counts as busy time, and Hestia's stored comparison is recomputed on the new rule, so reviews before and after are not comparable. No refusal rule changed: 0% of past accepted readings are newly refused. Tests: `cargo test -p athena-data the_live_config_raises_agent_and_build_slots`, `cargo test -p athena-core the_live_configs_build_slots_all_hold_at_once` and `cargo test -p athena-core landing_stage`; with the old `athena.toml` values the first two fail, and with `.max()` restored the two landing-stage tests fail.
- The Hades gate list report, build plan job 1 of `docs/design/hades.md` (job 20261219-041740-t1ft, a retry of 20261218-153423-v6g5, which was rejected because its list showed every reading rule as never fired). `gate_list` in `crates/athena-core/src/gate_counts.rs` takes the records and lists every check, admission rule and reading rule by name, including gates with 0 ends, with `ends`, `disagreements` and, for a reading rule, its `refusals` counted from `reading_attempt.refusal.rule` on every recorded reader invocation (not the 50-reading window of `ReadingRuleStats`). Groups: never fired (measured, ended no job, refused nothing), overruled, redundant (ended exactly the same jobs as another gate) and not measured; a reading rule is not measured when no reader invocation recorded a reading attempt and is never reported as never fired. Root cause of the earlier rejection: refusals are recorded on reader invocations, not on jobs that `gate_counts` reads. The rule names are one list each: `ADMISSION_RULES` in `admission.rs` (now also holding `build-output`, `study-outside-directory` and `study-one-directory`, which the capability crates use) and `READING_RULES` in `reading/checks.rs` (with `check_reading_size`); tests fail when a step or a violation is not listed. No record, check, refusal rule, prompt line or queue order is added: 0% of past accepted readings are newly refused. Decision D209. Tests: `cargo test -p athena-core gate_counts`. Not measured: the live counts over the real records.
- `athena drain` now lands verified jobs whose pull request is unmerged, at the start of a run before any new work and again before it ends, so a merge no longer depends on the run that opened the pull request (job 20261218-021530-9s4r; failure class drain-ends-before-merging-green-pr-main-behind-base-later-jobs-held-for-disk, 2 introspections in 2 jobs, among them 20261217-235418-r35h and 20261218-021514-9ey3). Root cause: a merge was tied to the drain run that started the job's pull request, not to the job's state. The work list a run builds when it starts (`approved_work`, `queued_work` and `interrupted_work` in `crates/athena-core/src/steward.rs`) holds only jobs that still have something to run, so a job that passed verification and then waited on its pull request (checks pending when the run's poll ended, or a landing blocked) was in no later run's list and stayed unmerged until a person ran `athena land`. Fix, at the work-list source and not for one job: `steward::landable_from` and `Athena::landable_work` (new) list, from records and the pull-request link files and with no host call, each job whose final verdict is a pass, on a drained channel, that is blocked or recorded landed with an open link and no landing record; `JobRecords::verified_pass` (`crates/athena-core/src/store.rs`) is the verdict test. A job is left out when a landed link carries it (`base_jobs`, followed down a stack), when its link is landed or merged with other content (`MergedUnverified`, which only a new job moves out), or when its line of work has an accepted attempt; a dispatched job (an unfinished attempt), a closed job that did not land, a queued request and a job on another channel are never listed. Per line only the newest job is landed and each older one is a note with its id, so a second copy of the same work cannot merge, whether or not the line is held. In `crates/athena-cli/src/drain.rs`, `Steps::unmerged` (default: none) feeds `Drain::sweep_unmerged`, called in `drain_with` after the in-flight rows and before `steps.queue()`, and after the last wave. Each job goes through the ordinary `Drain::land` and is never run again; a blocked job first has its landing retried through `Steps::run` (no model call) and is landed only if that lands it locally. The start sweep makes one look at the checks per job (`Steps::land_once`, `Lander::land_once`, `PrLander` with one attempt and no sleep); the end sweep waits once (the full poll) for the first job this run did not poll and makes one look at the rest; it skips a job this run's landing step found not landed and does not run after a requested stop, a rebuild, a config that this build cannot read or an environment stop. A job that stays unlanded is not a failure: it is a note with its job id (`Report.notes`). `queue()` and `athena plan` are unchanged (a verified job needs no plan), and no landing step, `athena.toml`, workflow or record type changed. No reading rule is added: 0% of past accepted readings are newly refused. Decision D207. Limits: a pull request a person closed on the host without merging, or an old stacked one with no `base_jobs`, cannot be told from records and is looked at in each run (once at the start, and at the end unless this run's landing step found it not landed) and noted until it is landed or its line is done; a pull request behind its base is refused by the host (the real drain does not rebase) and shows as a note with the host's words; the early-run CI wait of a landing (up to 600 s) ignores the one-look poll; with `[landing] merge_via_rest` off a green pull request stays open and is noted in every run. Tests: `cargo test -p athena-core unmerged_work` (the list from in-memory records: blocked, open, taken, merged with other content, carried down a stack, done line, older candidate, dispatched, failed, rejected, abandoned, queued, other channel), `cargo test -p athena-cli --lib unmerged_sweep` (a fake `Steps`: blocked job, notes, stop rules, the end sweep's one wait) and `cargo test -p athena-cli --test drain unmerged::` (real records and pull-request link files with a scripted lander: a waiting job is listed again and landed before queued work in the next run, a landed one is merged once, nothing is asked for a taken, closed, merged-unverified, carried or done-line job, a held line gets one landing, the concurrent drain sweeps at both ends).
- Hades is redesigned as a role that makes one cut per job, in `docs/design/hades.md`, and decision D206 (job 20261218-085718-q11n, a retry of 20261218-000436-q2fw). Request: try again on that job after its verifier found a red recorded test on an unrelated disk test, and `hestia.md` still folding Hades's cleanup into Hestia. The note states three cut kinds (unowned, never-firing or redundant checks and sensors, counted against a full gate list with overruled gates kept apart; context that changes no outcome; stuck work), the rules with what enforces each (all prose-only today), a worked stuck-line example, the boundary with Hestia, Artemis and `hestia.md` section 11, who owns cache and worktree deletion (the disk code and ordinary requests, not Hestia or Hades), alternatives and an eight-job build plan. Closing a request is a proposal to Sri. `docs/design/hestia.md` loses the fold-in, the split trigger and its delete allow-list job (header, sections 1 and 6, alternative 3, build jobs 2, 6 and 10). D206 amends D129 and D203 (two links in `docs/decision-links.toml`); the request named D204, which was already taken, so the entry is D206. `docs/spec.toml` OLY-2-13 matches. Docs only, no code: expected 0% of newly refused readings. Not measured: every relayed figure; the disk-test flake of the earlier run is out of scope.
- `athena status` and `athena drain-status` now say when the drain is gone and jobs were left interrupted, and the detached-worker notices say why to keep the default start. Request: fix the cause of the failure class untracked-long-run-killed-by-container-reclaim (9 introspections in 8 jobs, among them 20261026-100656-h9wq, 20261214-225903-mtq2 and 20261108-164918-yakx; their own scopes are not reused). Root cause: a long run tied to the lifetime of its launcher or of a reclaimable container (a time-limited foreground or background command, a container that is reclaimed) ends with it, and the caller was never told that the drain died and left jobs interrupted, nor how to resume. Detached workers and the drain's retry of interrupted jobs already exist; the missing piece was the information. Fix: `dead_drain_notice` in `crates/athena-cli/src/drain.rs` reads the pid file with `drain_state` and the interrupted list with `steward::interrupted_work` (the drain's own test, so it cannot disagree with what the drain retries); `display::dead_drain_notice` prints that the drain is not running, each interrupted job, and `athena drain` as the way to resume; `commands::status` and `commands::drain_status` print it after their usual text (human output only, JSON and exit codes unchanged). `display::run_notice` and `display::drain_notice` now say that a time-limited foreground or background launch ends the work with its launcher and that the default detached start should be kept. No notice while a drain runs or when no job is interrupted. No refusal rule, no supervisor, no record or configuration change: 0% of past accepted readings are newly refused. Limits: only `status` and `drain-status` show the notice (not `go`, `ask` or `retry`); a job another process still works on is not listed. Tests: `cargo test -p athena-cli --test drain dead_drain` (a dead pid file with an interrupted job names the job and `athena drain`; a live drain, or no interrupted job, prints nothing).
- An evidence-first method for Hades, in `docs/design/hades.md`, and decision D204. Request: Sri's relayed guidance that everything tracks against movement in the system, failures are diagnosed before an opinion is formed, and the opinion is stored and revisited as evidence arrives (jobs 20261215-091445-50y0 and 20261217-162035-bhbx). The design now has four method steps, a records source for each of the five cuts, and a Queue order section that names `athena priority <job> <level>` as the way to put Hades first today (ordering by who filed an item stays prose-only). D129 stands for Hestia's sweep; no link was added. Docs only, no code: prose-only, not enforced; expected 0% of newly refused readings.
- A design for Hades, `docs/design/hades.md`, and decision D203. Request: "Move Hades to the front with the five cuts" (job 20261217-162035-bhbx). The note states Hades's role (failure and retirement, rollback, cleanup, deprecation, safe termination), cites Sutton's "The Bitter Lesson", lists the five cuts Sri approved with their figures relayed from Sri's three reviews of 17 December (not re-measured here) and a check on the outcome for each, and records that Hades goes ahead of Athena's self-filed items; that ordering is prose-only, because the drain's sort in `crates/athena-cli/src/drain.rs` has no term for who filed an item. The OLY-2-13 row of `docs/spec.toml` points to the design. Docs only, no code, no refusal rule: expected 0% of newly refused readings. Limits: no cut is built; each is a later job.
- The reader brief now shows the reader the project's defined terms that the request uses, each with its definition and sources. Request: fix the cause of the failure class ambiguous-term-misread-as-narrow-deliverable (jobs 20261014-082328-g6vy, 20261014-174815-7bf8 and 20261017-173508-0wtc). Root cause: the reader was never shown the defined terms next to the request, so it could not check wording against the observable outcome; it learned what a term means only from a refusal after it had read, and the Hermes request of job 20261017-173508-0wtc was read with one sense of a name that `docs/ontology.toml` defines with two. Fix, where the reader's input is built: `reader_brief` in `crates/athena-context/src/briefs/reader.rs` prints a `# Defined terms in this request` section right after the request, one quoted line per ontology term whose name or alias is a whole word of the request (case-insensitive, with an optional `s` or `'s`, a multi-word name as a phrase), with its whole definition and its sources; a request that uses no defined term gets no section and a brief identical to before. `read_once` loads the terms with `repository_glossary` (`crates/athena-core/src/reading/terms.rs`) from `docs/ontology.toml` in the reader's own snapshot, through `ontology_definitions` in `crates/athena-core/src/mirrors.rs`, which shares the one TOML reader of `parse_ontology`; a missing, unreadable or invalid file gives an empty list and fails nothing. This is information, not a refusal: no check was added or changed, so expected 0% of newly refused readings follow, and no prompt file changed. Limits: the section shows only the terms the ontology defines; `publish` and `ladder` are not ontology terms, so they stay covered by the `Delivery:` and `Terms:` lines of the reading rules and their checks, and adding `publish` to the ontology needs the seven-name pin in `crates/athena-cli/tests/ontology.rs` changed; a common word such as job or Athena adds its definition to the brief; whether a reader follows the section is not measured. Tests: `cargo test -p athena-context glossary` (the definition of `Publish a first explainer page`'s term is in the brief, no section when the request uses no defined term, whole words, aliases and phrases only), `cargo test -p athena-core the_reader_brief_for` (the brief a reader receives for the Hermes request holds both senses of Hermes, a repository's own term works, a missing or invalid ontology leaves the section out and the read goes on) and `cargo test -p athena-core ontology_definitions` (the loader reads the same terms in the same order as `parse_ontology`).
- The reader brief now tells the reader that a delivery verb means a state the user can observe. Request: fix the cause of the failure class ambiguous-term-misread-as-narrow-deliverable (jobs 20261014-082328-g6vy, 20261014-174815-7bf8 and 20261017-173508-0wtc). Root cause: the reader was not told that a delivery verb (publish, deploy, share, release) means an observable outcome, such as being reachable at a URL, so the request of job 20261014-082328-g6vy ("Publish a first explainer page") was read as "a page file exists" and was refused only after the producer had worked; the other two jobs read a structural term as a narrow deliverable in the same way. `check_outcome_state` and `check_governance_coverage` already refused such readings, but `READING_RULES` named neither, so the reader learned of them only from a refusal. Fix, at the rule list every reader receives: `READING_RULES` in `crates/athena-context/src/briefs/reader.rs` goes from 14 to 15 lines; the new `Delivery:` line says publish, deploy, share and release mean a state users observe, such as a reachable URL, that a behavior criterion names it (`check_outcome_state`), and that a deploy to a URL lists its `.github/workflows` file and names it in a criterion (`check_governance_coverage`). It is information, not a refusal: neither check, `check_defined_terms`, the prompt files nor `crates/athena-core/src/reading/` changed, so 0% of past accepted readings are newly refused. The line is over 220 bytes, so the per-line bound in the brief test is 260 for it and 220 for the others, and the section bound is 3900 bytes. Limits: whether a reader follows the line, and how many refusals it prevents, is not measured; a structural term is still covered by `check_defined_terms` alone. Tests: `cargo test -p athena-context the_reader_brief_tells_the_reader_a_delivery_request_means_an_observable_state` (the brief for the request of job 20261014-082328-g6vy holds the line), `cargo test -p athena-context the_reader_brief_names_each_reading_rule_in_one_short_line` (15 rules, line for line, byte baseline), and `cargo test -p athena-core the_reader_delivery_rule_matches_the_checks_that_enforce_it`, which fails when the line, a delivery verb, an accepted state phrase, the workflows path or a check step drifts from the code that enforces them.
- The planner brief's callers list now shows the enclosing function of each call site, as `path:line in fn`. Request: fix the cause of the failure class `plan-leaves-code-answerable-questions-open-and-skips-adjacent-existing-path-fails-planning-rounds` (jobs 20261030-013555-f5qm, 20261031-030119-tw3v and 20261103-075205-wbtm, among others). Root cause: the callers list gave each call site as `path:line` alone, so the planner saw call sites without the enclosing function that contains them, and a mode path such as `[parallel] max_concurrency` into `drain_concurrent` into landing stayed hidden unless the planner found it by its own Grep; plans stopped at the first path found. Fix, where the list is computed and shown: in `crates/athena-core/src/run/planning.rs` the source scan keeps a stack of enclosing function names (free functions, methods and trait functions; a call in a closure, a nested function's parent or a macro argument gets the innermost enclosing function), `deliverable_facts` carries it into the index and `callers_of` into `CallSite::in_function` (new, in `crates/athena-context/src/briefs/planner.rs`); `callers_section` renders `path:line in fn` and then ` (test)` for test code, and a site outside any function (a `const` or `static`) reads `path:line` as before. This is information in the brief, not a refusal: no admission or critic rule is added or changed (`admission.rs` is untouched), so 0% of past readings are newly refused. Limits: still a name search, so a same-named method of another type is a false hit that now names a plausible wrapper; one level of enclosing function, and the planner follows the chain with Grep; at most 4 call sites per function are shown, production before test, with `(+N more)` for the rest, so a wrapper behind four earlier sites stays hidden. Tests: `cargo test -p athena-core deliverable_callers_name_the_enclosing_function` (`land` called from `drain_concurrent`), `cargo test -p athena-core enclosing_function` (two unrelated deliverables through a free function, a method, a macro argument and a module-level static; closure and nested function attribution), `cargo test -p athena-context a_planner_brief_shows_the_enclosing_function` and the updated `deliverable_callers_reach_the_planner_prompt`.
- The planner brief's callers list now shows the callers of each shown call site's enclosing function, and one site per distinct enclosing function. Request: retry of job 20261216-175442-e2w8, a fix for the failure class of 9 jobs such as 20261030-013555-f5qm. Root cause: the brief showed first-level callers only, capped at 4 sites, so adjacent mode paths (`[parallel] max_concurrency` into `drain_concurrent` into landing) were hidden behind the wrapper, and two calls in one wrapper took two of the four slots. Fix: `CallSite` in `crates/athena-context/src/briefs/planner.rs` gains `reached_from` and `reached_from_more`; `callers_section` prints an indented line under the function, `path:line in fn: reached from path:line in fn`, with `(+N more)`. In `crates/athena-core/src/run/planning.rs`, `deliverable_facts` indexes every call of the scanned files, `add_reached_from` fills at most 3 callers per production site (one per distinct file and function, production before test), and `callers_of` keeps one site per distinct enclosing function before the cap of 4. This is information, not a refusal: no admission or critic rule is added, so expected 0% of readings are newly refused, and `crates/athena-context/prompts/planner.md` is unchanged. Limits: a name search can have false hits; one extra level only, so the planner follows deeper chains with Grep; a wrapper behind four earlier distinct functions can still be hidden. Tests: `cargo test -p athena-core deliverable_callers_show_second_level_callers_and_one_site_per_function` and `cargo test -p athena-context a_planner_brief_shows_second_level_callers`.
- A pre-run notice for every command that runs a whole job. Request: show what a long-running command will do before it starts (failure class command-name-hides-long-run, jobs 20261102-001719-1fva and 20261213-123530-7zzm). Root cause: `approve-work`, `retry`, `ask --yes`, `accept-proposal --yes` and `go` start a whole job in the calling process with no pre-run statement of what will happen or how long it takes, so a caller with a foreground time limit could not know the limit would kill the job. Fix, at the shared run entry `go_and_report` in `crates/athena-cli/src/main.rs` (not per command): before `athena.go`, a read-only peek at records finds a proposed job with a reading and prints `display::run_notice` to stderr (so `--json` stdout stays one JSON value): the whole job runs here in this process in the foreground, an estimate (the reading's forecast `wall_time_s` p50 and p90, dispatch to the final verdict), the process id, and the liveness checks (`athena status`, `kill -0 <pid>`), plus how a time limit affects it and how to keep a job past one (`athena retry`, `nohup` or `setsid`). Not done: no detach by default, no `--run` flag and no refusal rule (Athena cannot see a caller's time limit); 0% of past readings are newly refused. Limits: the time is an estimate from a forecast; a job that is not proposed (queued, blocked, closed, unknown) gets no notice; a configuration change that forces a new reading can print the notice and then reread. Tests: `cargo test -p athena-cli --test run_notice` (approve-work, retry, go and ask `--yes` print the notice before the run; `--json` stdout stays valid JSON; no notice for an unknown or closed job), the `display` unit test of the wording, and a line for the new test target in `xtask/shard-timings.txt`.
- A design for restart tolerance, `docs/design/restart-tolerance.md`, and decision D194. Request: "Make Athena not care about restarts. Consider adopting temporal". The doc lists each step of `crates/athena-cli/src/drain.rs`, what a restart there does today and what it must do; it finds four faults (a passed job killed before its landing, the memory-only owed re-check, a kill between the push and the stored pull request link, a landed change to Athena's code with no rebuild), compares extending the records-based resume with adopting Temporal on cost, operational burden and Rust SDK maturity, and recommends extending; Temporal is not adopted. D194 amends D145 in prose only (link added in `docs/decision-links.toml`), and `docs/design/async-drain.md` gets a pointer. Docs only, no code. Limits: no kill test was run, so the "today" column is from reading code; the Temporal figures are recall, not fetched, and size estimates are labelled estimates.
- The ontology now defines the delivery verbs, so the reader's glossary gives their meaning next to the request. Request: fix the cause of the failure class ambiguous-term-misread-as-narrow-deliverable (jobs 20261014-082328-g6vy, 20261014-174815-7bf8 and 20261017-173508-0wtc). Root cause: when those jobs ran, the reader's brief held no definition of the project's terms or of a delivery verb, so request wording became the narrowest deliverable without a check against what the user will observe. Only job 20261014-082328-g6vy holds a delivery verb (its reading of "Publish a first explainer page" said only that a page file exists); the other two hold none, per the replay in D161, and are covered by `check_defined_terms` and the Hermes term. The Delivery line and the glossary were added later; the glossary's own comment named the gap that remained. Fix, as data where the glossary already reads: `docs/ontology.toml` gains the term `publish` (aliases deploy, share, release), whose definition says the goal is a state users can observe, such as a page that loads at its URL, that a behavior criterion names it, that a workflow file under `.github/workflows` that does the delivery is a governance file the reading lists and names in a criterion, and that a plain sense (sharing code between crates, releasing a lock) is not this term. It is in `UNGATED_TERMS` in `crates/athena-core/src/reading/terms.rs`, so no `Term publish:` line is required. This is information, not a refusal: no check was added or changed, so 0% of past accepted readings are newly refused. Limits: the term overlaps the Delivery line; share and release are common words, so a plain-sense request also shows the definition; published, publishing and deployed are not matched; whether readers of delivery requests change is not measured. Decision D201 (amends D165 in prose only, link added in `docs/decision-links.toml`). Tests: `cargo test -p athena-core terms` (the brief for "Publish a first explainer page on how firstmate handles work." built from the real repository root holds the defined-terms heading and the definition; each verb of `DELIVERY_VERBS` brings it; the brief built from the file without the term has no glossary), `cargo test -p athena-cli --test ontology` (the term's claims and controls) and `cargo test -p athena-core ambiguous_and_ungated_terms_cover_the_ontology`.

### Changed

- The scope guard's T5 signal now counts active agent time and not the time since dispatch (job 20261218-075623-27bm). Request: Sri's, after the Hades build line was paused by T5 ("159 minutes of agent time with no accepted candidate (flag at 60, pause at 120)", two tries, $3.37), to check that the agent is actually working. Root cause: `attempt_of` in `crates/athena-core/src/scope_guard.rs` took `agent_minutes` from `wall_time_execution`, the Athena clock from dispatch to the final verdict, so build, check, queue and landing waits between agent runs counted as agent time. Fix, where the minutes are made: `attempt_of` now reads the new `scoring::active_seconds` (`crates/athena-core/src/scoring.rs`), the merged `started_at..ended_at` intervals of the job's non-reader invocations (overlapping runs count once, as the throughput view's busy intervals do; a reader run is left out because the old clock started after reading; an interval that ends before it starts is skipped), rounded to whole minutes; a record with no such invocation falls back to its `wall_time_execution`, as before. Unchanged: the 60 and 120 thresholds, T1 to T4, the T5 flag and pause wording, `RunClock` and the stored `wall_time_execution` (it still feeds the `wall_time_s` forecast score), records, `athena.toml` and `defaults.toml`. A stored pause is recomputed from records on each read, so a line whose active time is under 120 minutes stops being paused; a line over it stays paused. No reading rule is added: 0% of past accepted readings are newly refused. Limits: one invocation that stalls until its timeout still counts in full, because an invocation record cannot tell idle from busy inside its interval; whether the two Hades attempts hold under 120 active minutes is not known from the code, since the records were not in the working copy. Tests: `cargo test -p athena-core t5_ignores_idle_elapsed_time` (159 minutes elapsed, 45 active, level none; no invocation falls back to 159 and pauses), `cargo test -p athena-core t5_still_pauses_on_130_active_minutes` (130 active pauses, 70 flags, 50 none, each with 400 elapsed), `cargo test -p athena-core t5_pause_message_keeps_its_wording`, `cargo test -p athena-core t5_thresholds_are_unchanged` and `cargo test -p athena-core active_seconds`.
- `athena ask --yes` and `athena retry --yes` now record the request first and read it, as well as run it, in a detached worker, so the reading stage no longer ends with its launcher. Request: fix the cause of the failure class untracked-long-run-killed-by-container-reclaim (9 introspections in 8 jobs; the prevention of introspection 20261026-104733-r58t, job 20261026-100656-h9wq, asks that the command start the job under an Athena-tracked, detached worker and return at once with the job id). Root cause: a long run is tied to the lifetime of its launcher (a time-limited command or a reclaimable container) because the stage before the detach point ran in the caller's process. D197 detached the run (`go_and_report` in `crates/athena-cli/src/main.rs` hands a proposed job to a worker), but `ask --yes` and `retry --yes` first read the request in the caller, with no job record until the reader returned, so a launcher that ended in the reading left nothing to resume. Fix, where the detach decision is made: `commands::ask` and `commands::retry` (`crates/athena-cli/src/commands.rs`) now ask the same `detach_wanted` rule through the new `detach_queued` (`main.rs`) BEFORE any reading. When it says detach, the new `Athena::queue_to_run` / `Athena::queue_retry` (`crates/athena-core/src/reading.rs`) record the request as a queued `cli` job with no model call, after the refusals `ask` makes before its reader (kill switch, empty or banned request, a retry's own guards, the admission budget), so each still exits 1 at once with nothing started. The new `spawn_job_worker` starts `athena go <job>` with the existing flag marker, and the command returns at once with `worker pid N · job J · log L` and the job id known. In the worker, `go_and_report` reads the queued job and, when the reading has a capability, prints it and runs the job in the same process, so the reading and the run are one tracked worker. A worker killed in its reading leaves a queued job that `athena status` lists with `athena go <job>`, `athena go` reads and `athena drain` works; one killed later leaves an interrupted job resumed by `athena retry <job>` or `athena drain`, as before. `athena status` and `athena trace` now show the ended-worker note for a queued job as well as a proposed one, so a worker that ends in its reading says why. `--foreground`, `--json`, a worker and a nested run without a scratch directory keep the in-process path (`detach_wanted` is unchanged) and now say first that the work ends with its launcher and how to resume it (`athena retry <job>`, `athena drain`; `reading_foreground_notice` and an extended `foreground_notice` in `display.rs`). An `ask --yes` or `retry --yes` job now has two commits before its run, `Queue a request: <title>` and then `Read a request: <title>`, the shape every `ask --later` job already has. The missing information was the launcher's: it was never told its process is not tracked; the change gives the whole job a tracked worker and says how to resume, and adds no refusal rule (0% of past accepted readings newly refused). D205 records the decision (extends D197 and D200). Limits: `accept-proposal --yes` and `approve-work --yes` still read in the caller (one reader call) and detach only the run; a reclaimed container still ends the worker, and `athena go <job>`, `athena retry <job>` or `athena drain` then resume it, with no supervisor added; a drain may read a queued job at the same moment as its worker, and the job lock lets one of them win. Tests: `cargo test -p athena-cli --test detach` (`retry --yes` returns with a worker pid and job id, the request is on record, and the reading and the run are in the worker's log, in its own session; a flag worker reads and runs a queued job and a user worker only reads it; refusals before the reading start no worker; status shows an ended worker for a queued job), `cargo test -p athena-core queue_to_run` (the request is recorded with no model call, and refused as `ask` refuses it), `cargo test -p athena-cli --test retry a_queued_retry` (a queued retry stands for its interrupted job and a second is refused), `cargo test -p athena-cli --bin athena the_notices` and `cargo test -p athena-cli --test run_notice` (unchanged).
- A plan critic's misread verdict now reads the request again once, as a linked retry job, instead of ending the job. Request: proposal 20261108-220029-48yj, six jobs lost this way (among them 20261027-054248-rjf1, 20261103-135304-bwqp, 20261107-031917-r96w, 20261107-110049-k8c2, 20261027-044511-q59y and 20261027-202603-9dpf). Root cause: `end_round` in `crates/athena-core/src/run/planning.rs` failed the job at once on a misread verdict, though a misread is a fault of the reading, which the reader can act on; the reader was never asked. Fix: `end_round` returns `RoundEnd::Misread` and `plan_round` returns `Planned::Misread`; `dispatch` closes the job as failed with the same text as before. Then `go_with_stages` calls the new `read_again_after_misread` (`crates/athena-core/src/run/pin.rs`), which, for a job that `stopped_as_misread` and has no earlier misread in its retry chain (new in `crates/athena-core/src/reading/retry.rs`, read from stored fields and the retry link), calls the existing `Athena::retry`, so the new reading goes through the ordinary reader path and refusal checks. The critic's explanation reaches the reader through the retry brief's earlier-attempt section, so no prompt file, reader input or budget changes. A flag caller whose new reading has the same scope plans and runs the new job; any other caller, a changed scope, or a reading refused twice gets `GoResult::Reread`. A job that is itself the reread and is judged a misread stops with the old text plus "The reading was already re-read once: job X read this request again after a misread verdict.". A job that ends by a reject, a revise in the last round or an agent failure is not read a second time. The first job stays closed as failed with its unchanged text and is introspected once; the reread is a second job ("try again on" the first), because a dispatched job's `job.json` and brief cannot be written twice under the append-only rule. In the drain, `Run.job` names the job the run ended on, so the drain lands and retries the reread and not the stopped job, adds the reread's spend, and finds the reread from the records when its run ends in an error. A handed-back reread is a proposed job on the `cli` channel, which the drain's work list runs on its next pass, as it runs any retry reading; the work list is unchanged. No refusal rule is added (0% of past accepted readings newly refused). D202 records the decision; `docs/design/job-planning.md` has a short note. Limits: whether a reread reading is accepted by the critic is not measured; the line's two-attempt hold counts the misread job and its reread. Tests: `cargo test -p athena-core a_misread_verdict_reads_the_request_again_and_carries_on` (the reader runs a second time with the critic's explanation in its brief, one introspection, the new job reaches the producer), `cargo test -p athena-core a_second_misread_stops_the_job_after_one_reread` (two reader calls, no third job), `cargo test -p athena-core an_ordinary_reject_or_a_last_round_revise_reads_the_request_no_second_time`, `cargo test -p athena-core a_misread_for_a_user_caller_hands_the_new_reading_back`, `cargo test -p athena-core a_misread_when_the_retry_cannot_start_returns_the_stopped_job_once`, `cargo test -p athena-core a_reread_the_refusal_checks_reject_or_whose_scope_changed_is_handed_back`, `cargo test -p athena-core reading::tests` (the three helpers), `cargo test -p athena-cli --test job_plan` (real committed records, history check, `RealSteps::run` for the Ok and the error arm) and `cargo test -p athena-cli --test drain misread`.
- `athena drain` now starts the drain as a detached worker in its own session and returns at once, so a drain no longer ends with the process, time limit or container that launched it. Request: fix the cause of the failure class untracked-long-run-killed-by-container-reclaim (8 introspections in 7 jobs, among them 20261026-100656-h9wq, 20261214-225903-mtq2, 20261215-194647-t3ht and 20261216-175442-e2w8). Root cause: the drain, Athena's longest run, ran its whole loop inside the process that launched it, so its lifetime was that process's; a background command with a time limit, a hangup or a reclaimed container ended it. The job commands were detached by D197, and the drain was the one long run left in the launcher. Fix, where the drain is started (`commands::drain` in `crates/athena-cli/src/commands.rs`, with the marker in `main.rs`): the same `detach_wanted` rule as for a job decides, and a plain `athena drain` starts `athena drain` as a worker (no input, output appended to `drain.log` in the state directory, marker `ATHENA_DRAIN_WORKER=1`, read only by `drain`, started from `/proc/self/exe` on Linux), which calls `setsid` first. The command returns exit 0 once the worker holds `drain.pid`, and prints `worker pid N · drain · log PATH` on stdout and `display::drain_notice` on stderr (build, log, `athena drain-status`, `athena drain-stop --wait`, `--foreground`). A stale build or a live drain is refused before anything starts (`drain::refuse_start`, the same texts as `drain::guarded`, which is unchanged and still takes the pid file in the worker); a worker that ends before the pid file with an end line of 0 or 2 (an empty queue, say) is a drain that finished at once, and exits 0, and any other early end is an error with the log tail read from after the start offset. `--foreground`, `--json`, a worker itself and a nested run without `ATHENA_SCRATCH_DIR` run the drain in the calling process as before (with a notice that a time limit ends it); a drain that rebuilt itself carries on with `--foreground`, so the new image keeps its pid file. `athena drain-restart` now starts its drain through the same `wiring::spawn_worker` (moved from `commands.rs`, which also treats a worker that ended right after its `setsid` as started, and gives a generic `--foreground` hint), so the restarted drain also leads its own session; `wiring::spawn_detached` is removed. A worker killed anyway (a container reclaim) leaves a dead pid file, which the next `athena drain` replaces, and it resumes the dispatched jobs through the existing `interrupted_work`; no custody record, heartbeat or supervisor is added, and no refusal rule (0% of past accepted readings newly refused). D200 records the decision. Limits: a session is not a container, so a reclaimed container still ends the worker; `--json` callers keep the old exposure; the command's exit code is 0 for a started drain, and the drain's own code is the end line in `drain.log`; Unix only. Tests: `cargo test -p athena-cli --test detach` (the drain starts a session-leader worker and returns; it stays alive, with its pid file, after its launcher's process group is killed, and ends on the stop file; `--foreground`, `--json` and the worker marker run in-process, stray markers change nothing; a second drain is refused), `cargo test -p athena-cli drain_detach_inputs`, `cargo test -p athena-cli refuse_start` and `cargo test -p athena-cli detached_worker`.
- `athena drain` now carries a verified job that went stale onto the new branch tip, once, instead of ending it as failed. Request: a retry of job 20261216-121048-gg00, to land stale jobs whose files do not overlap what landed (this is job 20261216-203231-gkya). Root cause, from the records of seven stale jobs (20261108-142640-egnb, 20261108-110309-qbwe, 20261108-063602-h7je, 20261107-224504-k8mh, 20261106-081018-0j4b, 20261106-042815-ntc7 and 20261106-030952-0f7a): the landing step reports a job stale whenever governed content on the branch differs from the job's base, whichever files changed, and the drain then did nothing with the verified work. In the four whose first changing commit is a recorded job landing, three share no file with that landing beyond the changelog and decision log (egnb, qbwe, ntc7): they went stale from a sibling's landing of other files, not from overlap; one (0j4b) shares `crates/athena-core/src/checks.rs`. The first change of the other three (h7je, k8mh, 0f7a) is a commit with no job trailer and no file list, so their overlap is not known; later landings were not compared. `athena retry` already merges a stale job's kept candidate onto the tip, with no planner or producer run when the merge is clean, but the drain retried only rejected, failed and timed out jobs, so a stale item's second attempt ran a closed job and ended failed. Fix, in the drain (`crates/athena-cli/src/drain.rs`): when a run ends stale and an attempt is left, `Steps::stale_changes` (real steps: the new `Athena::stale_changes` in `crates/athena-core/src/run/mod.rs`) says whether the retry can merge the job's kept candidate, and if so the item is read again as a retry once. The merged tree is checked and verified again, and lands by the unchanged rule that the landed content equals the verified content. The governed paths that changed on the branch are the new `land::governed_changes_since`: `diff-tree` paths whose class under the base's rules is governed (`athena_git::attrs::classify`), that is everything except `records/` and the owner's paths. The drain compares them with the job's paths by its existing rule (`stale_paths`) and notes whether they are disjoint, overlap (the shared paths are named) or are of unknown scope (the job changed only shared files); the retry is the same in each case, and git's merge decides whether a producer runs. The stale attempt does not count toward the line's hold for its own retry, and a second stale outcome ends the item. D198 records the decision (it amends D10); `docs/design/parallel-jobs.md` is updated. Not done: no serializing of jobs by deliverables, no change to the landing rule, `athena land`, `athena.toml` or `defaults.toml`, and no retry of the seven jobs themselves. Limits: how many of the seven would have landed is not measured; all seven and the four sibling jobs changed `CHANGELOG.md`, so a retry may meet a text conflict there and start a producer; a serial drain (`max_concurrency` 1) is unchanged unless a run returns stale, which a hand commit of governed content, a branch switch, a moved classification or a records replay conflict also cause, and those items are now carried too; a carry costs a reading plus checks and a verifier run (more with a producer); the core and the drain are tested apart and no test joins the real drain to a real stale job; the core tests use the recorded file shapes of two of the seven jobs with made-up contents and agents. No refusal rule is added. Tests: `cargo test -p athena-core governed_changes_since` (the governed paths of a branch with a sibling landing, records, an owner file and a hand edit; a readonly path; the base's rules), `cargo test -p athena-core stale_carry_tests` (a job stale from a disjoint landing is carried and lands with no new producer run, its checks and verifier run again on the merge; an overlapping one gets one retry with the request kept and nothing landed before it is verified) and `cargo test -p athena-cli stale_carry_tests` (a stale job is carried and lands; an overlapping one gets exactly one retry and a second stale ends it; a held line still gets the one carry; no carry when none is possible; a drain with no stale job logs as before; a candidate of only shared files is noted as unknown scope).
- A command that runs a job now hands it to a detached worker in its own session and returns at once, so the job no longer ends with the process, time limit or container that started it. Request: a retry of the failure class untracked-long-run-killed-by-container-reclaim (7 introspections in 6 jobs, among them 20261026-100656-h9wq, 20261214-225903-mtq2 and 20261216-010126-w2f3). Root cause: `go`, `ask --yes`, `retry --yes`, `accept-proposal --yes` and `approve-work --yes` all pass through `go_and_report` in `crates/athena-cli/src/main.rs`, which ran the whole job inside the launching command's own process, so the job's lifetime equalled the caller's; the pre-run notice (below) only advised `nohup` and `setsid`, and the failure recurred. Fix, in that one shared function and not per command: for a proposed job with a capability reading, `go_and_report` starts `athena go <job>` as a worker (no input, output appended to `<state>/workers/<job>.log`, marker `ATHENA_JOB_WORKER=<user|flag>` carrying the original `AcceptedBy`, started from `/proc/self/exe` on Linux), which calls `rustix::process::setsid` first; the command returns exit 0 only once the worker leads its own session, and prints `worker pid N · job ID · log PATH` on stdout and the reworded `run_notice` on stderr (the old text is now `foreground_notice`). The worker writes `athena worker: pid P, session S` first and `athena worker: ended, exit code N` last; `StateDir::worker_note` (`crates/athena-core/src/state.rs`) reads the end line, and `athena status` and `athena status <job>` show `worker ended, exit code N: error: ... (log PATH)` on a proposed job that no process holds (new `JobLine.worker` and `JobTrace.worker`, absent from JSON otherwise), so a worker refused before it dispatched is not a bare `proposed`. A new global `--foreground` runs the job in the calling process as before; `--json`, worker mode and a nested run without `ATHENA_SCRATCH_DIR` also stay in-process. The kill switch and the job lock are checked before the worker starts, so those refusals still show at once with exit 1. A worker killed after it dispatched leaves the job `interrupted` in `athena status`, and `athena retry` and the drain resume it, unchanged; no custody record, heartbeat or supervisor is added. This reverses the earlier choice, recorded in the pre-run notice item below, not to detach by default. No refusal rule is added: 0% of past accepted readings are newly refused. D197 records the decision, including that `rustix` (already locked) is declared in `crates/athena-cli/Cargo.toml` and not in the workspace table. Limits: a session is not a container, so a reclaimed container still ends the worker (then `athena retry` resumes the job); a worker killed before it dispatched leaves a plain `proposed` job; `--json` callers keep the old exposure; an error in the worker reaches the caller through the log and `athena status`, not the exit code; logs stay in `<state>/workers/`; Unix only. Tests: `cargo test -p athena-cli --test detach` (each run command starts a session-leader worker and returns; a job survives the kill of its launcher's process group and reaches a closing record; a refused worker shows as ended in status and trace; `--foreground`, worker mode, `--json`, closed and unknown jobs, nested without a scratch directory, the kill switch and a stray marker keep their behavior), `cargo test -p athena-cli --lib the_run_notice`, `cargo test -p athena-cli --bin athena detach_wanted`, `cargo test -p athena-core worker_note`; `tests/run_notice.rs` and `tests/binary.rs` pass `--foreground` to keep testing the in-process run, and `xtask/shard-timings.txt` has a line for the new test target.
- The rebuild of the local branch after a merge now keeps the work-branch heads already pushed, so the next push of such a branch is a fast-forward, and the branch moves only after the pushes succeed. Request: a retry of job 20261216-121001-n2d5 (this is job 20261216-124855-1ebq), after landing pushes were refused as non-fast-forward and had to be merged by hand. Root cause: the remote work-branch head was not an input to the post-merge rebuild, and the push was treated as the last step. `resync_tip` replayed a later job's landing commit `X`, already pushed as `athena/<job>`, onto the host's squash as a new commit `X'` with no link to `X`, and the local branch moved before anything was pushed. Fix, in `crates/athena-core/src/land.rs` and `gh/landing.rs` (`gh/mod.rs` is untouched): `after_merge` calls the new `Athena::rebuild_after_merge`, which reads the heads of the work branches of the job landings it replays; `resync_tip_keeping` inserts, before a landing whose branch holds exactly that commit, one keep commit (the tree of the rebuilt tip, parents the tip and `X`) and replays `X` on it, so `X'` has `X` as an ancestor. Each such branch is pushed as a plain fast-forward guarded by `check_push`, outside the repository lock, and only then does `reset_keep` move the branch, after the head is checked again under the lock. Exits: no keep applies, no origin, or a pending cutover is the old single locked step with nothing pushed; a push refused for a branch, or a head that moved, is an error that says the merge is done, names the branch, says the local branch is unchanged and that `athena land <job>` runs the rebuild again; an earlier push is adopted on the rerun. `resync_tip` and `resync_onto_merge` keep their signatures. Limits: a keep is made only when the gate's own cutover state is shown (`[history] cutover_job` at the head, `cutover_state` is `Shown`, its `c0` an ancestor of the head); only the branches of stacked jobs whose landing commit is replayed are kept, not the merged job's own branch; only the replayed landing and the keep commit are published, not records-only or intervention commits; a branch holding an early candidate or a pushed fix gets no keep; the next pull request's range holds the earlier landing, the old landing, the keep and the replayed landing. The test jobs are built with test helpers, not through `ask` and `go`, so their commits can differ from the writers' own. No refusal or probe rule is added, so no past reading is newly refused (0%). D196 records the decision. Tests: `cargo test -p athena-core landing` (a keep makes the pushed head an ancestor, the push a fast-forward and `check_pr_head` and the real landing flow pass on the next range; a refused push, made by a lock file in the bare origin, leaves the branch where it was and the next attempt succeeds; an earlier push is adopted; no origin and a config naming the cutover without a shown import keep and push nothing), `cargo test -p athena-core land::` (the keep commit and the adoption on plain git) and `cargo test -p athena-gate landing_tests` (the gate accepts a keep commit as records only).
- A drain relaunched after a kill now states what it does with each leftover in-flight row, a job that a live process works on is never retried, and `athena status` says why a job is interrupted. Request: a retry of job 20261215-205424-c14v (this is job 20261216-095326-fn2z). Root cause: a job run's lifetime is tied to the process that launched it, so a killed drain (a container reclaim, say) leaves dispatched jobs and rows in `in-flight.json`; the relaunched drain already retried a dispatched job on a drained channel whose process was gone, but it only noted each row ("it is not acted on"), never said which row led to which retry or why a row was left, and `athena status` printed "interrupted" with no stage or reason. Liveness was also judged by the process registry alone, so a live job between two agent calls (a registry process absent, its job lock held) looked dead and a second drain would have retried it. The channel filter is not the cause and is unchanged: every production request is on `cli` or `steward`, and `DRAINED_CHANNELS` and `interrupted_work` in `crates/athena-core/src/steward.rs` have no changed line. Changes: (1) the start note of each row says "this drain retries it as a new job" or "left alone" with the reason (a process still works on it, no record, not interrupted, already retried as a named job, or a channel the drain does not work), decided by the new pure `steward::leftover_row_outcome` on the same tests as `interrupted_work`; when the retry is read, `Steps::recovered` adds the note "job J was at stage S; retried as job X". (2) `Athena::worked_on` (a registry process or a held job lock) replaces the registry-only test in the drain queue and in `athena status`, so a lock-held job is not listed, retried or shown as interrupted; `Athena::running` stays registry-only because `go` takes the job lock first and then asks it. (3) `athena status` gives an interrupted job's next line its last in-flight stage, or "stage unknown", and "its process is gone"; the row type `InFlightRow` and the file name moved to `athena_core::state` (drain.rs re-exports them) with a read-only `StateDir::in_flight_stage`. Not done: no OS-level supervisor or automatic relaunch of a killed drain; no refusal rule (0% of past readings newly refused). Follow-ups: a by-hand `athena retry` of a job whose lock a live process holds is still not refused (it asks `running`, in `reading.rs`, outside this change), and `docs/design/restart-tolerance.md` and `docs/design/async-drain.md` still describe leftover rows as not acted on. Tests: `cargo test -p athena-cli --test drain a_killed_drains_in_flight_rows_are_recovered_and_each_recovery_is_stated` (a `cli` and a `steward` job, each retried once, notes name job, stage and retry), `cargo test -p athena-cli --test drain a_dispatched_job_whose_lock_a_live_process_holds_is_not_listed_or_retried`, `cargo test -p athena-core status::records_worktree_tests` (stage and reason; lock-held job is running) and `cargo test -p athena-core steward::tests::leftover_row_outcome`.
- The reading checks `check_code_survey` and `check_defined_terms` no longer refuse a reading for the wording of a label. Request: a retry of job 20261216-010126-w2f3, to stop refusing work for arbitrary checks; this is job 20261216-034340-6mrx. Root cause: `check_code_survey` accepted a survey only when an assumption began `Code survey:`, and `check_defined_terms` a definition only when an assumption began `Term <word>:`, so a reading with the right content under another wording was refused for its label. Fix, in `crates/athena-core/src/reading/surveys.rs` and `terms.rs`: any assumption that names a `crates/` path is the survey (`survey_assumptions` no longer filters on the label), and the evidence for a new record or data file may sit in any such assumption; a term is defined by the labelled `Term <word>:` line with three words of meaning, as before, or by any assumption of at least five words that uses the term as a whole word. The error texts say any wording counts and still name `Code survey:`, `Term <name>:`, `check_record_file`, `AnyRecord` and a round-trip test. Both checks keep their names, signatures and step lines, so they still refuse a reading that names no `crates/` path and a request term that no assumption of five words names (a content gap), and every reading they accepted before is accepted still. Kept as they were: `check_prior_result_and_scope`, `check_governance_coverage`, `check_criteria_evidence`, `check_scope_limit`, `check_records_measure`, `check_environment_reach`, the secret and personal-data scans, and the landing and history checks in `crates/athena-gate`. The doc comments of both checks now say they were relaxed and no longer say the higher refusal rate is intended; the earlier items below keep their text as the record of what each change did. Declared share: 0% of newly refused readings, an estimate by construction (the new rules accept a superset) and not a measurement; the replay at verification measures the real share. Limits: a definition by mention is weaker than a label (`Term rung: the step of a ladder on the wall` also defines the ladder), and a long assumption that names a `crates/` path counts as a survey whether or not it is one; the reader brief still asks for the two labels, which still pass, and is unchanged because it has no token headroom. D195 records the decision. Tests: `cargo test -p athena-core --test refusal_corpus` (unlabelled survey, ladder and Hermes cases accepted; short unlabelled lines and a new record file without evidence refused; `the_real_invariant_checks_still_refuse`) and `cargo test -p athena-core relaxed_checks_newly_refuse_nothing`.
- `athena drain` now starts a model call while spend is below `--budget`, and stops as "budget spent" only once spend reaches the budget. Request: a retry of job 20261214-225903-mtq2. Root cause: `Budget::room` and `Budget::fits` in `crates/athena-cli/src/drain.rs` compared spend plus the whole cap of the next call with the budget, so a call was refused with money left (a cap of 0.80 after 0.60 spent, against a budget of 1.00). Fix, in those two functions, so every guard gets it (the start of a job, the run after a reading, the re-check after a rebase, the rating, the source check, the approval, the read that fills a plan, the read-ahead and the plan-ahead cap): a call may start when spend plus the caps held by calls in flight plus its cap is within the budget, or when nothing is in flight and spend is below the budget; `Room::Short` applies only once spend has reached the budget (tolerance 1e-9). A call that does not fit beside calls in flight waits for them (`Room::Wait`) and never starts beside them past the budget. `Stop::meaning` and the drain docs describe the new rule. Limits: spend can pass `--budget` by up to what one call that started alone cost over what was left, and the report prints spend beside the budget; a request whose reading spends the last of the budget stays read and is not run; the per-job `[budget] job_usd` hold and the per-role caps are unchanged. Follow-ups outside this change: the `athena drain --help` text in `crates/athena-cli/src/main.rs` and `docs/design/async-drain.md` still state the old rule. D193 records the decision. Tests: `cargo test -p athena-cli a_call_may_start_below_the_budget`, `cargo test -p athena-cli a_cap_that_would_pass_the_total_beside_held_caps_waits` and `cargo test -p athena-cli --test drain`.
- A "Structural pass: <path>" request is now measured again when it is read and when it is dispatched, so its reading and criteria carry the current numbers and not those from when it was queued. Root cause: `structural_text` wrote the production-line count, longest function and breached limit into the request once, when code health queued it; a file that grew or shrank before dispatch kept the old numbers in the reader prompt, the reading's criteria and every later brief, and a file already split was dispatched anyway and its split job was rejected or went stale. Fix, in `crates/athena-core/src/code_health.rs`: `remeasure_structural` takes only the path from the first line, reads the file at the current head, and builds a fresh `FileHealth` with the same row builder `compute` uses (`file_health`), then returns `Over` with the text from `structural_text` and the criteria from `limit_criteria`, `Clean` with a reason naming the file as no longer over any limit, or `NotApplicable` (any other request, a path that is not measured, a file that is absent or does not parse), which leaves the request as queued. Three points use it. (1) Read: `read_once` in `reading.rs` gives the reader, `referenced_jobs` and the reading rules the fresh request text, and `apply_fresh_criteria` replaces the limit criteria of the reading (those starting `The file is under the limit it breached`) with the fresh ones; the stored request is unchanged. (2) Go: `go_job` closes a queued or proposed pass whose file is under every limit through `close_with`, as `dropped` with the reason `retired by code health: ...`, and returns the error `job <id> retired: <reason>` (`StructuralRetired`), so the reader, planner and producer never run; the command exits non-zero, as for any other refusal of `go`. `athena drain` reports such an item once as retired (`Steps::retired`, default empty, `ItemEnd::Retired`) and not as failed twice. (3) Dispatch: an accepted reading that lacks a fresh limit criterion is read again before anything else is spent (the existing reread, whose commit subject still names the configuration), and the planner, critic, producer brief and verifier read the fresh request text. No record type, config key or prompt changes, and the thresholds and `compute` results are unchanged. A retired pass is closed, so a later check queues a new one only if the file is over a limit again. Limits: a reader that words a limit criterion without the fixed prefix keeps its own beside the fresh ones; a clean file that is read by `athena ask` or `athena correct` still gets a reading, and is retired at `go`; the busy-file limit depends on landings in the last 7 days, so a landing that ages out between read and dispatch causes one more reading, bounded by `max_readings`. No reading rule is added, so no past reading is newly refused (0%). Tests: `cargo test -p athena-core code_health` (a grown file names the new count and both limits and not the old count; a clean file is retired; other requests are left alone; the function-length pin on `reading.rs`), `cargo test -p athena-core structural_pass_remeasure` (the reading, the stale reread with fresh text in every role's prompt, the retirement of a proposed pass, and no extra reading when nothing changed) and `cargo test -p athena-cli --lib a_retired_structural_pass`.
- A queued request whose last two reads were refused by the same reading rule is now set aside as needing rewording and is not read again; the drain goes on to the next item. Root cause: the two-read limit was the in-memory `unread` counter of `Drain::attempts`, kept for one drain, so every new drain read a stale request twice more. A queued request that named a file that was later split was refused at every read (8 reader runs) and held up about 40 queued items until it was closed. Fix: the state is derived from records already stored, so no record kind is added and no record is edited. Each refused read stores its rule and text on its reader invocation (`reading_attempt.refusal`); `reading::set_aside_reason` gives the reason for a request in state proposed, on a drained channel, with no stored reading, whose last two reads (a read is the reading and the one reading again with the refusal) were refused by the same named rule. The key is the rule name and not the text, because some refusal texts quote figures the reader forecasts afresh on every read (`check_reading_size`). A reader that gave no reading, a second run that could not start, and a refusal by the catch-all rule `other` (the reader's own malformed output) are not refusals of the request and start the count again, so a reader failure keeps its old path: read once more, then skipped for that drain only. `steward::set_aside_work` lists the set-aside requests; `Steps::set_aside` (default empty) lets `Drain::attempts` ask before each read and after each read that gave no reading, so a request has at most two refused reads over its whole life, across drains, `athena ask` and the planning read of an underspecified request. The item stays in `queued_work` and in `athena plan` as a `held` line with its reason, what depends on it is held as "depends on <id>, which needs rewording", the drain report has a note and a passed-over line for it, and `athena status` shows it as open work with `needs rewording: <reason>` and the next step `athena close <id> --why "needs rewording"`, then ask again with the request reworded (`JobLine.set_aside`, absent from the JSON when empty). `ask`, `correct`, `go`, `close` and `retry` are unchanged: a person closes it and asks again, and an accepted reading ends the set-aside. Limits: a request refused twice by one rule for two different faults is set aside, with the latest refusal text shown; records written before `reading_attempt` existed hold no refusal, so such a request is set aside after at most two more refused reads; `athena correct` on a request with no stored reading reads the same words again and, if refused, leaves it set aside. No reading check changes, so no reading is newly refused (0%). Tests: `cargo test -p athena-core set_aside`, `cargo test -p athena-cli --test drain a_request_refused_twice`, `cargo test -p athena-cli --test drain a_set_aside_request` and `cargo test -p athena-cli --lib drain::tests`.
- The spec gives the pause, resume and budget-stop headings of the brief their own requirements (OLY-A-61, OLY-A-62 and OLY-A-63 in `docs/spec.toml`), so the spec test `the_real_spec_covers_every_heading_and_addendum_of_the_brief` no longer reports them as having no requirement. Each requirement is sourced to a verbatim quote from its heading. Only the spec and this file change; no code, record or brief text changes.
- The producer brief now says how the verifier checks each criterion. Root cause (failure class criterion-unmet-at-final-verification, 43 introspections in 43 jobs, among them jobs 20261014-170031-2r9b, 20261014-172342-rqgb and 20261014-174937-hrzn): the brief listed the criteria but not what evidence the verifier looks for in each, and the send-back trusts any `criteria_check` entry marked met, so a sweep, line-width or command criterion reported met without evidence passed until the final verdict. The stored check was not the gap: the report with its `criteria_check` is kept in `candidate.producer_report` and shown by `pre_verdict_block` (commit 81b1374e, later than all 43 introspections). Fix: `producer_brief_with_evidence` in `crates/athena-context/src/briefs.rs` adds a section "How the verifier checks each criterion", one `Criterion N:` line each, from `verifier_check_hint`: a named file or diff line (content), a command that ran (behavior), `left to Athena's checks` (fmt, clippy and the full test suite), plus a repo-wide search with zero remaining hits for "every mention" or "no longer appears" criteria and a line-width check for rewrapped prose; matching is by whole words. `is_athena_check_criterion` moved from `run/send_back.rs` into `briefs.rs` so the hint and the send-back share it. A passing producer attempt now also stores `self-check passed; redacted report: <json>` in its invocation detail, a copy of the candidate's report (`producer.rs`). Guidance only: no refusal, send-back or hold rule is added (0% of past accepted readings refused), and the prompt files and budgets are unchanged. Not measured: the share of failures it prevents. D191 records the decision. Tests: `cargo test -p athena-context producer_brief_says_how_the_verifier_checks_each_criterion`, `cargo test -p athena-context verifier_check_hint` and `cargo test -p athena-core a_passing_attempt_stores_the_per_criterion_check_in_its_invocation_detail`.
- The introspection input now names each failed check's `failed_tests` and builds its excerpt from the cargo `failures:` section, or from the text before the CI runner's post-job cleanup lines, instead of the raw last 600 characters. Root cause: for a reused CI result those characters were cleanup text and a Node.js 20 warning, and the failed test list was left out, so introspections of jobs jkfa, hb84 and j07h said no failing test was named and proposed building capture that already exists. Fix: `failure_excerpt` in `crates/athena-core/src/introspect.rs`; with neither a `failures:` section nor cleanup lines the old tail clip applies. Tests: `cargo test -p athena-core introspect`.
- The planner brief now carries a computed list of the callers of the functions in each existing Rust deliverable, and a rule to tabulate the exits of a changed stage. Root cause (failure class plan-leaves-code-answerable-questions-open-and-skips-adjacent-existing-path-fails-planning-rounds, nine introspections; jobs 20261030-013555-f5qm, 20261031-030119-tw3v, 20261103-075205-wbtm and 20261115-202532-6mng): the planner brief gave no computed list of existing callers or exits for the functions in the deliverable files, only prose rules (`OPEN_QUESTION_RULE`, `CODE_CLAIMS_RULE`), and the planner has Read, Grep and Glob only, so plans skipped adjacent paths such as `[parallel] max_concurrency` into landing and stopped at the round cap on findings that reading the code would settle. Fix, as information and not a refusal: (1) `Athena::deliverable_facts` in `crates/athena-core/src/run/planning.rs` replaces the loop that built the deliverable facts. For each existing `.rs` deliverable it reads the base commit's Rust files (one `ls_tree`, then `cat_blobs` in chunks of 200), parses each with `syn`, and lists per function outside test code its call sites in other files (production before test, at most 4 shown, with a count of the rest) and a count of its calls inside the file. Test code is marked per item (`#[test]`, `#[cfg(test)]` modules, impls and functions), so production code after a mid-file test module is still listed; strings and comments are not calls; macro arguments are searched. `is_cfg_test` and `is_test_fn` in `crates/athena-core/src/code_health.rs` became `pub(crate)` so the scan shares the one definition of test code. (2) `DeliverableFact` in `crates/athena-context/src/briefs/planner.rs` gains `callers: Option<CallerList>` (`CallerList`, `FunctionCallers`, `CallSite`), and `planner_brief` prints it under the deliverable as a labelled, approximate starting list that the planner must extend with Grep: functions with callers elsewhere, functions called only inside the file, functions with no callers found (a deliverable with none says so), and the Rust files that did not parse and so were not searched. Every list is capped at 30 names with a count of the rest. (3) `EXITS_RULE` in the same file is added to the planner Report in the first round and in a revision: a plan that adds or changes a stage or core flow tabulates every exit (success, fail, error, hold, interrupt) with the file:line that handles it, the state it leaves and the code that reads that state next. No refusal rule is added: `admission.rs` and the reading checks are unchanged, so 0% of past accepted readings are newly refused. Limits: the search is by name, so a same-named method of another type is a false hit and trait dispatch or a function passed by name is missed; time and memory of the scan per planner call were not measured (an estimate is a few seconds and a few tens of MB, small against a planner run); whether a model planner follows the exit table, and how many round-cap stops this prevents, are not measured. Tests: `cargo test -p athena-context callers`, `cargo test -p athena-context exit_table`, `cargo test -p athena-core caller` (the scan on in-memory source, and a git fixture where one function has callers in two other files and a deliverable with none is shown as such, in the direct call and in the real planner prompt).
- The plan critic is now given the findings of earlier rounds and the planner's answers, and from round 2 checks that they were fixed. Sri's request: "go with a", plan a step 2, "give the plan critic the earlier rounds' findings so later rounds check they were fixed". Root cause: the critic saw only the plan under review, never earlier findings or the planner's answers, and any major finding forces another round, so each round could raise a different major and repeat an old one. Job 20261115-202532-6mng stopped at the 5-round cap for $14.32 with one new major each round and round 5's major repeating round 2's; 37 earlier jobs stopped the same way. Fix: `critic_brief` in `crates/athena-context/src/briefs/planner.rs` writes an "Earlier rounds on this plan" section from round 2, with each earlier round's findings, the planner's answer (the next plan's approach and decisions, or the plan under review for the last earlier round) and a code-computed list of what changed since the last reviewed plan (`plan_changes`: each part compared on exact text, order ignored, a changed approach marks only the approach). The history is built by `earlier_rounds` in `crates/athena-core/src/run/planning.rs` from the job's own `closing.plans` and `closing.critiques`; no record type is added and nothing is stored. Round 1's brief is unchanged. Two bullets in `crates/athena-context/prompts/critic.md`: from round 2, check that each earlier blocker and major was resolved and raise any that was not again at its earlier severity (so `plan_verdict` still turns an ignored major into a revise); raise a new major only on a part the brief lists as changed or new, or on a defect earlier rounds missed that stops the plan working or leaves a criterion unshown, with file:line evidence, and report any other new finding as minor. The critic set in `docs/system-facts.md` grows from 1056 to 1202 of 1300. The 5-round cap and the any-major-forces-a-round rule are unchanged, and no refusal rule is added. Limits: whether a model critic follows the bullets, and how many 5-round stops this prevents, are not measured; a major tied to the approach text or to a changed part stays allowed; the first critic round of a job resumed from an earlier job's kept plan has no history; the added brief size is an estimate. D189 records the decision. Tests: `cargo test -p athena-context critic_brief` (round 1 is byte for byte the old brief by a digest recorded before the edit; history, answers and change list), `cargo test -p athena-context composed_critic_prompt_checks_earlier_findings_from_round_two`, `cargo test -p athena-core the_critic_of_round_three_is_given_rounds_one_and_twos_findings_and_the_planners_answers` and `cargo test -p athena-cli --test job_plan the_second_critic_brief_carries_round_ones_findings_and_the_planners_answer`.
- The planner and producer briefs no longer state a time limit or tell the model how to pace against it, and the planner is told to check whether a queued fix still applies. Sri's request: "the planner is now told its time limit and asked to finish within it. That's pointless", and "It's not human, plus it'll take however long it takes", with "also do that" for the second part. A model does not pace itself like a person, and the work takes as long as it takes, so the text only added noise. This supersedes the two Added entries below it: job 6ee6c79d844c ("Tell the planner its deadline and to answer within it") and job 64a92cc76d29 ("Tell the producer its deadline and pacing in its brief"). Removed: the `## Deadline` section of the planner brief (`DEADLINE_RULE` and `deadline_section` in `crates/athena-context/src/briefs/planner.rs`) and the `## Time budget` section of the producer brief (`time_budget_section` in `crates/athena-context/src/briefs.rs`), with the `deadline_s` input of `PlannerInputs` and `ProducerInputs` and the callers that filled it (`planning.rs`, `run/mod.rs`). The limits themselves are unchanged and still enforced: `planner_timeout_s`, the producer limit, the 66w1 planner scaling (`PLANNER_ESCALATED_TIMEOUT_FACTOR`) and both toml files are untouched; the agent is still stopped at its deadline. Added: one bullet in `crates/athena-context/prompts/planner.md` (the planner set grows from 1105 to 1188 of 1200 tokens, and `docs/system-facts.md` says so): for a queued fix or retry, first check from the code and config whether its problem still exists, and if not begin `approach` with `No change:`, cite file:line evidence and list no file. Athena's own plan checks accept a plan with no file, so it reaches the critic. A rule in the critic brief (`NO_CHANGE_PLAN_RULE`, under `## Critique`) tells the critic to check that evidence and give the verdict reject when it holds, which stops planning with the critic's summary as the reason and runs no producer; if a critic accepts anyway, the producer's `no_change` report ends the job with `already done`. Whether a model critic follows the rule is not measured. Closing the other queued jobs whose problem is gone (for example 20261115-113508-66w1's retry source 20261114-052309-w3zt) is left to the owner. Tests: `cargo test -p athena-context planner_brief_has_no_deadline_or_pacing_text`, `cargo test -p athena-context producer_brief_has_no_time_budget_section`, `cargo test -p athena-context the_critic_brief_carries_the_no_change_plan_rule`, `cargo test -p athena-core the_producer_runs_under_the_configured_deadline_and_its_brief_does_not_state_it`, `cargo test -p athena-core a_planner_deadline_still_stops_planning_and_the_brief_does_not_state_it` and `cargo test -p athena-cli --test lifecycle a_plan_that_finds_the_problem_gone`.
- The planner's time limit is now multiplied by 2 for a revision call whose effort `[models] planner_revision_effort` raised, and is unchanged otherwise. Root cause (job 20261114-041123-hvyh): round 2 ran at xhigh for 606 s against a 600 s `planner_timeout_s`, so a stronger effort on a revision round could be stopped by a limit set for the ordinary effort. Fix, in `planning_round` (`crates/athena-core/src/run/planning.rs`): the model and effort choice moved above the planner brief; when `Models::planner_revision_setting` returns an effort that differs from the planner's own (it keeps the current effort for an unset, equal or weaker key), the limit is `planner_timeout_s` times `PLANNER_ESCALATED_TIMEOUT_FACTOR` (2, `saturating_mul`). The same figure goes to the agent and to the deadline the planner brief states, so the brief still names the enforced limit. Round 1, a seeded first call, and a revision with the key unset, weaker or equal keep `planner_timeout_s`. A model change alone does not scale the limit. Limits: the factor 2 is an estimate from one 606 s observation, not measured as enough for every xhigh round; the live `planner_timeout_s` is 86400, so the factor matters mainly for short limits; no config key was added. Tests: `cargo test -p athena-core planner_revision_escalated_effort_scales_the_planner_time_limit` (600 s then 1200 s after a critic revise and after a mechanical revision, with the brief stating 1200) and `cargo test -p athena-core planner_time_limit_is_unchanged_when_the_revision_does_not_raise_the_effort` (key unset, weaker and equal all stay at 600 s).
- Two jobs can run at once again: a build-folder slot lets only one job at a time hold a build folder, and the `max_concurrency = 1` stopgap is lifted (`[parallel] max_concurrency = 2` in `athena.toml`). Root cause: with `max_concurrency` at 2, two jobs passed the dispatch disk check while the disk was still empty, then each built in its own folder, `<job dir>/target`, which holds 15 to 24 GB on a disk that fits one; nothing ordered the builds, so free space fell below the low-disk gate and jobs were held or discarded. Fix: one slot, `crate::disk::BuildFolder`, over its own queue directory `<state>/build-folder/` (`slots::SlotQueue` with one entry, so first in first out and freed on drop or on process death). `dispatch` in `crates/athena-core/src/run/mod.rs` takes it after planning and before the baseline checks (before the resumed checks for a resumed job) and drops it after the job is closed; its drop removes the job's `target/` and then frees the slot, so a free slot means no job's build folder is held, on every way a job ends (landed, rejected, failed, held, killed, blocked; a blocked job keeps its directory until it is closed, but no longer its build folder, and its lifecycle test now says so). A second job reads and plans, then waits at the slot: no hold, no attempt used, no discard. The wait ends only by the holder's end, the kill switch or a limit of seven days (`BUILD_FOLDER_WAIT`; a wait that long is held as a build-slot wait, as the producer's is). At dispatch, `Athena::dispatch_disk_gate` does not hold a job for a shortfall that the slot holder's own measured folder explains (the holder is named in `<state>/build-folder/holder` and its job lock must be held); every other low-disk case holds as before, and the `[disk] min_free_gb` threshold is unchanged. The wait is left out of `wall_time_execution`, which now reads a `RunClock` in the run context, so a job that queued behind another job's build is not scored as slow to execute; no record shape changes and no past record is recomputed. The count of slots is 1 and has no setting; the check slots (`max_check_slots`) are a separate queue. Limits: builds are now ordered, so only reading and planning overlap, and a waiting job occupies a drain worker; a job short of disk for its own reasons plans (planner spend) before it is held; a holder that crashed while its job is locked by a manage command can credit a folder that is not freed; the drain's own rebuild after a landing and the check slots' warm target directories stay outside the slot, so free space can still fall below the gate with two jobs, and nothing here measured it on a real disk (tests simulate free space). Tests: `cargo test -p athena-core build_folder` (two jobs plan together and build one after the other with a measured peak of one holder; a waiting job is not held for low disk while a job short for its own reasons still is; the folder is freed after a landed, rejected, no-change, held and killed job; a resumed job takes the folder before its checks; the stale holder file; `RunClock`), `cargo test -p athena-cli --test drain the_live_config_allows_two_jobs_at_once`.
- The scope guard now records how far a rejected attempt got, and a near-complete rejection no longer pauses a line on spend. Root cause (failure class scope-guard-counts-environment-stop-as-line-spend, five introspections; the last is 20261103-101210-m2aa, job 20261103-092929-s7ts): the guard treated every attempt's spend as one number and did not record how far a rejected attempt got, so a rejection one named gap short of done paused a line the same as one that got nowhere. Environment stops were already out of T1, T2, T5 and kept-work T3 spend through `crate::disk::is_environment_reason` (called by `verdict_of`); that is unchanged and no second list of environment reasons is added. Fix, in `crates/athena-core/src/scope_guard.rs`: `AttemptRecord` gains `progress: Option<Progress>` (`met`, `total`, `bounded`), set by `attempt_of` only for a rejected attempt with a verification; failed, environment and accepted attempts carry none. `bounded` is read from structured fields, never reason text, and holds only when the verifier gave a verdict and its own invocation finished, no misread and no Blocker is recorded, verifier Majors number at most the unmet criteria, Athena Majors number at most the criteria `judge` marks itself (a behavior criterion or a criterion with no command whose commands were not seen), and every failed check is pre-existing or a revert run (the filter of `gate_counts`). `near_complete` is true for a bounded rejection with at least `NEAR_COMPLETE_SHARE` (0.8, an estimate and a judgement call, a share of criteria met and not of effort) of criteria met and at least one unmet. `t3_cost` flags instead of pausing when its last counted attempt is near-complete, once per trip: when the counted attempt before it was also near-complete and the line's spend was already at the pause limit then, the second near-complete rejection pauses through T3; a near-complete attempt under the limit does not use the allowance, and an environment stop between two attempts neither resets nor uses it. A flag written this way says in its T3 detail how many criteria were met and that the pause was withheld. T1, T2, T4 and T5 are unchanged, so near-complete rejections of one criterion still pause through T4 and a line over 120 agent minutes still pauses through T5. No stored shape changes. A T3 pause stored before this change on a near-complete line is no longer returned by `line_pause` (it is recomputed on each call), so `go`, `retry` and the drain are not refused; the line shows no flag until its next attempt finishes. `status.rs`, `drain.rs` and `disk.rs` have doc edits only. Limits: findings carry no criterion index, so verifier Majors are tied to unmet criteria by count (one unrelated verifier Major beside one unmet criterion with no Major of its own reads as bounded); criteria differ in weight; the effect on past lines was not measured, because the records were not in the working copy. Follow-up outside this change: `docs/design/scope-guard.md` section 5 is not updated here. No refusal rule is added and `reading.rs` is untouched (0% of past accepted readings refused). Tests: `cargo test -p athena-core near_complete` (unit tests for the 0.8 boundary, the last attempt deciding, the one-time allowance, T4 and T5 still pausing, the flag text; and whole-path runs through `go` where the first near-complete rejection is flagged and its retry dispatched, the second pauses, and an old stored pause stops blocking), `cargo test -p athena-core attempt_of_records_how_far` and `cargo test -p athena-core near_complete_gap_is_bounded` (records built with the real `verify::judge`), and `cargo test -p athena-core scope_guard::tests::` for the unchanged environment-stop tests.
- A job that edits `docs/decisions.md` is now checked before the verifier for links that no longer resolve, and the links in `docs/decision-links.toml` are keyed on decision ids (D187, which Amends D156). Root cause: a `[[link]]` carried the line of its phrase in the log, which moves whenever text is added above it, and nothing resolved a link until the final verdict's backtest, so an edit to the log broke links that no producer step looked at (jobs 20261104-153450-y72x and 20261010-225741-yvk0, failure class 20261104-153440-xf17). Links now carry no line: the pair of `older` and `newer` ids is the key, the two pairs that two phrases each named (D46 with D79, D87 with D88) are one link each, and a `line` key in an older list is ignored. `decision_gate` in `crates/athena-core/src/run/checks.rs` also calls `link_problems` when the change's paths include `docs/decisions.md`, and holds the job, with the one send-back, for a link no phrase names, a phrase the change adds that has no link, a statement-opening phrase with no id on a line the base lacks, or a list that does not parse; a fault already at the base is not blamed. The gate's sentence now says to write `Amends <id>` or `Supersedes <id>` in the new entry. The phrase parse moved from `athena-cli` to `athena_data::decision_links`, so the backtest and the check read the log through one parser. The check also lists the lines of other `docs/` files that cite the id of a decision the change adds a phrase for (every line for one a phrase supersedes, the first five and a count for one it amends); the list is advisory, reaches a held job's send-back and the job log as `decisions  note:` lines, and never fails a job. Limits: the list reads ids and not meaning; a producer whose change passes sees it only in the job log. Follow-ups outside this change: show it to the producer for a passing change (`producer.rs`), and reword the send-back intro (`send_back.rs`) and the producer brief's governing-decisions sentence (`briefs.rs`). Tests: `cargo test -p athena-data decision_links`, `cargo test -p athena-core governed` and `cargo test -p athena-cli --test backtest`.
- The stage time limits in `athena.toml` no longer stop work. `reader_timeout_s`, `producer_timeout_s`, `verifier_timeout_s`, `planner_timeout_s` and `critic_timeout_s` rise to 86400 s (24 h). `check_timeout_s` rises from 1800 to 14400 s (4 h) and stays only as a guard against a hung test. Root cause: six jobs between 13 and 14 Nov 2026 failed when the planner, at xhigh effort on revision rounds, reached the 600 s planner limit. The tests that pin the repository values are updated in `crates/athena-data/src/config.rs` (`the_repository_config_plans_hard_jobs_only_with_the_designs_caps` and `the_repository_budget_caps_cover_their_sum`) and `run::tests::a_check_killed_at_its_deadline_closes_as_an_environment_stop` in `crates/athena-core/src/run/tests.rs` now expects 14400. The budget caps and the cost limits are unchanged. Measuring how long each stage takes and why is follow-up work, not part of this change. Tests: `cargo test -p athena-data the_repository_config` and `cargo test -p athena-core a_check_killed_at_its_deadline_closes_as_an_environment_stop`.

- The reader brief tells the reader that a behavior criterion for a loop (drain, queue), a protection or denial, or rendered output names the real path run end to end, its observable effect and a check that fails without it. Root cause: the brief never said so, and criteria checked that parts existed (failure class criteria-check-presence-not-behavior; jobs 20261015-064153-wekz, 20261015-063409-hekk, 20261015-152305-6h8k). One `(prose only)` line is added to `READING_RULES` in `crates/athena-context/src/briefs/reader.rs`; no refusal check is added. Test: `cargo test -p athena-context the_reader_brief_tells_the_reader_a_behavior_criterion`. D184 records the decision.

- The reader brief now gives the token room of each prompt file, not only of each set. Root cause: its "Prompt token headroom" section listed sets by component id (`frame.verifier`, `capability.change.verifier`), so a reading that edited one prompt file had to work out which sets compose it and take the smallest room itself (failure class reading-edits-prompt-without-checking-token-budget, 20261024-002642-bm4c; seven jobs, for example 20261024-002644-1as8, planned growth past a set's room). Fix: `prompt_file_path` and `file_headroom` in `crates/athena-context/src/lib.rs` derive, from the same `HeadroomRow` figures the budgets test checks, each file's path, the sets that compose it and the smallest room; `headroom_section` prints one line per file after the unchanged per-set rows. No refusal rule is added (0% of past accepted readings refused). Tests: `cargo test -p athena-context headroom`, `cargo test -p athena-context reader_brief` and `cargo test -p athena-core token_headroom`. D185 records the decision.

### Fixed

- A job a restart cut short is no longer always taken after every queued request: the drain now orders its queued requests and its interrupted jobs together by the time their request was received, oldest first. Request: "try again on 20261220-154258-6zfy" (observed: two restarts on 20 December left jobs 20261219-085152-gm3f, the merge-sweep retry, and 20261219-220436-8t5d, the retry of the later-similar-task line, "interrupted", and the drain went on to other work). These two jobs are the reported cases. Cause, read from the two jobs' records, the code and a replay with a killed fake producer (not from a kill run of the real machine): both were retries on the cli channel, dispatched with no outcome, named by no request, on lines with no hold, pause or flag, and the interrupted listing includes both. `RealSteps::queue` in `crates/athena-cli/src/drain.rs` appended the interrupted jobs after all queued requests, and the plan reads an item's place as its age (it breaks every tie of priority and rung, and fills the urgent cap of 3 and the high cap of 10, by place). So an interrupted job stood behind every queued request of its tier, however much newer, and with new requests arriving between dispatches it was not reached; the dispatch times of 20 December show the drain taking seven queued requests received after gm3f's and three after 8t5d's, and neither job. Fix: in `RealSteps::queue` the queued and interrupted parts are sorted together by `request.received_at`, then job id; approved work stays first. The plan, tiers, caps, line holds, job limit, budget, `interrupted_work`, `retries_by_job` and the retry rules are not changed. Limits: the 40 older interrupted jobs in the records (requests from 27 October on) are older than both, so a drain now takes them first, as far as its job limit and budget go, and these two follow within their tier; close one you do not want with `athena close <job>`. A tier and its cap still decide before age (both jobs are urgent by their readings and the urgent tier holds three jobs). Not shown by the records: the drain's printed plan lines and each queued request's tier at the time, so the exact place of each job is not reproduced. Tests: `cargo test -p athena-cli --test drain resume_order` (a replay of each reported job's shape, a drain with room for one job that must take the interrupted job, a second drain that does not take it again, and a job a live process works on, by job lock and by registry process, is never listed or run); the two replay tests fail on the previous list order. D215 records it.
- The drain no longer restarts onto an installed build that is behind the code it landed. Request: after a job that changed Athena's own code landed (Build Hades cut 1, 19 December around 9:15pm Pacific), the drain printed "continuing with the new build" and restarted onto a binary built before that landing; the restarted process's own start check refused it with `stale build: run ./setup.sh` and the run exited with code 1 and $50.94 of its budget unspent, though an earlier landing in the same run had rebuilt. Root cause: the rebuild after a landing was driven only by the flag `State::rebuild_due`, set when the landing's reported path list named a build path (D140), and nothing compared the installed build with the head before the restart. A landing whose path list was empty or named no build path (`RealSteps::land_with` falls back to an empty list when the candidate cannot be read), a head moved by another process, a rebuild that left the install behind, or a restart built before another worker's landing all left the build behind with no rebuild. The exact path of the 19 December run is not shown by the code, and its drain log was not available to this change, so each candidate is a test. Fix, in `crates/athena-cli/src/drain.rs`: `Steps::build_stale` asks the start check's own rule (`athena_core::status::stale_build_line`) of the installed binary, through one function, `installed_build_stale`, which `RealLifecycle::installed_stale` also uses. After every landing the drain rebuilds when the landing flagged a build path or the installed build is behind; each check builds at most twice, and a build that is still behind after the second ends the run as `rebuild failed` with the reason in the output, instead of a restart that would be refused; and a last look just before a rebuilt pass hands over rebuilds again if the head moved since. The start check, `BUILD_PATHS`, `setup.sh` and the text of the refusal are unchanged. Limits: if `setup.sh` succeeds but the installed binary still names an older commit (or sits outside `$ATHENA_HOME/bin/athena`), the queue still stops, now as `rebuild failed` with the output and after two builds, because no loop can make that build current; a run whose installed binary was behind for an unrelated reason now builds at its next landing, which `setup.sh` refuses on a dirty working tree; the last look can build for a run that is reported as needing a reinstall; the cost of the check was not measured. To tell the causes apart from that run's log: no "the landing changed Athena's own code; rebuilding and installing it" line before "continuing with the new build" means a landing the flag missed (the queue now carries on); a "Athena rebuilt and installed" line just before the refusal means the build installed an older commit (the queue now stops with the output). No refusal rule is added (0% of past accepted readings refused). D210 records it and Amends D140. Tests: `cargo test -p athena-cli --test drain a_rebuild_that_leaves_the_installed_build_behind_is_rebuilt_before_the_restart`, `a_landing_that_hides_its_code_change_still_gets_a_rebuild`, `two_code_landings_in_one_pass_end_with_the_installed_build_at_the_last_head`, `a_swept_landing_that_changes_build_paths_is_rebuilt_before_the_restart`, `a_rebuild_that_stays_behind_ends_the_run_as_rebuild_failed_after_two_rebuilds`, `the_last_look_before_a_restart_rebuilds_when_the_head_moved`, `installed_build_stale_is_some_only_for_a_binary_naming_a_commit_behind_head` and `real_steps_and_the_restart_command_see_a_stale_installed_binary` (the real check through a stand-in installed binary), and `cargo test -p athena-cli --lib the_production_half_of_drain_rs_holds_no_second_copy_of_the_stale_build_rule`; the first six fail on the previous loop.
- A pull request that turns green while the drain works other jobs is now merged before the next job starts, not when the run ends. Request: job 20261218-225245-paxg; pull request 727 had every check green at 18:59 UTC on 18 December and was still unmerged at 22:51 UTC, which delayed the fix it carried (urgent requests picked up at the next job) by hours. Root cause: the sweep of verified jobs with an unmerged pull request (`Drain::sweep_unmerged`, D207) ran only at run start and run end, so a pull request that was pending when its own job's landing poll ended was looked at again only when the whole run was over. Fix, in `drain_with` in `crates/athena-cli/src/drain.rs`: a third sweep, `Sweep::Between`, runs at the top of the wave loop before each wave after the first, never after the last wave (the end sweep follows it). It is one non-blocking look at each pull request (`Steps::land_once`), so a pending one is left for the next sweep, is not a failure and delays no job. It leaves a blocked job (its retry runs `Steps::run`, which the start and end sweeps keep), a job already landed or not landed in this run, and the jobs of the wave that just ran (their own landing poll ended moments ago, tracked by `State::wave_from`); only the jobs it looks at are named in its `sweep (between)` output line. A landing that sets a stop ends the run as it does inside a wave. The module text of `drain.rs` says so. Trade-off: a job whose own landing poll ended pending is first looked at again one wave later (under `[parallel] max_concurrency` above 1 a wave is up to that many jobs), and each wave after the first reads the records and link files once more and makes one host look per waiting pull request; the ordered landing queue in `docs/design/continuous-landing.md` is the fuller fix. No refusal rule, record or configuration key is added. D208 records it. Tests: `cargo test -p athena-cli --test drain a_pull_request_that_turns_green_while_a_job_runs_is_merged_before_the_next_job`, `cargo test -p athena-cli --test drain a_pending_pull_request_gets_one_look_between_jobs_and_is_not_a_failure` and `cargo test -p athena-cli --lib unmerged_sweep`; all four new tests fail without the between-wave call.
- An urgent item added while a drain runs two jobs at once is now picked up after the running wave, not after the whole group. Request: job 20261217-195421-d78g, failure class queue-has-no-priority-or-graceful-stop (introspections 20261016-035314-g07e and 20261217-195406-v6fe; jobs 20261010-154002-g61b and 20261215-091445-50y0). Root cause: the drain re-reads the queue and plans again only between waves, and under `[parallel] max_concurrency` above 1 a wave was the whole first plan group, with no limit on its size. Every item of the group was handed to the workers before `steps.queue()` and `Drain::prepare` ran again, so an item added during the group, urgent or not, waited for all of it; the live setting is two jobs at once, so the live drain had this wait. One job at a time was already cut to one item per wave. The priority tiers, the per-wave re-read and the stop file were already in place. A reading made ahead is only a cache for its own job (`claim`) and never decides the dispatch order, so it is not the cause and is not dropped. Fix, in `drain_with` in `crates/athena-cli/src/drain.rs`: the `one_at_a_time: bool` parameter becomes `wave_size: usize` (`drain` passes 1, `drain_concurrent` passes its worker count), the wave is at most `wave_size` items of the first group, and the rest of the group goes back as the next batch and is still offered to the read-ahead as `later`. Every full wave now ends at a re-plan point, so the new plan puts a newly added urgent item first. The module text of `drain.rs` and `plan.rs` and the docs of `drain_concurrent` and `run_parallel` say so. Trade-off: when the first group is larger than `max_concurrency`, a worker that ends early waits for the other jobs of its wave before the next wave starts (the shipped bound is 2, so this applies to a group of three or more). A stop file asked for during a wave is seen at the next job boundary as before; the held-over items stay queued. No queue field and no refusal rule is added (0% of past accepted readings refused). Follow-up outside this change: `docs/design/parallel-jobs.md` and `docs/design/async-drain.md` still describe whole-group dispatch. Tests: `cargo test -p athena-cli an_urgent_item_added_while_a_wave_runs_starts_before_the_rest_of_its_group` (an item added while a wave runs starts third, before the rest of the group, and the reading of n3 made ahead is used once at n3's own turn) and `cargo test -p athena-cli a_stop_asked_for_while_readings_are_made_ahead_starts_no_further_job_and_keeps_the_items_queued`; both fail without the change.
- A pre-push hook that belongs to another tool no longer makes setup fail. Request: make a foreign pre-push hook non-fatal in xtask setup. Root cause: `install_pre_push` in `xtask/src/main.rs` bailed when `.git/hooks/pre-push` existed and was not Athena's, so `./setup.sh` exited non-zero and the drain's rebuild after a landing that changes Athena's code reported "rebuild failed". Fix, in the hook installer: the hook (a file or a link) is left unchanged, a warning names it, and the spec-gate script is written beside it as `pre-push-spec-gate` for the foreign hook to call; setup exits 0. `--force` still replaces the hook; pre-commit and commit-msg still refuse a foreign file; the drain is unchanged. Limit: if the foreign hook does not call `pre-push-spec-gate`, the spec gate does not run on push. D199 records it. Tests: `cargo test -p xtask foreign_pre_push` and `cargo test -p xtask force_replaces`.
- The review (introspection) of a failed job now sees the producer's own final report: its summary, open issues, desires and the reason it left the tree unchanged. Root cause: `event_of_job` in `crates/athena-core/src/introspect.rs` read only the job title, the outcome reason and the verification, and a failed job with no verification has a reason that only points to the producer report. The review of job 20261017-205554-zaj2 (introspection 20261109-075105-011b) therefore never saw that the producer stopped because the base lacked a schema an earlier job was to add; it said the cause was not recorded, blamed job size, and led to 20261109-075120-7zqw and 20261109-075131-e5cg. Fix: for a Failed job whose stored candidate has a producer report, `event_of_job` appends the block `producer_report_block` builds, headed as the producer's own words. At most `DETAIL_CAP` open issues and desires are shown (with a "more not shown" line), each string is clipped to `TEXT_CAP`, and all strings go through one redaction pass before the clip, so a clip cannot leave half a secret. The redactor is built (from the config at the head commit) only when the report has text. New failure exit: if the config or the redactor cannot be read, the introspection is not recorded and `settle` prints that; the job outcome is untouched. Limits: the report is the producer's claim and is shown as such; Rejected jobs, `failure_details` and the failure-class logic are unchanged; the three named jobs are not redone; `docs/design/defaults-loop.md` section 3.3 still says the text is not redacted again and lists only verification failures (follow-up). No refusal rule is added. Tests: `cargo test -p athena-core introspect` and `cargo test -p athena-cli --test introspection`.
- A job that passed no longer goes stale only because a landing rebuild replaced the branch tip, and a dispatch now waits for a rebuild in progress. Request: a retry of job 20261108-164918-yakx (dispatched, never verified, no candidate kept). Root cause, read from `crates/athena-core/src/land.rs`: `plan` returned Stale ("no longer an ancestor") whenever the job's base commit was not an ancestor of the tip. A rebuild (`resync_tip`, moved by `resync_onto_merge`) replays the commits after the landed one onto the commit the host made, which has the landed commit's tree, so the replayed commits keep their trees and get new hashes. A job dispatched before the rebuild then had a base that was no longer on the branch though no governed content had moved. Separately, `go_job` and the dispatch re-read took the tip with no lock, so a dispatch that started while a rebuild held the repository lock could record the old tip. Fix: (1) `land::equivalent_base` returns the base when it is an ancestor of the tip, else the newest commit on the tip's first-parent chain, outside the base's own history, whose tree equals the base's (`Git::commit_with_tree` in `crates/athena-git/src/lib.rs`, one `git log --first-parent <tip> ^<base>`), else nothing. `plan` calls it where it returned the Stale and runs every later check from the commit it returns: the exclusion-rule check, the records-only replay (`merge_tree`), the governed-fingerprint check and the check that the landed content equals the verified content. A real governed change after that commit still gives "governed content changed"; no equal-tree commit gives the old Stale text. (2) `Athena::stale_seed` uses the same lookup and merges the kept candidate from the commit it returns, which it also records as the resume mark's base, because the recorded base may be off every branch after a rebuild. (3) `Athena::tip_after_rebuild` takes the repository lock, reads the tip and drops the lock; `go_job` and the re-read in `dispatch` use it, so a dispatch that starts during a rebuild waits for it and reads the new tip, and its evidence snapshot and recorded `base_commit` come from the rebuilt branch. Limits: the lookup is first-parent only and needs an equal tree, so a rebuild that changed the base's content (the host merged other work in, or one squash holds the base and the landed commit together) still leaves the job stale; the walk is bounded by the base's history, so it covers the rebuilt section, and a tip that shares no history with the base is walked whole once (time not measured); the lock orders only the read and is not held across dispatch (the records commit and the landing take it again, and a second hold in one process would never end), so a rebuild that starts after the read is covered by the equal-tree lookup and not by the lock; `plan_rebase` has no production caller, so that path is checked only at the function level. Follow-ups outside this change: `docs/decisions.md` D10 ("the base commit P is an ancestor of the branch tip H"), `docs/design/parallel-jobs.md` and `docs/design/athena-v0.md` still state the old rule. The fingerprint and exclusion rules, `resync_tip` and the configuration are unchanged, and no record shape changes. Tests: `cargo test -p athena-git commit_with_tree`, `cargo test -p athena-core land` (a job lands after a squash rebuild and after `plan_rebase`; a governed change after the rebuilt base, a different squash and a squash that holds the base stay stale), `cargo test -p athena-core a_job_lands_without_a_rerun_after_the_branch_is_rebuilt_on_an_equal_tree_squash` (a whole job lands with one producer run and one verifier run after its producer turn rebuilds the branch), `cargo test -p athena-core stale_seed` and `cargo test -p athena-core waits_for_the_repository_lock` and `cargo test -p athena-core tip_after_rebuild`.
- The drain no longer ends as `budget spent` because of caps that other calls hold for the moment, which is how a refused reading beside a running job ended a run at about $0.39 of $100. Retried jobs: 20261213-123530-7zzm and 20261213-132113-bdnq; the previous attempt is 20261214-125119-0hjy (dispatched, no candidate). Root cause, read from `crates/athena-cli/src/drain.rs`: the read-ahead leak the brief assumed does not exist (`RealSteps` has read-ahead 0, and every `Budget::hold` has a release on every exit of `run_job`, the pump, `rate` and the re-check). The fault is the checks that start a call: `run_job`'s start check, its post-read run-cap check, `rate`, the source check and `recheck_after_rebase` each asked `Budget::fits`, which counts the caps of calls other workers still have in flight, and the first failure became `RunStep::Budget` or a returned `Stop::BudgetSpent`, which ends the run for every worker. With `[parallel] max_concurrency = 2` and the live caps (`reader_usd` 2.00, `job_usd` 50.00) two starting jobs hold 52 each, so the second worker's start failed against $100 while a refused reading, or a good one, was still being made; the item was passed over and `budget spent` was reported with almost nothing spent. With one worker nothing is held when a call starts, so serial runs were never affected. Fix: `Budget::room` answers `Fits`, `Wait` (the cap fits what is spent but not beside the caps in flight, so some are in flight) or `Short` (spend plus the cap exceeds the budget, which no call that ends can change). The new `Drain::reserve` holds the cap on `Fits`, waits on `Wait` and gives up on `Short`; `run_job` (start and post-read), `rate`, the source check and `recheck_after_rebase` use it, and the start wait also ends on a stop, the job limit, or a drain-stop request (`RunStep::Requested`, ended as `Stop::Requested`). A thread that panics now sets `State::crashed` from `CrashOnDrop` (worker and read-ahead pump), so no waiter waits for a cap that will never come back; the drain still ends with the panic. `Stop::BudgetSpent` now means spend plus the next call's cap exceeds the budget with nothing in flight that could change it; its doc, `Stop::meaning` (printed by `display.rs`, which needs no edit) and the `athena drain` help line say so. The caps, and what counts as a cap, are unchanged; a refused reading holds nothing after it ends and ends no run. Known cost: a rating, source check or re-check that waits holds the landing lock, so landings behind it wait for the longest call in flight; base ended the run at that point instead, and it happens only when spend plus the cap fits alone but not beside calls in flight (late in a run with the live caps). Changed test: `jobs_side_by_side_hold_their_caps_so_they_cannot_overspend_the_budget` now uses a budget of 1.7, where the first job's 0.8 spent plus the second's 1.2 really exceeds it (its assertions are kept); the same two jobs at 2.0 are a new test where both run, one after the other. No reading or refusal rule is added or changed (0% of readings newly refused). Tests: `cargo test -p athena-cli --test drain a_refused_reading_beside_a_running_job` (a $100 budget, `stale` refused twice and `ok` read and run, which fails on the previous code), `cargo test -p athena-cli --test drain a_rating_waits`, `cargo test -p athena-cli --test drain a_re_check_waits`, `cargo test -p athena-cli --test drain a_worker_that_panics`, `cargo test -p athena-cli --test drain jobs_side_by_side` and `cargo test -p athena-cli --lib drain::` (`Budget::room`, `reserve`, `CrashOnDrop`, and `a_refused_reading_made_ahead_gives_back_its_cap_and_the_later_item_waits_and_starts`, which runs `drain_with` with read-ahead and checks the held amount is back to zero at budgets 20.0 and 2.8).
- The introspection event now shows the producer's own check of each unmet criterion, taken before the verdict. Root cause: the producer's self-check of each criterion (a passing one too) was already stored in `candidate.producer_report.criteria_check`, but the introspection event built in `event_of_job` (`crates/athena-core/src/introspect.rs`) read only the outcome reason and `verification.json`, so the stage that reports the failure could not see the check. The earlier job 20261114-160745-8e6x read "stored event" as the producer invocation detail and so planned a change to the wrong input. Fix: `event_of_job` passes the stored report to `failure_details`, which, after the unmet list, adds for each unmet criterion (at most `DETAIL_CAP`, text clipped to `TEXT_CAP`) the producer's status and evidence. An unmet criterion the producer did not list shows "no pre-verdict check recorded"; a job with no stored candidate or report gets one line saying so, which is how the two conflicting criteria were reconciled: no status or evidence is ever invented, and the absence is stated. A passing verification, a missing one, and a failed verdict with no unmet criterion add nothing. Matching uses `criterion_key` (numbering, kind tag, case, spacing and trailing punctuation ignored), now `pub(crate)` in `introspect.rs` and imported by `run/send_back.rs`, so both use one definition; a reworded criterion shows as not recorded. No refusal rule is added (0% newly refused). Tests: `cargo test -p athena-core introspect` and `cargo test -p athena-cli --test introspection`.
- The job budget is checked before every spend, and each entry point is proved to do it. Root cause: the budget was checked per invocation, after planning had already spent from it, against a reserve that left out the critic and every later planning round, so a job could start on money that could not pay for the rounds it was allowed. Jobs 20261028-082151-67fa, 20261030-033434-3v30 and 20261030-151827-48rm stopped in planning with no candidate; their work is dropped and this change supersedes them. The fix itself is in the code already: `reading::budget_reserve` is the one reserve, summed only through `Config::planning_usd`, `Config::critic_usd`, `Config::run_usd` and `Config::budget_required` in `crates/athena-data/src/config.rs`, and `Athena::preflight` applies it at admission (`ask`, a queued read, and a read made again with its earlier spend), in `retry`, at dispatch, before each planner round, before each critic round and before the run stage. This change adds no production check and no refusal rule. An audit of every spend site found no path that starts planning before the reserve is judged. `Athena::correct` and the re-read after a configuration change spend the reader only, bounded by the reader's cap, and the next `go` is judged at dispatch, so they get no admission check: with the shipped hard mode (planner and critic 3.00, five rounds, `job_usd` 50.00) an unplanned job needs 15.00 at dispatch and 47.00 at admission, and an admission check there would refuse corrections that work today. Doc comments name each entry point on `ReserveStage`, `Config::planning_usd` and the drain. Tests: `cargo test -p athena-core preflight_` has one test per entry point (`ask`, `retry`, dispatch, planner round, critic round, run stage, and a resumed job with prior spend), each giving the job one cent under the reserve of its stage, asserting the hold before the next invocation, then exactly the reserve, and two tests pinning that `correct` and the re-read are not gated by admission; `cargo test -p athena-core every_cap_moves_the_reserve_and_the_threshold_by_exactly_that_amount` raises each of the six caps at all ten stage forms and checks the reserve and the refusal threshold move by exactly that amount; `cargo test -p athena-core no_second_sum_of_stage_caps_in_core` parses the core source and fails on a second sum of caps; `cargo test -p athena-data planning_and_run_caps_move_by_exactly_the_cap` does the same for the four `Config` sums; `cargo test -p athena-cli --test drain budget_short` shows a drain leaving a short item queued with outcome `budget short` while the next item lands, and an item at exactly the reserve running. 0% of past accepted readings are newly refused: no refusal rule is added, and the shipped `job_usd` of 50.00 is above the largest reserve.
- A critic or verifier that wrote "None…" in the misread field is no longer counted as having found a misread. Root cause: both agents filled one free-text field, `request_reading_mismatch`, and Athena read any non-empty value as a flag. In job 20261114-012353-pbvc the critic accepted the plan with no blocker or major finding and wrote "None for the plan. One factual error…"; `end_round` in `crates/athena-core/src/run/planning.rs` stopped planning on that text before it looked at the verdict, and the job failed and was retried (20261114-013056-pkhp). In job 20261029-084645-sza7 `judge` in `crates/athena-core/src/verify.rs` did the same for the verifier's "None for this change." and failed verification with "the reading misread the request". Fix: `CriticOutput` and `VerdictOutput` (`crates/athena-context/src/outputs.rs`) lose the free-text field and gain a required boolean `request_misread` and an optional `request_misread_reason`. `critic_round` stores the critique's `request_reading_mismatch` only when the boolean is true and passes the boolean to `end_round`, which branches on it; `judge` branches on it too and reads the reason only as the finding's evidence. A true value with no reason still stops planning or fails verification, with the explanation "no explanation given". D93's rule is kept: a real misread is a major finding (the verifier path adds it in `judge`; the critic prompt tells the critic to add it). The stored record fields `Critique.request_reading_mismatch` and `Verification.request_reading_mismatch` keep their type and are set only for a real misread, so old records, `check_record_file`, retry, status and the job view read as before; records written earlier with a "None for…" text still read as a misread. The critic and verifier prompts and the schema text say the boolean is true only for a real misread and that other remarks about the reading go in findings; the critic set grows from 1002 to 1056 tokens and the verifier set from 1233 to 1264 (budget 1300), and `docs/system-facts.md` is updated to match. Known trade-off: a remark sent in `request_misread_reason` with the boolean false is not kept (the invocation record keeps no structured output). Agent output in the old format no longer parses (`deny_unknown_fields`), so a job planned before this change and finished after it needs its critic or verifier turn rerun. Tests: `cargo test -p athena-core a_critique_whose_reason_starts_with_none_does_not_stop_planning` and `cargo test -p athena-core the_sza7` replay the openings of the pbvc and sza7 texts through the new parse, `end_round` and `judge`; `cargo test -p athena-core a_true_request_misread` shows a real misread still stops planning and fails verification; `cargo test -p athena-context request_misread` pins the schema. D181 records the decision.
- The drain test `parallel::a_group_of_urgent_items_does_not_start_ahead_of_the_improvement_turn` (`crates/athena-cli/tests/drain.rs`) no longer depends on thread timing in its first check. It had been recorded as failing in its CI shard in jobs 20261029-204942-2zqw, 20261111-213010-8jgz and 20261029-233047-ab43, none of which changed drain code. Cause, read from the code: `run_batches` in `crates/athena-cli/src/drain.rs` starts the workers over one queue, and each worker in `take_until_done` pops an item and runs it (the stub logs `start`) before it pops again. With three workers and one group ordered u1..u6, s1, s2, s1 is popped only after six urgent items were popped, so at least four of them have logged a start before s1 can. But which of the last two urgent items logs before s1 depends on thread scheduling: s1 can sit at index 4 or 5 of the log, for example `["u1", "u2", "u3", "u4", "s1", "u5", "u6", "s2"]`. The old check, that the first six starts are exactly the six urgent items, fails on that log although the drain handed items out in the right order. The test now asserts the order the drain decides (`report.plan_groups.concat()` equals u1..u6, s1, s2, which is deterministic) and that s1's start index is at least 4, which holds under any scheduling and still fails if s1 is handed out ahead of the urgent items. The stub is unchanged, and the other assertions (eight starts, at most two non-Steward starts in a row, improvement turns s1 then s2) are kept. No drain production code changed. In this job the test and the whole `parallel` module passed with 64 test threads, so a failure was not reproduced here; the cause above comes from reading the code. A run of this test that never finished was not reproduced either, so whether a shard's "did not finish" has this cause is still open.
- Hestia no longer treats a failure cause as addressed forever by a landed request. `addressing_request` in `crates/athena-core/src/hestia.rs` had no recency check on its landed branch (an independent review's finding 2), so a cause that kept recurring after its fix landed was never queued again. A landed request now addresses a cause only if no introspection of the cause was recorded after its landing, the same comparison the closed-by-person branch makes; an open request still addresses the cause whatever is recorded later. The module and function docs say so. This lets Hestia queue more requests for recurring causes, which is intended; no refusal rule is added. Tests: `cargo test -p athena-core a_landed_request_stops_addressing` and `cargo test -p athena-core an_open_request_still_addresses`.
- A failed check's stored output no longer ends in CI runner cleanup text, and a log with no failing test section says so. Failure class failed-check-output-is-ci-noise-cause-of-test-failure-invisible (six jobs, for example 20261106-022423-vdtn, 20261106-045349-f6x6 and 20261027-054225-ycks). Root cause, read from the code: `checks::failure_section`, the one place that chooses the output stored for a failed check, knew only two things, a test runner marker (`failures:`, `panicked at`, `test result: FAILED`) and a cleanup header (`Post job cleanup`, `Post Run`, `Cleaning up orphan processes`; the header cut dates from commit fe42b01). A log whose cleanup block had no recognised header (a cancelled or cut-off shard, or git credential-removal lines above the header) fell through to a plain tail of cleanup text, and nothing said that no failing section was found. It also never read the `== shard k/n: <unit>` lines and the `units failed:` summary that `cargo xtask test-shard` prints to name the failing unit, so a failing unit's output gave way to the last 200 lines of the passing units that ran after it. The logs of the six jobs were not available, so no claim is made about which shape each had. Fix: (1) in `checks.rs`, `is_cleanup_line` is the one recogniser and now knows the runner's cleanup text itself (git `[command]` lines, `Removing HTTP extra header`, `Removing includeIf`, `Complete job`, `##[warning]Node.js` and the header forms), and `failure_section` cuts a trailing block found by a walk back from the end that stops at the last runner marker or `##[error]` line, at a `##[group]Run ` step start and after two plain lines in a row; a non-empty log that held only cleanup becomes `(no output was kept: the log held only runner cleanup text)`, and empty output stays empty. (2) In `gh/client.rs`, `detail_from_job_logs` reads the shard's own summary: when it names a unit that has a `== shard` line, the stored text is that unit's output whole (marker or not), the passing units are one `(output of N passing units not kept: ...)` line, and the summary stays. (3) A shard with no failing test section keeps the last lines of its log before the cleanup, and one note as the last line of the whole tail, `(no failing test section was found in <shards>; ...)`, names those shards; the note is counted inside the 200-line and byte limits. No note is added for a `failure` log that was stored whole, since nothing was cut from it. (4) `CheckFailure::of` in `run/send_back.rs` cuts the stored output with `failure_section` before taking its last 3000 bytes, so a record written before this change is cleaned in the send-back. Limits: cleanup is recognised by known text, so an unknown cleanup form can still appear; the reduction reads the text `xtask test-shard` prints and does nothing if that text changes; in a log with no summary a stray `panicked at` line still counts as a failing section; records already stored keep their old text; the multi-shard second pass of `with_failure_detail` can drop a shard's rest when a header-like line sits inside a failing step's output. No refusal or admission rule is added (0% of readings newly refused). The flaky drain test and a rerun of the failing test on the base tree are not part of this change. Tests: `cargo test -p athena-core failure_section`, `cargo test -p athena-core detail_from_job_logs` and `cargo test -p athena-core with_failure_detail`.
- A failing check now comes with a finding that links the files its output cites to the files the job changed. Failure class failing-check-blocks-all-criteria-unjudged-no-baseline (six jobs, for example 20261017-044408-wcwy, 20261017-182453-a5sf and 20261026-232434-6wfq). Root cause: the check stage has a baseline of base-commit failures but no mapping from a failing test's reported file paths to the paths the job changed, so a failure from a concurrent change is indistinguishable from the job's own, and the verifier is shown no output at all for a check Athena ran itself (`check_result_view` fills the tail only for a reused result). Fix, at those two inputs: in `crates/athena-core/src/verify.rs`, `failure_paths` reads the path-shaped tokens of a failed check's output tail, keeps only those that name a file tracked at the base or the candidate (exact match first, then a suffix match for a token with a `/`; a name that matches several files is listed as ambiguous and never called touched or untouched) and splits them into the files the job changed and the files it did not; `failure_path_finding` makes one Minor Athena finding from that, which also says how the failure got past the baseline (no usable baseline, a baseline with a note, no entry for the check, the same check passed on the base, the same check failed there with other tests, or a reused CI result), that the check ran on the candidate commit (the base plus the job's change), and that a cited path is where a test panicked or a file its message names and does not show what caused the failure; `judge_with_tree` calls the unchanged `judge` and appends those findings after every finding `judge` made, so a verifier Blocker or Major keeps its place among the first five findings a rejected job shows. In `crates/athena-core/src/run/verification.rs`, `verification_stage` reads the tracked paths of both commits from the verifier's snapshot, calls `judge_with_tree`, and `verifier_check_views` appends the same text to the detail of each blocking failed check in the verifier's brief, so the criteria are still judged and the verifier can see which red check could come from the job. A concurrent change reaches the tested tree only by being in the base, and a usable baseline then already marks the failure pre-existing; without a usable baseline the finding says so. No refusal rule is added: the finding is Minor and the check's reasons and the verdict are those of `judge`, so 0% of past accepted readings are newly refused. Limits: a cited path is not proof of cause (a test can fail on a file the job did not edit because of what the job changed); only the last 200 lines of a failed run's output are kept, so a cut panic line gives no finding; no finding is made when the output cites no tracked path, when the change list is unknown or the snapshot cannot be read, or for a pre-existing failure; the finding is part of what a retry carries with the failed output. Tests: `cargo test -p athena-core verify` (`failure_paths_resolves_cited_paths_against_the_tracked_files`, `a_failure_citing_a_path_the_job_did_not_change_carries_that_finding`, `a_failure_citing_a_path_the_job_changed_says_so`, `path_findings_follow_every_other_finding_and_leave_the_verdict_alone`) and `cargo test -p athena-core a_failing_check_citing` (a whole job whose check fails on a path it never touched and the verifier's brief holds the finding). D186 records the decision. This corrects the note under the baseline entry that said a clash with a concurrent change was not covered: the clash cannot be in the tested tree without being in the base.

### Added

- A push that changes `BRIEF.md` or `docs/spec.toml` is now checked before it leaves the machine, and on main in CI, and a BRIEF.md heading or dated addendum with no `docs/spec.toml` entry is refused with its name. Failure: a hand edit to BRIEF.md with no matching spec entry broke the spec coverage tests (`the_real_spec_covers_every_heading_and_addendum_of_the_brief`) and got three jobs rejected. Root cause: the spec coverage tests ran only inside a job's test run, and nothing ran them on a commit made outside a job, so the break showed three jobs later. Fix: `cargo run -p xtask -- spec-gate <old> <new>` (and `--pre-push <remote> <url>`, which reads git's pre-push lines from stdin) asks git which paths each pushed ref changes. When neither file is among them it prints `spec-gate: skipped ...` and exits 0. Otherwise it writes both files as they are at the pushed commit to a temporary directory and runs the real coverage tests of `xtask/tests/spec.rs` on them (`ATHENA_SPEC_ROOT`; the rule is not copied), then prints one `uncovered: heading <name>` or `uncovered: addendum <name>` line for each section with no entry and exits 1, or prints `spec-gate: ok`. A requirement with `mechanism = "none"` covers a section. `xtask setup` (so `./setup.sh`) writes `.git/hooks/pre-push`, a short generated script that runs it; a pre-push hook that is not that script is left alone unless `--force`, and a script of ours from another workspace path is rewritten. CI runs `cargo run -p xtask -- spec-gate "$BEFORE" "$AFTER"` as the last step of the `history` job on a push to main, with the read-only token and no write; a zero or unknown base commit runs the check. D192 amends D18: `pre-commit` and `commit-msg` stay symlinks to the adopted binary, and `pre-push` is the one generated script. Limits: it is a convenience gate and not a backstop, because it builds and runs the working tree's xtask and `spec.rs`, not those of the pushed commit, so a push that changes `spec.rs` is judged by the local rules, and `git push --no-verify` skips it; a working tree whose xtask does not build, a stale `Cargo.lock` (the hook uses `--locked`) or a moved workspace path makes the hook fail and refuses every push, even one that touches neither file, and the first push builds xtask; it judges the tip commit of each pushed ref, not every commit in the range, and runs only the two coverage tests, not the rest of `spec.rs`; a new branch is judged by the commits no remote-tracking ref has; CI on main fails the `history` run but cannot block a merge by itself, which is a host setting outside this change; Athena's own pushes run with hooks off and are not gated. No reading or refusal rule changes. Tests: `cargo test -p xtask --test spec_gate` (a new heading and a new dated addendum are refused and named, only the uncovered ones are named, the same edit with a mechanism-none entry passes, a range that touches neither file is skipped while a deliberately broken spec file would fail the check, a zero or unknown base runs the check, the pre-push form with a delete, empty input and a new branch), `cargo test -p xtask --bin xtask` (the hook is installed, executable and runs `spec-gate`, a foreign hook is kept without `--force`, and a real `git push` to a local bare repository is refused and leaves the remote ref, then passes with the entry, then skips) and `cargo test -p xtask --test spec` (the failure message lists one `uncovered:` line per gap).
- A reading of a request that claims a delay or a speed-up is now refused until it carries a `Timeline:` assumption with the real stage order and durations. Root cause: nothing required a reading of a delay or speed-up request to check the claimed figure against the real stage order and durations before planning around it. A request named a fix (move a call earlier) and a timing figure, and neither the reader nor the planner was required to compare that figure with the stages and their measured durations. Jobs 20261025-110525-8hzb, 20261025-034733-c453 and 20261025-190606-eebk each began that way, and introspections 20261025-110857-eqhd, 20261025-183009-xw7y and 20261025-190659-jvd7 each proposed a timeline of stages and durations before the method is fixed. Those jobs' own candidates are dropped and not redone. Fix, where readings are accepted and for the whole class: `reading::check_timing_claim` in `crates/athena-core/src/reading/surveys.rs`, one `step!` line in `refusing_check` after `check_records_measure`. It applies to a code or tests reading with a behavior criterion. It fires when the request (without the lines Athena's root-cause request copies from earlier records), the summary or a criterion holds, in one sentence, a speed, delay or cut phrase and a duration figure, or a speed phrase and a stage noun, or a cut verb, a time word and a stage noun. The reading must then hold a `Timeline:` assumption with a `crates/` path, two or more durations, the order of the stages, a source label (`measured`, `recorded` or `estimate`) and the claimed figure. The reader has no records and its prompt has no room, so the refusal text carries what it lacks: the six stages in pipeline order (reading, planning, producer, checks, verifier, landing and rebuild), that `athena status` prints their medians, a request to say whether the request's own figure matches or to label it an `unchecked estimate`, and an example whose path exists. A reading that adds or changes a reading check (a criterion declares `newly refused` readings and a deliverable is under `crates/athena-core/src/reading` or the refusal corpus) is exempt; the same declaration beside a pipeline file is not. This check refuses more readings; the higher refusal rate is intended: expected 4% of newly refused readings. That is an estimate, not measured: 3 of about 1000 scored jobs recorded the class, and the replay at verification measures the real share. Limits: lexical, with no reading of negation; figures written as words are not read; `earlier`, `delay` and `slow` need a figure, and `earlier` before a noun such as `attempt` is not a trigger; `throughput` requests are not read; a timeline proves presence, not that its figures are true. The corpus case `ci-wait-time-spent-reading` (`Reduce time spent waiting for CI`) now expects a refusal by `check_timing_claim`, since it is a request to cut a stage's time; `check_records_measure` still does not refuse it, and the new case `ci-wait-time-spent-with-timeline` accepts it with a timeline. No prompt is changed. Tests: `cargo test -p athena-core timing_claim` (the 8hzb-style request refused without a timeline and accepted with one, the shapes of the class, the readings left alone, each missing timeline part, the example checked against the repository files) and `cargo test -p athena-core --test refusal_corpus` (17 new cases, 14 new input forms). D190 records the decision.
- The planner brief now states the planner's own deadline and how to pace against it. Root cause: the planner's fixed wall-clock deadline (`planner_timeout_s`) was never stated to it, so it explored until it was killed and left no plan; planning then stopped with "the planner did not complete: deadline of 600s reached" (jobs 20261114-041123-hvyh and 20261030-113229-kgrg, both under a 600 s planner limit). Commit 740a9e4 later raised the live `planner_timeout_s` to 86400 (`athena.toml`, see Changed), so this change does not end those two failures by itself; it covers any configured deadline, such as the 600 s the run tests and other repositories use. Fix: `PlannerInputs` in `crates/athena-context/src/briefs/planner.rs` gains `deadline_s`, filled in `planning_round` (`crates/athena-core/src/run/planning.rs`) from `cfg.planner_timeout_s`, the value passed to `agent_spec`, so the figure shown is the figure enforced. `DEADLINE_RULE` is written by `planner_brief` as its own `## Deadline` section before `## Report`, in first-round and revision briefs. It says a planner stopped at the deadline sends no plan; that the planner has no clock (Read, Grep and Glob show no time), so it counts tool calls against a reading order (deliverables, then the callers, tests and config each criterion names, then the rest); to stop exploring by half the deadline (an estimate and a judgement call, not measured); and to return the best complete plan with unresolved items as `User:` or `Host:` open questions. It is prose, information and not enforcement: no refusal rule (0% of past readings refused), no prompt, config or token budget change, and no draft persistence, resume or retry of a timed-out plan. Whether planners follow it is not measured. The two jobs' own requests (follow-up queueing, kill-switch resume) are separate. Tests: `cargo test -p athena-context planner_brief_states_its_deadline_and_the_stop_early_rule_in_both_rounds` (deadlines 600 and 1200, both rounds) and `cargo test -p athena-core the_planner_brief_states_the_enforced_deadline_and_a_planner_deadline_still_stops_planning` (configured 600 and 4321: the brief figure equals the recorded timeout, and a planner stop at the deadline still ends the job as a planning stop).
- The planner brief now tells the planner to cite the code behind each claim about existing behavior. Root cause (failure class plan-leaves-code-answerable-questions-open-and-skips-adjacent-existing-path-fails-planning-rounds, eight introspections): the brief asked the planner to settle questions and list callers but never required each claim about existing callers, producers and states (what consumes a state, which sites produce each error class, which forms a rule accepts, which records a gate reconciles, a role or config limit) to name the function and file:line read, nor a revising planner to settle a finding that names a file and function by reading that code, so plans guessed or missed an adjacent path such as `[parallel] max_concurrency`. Jobs 20261030-013555-f5qm, 20261031-030119-tw3v and 20261103-075205-wbtm recorded no candidate; their work is not redone. Fix: `CODE_CLAIMS_RULE` in `crates/athena-context/src/briefs/planner.rs`, appended to the Report of `planner_brief`, so first-round and revision briefs both carry it. It is prose only: no refusal rule (0% of past readings refused), no prompt change, no token budget moves. Whether planners follow it is not measured. Tests: `cargo test -p athena-context planner_brief` (new `planner_brief_requires_code_claims_to_cite_the_code_in_both_rounds`; the Report size pin includes the new rule).
- Athena now runs a real-records criterion itself before the verifier does. Root cause (failure class 20261111-105030-a2bc, five status- or usage-measure jobs between 11 and 12 Nov 2026; introspections 20261111-105017-5k6m, 20261111-122618-q1ha, 20261111-145341-v9p4, 20261111-212939-722z, 20261112-074421-cpkp, 20261112-180919-sydm, 20261112-190037-pkhv, 20261113-000027-1saa): the reading gate already makes such a reading carry a behavior criterion that runs `status --snapshot` on the real records against an independent range, but nothing ran that criterion before the final verdict, so producers shipped measures checked only on fixtures, or evidence that cited no command that ran, and the verifier rejected the whole job. Now, after each producer report and the in-loop checks and before the loop can end, `Athena::loop_records_criteria` (new `crates/athena-core/src/run/records_criteria.rs`, called from `producer_loop`) runs each behavior criterion whose text holds `status --snapshot` and `real records`, in Athena's own process, on the producer's work tree and the job's evidence snapshot. Any form of the command (`cargo run -p athena-cli -- status --snapshot evidence`, `athena status ...`, a bare `status --snapshot ...`) runs as `cargo run -p athena-cli -- status --snapshot <evidence>` with the arguments after the directory kept, so it measures the producer's change. It runs only where the repository has the `athena-cli` package; elsewhere each criterion is recorded as `not run`. The command and its output reach both readers: a problem is sent back in the one existing send-back (`PRODUCER_SEND_BACKS` is unchanged, so no loop is added) with the command, the judged lines and the output, and every run, judged or not, is an entry `records-criterion-<n>` under the checks in the verifier's brief. That entry says it is Athena's own run, that it does not count as the verifier's command, and that the verifier must run the same command in its snapshot and cite it. A send-back has two causes only: a parenthesised list of three or more job ids (`YYYYMMDD-HHMMSS-xxxx <value>`) that all show the same value, which needs no stated range, and the first figure after the criterion's measure phrase (the words after `real records` between `the` and `it prints`) that lies outside the range stated after `expected range`, in minutes, seconds, hours, USD or percent. Figures after a `;` or inside parentheses, such as `the 5 landings before: 0.40 USD` or `longest 1.0 s`, are never judged, and stage medians or daily counts are never a per-item list. Everything else is only recorded as `not judged` or `not run` with its reason: no phrase on any line, no range that can be read, no figure in the unit, a failing build (already a failing in-loop check), a timeout, low disk or a busy build slot. An evidence snapshot that is missing, has no readable `history.json`, or is not readable under the producer's policy ends the job early, before any verifier, with a reason that names the snapshot. A limit to know: today's `athena status --snapshot` prints medians, totals and daily counts and no per-job list labelled by job ids, so the constant rule can fire only when the producer's change makes the command print one; the range rule fires for a criterion that states a numeric range and whose phrase names a line printing a figure in that unit. A candidate taken through the resume shortcut runs no producer pass and so gets no records run; a retry that runs the producer again gets one after each pass. The producer brief's `## Checks before the verifier` section gains one sentence saying how this is judged and asking for no change to what a command prints. The stored verifier brief, the invocation detail and the failure reason carry `<state>/jobs/<id>/evidence` and no machine path; the text sent to an agent has the real path. The verdict is unchanged: the criteria a verifier cites are now redacted the same way as the commands it ran (`verification_stage`), so a cited command that names the evidence path is compared in one form on both sides. Tests: `cargo test -p athena-core records_loop` (fake producer: a constant measure is sent back and the fix reaches the verifier, an in-range measure is recorded in the verifier's brief, a verifier that runs and cites the command lands and one that cites it without running it is unmet, an out-of-range figure is sent back, an unreachable snapshot ends the job with no verifier, stored versus sent text, fixture-only criteria run nothing, no `athena-cli` package, a busy slot, and the real `Throughput::text()`), `cargo test -p athena-core records_criteria` and `cargo test -p athena-context records_run`. D183 records the decision.
- The producer brief now states the producer's own per-run time limit and how to pace against it. Root cause of the failure class "producer deadline exceeded on a small job": the producer stage was never told its own per-run limit, so it could not pace against it and its existing pacing rules (targeted tests, the full suite at most once) had nothing to hang on. The limit was enforced (`spec.timeout` in `crates/athena-agent/src/claude.rs`) but written nowhere the producer reads. Fix, at the stage's inputs: `ProducerInputs` in `crates/athena-context/src/briefs.rs` gains `deadline_s`, and the brief gains a `## Time budget` section (`time_budget_section`) for every brief shape (fresh, retry from a seed, retry from the base, stale conflict, timeout resume; a send-back is the brief plus its own text). It says each run, the first and any send-back, is stopped after that many seconds, that a stopped run sends no report, to do the smallest change that meets every acceptance criterion first and report when the criteria are met, to leave no half-edited file and no broken build between steps, to use targeted tests, and to run the full suite at most once because Athena runs it again. The number is `producer_deadline_s(jc)` in `crates/athena-core/src/run/producer.rs`, the one accessor that sets both the invocation's timeout and the brief's text, so the stated and the enforced limit cannot drift. Jobs 20261010-154006-vc5k, 20261016-052605-qw38 and 20261018-070117-qmxv recorded no candidate, so nothing is kept from them; this change addresses their shared cause, and their original requests (the verifier snapshot note, the auditor and warden roles, the baseline checks) are not redone here. Limits: the live limit is 86400 s (`athena.toml`, see Changed), so the brief states 86400 seconds today; the 1800 s of the failure class was the earlier value, and the number matters most if the limit is lowered again. The producer has no `date` command under the default grant, so the brief says to read the time only if its own command list includes `date` and otherwise to pace by the order of work. A silent stretch of one third of the limit still stops a run; the brief does not state that window. No refusal rule, hold or watchdog is added: the expected share of past accepted readings newly refused is 0%. No prompt file, `athena.toml` or `defaults.toml` changed, so no token budget moves. Whether producers follow the text is not measured. Tests: `cargo test -p athena-context time_budget` (each deadline appears in its own brief, in five brief shapes), `cargo test -p athena-context a_small_job_brief_carries_its_short_deadline` and `cargo test -p athena-core the_producer_deadline_in_the_stored_brief_is_the_one_the_invocation_runs_under` (a configured 4321 s is the invocation's timeout, the recorded caps and the number in the stored `brief-producer.md`).
- Athena now runs the configured checks (fmt, clippy and test) on the producer's tree before the verifier, and sends a failure back once. Root cause: the recorded checks ran only at verification, so the producer could not see a failing gate before the verdict, and one failed check rejected a whole job that one repair pass could have fixed (job 20261114-045625-aymy asked for this and died in planning at the deadline). In `producer_loop` (`crates/athena-core/src/run/producer.rs`), after the format step, the replay and the mirror check, `Athena::loop_check_failures` (`run/checks.rs`) runs the routed checks through the verification executor, `SnapExec` and `run_check`, in the producer's own build directory (`target/produce`, so the job still holds one build) and with a build slot only if one is free (it never waits). A failure that did not time out and did not already fail on the base joins the unmet criteria in the one existing send-back: `append_check_failures` (`run/send_back.rs`) adds its command, exit status and output tail, and the stored `self-check failed: …` detail names it. `PRODUCER_SEND_BACKS` stays 1 and no loop is added; a check still failing after the send-back reaches the verifier as a `producer-report-gaps` entry, flagged. The run is advisory and the verification run stays the verdict: low disk, a busy slot, an error and a change to check-tool configuration skip it with a `producer   checks not run before the verifier` line, and only the kill switch ends the job from it. So that `git ls-files` in a check lists the files the producer added, `ExposedIndex` builds the work tree's index in a temporary file (`GIT_INDEX_FILE` set only for that one `git add -A`), installs it as the snapshot's index for the run and restores the old one on drop; the variable is never exported to the checks, a departure from the request's wording, because the git calls of Athena's own tests would share one index. The producer brief gains a `## Checks before the verifier` section and `prompts/producer.md` says the same in the same number of bytes. Cost, an estimate and not measured for this run: about one more check run per pass (a median of 1107 s in `docs/design/warm-baseline-build.md`), and up to about half the early runs skipped when two jobs overlap on the one build slot. In the tests the CI-reuse constant `MARKS_BASELINE_OUTSIDE` now marks only in a `*/baseline` directory, because the configured command now also runs in the work tree. Tests: `cargo test -p athena-core a_failing_check_is_sent_back`, `a_check_still_failing_after_the_send_back_is_flagged`, `all_checks_passing_means_one_producer_call`, `a_file_the_producer_added_is_seen_by_the_in_loop_check`, `the_exposed_index_lists_new_files_and_is_restored_on_drop`, `an_error_in_the_in_loop_run` and `cargo test -p athena-context producer_briefs_say_athena_runs_the_checks_before_the_verifier`. D182 records the decision; D115 and D156 stand.
- The explainer page has a skip link, a CSS-only core/expert track switch (a checkbox; no script), a learning-path list of every section under the header, `:focus-visible` outlines and a `prefers-reduced-motion` rule. The Counters and Transitions sections are expert-only; the claims, the glossary and the next steps stay in every track, so no in-page link is dead. The decisions page gets the skip link and shared styles only. `cargo test -p xtask site` renders the real page in both tracks and fails on a dead anchor or a hidden claims section. Spec requirement OLY-B-D2-02 now names `xtask/src/site.rs` with `status: not shown`.
- OLY-B-S7-01 now has a mechanism: `check` in `crates/athena-core/src/comparison.rs`, a pure function over a `Comparison` record. It reports a gap for a concept or mechanism comparison missing one of the three systems (`lab::SYSTEMS`), no concepts, no comparisons, and an essay that is absent, blank, over 800 words, or lacks `prompt` or `orchestrat`. Limits: an entry counts when it names a system and has text, a concept or mechanism left out is not detected, and nothing runs `check` on a real three-system study, so the measure ends `status: not shown`. Test: `cargo test -p athena-core --test comparison`; the test target is registered in `xtask/shard-timings.txt`.
- The reader and the planner are now told to read a reused field's documented meaning before mapping a requirement onto it. Root cause: neither stage was ever told to verify that a struct field, CLI argument, record key or config key it reuses means what the requirement needs, so two jobs matched a field by name: 20261030-013421-tfwf (a restart's `via`, documented as what the new context read to resume, taken as "fixed in Athena") and 20261113-194336-scfc (`hard_producer_*` taken as a planner upgrade without checking the live `athena.toml`). The reader brief's Reading rules (`READING_RULES` in `crates/athena-context/src/briefs/reader.rs`) gain one `(prose only)` line asking for a `Field meaning:` assumption that quotes the documented meaning with a path:line, says why it fits and, for a config key, gives the live `athena.toml` value, or plans a new field; the planner brief's Report (`FIELD_MEANING_RULE` in `crates/athena-context/src/briefs/planner.rs`) carries the same instruction. Both texts are generic. No refusal check is added and `crates/athena-core` is unchanged, so the expected share of past accepted readings newly refused is 0%. The prompt files are unchanged, so no token budget moves. Tests: `cargo test -p athena-context the_reader_brief_requires_a_field_meaning_assumption_for_a_reused_field` and `cargo test -p athena-context the_planner_brief_requires_a_reused_field_to_quote_its_meaning_and_check_the_live_config`, with the size pins in `briefs.rs` moved by the new text. Whether the stages follow the rule is not measured. D180 records the decision.
- The planner can run at a stronger model and effort on a revision call. Two optional `[models]` keys, `planner_revision_model` and `planner_revision_effort`, apply to a planner call that follows a critic revise or a mechanical plan-rule revision (`planning_round` in `crates/athena-core/src/run/planning.rs`). Round 1's first call, and a seeded first call from a kept plan, keep the ordinary planner setting. Each part is used only when the key is set and not weaker than the planner's current value: effort by position in `EFFORT_LEVELS`, model by position in `producer_allowed`, which is now documented as weakest first (`Models::planner_revision_setting` in `crates/athena-data/src/config.rs`). A part that would lower the value is ignored on its own, and neither key reads `hard_producer_model` or `hard_producer_effort`. `planner_revision_model` must be in `producer_allowed`, and `planner_revision_effort` must be an effort level; both keys are cleared from the reading digest, so no stored reading goes stale. The planner line now shows the effort (`planner    <model> · <effort> · …`), and the invocation record carries both values. In this repository `athena.toml` sets `claude-sonnet-5-5` and `xhigh`. Effective planner setting here, without the change and with it: a hard reading ran sonnet at high in every round; now round 1 is sonnet at high and each revision call is sonnet at xhigh (effort only). An unmarked reading planned because it asks for a fails-without run ran the reader's pick (haiku or sonnet) at high in every round; now round 1 is unchanged and each revision call is sonnet at xhigh, so a haiku planner moves up to sonnet. `planner_usd` and `planner_timeout_s` are unchanged, so a stronger call can reach its cap. Tests: `cargo test -p athena-core planner_revision`, `cargo test -p athena-core a_critic_revise_sends_the_next_planner_call_at_the_revision_model_and_effort`, `cargo test -p athena-data planner_revision` and `cargo test -p athena-cli --test drain planner_revision`. D179 records why dedicated keys replace `hard_producer_*`.
- A design note, `docs/design/direct-main-single-commit-landing.md`, for throughput review 20261113-190159-mapn (job 20261113-194957-ws30, a retry of 20261113-190327-f794). It proposes retiring the long-lived local landing branch and building each job's single landing commit on fetched host main by `Git::merge_tree` from the base `Verified::base()` gives. It names the preconditions of `plan` in `crates/athena-core/src/land.rs` and how migration meets them, lists alternatives and risks, and predicts 5.0 minutes saved against the 2342.1 median, scored as the `THROUGHPUT.md` median after the change against 2337.1. Docs only; nothing in `crates/` changes. D178 records it.
- The homepage's Next steps now lists the prerequisites as a nested list (git 2.40 or later, a C linker (`cc`), curl, and Claude Code or npm to install it), matching the checks in `xtask/src/main.rs` `setup()`, and says that `athena ask` acts on the git repository in the current directory (`Git::discover(cwd)` in `crates/athena-cli/src/wiring.rs`). `cargo test -p xtask --test site_page` asserts the clone command, the list items and the sentence.
- A request can be put on hold so that `athena drain` never dispatches it. Before this, the only way to keep a queued request from running was to lower its priority, and a drain still dispatched it once nothing better was waiting. `athena hold <job>` appends an `athena.hold/1` record (`<job>/hold-<n>.json`, state `on_hold`) and `athena release <job>` appends a later one (state `released`); the highest `n` wins, the request record is never rewritten, and the hold is independent of priority. A request can be held while it is queued, read (proposed) or interrupted, but not while it runs; releasing a request that is not on hold, or holding one that already is, is refused with a message and commits nothing. `Plan::build_with` (`crates/athena-core/src/plan.rs`) leaves an on-hold item out of the order at any priority and holds back whatever depends on it; `Drain::prepare` does not read it, so an on-hold item costs nothing. `athena plan` lists it as a `held` line with the reason "on hold", `athena status` ends its line with "on hold", and a lower priority alone still never holds a request back. The error-review backfill (`backfill_step` in `crates/athena-core/src/hestia.rs`) skips an on-hold request, so it is not closed and replaced by an unheld copy. This is not the disk-space hold on a status line and not the dependency hold. The dependency rule for rejected jobs (job 20261030-013323-nmnv) is unchanged. Tests: `cargo test -p athena-cli --test drain on_hold`, `cargo test -p athena-cli --test drain hold_and_release`, `cargo test -p athena-core on_hold` and `cargo test -p athena-data a_hold_record`.
- Introspections are deferred while the kill switch is on and run after `athena start`. `Athena::introspect_job` and `Athena::introspect_intervention` read the switch before the model can be reached. With it on, the event is kept as a file in `<state>/introspect-pending/`: no model call, no failed record, and an event already queued is not queued twice. `athena start` (`Athena::start_with`) then runs the queue, oldest first, deleting each file once its record is committed; an event whose run fails stays a failed record and is not queued again. `athena start` also queues an event whose only introspections failed with "the kill switch is on" (a record written before this change), so those are rerun once: the introspections of jobs 20261029-142858-5c0p and 20261017-155259-7mjc are such cases, and each costs one model call on the first `athena start`. Two `athena start` commands at the same moment are not guarded against running one event twice. No record type, status or schema changed; `cargo test -p athena-cli --test introspection` shows the deferral, the run on start, the intervention case and the rerun. D177 records the design.
- OLY-B-S4-01 now has a mechanism: `check` in `crates/athena-core/src/mechanism_explanation.rs`. It takes mechanism explanations and returns a gap for each absent prompt, code or run source, and, for the Athena instance, a gap when no source is one of Athena's own records. `cargo test -p athena-core --test mechanism_explanation` shows each gap, no gap for a complete explanation or for a non-Athena instance without records, and checks the spec entry. Limits: a record source stands in for primary evidence, and a mechanism with no explanation is not detected. Its measure ends `status: not shown`; nothing yet runs it on a real Athena study. The test file is registered in `xtask/shard-timings.txt` with a 5.00 s estimate.
- OLY-B-S3-02 now has a mechanism: `reconcile` in `crates/athena-core/src/divergence.rs`. It compares claims from prompts and docs with observations by key and returns a `Divergence` finding for each mismatch, unobserved claim and undocumented observation. `cargo test -p athena-core --test divergence` shows each kind and no finding for matching input, and its test `spec_entry_has_a_real_mechanism` checks the spec entry. Its measure ends `status: not shown`; nothing yet runs it on the real prompts and docs. The test file is registered in `xtask/shard-timings.txt` with a 5.00 s estimate.
- OLY-B-S3-01 now has a mechanism: the lab run configuration in `crates/athena-core/src/lab.rs`. `LabConfig::parse` refuses a configuration without a task, a pinned commit, or a positive USD spend cap for each of the three systems; `check_run` refuses a run whose recorded spend has reached its cap; `fingerprint` gives a stable hash of the configuration. `cargo test -p athena-core --test lab_runs` shows each outcome and checks the spec entry. Its measure ends `status: not shown`; nothing runs the systems yet. The test file is registered in `xtask/shard-timings.txt` with a 5.00 s estimate.
- OLY-B-S1-02 now has a mechanism: `crates/athena-core/tests/study_instance_split.rs`. On the real files it checks that every `studies/<id>/` holds no code file and has a `pin.json`, and that nothing under `crates/athena-cap-study` names an instance by `studies/<id>` or a quoted id. It complements `StudyCapability::admit` and the per-instance conventions test in `crates/athena-cap-study/src/rules.rs`, which the mechanism text cites. Negative tests cover a code file, a missing pin, a capability naming an instance, and a bad measure. A fresh context per instance and the fix-and-re-check of gaps are not shown by static files, so the measure ends `status: not shown`. The test file is registered in `xtask/shard-timings.txt` with a 5.00 s estimate. No runtime or prompt change.
- OLY-B-A13-01 now has a mechanism: `ContextLoad::compute` in `crates/athena-core/src/context_load.rs` and a `context` line in `athena status`. For each class of work with at least three landed jobs that have a token record, it prints the mean input, cache-read and cache-write tokens loaded per landed job, the landed share of the class's closed jobs, and the mistakes attached to those same closed jobs; a mistake with no job, or on a job outside a shown class, is counted in a separate note and never folded into a class. A thin history prints no line. `cargo test -p athena-core --test context_compression` asserts exact figures for known token counts and that mechanism `none` is a gap; a display test in `crates/athena-cli/src/display.rs` seeds records in a temporary repository and checks the printed line. The test file is registered in `xtask/shard-timings.txt` with a 5.00 s estimate. Measure ends `status: context`. D175 records the measure. Job 20261113-023315-gk4a, a retry of 20261030-033234-vm1m; no drain code changes.
- OLY-B-A9-01 now has a mechanism: the automation register in `crates/athena-core/src/automation.rs`. Each entry has an owner, a cost, measured savings and its source toil or repeat cause; `register` refuses an entry with no savings, and `review` lists the entries that cost more than they save for retirement. `cargo test -p athena-core --test automation_register` shows retire, keep and refuse outcomes and checks the spec entry. Its measure ends `status: not shown`; the rule is not wired into the drain or any gate, and the test file is registered in `xtask/shard-timings.txt`.
- OLY-B-A4-04 now has a mechanism: `setup.sh` (pinned, checksum-verified rustup-init only when cargo is missing) ending in one locked `cargo run -p xtask -- setup`. `cargo test -p xtask --test setup_one_command` reads the committed files and checks the spec entry, the single locked command, the pinned installer, the README entry point and that a mechanism of `none` is a gap. Its measure ends `status: not shown`; the test file is registered in `xtask/shard-timings.txt`. Setup behavior is unchanged.
- OLY-B-A3-02 now has a mechanism: `crates/athena-core/tests/learnings_recorded.rs` checks that every firstmate rationale record in `studies/firstmate-work-handling/rationales.json` has a decision, alternatives, tradeoff, reversal cost, provenance and a quoted source (on the card or on a claim it cites), and that `README.md` and section 15 of `docs/design/athena-v0.md` attribute the harness-engineering bundle under CC BY 4.0. Mutated copies (an emptied tradeoff, a missing quote, a missing claim, no license, no departure table) are each reported. Hermes has no study records yet, so it is not covered, and whether each section 15 row is true stays a verifier judgement. Its measure ends `status: not shown` and names the test; the test file is registered in `xtask/shard-timings.txt`. No refusal rule or configuration changes.
- The reader brief now ends its reference part with a `# Rules that judge criteria` section. Root cause of four repeated failures (criterion-contradicts-athena-default-or-invariant): the reader was never shown the rules that judge criteria, so readings wrote criteria that contradict them. The section (`criteria_judging_section` in `crates/athena-context/src/briefs/reader.rs`) states the verdict rules D43, D63 and D115 (a passing Athena check on the same tree counts as evidence), that `docs/decisions.md` and `records/` are append-only (record in a new appended decision with a Provenance bullet), and that the default-written `CHANGELOG.md` cannot be forbidden. `CHANGELOG_PATH` is now defined once in `athena-context` and used by `crates/athena-core/src/reading.rs`. Three tests in `crates/athena-context/src/briefs.rs` check the section and tie its wording to `VERDICT_RULES`, `DEFAULT_WRITTEN_FILES` and the append-only and changelog messages in the enforcing code, so a new or reworded row fails until the brief follows. No refusal rule is added and no prompt file changes: expected 0% of newly refused readings. D174 records it.
- OLY-B-A1-03 now has a mechanism: `push_back` and `next_big_task` in `crates/athena-cli/src/pushback.rs`. Evidence that a request is wrong, costly or in tension gives a pushback note carrying the evidence and an alternative; the request stays in effect until the change is agreed; a finished study gives a next-big-task proposal with reasons. It is not wired into any prompt. Its measure ends `status: not shown` and names the test `pushback_is_the_mechanism_of_oly_b_a1_03`.
- OLY-B-A1-02 now has a mechanism: `athena strategy` (`crates/athena-cli/src/strategy.rs`) with `docs/design/strategy-view.md`. Its measure ends `status: not shown` and names the test `strategy_view_is_the_mechanism_of_oly_b_a1_02`, which reads `docs/spec.toml` and runs the command over the real map and view.
- OLY-B-BND-01 now has a mechanism: a guard so Athena's pushes, replaces and branch deletes reach only the repository's own `origin` when it has a single URL (`guard_origin_write` in `crates/athena-core/src/gh/remote.rs` and `Git::own_origin_url` in `crates/athena-git/src/lib.rs`, used by the records writer too), and its pull request calls target only the repository named by that origin; `athena land --pr` now needs an https github.com origin, and an origin with a second push or fetch URL, or a push URL on another repository, is refused. Its measure ends `status: not shown` and names the test `gh::tests::git_remote_refuses_writes_to_any_remote_but_origin`.
- OLY-B-STD-03 now has a mechanism: `crates/athena-core/tests/buy_first.rs` checks that every external crate in the root `[workspace.dependencies]` is named in the Decision bullet of a Buy before build entry (D36 and a new entry that records `proc-macro2`, `syn` and `toml_edit` with their unmet needs), and refuses a stray crate. Its measure ends `status: not shown` and names the test; the test file is registered in `xtask/shard-timings.txt`. `Cargo.toml` is unchanged.
- OLY-B-RUN-02 now has a mechanism: `setup.sh` (pinned, checksum-verified rustup-init only when cargo is missing) followed by `cargo run --locked -p xtask -- setup`. Its measure ends `status: not shown` and names `cargo test -p xtask --test setup_repeatable`; the new test file is registered in `xtask/shard-timings.txt` with a 5.00 s estimate. Setup behavior is unchanged.
- OLY-B-RUN-01 now has a mechanism: the capability preflight in `crates/athena-core/src/preflight.rs` looks up each program a job's checks run, records the result in the job's `note` before any agent runs, and stops the job with an `environment:` blocker and a workaround plan when a bare-name program is missing; a missing bare-name check program used to land as a recorded pre-existing failure. Its measure ends `status: not shown` and names the test.
- OLY-B-O5-01 now has a mechanism: `Manager::restart` in `crates/athena-core/src/manage.rs` (the
  `athena restart` command) records each restart, and the `restarts` line of `athena status`
  (`crates/athena-core/src/status.rs`, `crates/athena-cli/src/display.rs`) counts them. Its measure ends
  `status: restarts`, a new entry in `STATUS_MEASURE_LABELS`. A real-spec test in `status.rs` covers the spec
  entry and the label. A restart at each milestone or when efficiency drops is not enforced and stays prose.
- OLY-B-O1-01 now has a mechanism: `bootstrap_range` (rule M6) in `crates/athena-gate/src/invariant.rs`, which
  accepts `Athena-Job: bootstrap` commits only until `records/jobs/bootstrap/outcome.json` closes the range. The
  measure is `status: not shown` and names `cargo test -p athena-gate bootstrap` (the new
  `crates/athena-gate/tests/bootstrap_requirement.rs` plus the existing rule-M6 test) and the `athena-core` test
  `oly_b_o1_01_no_longer_appears_in_the_spec_gap_list`. That v0 stays small remains prose. The gate and the
  records are unchanged. The new test file is registered in `xtask/shard-timings.txt` with a 5.00 s estimate.
- OLY-B-GOAL-03 now has a mechanism: `build_reading` in `crates/athena-core/src/reading.rs` commits the reader's
  forecast and a reference forecast in the reading before any work, `go_job` dispatches only a committed reading,
  and `class_forecasts` in `crates/athena-core/src/status.rs` scores them per class. Its measure ends
  `status: forecasts`, a new entry in `STATUS_MEASURE_LABELS`; `athena status` prints that line through the
  new `forecast_headline_lines` helper in `crates/athena-cli/src/display.rs` (same text as before). Three tests
  cover it: the spec entry, a reading that carries the forecast (and is refused without one), and the printed
  rows. Scoring is unchanged and no reading is newly refused.
- OLY-B-SET-04 now has a mechanism: `check_generation` in `crates/athena-core/src/iris.rs` reads the committed
  Iris spend ledger `docs/iris-ledger.toml` (whole cents, no entries yet) and refuses a generation that would
  take lifetime spend over the 1500-cent ($15) cap; exactly the cap is allowed. The cap is a constant in code,
  not a ledger field, and the ledger parser accepts only `date`, `cents` and `note`, so it cannot carry a
  credential. No generation path calls the guard yet, because no Iris client exists, so no reading is newly
  refused. The harness-engineering reference stays prose (`README.md` Attribution). The measure is
  `status: not shown` and names `cargo test -p athena-core iris` and `cargo test -p athena-core hestia`.
- OLY-B-SET-02 now has a mechanism: `Config::validate` in `crates/athena-data/src/config.rs` refuses any
  `athena.toml` Athena loads (this repository's or a user's) whose `[models]` roles (reader, producer_default,
  producer_allowed, verifier, hard_producer_model) name no Opus, no Sonnet or no Haiku model, with the new
  `ConfigError::ModelFamily`. The match is a case-insensitive substring of the model name, so a version bump
  passes; `[models.names]` (display text) is not read. Unit tests in `config.rs` drop each family, and
  `crates/athena-core/tests/model_roster.rs` loads the repository `athena.toml` through the real loader and
  checks the Jev gateway constants. Jev stays shadow-only. The 5.00 s shard value for the new test is an
  estimate. The measure stays `status: not shown` and names `cargo test -p athena-data` and
  `cargo test -p athena-core --test model_roster`.
- OLY-A-12 now has a mechanism: `undecided_surface_changes` in `crates/athena-core/src/design_surface.rs` takes the
  difference between two design-surface inventories and the changed paths, and reports one finding per surface
  kind with changes unless `docs/decisions.md` is among the paths. An empty difference gives no findings. It tests
  the path, not whether the log gained a new `## D<n>` heading, and it is not yet called when a change lands, so
  no reading is newly refused. The measure stays `status: not shown` and names
  `cargo test -p athena-core design_surface`.
- OLY-A-09 now has a mechanism: the re-triage function in `crates/athena-core/src/retriage.rs` keeps each open
  proposal queued before Olympus (2026-10-17) whose finding key is still raised and closes the rest with a
  recorded rejection reason. It is idempotent and an empty queue yields no decisions. The measure stays
  `status: not shown` and names `cargo test -p athena-core retriage`.
- The producer brief now tells the producer to find and run the existing tests that read the output it changes.
  Root cause of the repeated failure (jobs 20261111-105048-n7bm and 20261111-213010-8jgz, a new status line that
  broke an existing test, caught only at the final verdict): nothing in the brief asked the producer to find the
  tests that read the status, plan or display text it was changing before it reported. A new section, emitted for
  every reading and retry, says to Grep `tests/` and the `#[cfg(test)]` modules for the output, run each test with
  `cargo test -p <crate> --test <name>`, then the whole crate, and cite the commands and any failing test name in
  the evidence. It is information only; no check, gate or refusal rule was added, so 0% of past accepted readings
  are newly refused. The candidates of those two jobs are dropped, and the drain test flake is out of scope.
- An empty producer diff now fails with a recorded reason. Root cause of the repeated failure (jobs
  20261027-011733-vrsk and 20261111-145400-dx3z, both ended "the producer made no change"): the producer was not
  asked for a no-change outcome, and Athena discarded the report it had when the diff was empty, so an empty diff
  was a bare failure that did not say whether the work was already done, blocked or abandoned. The producer's
  structured output has a nullable `no_change` field (`already_done` with the evidence, `blocked` with the
  blocker, or `gave_up` with the reason); the producer brief asks for it whenever the tree is left unchanged; the
  kept report and the failure reason carry it, and a run that reports none says no reason was reported and names
  the `no_change` field. The job still fails exactly as before; no check, gate or admission rule was added.
  Records made earlier still parse. Left out of scope: a pre-dispatch check that refuses a job whose named source
  symbol is absent; stating in the brief that the item already sits at its target is a possible follow-up.
- Guards so a usage measure cannot go blind to a role again. Root cause of the repeated failure (usage measures
  that would have retired the steward, audience and auditor): invocations are kept in four places (each job's list
  and the steward, audience and auditor lists), and nothing guarded the list of sources or the list of roles, so a
  measure author could read one source without knowing of the others. The source fix landed in 41539a7 and b670592
  (`Records::all_invocations`, the split documented on `JobRecords::invocations` and in `docs/system-facts.md`).
  This change adds: a test-only `ALL_ROLES` list in the store, with a test that fails when a `Role` variant is
  missing from it; the store test that every loaded invocation is in `all_invocations` now loops over it;
  `MEASURED_ROLES` in `role_need`, with a test that every role is measured or on demand, never both and never
  neither; and a test that loads one run of every role through `Records::from_parts` and checks the output of
  `RoleNeed::compute` (every role counted, the steward, audience and auditor not measured and never candidates).
- The `role need` replay lists every role with its run count and the data source of that count. Root cause of the
  earlier wrong retire flags: the usage measure read a partial run source (the jobs' own invocation lists), which
  holds none of the steward, audience or auditor runs. Usage is now read only through `Records::all_invocations`;
  `athena status` prints one line per role, for example `steward: 1 (runs outside job records, since the window
  began)`, and marks flagged roles. Tests cover known-active roles and a mixed record set.
- `role_need` in `athena-core` (requirement OLY-9-11) and a `role need` line in `athena status`: roles with no runs
  in the newest eight jobs that ran a model are retire candidates, printed only when one exists. Jobs that never
  ran a model (dropped, stale, abandoned, declined, closed) are left out; failed, rejected and timed-out jobs are
  counted as failed. The steward, audience and auditor run on demand, so they are listed as "not measured" and are
  never candidates. Root cause of the earlier rejected attempt: the usage measure was blind to roles whose runs are
  kept outside job records (the steward, audience and auditor) and would have advised retiring the auditor. The fix
  is `Records::all_invocations`, the only source the measure reads, the split documented on
  `JobRecords::invocations`, `Records` and in `docs/system-facts.md`, a store test that every loaded invocation is
  in `all_invocations`, and tests that replay the measure over records holding those three roles.

- `role_value` in `athena-core` (requirement OLY-9-12): judges a new role against a simpler alternative by reusing
  `method_experiment::compare`, and allows retiring a role only when all its knowledge items are recorded elsewhere.

- `improvement_cycle` in `athena-data` (requirement OLY-10-02) and an `improvement cycle:` line in `athena status`:
  shows whether the records hold the final acceptance chain (a landed repair, a process finding, a candidate
  improvement linked to that finding by introspection id or failure class, an evaluation result, and an adoption
  decision). The evaluated stage needs the new optional `evaluation` field of a defaults proposal (cases and the
  failures of the baseline and candidate arms), never the number of jobs the proposal cites, so on records with no
  evaluation the line reads `not shown (missing: evaluated candidate, ...)`; no records at all is never success.

### Changed

- `athena status` prints one `learning:` line per repeated failure class under the `repeated` label, joining it to
  its addressing request (landed or open) and the specialization and trend outcome of that request's class of work
  (`learning::join`, requirement OLY-9-09). Nothing is printed when no cause repeated.
- A new reading check, `reading::check_records_measure`, refuses a code or tests reading that changes a measure
  computed from Athena's records (throughput, the keep rule, planning cost, refusal rates, check durations, landing
  time) unless one behavior criterion runs it against real records and names an expected range from an independent
  source (`history.json` commit times, landing record timestamps, recorded check durations, or `git log` with an
  `Environment:` assumption). Root cause: measures computed from the records were verified on fixture records alone
  and then showed wrong figures on the real records; on 2026-10-29 the landing time shown by `status` was 0.1
  minutes, then, after the first fix, 273.8 minutes, both against real landings of a few minutes. The check fires on
  the measure names in the summary or a criterion, and on a change to `status/throughput.rs` or `status/planning.rs`
  in `athena-core`, so a split or move of those two modules needs the criterion too, because a moved figure can
  change; a reading that names a measure only to say it is unchanged is also refused. The refusal text gives an
  example criterion that takes its range from `history.json` commit times and compares the `status --snapshot`
  output with it. The reader brief gains one rule line (other lines are shortened, so the section does not grow)
  and the planner brief one line. The check is lexical and proves only that the criterion exists; the verifier runs
  it. This check refuses more readings; the higher refusal rate is intended, expected 3% of newly refused readings
  (an estimate, not measured: about 7 of the last 200 commit subjects name these measures). Stored readings of
  queued requests that lack the criterion leave the drain queue until `athena go` or a new read.
- New design note `docs/design/direct-main-merge-tree-landing.md` for throughput review `20261111-055051-tjym`
  (landing and rebuild 2984.3 of 2990.6 median minutes per landed job): build each verified job's single landing
  commit on fetched host main with `Git::merge_tree`, not on the long-lived local landing branch. Covers the
  mechanism, existing code, alternatives, conflict handling, migration and rollback. Race handling rests on the host
  merge (an ancestry check before it, then a rebuild), not on a push refusal. Predicts 5.0 minutes saved per landed
  job, scored against the verifier-to-first-record stage, not the headline median. Design only; no code changes.
- The plan check (`open_questions_findings` in `crates/athena-core/src/admission.rs`) now sends a plan back to
  the planner, with no critic call and no round used, when an open question asks whether existing tests break
  or what a backticked named function does on its failure or retry path, even with a `User:` or `Host:` prefix.
  The prefix is stripped before the exemptions (a decision form, or a host-environment word in the body) are
  checked. About 3% of newly refused plans (an estimate, not a measurement). A new test in
  `crates/athena-cli/tests/job_plan.rs` shows it. The planner brief (`prompts/planner.md`) now requires each
  claim about existing code to be cited with file and line and every question the code can settle to be
  settled, and keeps "name only what you saw"; its size is unchanged. `crates/athena-agent/src/fake.rs` is
  unchanged on purpose: the scripted planner in the tests is the seam, and the built-in fake planner emits no
  open questions.
- The critic role prompt (`frame.critic`, now version 2) tells the critic to search for ways the plan's
  conclusions might be wrong; a test pins the rule and OLY-8-05 records it as its mechanism (`status: planning`).
- `planning_round` in `crates/athena-core/src/run/planning.rs` is split into smaller private methods
  (`critic_round`, `stop_on_mechanical_limit`) so no function exceeds the 200-line limit. Behavior is unchanged.

### Added

- `crates/athena-core/src/method_experiment.rs` defines a bounded baseline-versus-candidate experiment for a
  change to an engineering method (refused when unbounded or incomplete, stopped over its bound, else Better,
  Worse or NoDifference); OLY-9-05 records it as its mechanism (`status: not shown`). It is not wired into runs.
- `athena status` prints a `specialization` section: per class of work, each producer model and effort with its
  first-pass rate and landed share against the class's most-used setting, flagged "specialization helps" only
  when a non-default setting with at least 3 jobs does better, otherwise "not enough jobs" or "no better
  setting". It is the mechanism for requirement OLY-R8-01 in `docs/spec.toml`.

- An experiment's result is recorded as supported, unsupported or inconclusive (OLY-R6-02). `exploration.rs` gains
  `ExperimentResult`, a `result` field on `Experiment` and `record_result`, which refuses an invalid or unconcluded
  experiment. The spec measure ends `status: not shown`; the exploration tests show it.
- An introspection can record several causes, open hypotheses and contradictory evidence (OLY-R1-03). The model's
  answer and `IntrospectionRecord` gain `other_causes`, `open_hypotheses` and `contradictions`, each a list of at most
  5 entries, omitted when empty so older records read and write unchanged. `apply_answer` redacts and rewords the
  entries with the other prose fields and drops blank ones; `validate()` refuses a blank entry or a sixth. `cause`
  stays the one main cause that Hestia counts. `athena status` does not print the lists. The refusal of a text that
  cannot be reworded is tested through `clean_texts` with a closure for the reword step.
- `validate_item` in `crates/athena-core/src/steward.rs` now refuses a repeated-failure or proposal item that cites
  fewer than two distinct instances, so one instance is not treated as a general weakness (OLY-5-07). A repeated
  failure counts distinct jobs only; a proposal counts distinct references other than its own source. Commit ids and
  paths are not counted for a repeated failure, since neither is checked to exist. Blind spots are exempt. The rule
  does not check that the jobs show the same failure, and the clause of OLY-5-07 on inappropriate universal rules is
  not mechanized. The steward prompt is unchanged.
- `missing_neighbor_cases` in `crates/athena-core/src/verify.rs` lists the neighboring cases (nested navigation,
  browser history, direct links, interrupted flows) that a navigation fix's added tests do not mention. It is the
  mechanism for OLY-4-03; it is a helper, not a gate rule, and changes no verdict.
- `feedback_dimension_counts` in `crates/athena-core/src/introspect.rs` reports how many hypotheses or work items
  an introspection record holds for each feedback dimension (OLY-3-06); list fields count one per entry.
- The drain holds a line of work after two attempts that did not land, and does not retry it. A line is the
  scope guard's grouping (a request, its retries and its re-asks of the same words). It is held when none of its
  attempts was accepted and two did not land: a job rejected or failed (an environment stop is not counted, as
  for signal T1), or a job that closed landed locally but that the host did not take. A job counts as not taken
  when its pull-request link (its own, else the one opened early) has a state other than `landed` and no landing
  record names it; a link whose state is `landed`, or a landing record, takes the job out of that count. A job
  with no pull-request link at all is treated as landed, so it is retried as before, and a waiting pull request
  counts as not landed until it is seen merged. Held items are passed over as "awaiting diagnosis", not counted
  as failures, and `athena plan` lists them as held; nothing is written, so the hold lifts when a pull request
  lands or the request words change. The check never runs between an item's verified job and its landing, so
  an item's own landing retry still happens. Only the drain stops: `athena go` and `athena retry` are
  unchanged, as are signals T1 to T5. Not done here: the diagnosis job, its role brief and output schema, a
  line field on every job, and the `athena status` display of open lines.

- `filled_feedback_dimensions` in `crates/athena-core/src/introspect.rs`: reports which of the ten feedback
  dimensions (OLY-3-05) an introspection record fills. Recorded as the requirement's mechanism in
  `docs/spec.toml`.

- `crates/athena-core/src/exploration.rs`: a bounded-experiment model for Dionysus (OLY-2-15) that refuses
  empty or unbounded experiments and reports one that exceeds its bound as stopped. Recorded as the
  requirement's mechanism in `docs/spec.toml`.

- The homepage built by `cargo run -p xtask -- site` has a "Check it on a real job" section under the header.
  For one named landed job it shows the producer model, the verifier model, the verdict and each stage's
  recorded cost, all read from that job's records on the records branch, with links to the source records. It
  backs the header's claims that a different model checks the work and that each step's cost is recorded. When
  the records branch is not in the checkout, the section says so and shows no values.
- Hestia's sweep now owns Athena's recurring duties and schedules them, so none depends on a person remembering.
  `DUTIES` in `crates/athena-core/src/hestia.rs` and one table in `docs/design/hestia.md` (section 13, compared by a
  test) list six: the error-review backlog pass and the evidence-label derivation (every drain start), the
  code-health check (every landing), the periodic design review and the keep-rule threshold check (every 10
  landings) and the reading-rule refusal-rate check (every 5 landings). A drain start, a landing and
  `athena hestia sweep` each run the duties that are due and nothing else: a second sweep within the cadence runs
  none (it no longer re-runs the backfill and the label derivation, which still run at every drain start). Each
  duty that ran is recorded as a check named by its id in an `athena.hestia-sweep/1` record whose new optional
  `duty_pass` field holds the occasion and the landing total, which "every N landings" counts from; older sweeps
  still parse and make a duty read as never run. A duty that fails is recorded as errored and tried again at the
  next pass. `athena status` (text and `--json`) gains a `duties` section: each duty with its cadence, last run,
  next due point and an OVERDUE mark when the next sweep would run it (never run, last attempt failed, or its
  landings reached). The design review is read from the code-health baselines, the counter that queues it.
  `athena hestia last` skips drain-start and landing passes, which list only the duties that ran. Cost: every drain
  start and every landing that runs a duty adds one small records-only commit (none when nothing was due; the
  second landing hook for one landing runs nothing). The landing hook `code_health_after_landing` now goes through
  this schedule.
- A producer reply that says the weekly or session usage limit was hit (`You've hit your weekly limit · resets
  Nov 12, 3pm`) is now an environment stop, not a failure of the work. Before, only an `API Error: 429` was read as
  a usage limit, so this reply closed the job as `the producer did not complete` and counted against its line.
  `usage_limit_hit` in `crates/athena-agent/src/claude.rs` reads the reply (only an error result of subtype
  `success` or `error` whose text starts with the sentence; a model's own prose about a limit stays a failure of the
  work), and `producer_stop_reason` and `StopCause::of` in `crates/athena-core/src/disk.rs` close it as
  `StopCause::UsageLimit` with the reset time kept in the reason (`usage_limit_reset` reads it back). No record kind
  is added, and retry and resume read the cause as they do for a 429. `athena drain` now ends at the first job
  whose reply hit a usage limit, without a second attempt, with the new stop reason `usage limit` (`Stop::UsageLimit`)
  and a note `usage limit reached; it resets <time>`. A 429 now stops the drain the same way, at its first job, not
  after the item failed twice.
- `athena status` now shows, for each reading rule, how many first readings it refused and how many second
  readings (the reading made again with the refusal as a correction) it refused, over the last 50 first readings
  (`READING_WINDOW`, `ReadingRuleStats` in `crates/athena-core/src/status.rs`). A rule is named by its check
  function; a reading that was not valid reader output is counted under `other`. A reading is refused by the first
  rule that refuses it, so each refusal is counted under one rule. Nothing recorded which rule refused a reading,
  so a reader invocation record now has an optional `reading_attempt` field (`attempt` 1 or 2, and the refusing
  rule and its redacted text when refused); older records have none and are not counted.
- The Hestia sweep has a check, `reading-rule-refusals`, that flags any reading rule refusing more than 30% of
  the first readings in that window (`REFUSAL_FLAG_PERCENT`; a rule at exactly 30% is not flagged). The finding
  names the rule and its most common refusal text, so the reader's brief or the rule can be fixed. With fewer than
  10 first readings (`MIN_FIRST_READINGS`) the check examines nothing, flags nothing and does not report the rules
  as healthy. No reading rule, refusal text or prompt changed.

### Changed

- `deterministic_turn` in `crates/athena-agent/src/fake.rs` now hands the reader, producer, verifier and planner
  turns to separate private functions, so no function there exceeds the code-health limit. No behavior change.
- The root-cause request Hestia queues now asks first that the information the failing stage lacked be given to
  it (in its brief, the system facts it is shown, or its reader's inputs), and allows a refusal rule only when
  giving that information cannot prevent the failure, with the expected share of past accepted readings it would
  refuse stated in the request. Prose in the generated request only; no reading rule changes.
- New design note `docs/design/direct-main-landing.md` for throughput review `20261110-024838-mch9`: build each
  verified job's landing commit on host main (`Git::merge_tree`, then `Git::commit_tree`) and push it, instead of
  staging it on the local landing branch. Predicts 5.0 minutes saved per landed job and says how the next review
  measures it. Design only; no code changes.
- Records-history step 7b (D111), first slice: readers can now read the current records from the `athena/records`
  worktree. `athena_data::paths::records_worktree(state_dir)` is the one place that builds the worktree path
  (`<state>/records-worktree`). `Records::load_current` (`athena-core`, `store.rs`) and `RecordSet::load_current`
  (`athena-gate`, `records.rs`) read that directory when it exists, even when it is empty, and read `records/` in
  the treeish as `Records::load` and `RecordSet::load` do only when it is absent. `RecordSet::load_dir` is the
  new filesystem loader the two share (`Records::load_dir` now takes its `records/` half from it). With a
  worktree, landings come only from its `landings/`, not merged with the local records branch's tip. Only these
  readers moved: `athena status`, which includes its per-class forecast headline (`class_forecasts`), and
  `Athena::land_pr`'s job lookup. Every other reader, including the reference forecaster in `reading.rs`, still
  reads `records/` at HEAD and is listed by file and function in `docs/design/records-history.md` §14 as a
  follow-up for later slices. Nothing creates the worktree yet, so production behaviour is unchanged until the
  writer slice does. Tests with different job ids in the worktree and in `records/` show which source each of
  the three readers used, with and without the worktree.
- `xtask/src/site.rs`: `render` was 333 lines, over the 200-line function limit. Each page section (start here,
  states, counters, transitions, rationales, glossary, findings, next steps, claims, and the about/footer/wrapper
  tail) is now a private helper that `render` calls in the same order. The page is byte-for-byte unchanged and
  validation errors keep their order and messages.
- A change whose candidate leaves out `CHANGELOG.md` is refused at admission, and the producer is sent back for
  it first. The root cause of jobs 20261108-183842-fsaz and 20261028-000831-rkv5, which were failed only by the
  final verdict: `ensure_changelog` adds `CHANGELOG.md` and the `changelog` default to every change reading, but
  the default was a rule the producer must remember, and no code compared the diff's file list with the
  deliverables. A stated reason in `unchanged_planned_files` excused the file, and a docs-only design job gave
  one. Now `reading::changelog_unproduced` is true for a change reading that lists `CHANGELOG.md` (modify) with
  the `changelog` default while no changed path is the root `CHANGELOG.md`. `admission::changelog_required` adds
  one check: the base must classify `CHANGELOG.md` as an ordinary governed file, because a repository that marks
  it `athena-readonly` or `athena-exclude` already refuses any edit to it. Admission (`admit_without_secrets`)
  raises a `changelog` violation naming `CHANGELOG.md`, so the job ends before the verifier. The producer loop
  runs the same function after each report: a missing entry is sent back, with a reason in
  `unchanged_planned_files` no longer excusing it, using the extra send-back slot that files outside the allowed
  paths already have (`SCOPE_SEND_BACKS`). The shared fake change producer and the CLI test scenario now edit
  `CHANGELOG.md` when their brief lists it. Consequences: about 5% of change jobs are refused that were not
  before (an estimate, not measured), which is intended because those jobs failed later at the verifier; a
  repository with no `CHANGELOG.md` has each change job create it; a job refused at admission has no
  verification, so a retry restarts from the base; and a candidate admitted before this change without a
  changelog entry, if merge-resumed, is refused at admission.
- The firstmate page's Glossary gains `wake`, `endpoint`, `captain call`, `heartbeat` and `durable record`, the
  terms the transition cards use without defining. Each entry says the source does not define the term and
  states only what its cited claims show (c2, c3, c9, c17, c19, c23, c24). `ship` now opens with what a ship does
  (a task that changes a project, where a scout produces a report) and cites c33, c37 and c39 for it. A test in
  `xtask/src/site.rs` fails when a card uses one of the five terms as a whole word with no glossary entry, and
  pins the `ship` definition to the start of its entry. Changed in `intro.json` and `xtask/src/site.rs`.
- Every study is validated against its own pin, so a second study can be checked at all. The kept test in
  `crates/athena-cap-study/src/rules.rs` no longer hard-codes firstmate. It checks the conventions of every
  `studies/<id>/` (a 40-hex pin, a study id equal to the directory name, a quote on every file source, every
  claim text starting `[mechanism]` or `[prose-only]`, no guard of `none` said to be checked by code, and no
  `UNRESOLVED` or "not examined" placeholder in any study JSON file) and names the offending id in each
  failure. The placeholder check skips only a `sources[].quote`, because a studied system's own text may use
  those words and quotes must stay verbatim. It runs the full validation against `pinned-source/` only for
  the study whose `pin.json` URL and SHA equal `ATHENA_PIN_URL` and `ATHENA_PIN_SHA`, and compares the
  computed result with that study's `validation.json`. A `pin.json` with the same URL and a different SHA
  fails, naming the study. Precondition: the pinning change must set those two variables for the study's
  checks. With them unset the kept test checks conventions only and, when `pinned-source/` is mounted, prints
  a `WARNING` line; until the pinning change lands, the study verifier prompt's line that code already ran the
  validation rules does not hold. Several studies of one repository URL share that pair, which carries no
  study id, so the other studies of the URL fail the kept test with a different SHA; whether to skip them
  instead is open. Tests on rebuilt trees and temporary copies cover the matching, mismatching and tampered
  cases. The conventions are stated in the study producer prompt (the study set stays within the recorded
  producer budget). Study admission now refuses a change that spans more than one `studies/<id>/` directory
  (`study-one-directory`) and any path outside one study directory and `CHANGELOG.md`
  (`study-outside-directory`), beside the existing `build-output` refusal. In `xtask/tests/policy.rs` the
  boundary scan exempts only a source quote in `studies/<id>/claims.json` from its word list, never a study's
  own prose, and still scans machine-path fragments everywhere. Rationale-card quotes are not exempt. No
  file under `studies/firstmate-work-handling/` changes.
- The reader prompt gains one rule under "Reading the request". Root cause of a repeated misreading: "Athena
  knows X" is ambiguous between documentation for readers and behavior built into the agents, and nothing made
  the reader ask which, or list the rules that bound the affected role. Now, when a request says Athena or its
  agents should know or act on something, the reading says docs or agent behavior, names the roles and prompts
  that change, lists the bounding rules (ladder rungs, budgets, role limits, admission) and makes the blocking
  rules that are not owner-only deliverables. The fix is in the reader prompt, not in jobs 20261109-080749-p0fs
  or 20261109-080220-zkhy, whose README and steward changes are not kept. Prose-only: no refusal rule, check,
  governance file or budget changes. The filler "Users write lazily." is removed to fit; the reader set goes
  from 1929 to 1998 of 2000 tokens. A new test composes the real reader prompt and asserts each element. Docs:
  D170.
- The steward decides for itself and asks the owner only for an environment change or a token or credential
  Athena lacks (such as a missing `GH_TOKEN`). The steward role is version 3 (`records/roles/steward-3.json`):
  its prompt tells it to step back across repeated failures and blind spots, to decide and queue a request
  itself, and to write the five-field brief only for an environment or token need, with the owner's action in
  `if_yes`. The routing is enforced by code, by the brief's presence: `decide()` records a change with a brief
  as a proposal at any rung and never applies it; a change without one is applied inside the limit and only
  recorded above it. `open_proposals` lists a proposal that has a brief, or one with none that the raising
  role may change itself (the drain approves those); `in_limit` is false for a briefed item; the decisions
  page lists only briefed proposals. A new `blind_spot_needing_owner` gives a missing-token source a brief
  (key `blind-spot:github:owner-action`). The prompt and the output-schema descriptions are prose-only. A new
  test composes the real `STEWARD_PROMPT` with the contract and asserts at most 600 estimated tokens. An
  unbriefed item above the limit is recorded but no longer reaches the owner, so such an item is found only in
  the records or by its id. Docs: `docs/design/roles-and-ladder.md`, D169.
- The change producer prompt gains one sentence, and `docs/conventions/study-claim-support.md` explains it:
  when a job's files are under `studies/`, the producer opens each claim id a new or reworded statement cites,
  checks the claim text supports the sentence (including who acts), and lists each statement with its claim
  text in the change description. An unsupported statement gets a sourced claim or is dropped. Prose-only.
- README.md gains a section, "What can be changed", saying that no part of Athena's design is fixed and that a
  design change is an ordinary request recorded as a new entry in `docs/decisions.md`. It lists the
  paths admission refuses, from `admission.rs` and `.gitattributes`: `records/` (D06), `athena-readonly`
  paths (`BRIEF.md`, `LICENSE`), `athena-exclude` paths (`CLAUDE.md`), and any change to path classification
  (D09). Docs only.
- The always-loaded prompts are rewritten leaner, and the producer budget is rebased. The contract, the five
  role frames (reader, planner, critic, producer, verifier) and the four capability prompts drop text that
  repeats the output schema, the brief, the checks, the catalog or the defaults, and keep each role's job, its
  hard rules, every phrase a test or check reads, and the severity definitions (blocker, major, minor, nit).
  Explanation and examples move to the new `docs/agent-reference.md`; each of the five frames carries one line
  that says to read it "if docs/agent-reference.md exists in the working copy". The file exists only in
  Athena's own repository and is not compiled in, so on other repositories the pointer finds nothing and the
  frames stand alone; no rule lives only in the doc. A new test
  (`frames_name_the_reference_doc_as_optional_and_it_exists`) pins the pointer, a list of rule phrases and the
  severity terms in the frames. Estimated tokens (bytes / 3, rounded up), before then after, with the budget
  before then after: contract 326 then 310 (350, 350); reader 1997 then 1929 (2000, 2000); producer, the largest
  capability set, 1257 then 1018 (1300, 1200); verifier, the largest capability set, 1298 then 1233 (1300, 1300);
  planner, measured against the producer budget, 1217 then 1105 (1300, 1200); critic, measured against the
  verifier budget, 974 then 955 (1300, 1300).
  `BudgetSet::Producer` falls from 1300 to 1200; no budget rises. The contract and reader budgets stay because
  `run_pin_tests.rs` and `live.rs` pin those figures. The frame bound in `athena-context` tests drops from 900
  to 800 tokens and the contract test stays an exact pin, now on 929 bytes.
  Rules the first trim dropped are restored (the verifier's cited-document rule, judging user-facing output as its
  audience would, personal data in the harms list, "Change nothing", the reader's `producer_model` guidance and
  the planner's revision rule) and pinned in the frame phrase list; decision D168 lists every passage still
  removed with its reason.
  The six budget lines in `docs/system-facts.md` are updated because a test fails when they differ from the
  computed sizes; the file is not otherwise changed. The budget and size figures in
  `docs/design/context-engineer.md` are historical, and no test reads them.
- `crates/athena-context/src/briefs.rs` is split so it is under the code-health limits (it had 2544 production
  lines and `reader_brief` had 217). The boundary scan moves to `briefs/boundary.rs`, the reader's brief and its
  types to `briefs/reader.rs`, the planner and critic briefs to `briefs/planner.rs`, and the findings and plan
  rendering to `briefs/plan.rs`. `briefs.rs` re-exports every public item, so `athena_context::briefs::` paths
  are unchanged. `reader_brief` is now a list of calls to one helper per section. The brief text is
  byte-identical; `briefs.rs` has 1411 production lines and its longest function is 100 lines.

### Fixed

- A producer whose model login expires no longer loses its work. On 2026-10-28 a producer ran 30 minutes and
  then failed with `API Error: 401 OAuth access token has expired`; the login refreshed by itself minutes
  later, but the job was closed as a plain failure, nothing it had edited was kept, and the retry started from
  scratch. Now a 401 closes the job as an environment stop (`environment: producer login expired`, still
  `failed`, still resumable) and keeps the producer's edits the way a deadline does: the run builds a candidate
  commit from the work tree and a progress note, and the reason names the candidate. `athena retry` (and the
  drain's second attempt) starts the next producer from that candidate, with the note in its brief; the
  `## Resume` section no longer says the earlier producer reached its deadline, since either stop leads
  there. A usage limit (429), low disk and other failures keep what they kept before. The driver also calls
  again once, after a 30 second wait, when a call ends on a 401: the two calls count as one invocation, the
  second gets the time and budget the first left, the cost and usage of both are recorded, and the retried
  model is told that an earlier attempt stopped and its edits are in the working directory (the CLI keeps no
  session, so it cannot remember them). If the second call fails on a 401 too, or too little time or budget
  is left, the environment stop above applies, so `athena retry` is the next step. `athena stop` during the
  wait ends the call. `api_error_status` moved from `disk.rs` to `athena_agent::claude`, so the driver and the
  stop classification read a 401 the same way. Tests cover the driver (one retry and no more, the sums, the
  remaining budget, no retry on a 429, a stop during the wait), the kept candidate and note, and a retry that
  resumes from it.
- `athena drain`'s closing summary now covers the whole run across rebuild re-execs. On 2026-10-27 a run landed
  four jobs but printed `landed 1`: each rebuild re-execs `athena drain`, and the new process started its
  tallies at zero, so the summary showed only the last pass. Now `drain::run_pass` writes the run's tallies so
  far (landed, spend, the job lines, which are the jobs started, notes, rebases, improvement turns, the rating)
  to `drain.carry` in the state directory before the re-exec, and the continuing process takes the file and
  adds it to its own report; the summary's budget is the whole run's, so it reads `spent X of Y`. The
  remaining budget and job limit handed to the new binary are unchanged, so spend is not counted twice against
  them. `guarded` drops a carry when the start is not the drain's own exec, so a fresh drain starts at zero,
  and a carry that cannot be read is ignored. The plan, queue and waiting lists stay those of the last pass.
  Tests drive a rebuild between two landings and three passes with two rebuilds, and check the printed text.
- `athena drain` now dispatches in `athena plan`'s order when groups are involved. On 2026-10-27 the plan began
  with urgent items, yet drain started a normal item first. Root cause: `Plan::build_with` built the parallel
  groups wave by wave with greedy joining (an item joined the first group it could run beside), so a
  lower-priority item could sit in an earlier group than a higher-priority one that clashed with an earlier
  item, and drain, which works the groups in sequence, started it first. Groups are now built from the plan
  order (`groups_in_order`): each item, in plan order, joins the last group if it is path-disjoint with its
  members and depends on none of them, otherwise it opens a new group. A group is never before the group of
  anything it depends on, the groups flattened equal `Plan::order`, and with one job at a time drain dispatches
  exactly in plan order. Effect on group shape: an item that clashes with an earlier one now opens a new group
  and later disjoint items join that group, not an earlier one, so a clash chain can give narrower groups, and
  disjoint items of different priorities can share a group. `athena plan` prints the new groups.
- A request's title in `athena plan` and `athena status` skips leading `Priority:` lines and blank lines, so a
  request that starts with `Priority: urgent` is titled by its next line. Root cause: the shared title in
  `JobRecords::title` (`store.rs`) took the request's first line; it now calls `plan::title_line`. A request
  made only of Priority lines keeps its first line. Titles that come from a reading are unchanged.
- The commit subjects of queued and dropped requests skip leading `Priority:` lines and blank lines, so a request
  that starts with `Priority: urgent` is no longer titled `Priority: urgent`. `Queue a request:` takes its
  subject from `plan::title_line` (in `reading.rs`, `queue_subject`). `Dropped:` already took its title from
  `JobRecords::title`, which uses the same helper, so it is unchanged in code. Subjects are still cut at 60
  characters for queued requests.

### Added

- Design note `docs/design/per-job-main-landing.md` (proposed, nothing built) for throughput review
  `20261109-014617-5cg0`: one job, one commit, one pull request cut from current main. It first checks the review's
  premise: the 1842.1-minute landing stage is mostly a measurement effect (the newest landing record that lists a
  job's commit is used, and later pull requests list it again), so the 1830.0-minute saving is not claimed. The
  saving is stated in minutes from verifier pass to first landing record, and the next review reports both stages.
  `per-job-landing-branches.md` points to it.
- Earlier pull requests are closed when a later job's pull request lands their commits. Root cause: a job built
  on an earlier unmerged job's branch had no recorded dependency, and nothing reconciled the earlier pull
  requests after the later one merged, so they stayed open although `main` carried their commits. Failure class
  stacked-job-content-lands-via-later-pr; jobs 20261010-154004-60r4 and 20261010-154007-jbt9 (introspections
  20261017-125701-mkgp and 20261017-141752-2ffq). `PrLink` (`crates/athena-core/src/pr.rs`) gains `base_jobs`,
  found at landing, not when the job is cut: `land_pr` records the other jobs whose open link head is an ancestor
  of the landing commit (`record_bases`). Old links load with it empty, and an empty list is not written. After
  `land_pr` sees its own pull request merged (also on a later call, which retries a failed close),
  `close_carried_prs` in `crates/athena-core/src/gh/landing.rs` walks `base_jobs` and each earlier link's own
  `base_jobs`, so a chain A, B on A, C on B closes both A and B. An earlier pull request is closed, with a comment
  naming the merging pull request and the merged commit, only when the host reports it open and its head, as the
  host reports it now, is an ancestor of the merged commit or of the head the host was asked to merge. The second
  test is for squash merges (the only method this repository uses), whose commit never has the earlier head as an
  ancestor. A pull request that is merged or closed, or has a commit the merge does not carry, is not touched. A
  failure is a `PrReport.warnings` line; the merge and the landing record stand. `PrHost` gains `pr_status` and
  `close_pr` (default bodies are errors); `GhClient` reads `pulls/N`, patches it closed and posts the comment,
  under the existing read-pr host operation. Left open on purpose: a pull request whose head is still its job's
  early candidate, which is on no branch (the job was landed locally but `athena land --pr` never ran for it), and
  a stack that `plan_rebase` replayed under new hashes. Neither is reachable from the merge, and closing them needs
  another rule. Tests: the `stacked` module in `crates/athena-core/src/gh/tests.rs` and the link tests in
  `pr.rs`.
- A reading check for scope limits, `reading::check_scope_limit`, run as a `step!` in `refusing_check` right after
  `check_defined_terms`. Root cause: a scope limit written from the named files without listing default-written
  files and config consumers. The reader wrote "only these files may change" from the files the request named, and
  nothing at the reading gate compared the limit with the files Athena always writes (`CHANGELOG.md`) or with the
  tests and tools that load a changed config, so the job passed the gate and failed at verification. Failure
  class scope-criterion-too-narrow-misses-dependent-tests; jobs 20261018-045437-7z81 (the tests that load the real
  `athena.toml` were not allowed to change) and 20261023-052543-9bw7 (the limit left out `CHANGELOG.md`). The
  check refuses a limit that names its allowed files without `CHANGELOG.md` or "the deliverables", and a reading
  with an `athena.toml` or `defaults.toml` deliverable and a limit that has no `Consumers:` assumption naming
  deliverable paths, or saying none found or unchanged; the error names the file, why, and the repair. One matcher
  reads the limit: `change_limit` in `crates/athena-context/src/briefs.rs`, which `limits_changed_files` now
  wraps, so the gate reads a sentence as verification does. Only criteria are read, as in verification. The
  accepted reading asked for CHANGELOG.md to be listed as a deliverable; `ensure_changelog` lists it before the
  gate in production, so that would never refuse, and the check asks for it to be named in the limit instead.
  A defaults-proposal job lists `defaults.toml`, so its reader now writes `Consumers: none found` (or a real
  list) once. A proposed job whose stored reading has such a limit and omits these will leave the drain queue
  until it is read again, because the queue re-checks the stored reading. The scope tests in
  `crates/athena-core/src/run/tests.rs` pass a limit through the real gate, so their `LIMIT` constant now names
  CHANGELOG.md. The reader rule line is a new `READING_RULES` entry; the reader prompt is unchanged. The check
  does not search the repo: it forces the question and checks that each named consumer is a deliverable.
  Tests: `scope_limit_changelog`, `scope_limit_config_consumers`, `scope_limit_proposal_apply_shape`,
  `scope_limit_unaffected_readings`, `scope_limit_doc_and_changelog_name_the_cause`,
  `change_limit_reports_the_allowed_words` and the `scope-limit-*` cases of the refusal corpus. This check
  refuses more readings; the higher refusal rate is intended, expected 3% of newly refused readings (an
  estimate, not measured here; the replay at verification measures it). Recorded in D166.
- A cache-scope rule in `check_environment_reach` (in `reading`). Root cause: the reading stage had no step asking, for
  each CI cache or stored artifact, which ref saves it, which runs restore it, and which runs may write shared
  entries (jobs 20261025-034731-2am0 and 20261025-055626-er96; introspections 20261025-050603-wrv7 and
  20261025-065849-n99a), so two plans designed a fingerprint-keyed result cache and an early push whose CI run is
  reused at landing without asking. The check now also fires on a behavior criterion that ties a CI place to a
  cache or artifact word (or names `actions/cache`), on a CI run or result reused across refs, and on a
  created or modified `.github/workflows/` deliverable with a cache or artifact word. The reading then needs one
  `Environment:` assumption that names the cache, artifact or result and states its save scope, restore scope and
  write rights, for example "saved by the main branch push run, restored by pull request runs of the same branch
  and by main, written only by main"; the error names the part that is missing. A CI result matched by commit
  SHA is not a trigger. Tests: `environment_reach_cache_refuses_a_workflow_with_a_cache_without_scope`,
  `environment_reach_cache_refuses_a_behavior_cache_criterion_without_scope`,
  `environment_reach_cache_scope_covers_the_class`, `environment_reach_cache_scope_doc_and_changelog_name_the_cause`
  and the corpus test `environment_cache_scope_refusal_is_declared_intended`. This check refuses more readings;
  the higher refusal rate is intended, expected 3% of newly refused readings (an estimate, not measured).
  Follow-up, not done here: add the cache clause to the reader rule line in `crates/athena-context/src/briefs.rs`
  within its 220-byte limit.
- The reader's brief lists the pipeline roles enabled in the effective config under "Enabled roles", and
  `READING_RULES` gains a tenth, prose-only line: brief content targets only enabled roles. Root cause:
  readings put new content into planner and critic briefs although `[job_plan]` was off, because the reader was
  never told which roles run. `Config::enabled_roles` (reader, producer and verifier always; planner and critic
  when `[job_plan] enabled` is true) feeds the new `ReaderInputs::enabled_roles` in `read_once`. Tests:
  `the_reader_brief_lists_only_reader_producer_and_verifier_when_job_planning_is_off`,
  `the_reader_brief_lists_planner_and_critic_when_job_planning_is_on`,
  `the_reader_input_roles_come_from_the_config_job_plan_enabled_value`.
- A check that a verifier prompt does not contradict the verdict rules. Root cause: `judge` in
  `crates/athena-core/src/verify.rs` refuses a behavior criterion that cites no command or one the core did not
  see run (D43, D63, D115), but nothing compared the verifier prompts with those rules, so an edit such as
  "accept uncited commands" would have shipped and only been met by `judge` at run time. `verify.rs` gains a
  table of rules (`VERDICT_RULES`, each with a `source` phrase quoted from its header or a `format!` finding
  string) and a table of instructions the frame must keep (`REQUIRED_FIELDS`: `commands`, `whole simple command`,
  `request_reading_mismatch`), and one pure function, `check_verifier_prompt(text, scope)`. The enforcement point
  is the existing `cargo test` run on every candidate: the test
  `shipped_verifier_prompts_have_no_verdict_rule_conflict` runs the check on the shipped verifier frame and the
  cap-change and cap-study `verifier.md`, and a conflicting edit fails it with the rule id and the prompt line.
  Negation is judged per clause (split on semicolons, colons, full stops, commas and line breaks), so "Never
  refuse; accept uncited commands" is refused, and "evidence text alone is not enough" is accepted. A required
  field counts only where the instruction naming it stands (for example `in commands`), not as a bare word. The
  test `rule_sources_appear_in_the_header_or_judge_format_strings` reads only the header lines and the `format!`
  strings in `judge`, so a changed finding string fails until the table follows it. Limits: it is a word-set
  screen of the listed contradiction forms, not a language parser, and a comma splits clauses, so "Never, for
  any reason, accept uncited commands" is refused and must be reworded. No prompt file, `reading.rs` or reading
  rule changes; the reading gate is unchanged, so the expected share of newly refused readings is 0%.
- Crate reach facts and a test-placement reading rule. Root cause: a reading and a plan placed a test in a
  crate that cannot import the code under test (xtask is binary-only, with no library target), and nothing
  they read said which crates have libraries or may depend on which, so it was found late and fixed by hand.
  `docs/system-facts.md` gains a "Crate reach" bullet (4990 bytes in all, under the 5,000 cap) with one
  `- crate <name>: lib|bin|lib+bin; deps ...; dev ...` line per workspace crate, taken from the Cargo.toml
  files; the budget tests `system_facts_crate_lines_match_manifests` and `system_facts_crate_drift_is_rejected`
  fail on a doctored, missing, unknown or repeated line. `READING_RULES` gains a ninth, prose-only line
  ("Test placement"; no check, no refusal), and the reading-rules section cap moves from 2600 to 2750 bytes
  (about 2540 before the line, 2718 after). Merging failure classes 20261026-155850-0ksw and
  20261026-170231-4fcf lives in `records/`, outside a job, and is left to the records tooling.
- Plan admission refuses a plan that leaves caller and test impact to the producer. Root cause: planning was
  not required to settle which existing callers and tests run a changed path, and a risk or a dependent could
  say "producer to check", so plans passed the gate with that impact open (job 20261025-055626-er96: the risk
  "Existing go tests would call real gh" was left to the producer, and the lifecycle tests that assert no
  warning were missed). `plan_findings` now calls two rules after the open-questions rule: `risks_findings`
  gives a major finding at location `risks` for each risk whose text or mitigation defers the search for
  callers, readers or tests to the producer, and `dependents_deferral_findings` does the same at
  `dependents, dependent N` for a dependent's test or reason, so a deferral cannot move there. The plan goes
  back to the planner without a critic call. A mitigation that states a found answer with file and line, a
  procedural one such as "the producer should check that cargo fmt passes", and an empty risks list pass.
  Limit: the rule refuses written deferrals only. An omission with nothing written (job 20261026-193430-avnq:
  a move broke an `include_str!` read of `display.rs` that no one searched for) is covered only by the new
  line in the planner brief, which is prose. The rule refuses more plans: expected 5% of newly refused plans
  (an estimate, not a measurement); the higher refusal rate is intended, because those plans cost critic
  rounds on impact the planner can find by searching. Follow-up: the `OPEN_QUESTION_RULE` doc in
  `crates/athena-context/src/briefs.rs` still says the caller listing is prose only.
- The reader and producer briefs require every acceptance criterion to be checkable from the snapshot, the diff
  or the commands the verifier runs, never from the producer's report or change description. Section 5 of
  `docs/design/structure-pass.md` now puts its proofs in the snapshot or in commands the verifier reruns.
- `athena check --host-rules`: the read-only check of the host rules (GET requests only). It reports whether
  force pushes and deletion are forbidden on `athena/records` and whether branches must be up to date before
  merging on `main`, and exits 2 when a required rule is not in force or cannot be read.
- A design-surface inventory, its diff and its record (`crates/athena-core/src/design_surface.rs`), so the
  question "is the design settling?" has a number before any design review runs. `inventory_at(git, commit)`
  lists, from the files of one commit and with no model call, the commands and their flags (from the clap
  definitions in `athena-cli`), the `athena.toml` sections and keys the config schema accepts, the record
  schemas with their versions, the roles with their versions, and the workspace crates, each kind sorted by
  name so the same commit always gives the same bytes. `diff(old, new)` returns added, removed and changed
  items per kind with totals; a section added or removed counts once, not once per key.
  `Athena::record_design_surface` commits an inventory as the new `athena.design-surface/1` record
  (`records/design-surface/`), described in `docs/records.md`. No command was added, since one would change
  the surface being measured. Tests build a repository with two commits and check that an added command, a
  removed config section and a record schema moving to version 2 are exactly three changes, and check that the
  inventory at this repository's HEAD lists every command `athena --help` prints and every section
  `athena.toml` uses.
- A format step in the producer stage (`crates/athena-core/src/run/format.rs`): a job whose only defect is
  rustfmt layout now reaches the verifier formatted. Root cause: the producer may run `cargo fmt`, but only
  prose asked it to, and nothing made the work tree formatted before the `fmt` check, so jobs were rejected
  for layout and not for their work (job 20261108-023649-67f6 was rejected on one constant). After each
  producer pass, before the change list is taken, Athena runs `cargo fmt --all` and then
  `cargo fmt --all --check` on the work tree, as Athena code and not as an agent command, so the policy that
  denies `cargo fmt` without `--check` to agent roles is unchanged. The step runs only when the work tree has
  a `Cargo.toml` and a Rust file was changed and not deleted. The loop's replay, the candidate, the checks and
  the verifier see the formatted tree, and the recorded change list includes the formatter's changes. A
  `format` line tells the user when the tree was rewritten and when the formatter changed a file the producer
  had not. An error the formatter cannot fix (a file that does not parse) stays in the tree, and the `fmt`
  check still fails on it with rustfmt's text; the gate is not relaxed. A job stopped by the kill switch, or
  one whose format run hits its deadline, ends at the step as failed and runs no check or verifier.
- Per-gate counters, the `relax` and `remove` prevention kinds, and Hestia's review of a gate
  (`crates/athena-core/src/gate_counts.rs`, `docs/design/defaults-loop.md` section 3.8). A gate is a failed check
  of a rejected job, the verifier when no check failed, or an admission rule that ended a rejected or failed job.
  `gate_counts` reads the job records alone and counts, for each gate, the jobs it ended and the times a later
  "try again on <job>" request landed the same change (a disagreement; at most one for each ended job). The
  same change means equal candidate fingerprints when both candidates were made on the same base fingerprint,
  and otherwise equal, non-empty lists of changed files (path, status, mode, size); the list has no content
  hash, so equal-size edits to the same files read as the same change when the base moved. `athena status`
  prints each gate's counts, most overruled first (field `gate_counts` in `--json`, left out when no gate has
  ended a job). The introspection prompt carries the counts as `gate_counts` and says that a rule or check can
  be wrong. `prevention_kind` gains `relax` and `remove`, with a nullable `gate` answer field: code accepts
  these only for a gate with at least one end and one disagreement, and keeps the gate as `[gate: NAME] ` at
  the start of `prevention`; any other answer is a failed record. Records of the three earlier kinds parse and
  serialize as before. Hestia's error review queues one normal-priority request for such a record, with the
  line `Gate under review: NAME.` and the gate's counts, and at most one open request for each gate. A
  `relax` or `remove` record is left out of `cause_key` (so it never joins a root-cause request), out of the
  cases that default proposals read, out of retry seeds, and out of the producer's list of recurring failure
  classes. Nothing relaxes or removes any gate by itself.
- A reading check for structural request terms and ambiguous ontology names, `reading::check_defined_terms`,
  run as a `step!` in `refusing_check` right after `check_environment_reach`. Root cause: readings are not
  checked against the outcome the user observes, so structural terms stay undefined, and so do ambiguous
  ontology names such as Hermes. Job 20261014-174815-7bf8 asked for roles and "a ladder of requirements", the
  reading never said what the ladder was, and the work was built on a guess; job 20261017-173508-0wtc, an
  ontology decision, named Hermes Agent, a name `docs/ontology.toml` records with two senses (the studied
  agent, and the Orchestration god), and was built on one guess at it. The check refuses a reading that does
  not define a structural term (ladder, rung, tier, layer) or an ambiguous name (the `AMBIGUOUS_NAMES` list,
  today Hermes) the request itself uses, as a whole word in its plain prose; the reading defines a term with an
  assumption that starts `Term ladder:` or `Term Hermes:` and may cite the file that defines it. The repair
  line is `Term Hermes: <meaning of at least three words>`, and for an ambiguous name the refusal asks the line
  to say which recorded sense applies and to cite `docs/ontology.toml`. A quoted or cited mention is not a use:
  quoted and backtick spans, a parenthesised list of examples, paths and identifiers, `stepladder`, `delayer`
  and `hermeshub`, and the text Athena's own generators write or copy (the earlier introspections in a
  root-cause request, and the rung line, proposal line and copied sections of an approved-work request) do not
  count. Which check covers which cited job: `check_outcome_state` and `check_governance_coverage` cover
  20261014-082328-g6vy; check_defined_terms covers 2 of the 3 cited jobs, 20261014-174815-7bf8 and
  20261017-173508-0wtc, as the replay of the recorded requests shows. The list cannot drift from the shared
  vocabulary: a test in `reading.rs` requires every `[[term]]` of `docs/ontology.toml` to be in exactly one of
  `AMBIGUOUS_NAMES` and `UNGATED_TERMS` (each ungated term with a reason), and every listed name to be an
  ontology term, so a term added to the ontology fails the build until someone decides whether readings must
  define it. A name is added to the list only after it caused a misread. Limits: terms outside the list, and
  the sense of an ambiguous name: the check forces a restatement but cannot verify that it matches the
  recorded senses. This check refuses more readings; the higher refusal rate is intended: expected 2% of newly
  refused readings, an estimate over hand-written requests and not a measurement; the share the loop replay
  measures is recorded in the job's replay record at verification. Terms the repository defines (ladder, rung)
  are refused until the reading restates them, and so are plain technical uses of tier (priority tiers) and
  layer (a caching layer). A proposed request read before this change whose plain prose uses a term is held
  until a person runs `athena go`: the queue re-checks its stored reading and leaves it out. The reader sees a
  rule line for it and the refusal text, as recorded in D164 and revised in D165.
- A reading check for landing, history and attribution rules, `reading::check_history_fixture`, run as a
  `step!` in `refusing_check` right after `check_code_survey`. Root cause: rules about landing, history and
  attribution were derived from the happy-path commit shape, the job's own commits, and not from every shape
  the real branch holds; the only guard was prose in the planner and critic prompts. Jobs
  20261024-153908-1rve, 20261024-154552-e65v and 20261025-012657-hac3 each began from a reading whose criteria
  never required a branch with an intervention commit, a records-only commit and the job landing, and the
  missing shapes surfaced late. The check is fixed where readings are accepted, not at one `pr_commits` or
  trailer instance, because every landing rule passes that seam and the next one would otherwise be tested on
  job commits only. The check reads only the reading: it applies to a code or tests reading with a behavior
  criterion, and fires when any criterion holds a classification phrase or function name (`commit shape`,
  `pr_commits`, `classify_commit`, `history check`, `attribution check`, `trailer`, `--history` and the like).
  A file path or the bare word `landing` does not fire it. It is met by a behavior criterion that names a
  realistic-branch fixture with an intervention commit, a records-only commit and the job landing. The
  retry-after-block landing, and any other shape the branch produces, is not enforced: the planner's
  commit-shape table remains the guard, and the refusal text asks the reader to name them. There is no reader
  rule line for it, because this change does not grow reader-facing text and the rule list lives in
  `briefs.rs`, which it leaves alone; the reader sees the refusal text, with an example criterion, on its
  second read. This check refuses more readings; the higher refusal rate is intended: expected 4% of newly
  refused readings, an estimate and not measured (about 8 of the last 200 commits changed classification,
  history or attribution behavior).
- A reading check for the place an action runs, `reading::check_environment_reach`, run as a `step!` in
  `refusing_check` right after `check_outcome_state`. Root cause: the reading stage had no step asking who
  performs each action, where, with what permissions, and what data it reaches, so a reading worked from the
  request text and the local repository view and assumed that CI can write, that a GitHub origin exists, or that
  the job records are reachable. Job 20261024-220048-engm stopped in planning on records a read-only CI job could
  not reach; job 20261025-070538-8ra0 was refused because its early push and pull request met a working copy
  with no origin or a non-GitHub origin; job 20261025-034247-nm0k cited job records and history without quoting
  the figures or listing a file that holds them. The check reads only a created or modified workflow
  deliverable, behavior criteria and the summary. It fires on a workflow deliverable, on a host action in a
  behavior criterion (a `git` or `gh` command, a push with a ref or origin, a pull request or `PR` with an
  opening, merging or reusing verb, a GitHub API call, a CI write), on a behavior criterion that reads the
  records branch or git history, and on a summary that cites job records or history as a source. The first
  three are met by one assumption that starts `Environment:` and names the site, its read or write permissions
  and the data or refs it reaches; a local working copy must also say what happens with no origin or a
  non-GitHub origin. The summary case is met by a counted figure quoted in an assumption (`3 jobs`, `40%`) or by
  an `Environment:` assumption that lists a reachable data or doc file. A records-branch read in a criterion
  asks for the `Environment:` statement and not for figures, because figures say nothing about where code runs.
  The reader brief gains one rule line. Limits: the check is lexical, skips paths, identifiers and non-command
  backticks, misses a source more than 6 words from its verb, and does not check that a listed file exists
  (`check_reading_references` does, for known top directories). This check refuses more readings; the higher
  refusal rate is intended; expected 8% of newly refused readings. That 8% is an estimate and was not measured:
  the records are not in the producer's working copy, and the basis is that few stored readings carry a
  workflow deliverable, a push or pull request action, or records cited in the summary. The replay at
  verification measures it. Tests: `cargo test -p athena-core environment_reach` and the `environment-*` cases of
  `cargo test -p athena-core --test refusal_corpus`.
- Two structure rules in the mirror registry (`crates/athena-core/src/mirrors.rs`), so a prompt edit that breaks
  its list structure and a decision inserted inside another are sent back at the producer step, not found at the
  final verdict. Root cause: nothing compared the finished diff with the structure it must keep, before
  verification. A prompt file is edited as free text, so job 20261015-095214-y8kr joined two bullets into one
  line (`...suffice.- deliverables: ...`); job 20261025-034452-wqp8 inserted a decision inside the entry above it,
  which left that entry without its Provenance bullet. Both were found only at the final verdict. The rules are
  two `REGISTRY` entries, so `mirror_drift_in` in the producer loop and the candidate gate run them with no new
  call site. `PromptStructure` covers `crates/*/prompts/*.md` (new `Mirror::files` and `Mirror::covers` let one
  entry name a glob; a finding names the edited file) and judges only lines the change adds: a list item that the
  base text kept on its own line must not sit inside another line, and an added list item must not hold a second
  item glued after its text, where an item head (`name:` or the next number) follows the second marker, so
  `one- or two-line`, `*Never do X.* Then` and `see 1.2. Then` are not found. `DecisionEntries` judges only the
  entries after the end of the base text, when the base is an exact prefix: a `## D<n> · ` heading, the id one
  greater than the highest before it, and a Provenance bullet inside the entry's own text; legacy entries are
  not reported. The append-only finding names the entry that holds the first changed line (`in D121`) or the
  entry the change was inserted before. The decision log now has one definition of a well-formed log
  (`decision_log_problems`), which the `athena-cli` log guard also calls. Limits: the rules judge structure, not
  intent, since the job carries no machine-readable intended edit; other file classes and the truth of a
  changelog claim are not covered. Tests: `cargo test -p athena-core mirrors` (the shapes of both jobs, prose
  that must not be found, untouched legacy entries) and, in `run/tests.rs`, the `mirrors_` tests that show a
  break sent back at the producer step. Three files beyond the listed deliverables changed because the change
  needs them: `crates/athena-cli/tests/mirrors.rs` (an exhaustive match on the rule and a glob-aware
  assertion), `crates/athena-core/src/run/tests.rs` (the producer-step tests) and
  `crates/athena-cli/src/decisions.rs` (the single log definition). Recorded as D162, which amends D158 in
  prose only.
- A reading check for delivery requests, `reading::check_outcome_state`, run as a `step!` in `refusing_check`
  right after `check_governance_coverage`. Root cause: a delivery verb (publish, deploy, share, release) was
  read as a narrow deliverable, and reading acceptance had no check against the state the user observes, so
  "Publish a first explainer page" was accepted with criteria that said only that a page file exists. The check
  refuses a reading when the request uses one of the four verbs as a verb (at the start of a sentence, line or
  list part such as `2)`, `(a)`, `1.`, `-` or `*`, or after `and`, `please`, `can you`, `want to` and similar)
  with a delivery object near it (a page, site, docs, report, a version such as `v1`, a destination such as
  `crates.io`, an audience such as the team), unless a criterion of kind behavior holds a whole-word state phrase
  (a reachable URL, a served page, an HTTP 200 answer, a downloadable release) or every detected verb is named
  as a whole word, or in its `-ing` form, in `out_of_scope`. A content criterion that mentions a state does not
  pass, because a Grep on a file can meet it. `release notes`, `share button`, `shared helpers`, a lock or an
  HTTP client are not delivery. Scope, measured by `delivery_verb_replay_over_the_cited_jobs` over the recorded
  request text of the three cited jobs: the check covers 1 of the 3 cited jobs, 20261014-082328-g6vy. The other
  two, 20261014-174815-7bf8 (a ladder of requirements) and 20261017-173508-0wtc (an ontology decision), contain
  no delivery verb, are another class (structural terms and ambiguous names that need a definition) and are not
  caught by this check; `check_defined_terms` covers them.
  This check refuses more readings; the higher refusal rate is intended: expected 5% of newly refused readings.
  The 5% is an estimate, not a measurement; the only count is that 29 of the 1045 recorded requests contain one
  of the four words anywhere, most as the noun "share". The existing governance tests and the corpus case
  `brand-word-and-placeholder-are-not-repo-paths` gained a behavior criterion that names a served state. The
  reader prompt and its rules are unchanged (the reader learns of the check from the refusal text on its
  re-read), as recorded in D161.
- Planner and critic prompts now require landing, history-check and attribution rules to be derived from every
  commit shape the real branch holds. Root cause: such rules were derived from the happy-path commit shape, not
  from the full set of shapes, and demonstrated on an unrealistic fixture; introspections 20261024-154443-51wt,
  20261024-161503-q0pp and 20261025-012736-2q6w saw the class. The fix is in the planner prompt (a commit-shape
  table, a realistic-branch fixture with an intervention commit, a records-only commit and the job landing, and
  the tests of every crate that calls the changed classification functions) and the critic prompt (a major
  finding when any is missing). The guard is prose-only; a phrase-pinning test in `athena-context` keeps the
  wording from being dropped.
- Wasted work in the throughput section of `athena status` and in the throughput review. The section now shows
  attempts per landed change, money spent on attempts that did not land, and the share of changes that landed on
  the first attempt, over the newest 20 landings and the 20 before them (`athena_core::status::waste_windows`,
  `WasteWindow`). An attempt that did not land is a request job that ran a model and failed, was closed unlanded or
  was stopped in planning; a job that never ran a model is not counted. The throughput review is also due, with
  the new trigger `wasted`, when attempts per landed change or the money spent on attempts that did not land
  rises by more than 20% against the figures the previous review stored, or the first-attempt share falls by more
  than 20% (`hestia::throughput_due`, `waste_rises`). The `athena.throughput-review/1` record gains an optional
  `waste` field with those figures, so earlier records still parse.
- A noise rule for the requests the throughput review queues. A design request is queued only when one of the
  four measures (median minutes, attempts per landed change, wasted spend, first-attempt share) got worse by more
  than the noise between the older 20-landing windows and by more than one job's worth (`hestia::request_gate`);
  the record's note says which measures were beyond, or that the change was within noise. The noise needs 60
  landings: under that, no design request is queued after the first review and the note says "not enough
  history". Noise taken from adjacent windows absorbs a steady trend, which the design note states. The slowdown
  request follows the same rule with 60 or more landings (`hestia::slowdown_beyond_noise`); under 60 the 25% rule
  alone decides and the note says the noise could not be estimated.
- A guaranteed drain turn for Athena's own improvement requests, and the plan and report lines that show it.
  Root cause: the plan ordered by priority alone, and a person marks requests urgent or high freely, so a request
  from the Steward or from Hestia's reviews, which names a cause, sorted behind them and rarely ran (5 of 32
  Steward requests filed 4 to 6 Nov ran). `Plan::build_improving` (`athena_core::plan`), which `Drain::prepare`
  now calls in place of `Plan::build_capped`, walks the order once and lets at most two other items run in a
  row while a ready improvement request is queued: the best ranked one moves into the place that is due. It must
  be in the order (its reading passed, none of goal, rung or acceptance is missing) and every dependency of it in
  the order must already be dispatched or stand before that place; a request that fails either is skipped. A moved
  request is a group of its own, `Plan::priority_violations` does not report a moved request as a priority
  contradiction, and the drain counts its dispatches so each replan keeps the gap. The requests found are
  (`athena_core::hestia::improvement_of`, by recorded links and not by title): open requests on the `steward`
  channel (`steward::improvement_requests`), the open request that cites a repeated cause's introspections (the
  error review's; a request of a person that cites them counts too), the `request_job` of a recorded throughput
  proposal, and the open request holding a `Spec requirement: <id>` line (the spec review's). The throughput
  slowdown request is not covered: no record links it. A cause recorded in three or more distinct jobs
  (`REPEAT_URGENT_JOBS`) makes its request urgent, in memory only: the raise is made before `[priority_caps]`, so
  a full urgent tier can demote it again, and a priority a person set is never changed. The filing threshold of
  two jobs (`hestia::REPEAT_JOBS`), the text Hestia and the Steward file, and the caps are unchanged. `athena plan`
  prints a `turn` line for each item that takes the turn and a `promoted` line for each raised request (with the
  demotion that followed, if any); the drain report (`Report::improvement_turns`, shown by `athena drain`) lists
  each improvement request that took its turn, with the dispatch number. The `Steps` trait gains a default
  method `improvement`; the JSON of `athena plan` gains `turns` and `promoted` when they are not empty, and the
  drain report's JSON gains `improvement_turns`.
- `athena retry <job>` and `athena ask "try again on <job>"` accept a stale job (D159, which reverses
  alternative (d) of D10, because stale landings now recur with parallel jobs). The retry reads the candidate commit
  from the stale job's `candidate` record and merges it onto the branch tip with a three-way merge from the
  candidate's own base (`athena_git::Git::merge_tree_report`, which also returns the conflicted paths and the tree
  git wrote). A clean merge becomes the retry's candidate on the new base: admission, the checks, the replay and the
  verifier run on the merged tree, no planner or producer runs, and the job lands through the unchanged landing rule,
  so the landed fingerprint is the verified one. A merge that leaves the tree equal to the tip fails the job instead
  of landing nothing. A conflict starts a producer run whose working directory is git's conflicted merge, with a
  brief that names the conflicted paths; a candidate that still holds an opening and a closing conflict marker line
  in one of those paths is closed before the checks and the verifier. Conflicts that git reports without marker lines
  (modify/delete, rename, binary) are not seen by that check: the brief asks the producer to decide such a path
  explicitly and report it, and the verifier judges the result. When the candidate or its base is gone, the base is
  no longer an ancestor of the tip, or the request is pinned, the retry starts from the base. Staleness rules
  (`land::plan`) and the drain are unchanged: nothing re-verifies a stale job without an explicit retry, and the
  hint of `display::finished`, "ask again to redo the work", is unchanged. The stale line printed when a job goes
  stale gains a second line that names `athena retry <job>`.
- A registry of hand-kept mirrors, `athena_core::mirrors::REGISTRY`, that compares each mirror with its source
  by content (D158). Root cause: a file kept by hand as a mirror of a governing source was tested for its
  structure only, not its content against the source, so drift reached the final verdict in five jobs. Four
  rules, each naming the file and the fix: every `--test` and `--lib` unit on disk has a line in
  `xtask/shard-timings.txt` (and the reverse); `docs/decisions.md` starts with its base text; the CI `athena-bin`
  `hashFiles` globs and `BUILD_PATHS` cover each other; every line of `BRIEF.md` or a term's source that names an
  ontology term as a definition or role is covered by a sense or an excuse (the walk moved out of
  `crates/athena-cli/tests/ontology.rs` into the module). The producer loop runs the entries a change touches
  before verification and sends a drift back once; the new `athena-cli` test target `mirrors` runs every entry
  over the real files and a drifted fixture for each, so a new entry is covered with no other edit. The producer
  brief tells the producer to run it. `BUILD_PATHS` gains `rust-toolchain.toml`, `athena.toml`, `defaults.toml`
  and `docs/system-facts.md` (nine roots, matching the CI key), so a landing that changes one now triggers the
  drain's rebuild.
- `athena_git::script_writer::write_executable(path, bytes)` writes a stand-in script from a short-lived `sh`
  child (`cat` to a temporary file, `chmod 755`, `mv` into place) and waits for it, so a test process never holds
  the script open for writing and cannot meet "Text file busy" when it runs the script. The tests that wrote a
  file and then made it executable now use it: `checks.rs`
  (`a_cargo_test_check_records_its_failing_tests_and_the_flag_it_ran_with`), `reading.rs` (the `stub_binary`
  helper), `claude.rs` (the `stand_in` helper), `reconcile.rs` (the fake `gh`), `athena-git` `snapshot.rs`
  (`user_repo`) and the `xtask` tests (`stand_in_claude` and
  `a_cached_gitleaks_is_skipped_only_when_it_reports_the_pinned_version`). A stress test runs 400 write-then-exec
  cycles on four threads while four other threads fork, and asserts every exec succeeds. `athena-agent` gains
  `athena-git` as a dev-dependency.
- A job whose accepted reading limits which files may change (a criterion such as "no file outside X changed",
  "only X may change", "test-only change" or "production unchanged") now stores that limit on its job record as
  `allowed_paths`, the reading's deliverable paths (an entry ending in `/` covers a directory tree, so a limiting
  reading needs a complete deliverable list). A code check compares the files the candidate changed, deleted
  files included, with that list after each producer report and again before verification. A file outside the
  list is sent back to the producer, with each path named and the criterion quoted, and an instruction to revert
  it; this send-back is separate from the one for unmet criteria, so a change made outside the list after that
  one is still sent back. A candidate still outside the list afterwards closes the job as failed before the
  checks and the verifier run, with the paths in the reason, which `athena retry` carries to the next producer.
  A job whose reading has no such limit, and a nested run, are not checked.
- The producer's prompt now has a `## Decisions that govern files you will change` section, added after the
  plan, that lists each decision of `docs/decision-links.toml` governing a file the plan or the reading's
  deliverables expect to change: the decision id, the governed paths and the rule for reconciling it (a log entry
  in `docs/decisions.md` and a `[[link]]` whose `older` is the decision and whose `newer` is the entry). The
  producer loop also runs the decision gate on the work tree after each report: a change that touches governed
  code without reconciling it is sent back once, with the gate's message, sharing the one send-back that unmet
  criteria use. A change still unreconciled afterwards leaves the loop and the gate at the candidate closes the
  job with the same `decisions not reconciled:` message as before. A base list that cannot be read sends no one
  back and prints no new line.
- The drain report now records how many items each plan group held when the run started (`plan_group_sizes`)
  and how many queued items had no plan entry (`unplanned`, never counted as a group of one), for the
  one-at-a-time and the parallel path alike. `athena drain`'s summary prints them as a `group sizes` line.
- A change to code that a decision of `docs/decisions.md` governs now fails before the verifier starts unless the
  change reconciles the decision, and the `athena drain --help` ceiling is read from the constant that enforces
  it. Root cause: The decision log is prose with no link from a decision to the code or limit it governs, so
  reversals were found only at the final verdict. Job 20261010-225741-yvk0 reversed D08 and job
  20261105-180339-w5h7 left "at most 8" in the drain help after raising the limit; each was found by the
  verifier, after the checks and the verifier's cost, and the producer had no step that searched for the
  statements its change makes false. `docs/decision-links.toml` gains a `[[governs]]` table (a decision id and
  the paths it governs, an exact file or a directory prefix ending in `/`), read and validated by
  `ConfirmedLinks` through one parser in `athena_data::decision_links`; D08 is mapped to
  `crates/athena-git/src/snapshot.rs` and `crates/athena-core/src/run/candidate.rs`. At the top of
  `check_and_verify`, before the CI push, the early pull request, the checks and the verifier, Athena compares the
  paths of the change with the base commit's list. A governed decision whose paths the change touches (added,
  changed, deleted or renamed) fails the job unless the change adds a `[[link]]` from that decision to an entry
  it adds to `docs/decisions.md`; `amended` and `superseded` both count, so a change that reverses nothing adds a
  one-line entry that says the decision was checked and stands. The job closes failed with a reason that begins
  `decisions not reconciled:` and names each decision, its paths and the fix. It is not an environment stop, so
  `athena retry` starts a new producer, and `retry_findings` now returns that reason for a job closed this way
  (it has no verification), so the retry brief lists the decision ids under "Findings you must address". A
  governed id that is not an entry of the log is a condition (a) finding of `athena backtest`. A resume at the
  verifier stage and a nested run do not run the check again. The `athena drain` help text states its ceiling
  from `MAX_CONCURRENCY_CEILING` when the command is built (`cli_command`), so raising the constant cannot leave
  "at most 8" behind. Left out: other copies of the ceiling in design prose, and sending the finding back to the
  producer in the same run (it arrives with the next attempt); D08 is the only seeded decision. The commit
  visibility change of job 20261010-225741-yvk0 and the ceiling change of job 20261105-180339-w5h7 are not
  re-landed here. Recorded as D156.
- The producer's `cargo build`, `test`, `clippy` and `check` now take a build slot. Root cause: only Athena's
  checks went through the build-slot queue, so any number of producers built at once (each with its own target
  directory) and `max_check_slots` bounded nothing for the biggest part of a job's builds. The `athena` binary,
  linked as `cargo` in a `shim` directory of the job and first on the producer's `PATH` only, takes a
  `Class::Producer` slot, runs the real `cargo` and frees the slot when it exits. It finds the subcommand after the
  global options with the tool policy's own list (`CARGO_GLOBAL_FLAGS`, shared with `check_cargo`), so
  `cargo -q build` and `cargo --locked test` count; `fmt`, `metadata` and the other subcommands take no slot. The
  wrapper waits at most half the agent's default Bash timeout (300 s for the shipped settings, never more than
  `build_wait_s`), because a longer wait would be cut off by the tool before it could say why. Past it, it prints
  `no build slot free for 300 s; try again`, exits 75 without starting `cargo` and leaves a note; a producer that
  ends on that note holds the job as `environment: build slot wait` (no failure, no attempt used). The verifier's
  and the checks' environments are unchanged. The new test file is registered in `xtask/shard-timings.txt`.
- The replay of accepted readings now runs as a check inside the producer's loop, so the producer sees the
  newly refused readings and the measured share while it can still fix them. Root cause: nothing made the
  producer measure a new or tightened refusal rule against past accepted readings while it worked. The replay
  (`replay_stage`) ran once, after the producer finished, as a hold at verification; a rule such as a bug-fix
  check that newly refused 18% of past readings was rejected after the work was done, and the producer never
  saw the list. After each parsed report whose change list touches `crates/`, `Cargo.toml` or `Cargo.lock`
  (`touches_reading_rules`; a change of documents only cannot alter the compiled rules), `producer_loop` calls
  `Athena::loop_replay`: it builds the candidate commit, takes a build slot of the producer class for the two
  builds (into the slot's warm target directory, cleaned afterwards as the checks do) and replays the newest
  accepted readings through the base and candidate builds. The limit is the hold's own, from the one function
  `replay_limit_percent`: `REPLAY_HOLD_PERCENT` (10%), or the share the criteria declare plus 5 points; exactly
  the limit passes. A share over it is sent back in the one existing send-back (`PRODUCER_SEND_BACKS`), with
  the job ids, the reasons, the measured percent and the limit in the producer's brief; the producer brief also
  says the replay runs while it works. No config key and no model call is added. A replay that cannot run (empty
  history, low disk, no free slot within `build_wait_s`, an unbuildable side, a fake driver) prints
  `replay     in the loop: no replay: <reason>`; it is never a pass and never a send-back. The hold at
  verification, the verifier's blocker and `replay.json` are unchanged and stay as the backstop (a job resumed
  from a kept candidate has only the hold); the hold reuses the loop's measurement only for the same candidate
  tree and the same accepted readings, so a job that is not sent back builds nothing more than before. The
  bug-fix rule of job 20261105-093556-zyt3 is not re-landed here; this mechanism is what would have shown its
  false positives early.

- On a docs-only change (every changed path is under `docs/` or ends in `.md`), the verdict now counts a check
  Athena skipped by the docs-only path rule (`skip_when_only`) as seen running, as it already did a check
  reused from a green GitHub run, so a criterion such as "cargo test and cargo clippy still pass" can cite it.
  Root cause: a skipped check has no exit code, so the seen-running rule (D43) never accepted it, and a docs-only
  design note was rejected for a command Athena had skipped on purpose. `judge` takes the changed paths; a
  skipped record on a change that touches code, a skip for another reason, and a failed check still do not count.
- `athena measure-build` now records the whole-build peak memory and the peak number of concurrent processes of
  each cold build, and `athena status` prints them as "build total peak memory" and "peak concurrent
  processes" for build 1 and build 2. While cargo runs, a sampler reads `/proc` every 25 ms and sums the resident
  memory of all processes of the build at that moment: cargo's descendants plus every process carrying the
  build's `ATHENA_BUILD_MARK` environment variable, which reaches compilers that an `sccache` server runs for the
  build. The record keeps the highest sum and the highest count. A process that lives under 25 ms can be missed,
  and shared pages are counted once per process, so the memory figure can read high. The fields are optional in
  `athena.build-measurement/1`, so older records still read and print without them. Not measured here: agent
  memory. The mark's reach through a real `sccache` server is inferred from how `sccache` passes the client's
  environment; the tests use a process that detaches itself, not `sccache`.
- Drain life-cycle commands, so no one finds, stops or restarts a drain by matching text in the process list.
  Root cause: Athena kept no record of its own drain, so a person found it with `pkill -f`, `pgrep` or a wait
  loop whose pattern also appeared in the command doing the matching; the command matched itself, killed its own
  shell or never fired, and the queue sat idle or ran on an old build (recorded three times). Now `athena
  drain` writes a pid file, `drain.pid` in the state directory next to `drain.stop`, when it starts and removes it
  when it ends. The file holds the pid, a process start marker (field 22 of `/proc/<pid>/stat` on Linux, `ps -o
  lstart=,stat= -p <pid>` elsewhere), the build and the start time. Every command finds the drain only through
  that file: a missing file, an unreadable one, a process that has exited (a zombie counts as exited) and a pid
  that another process now holds are each reported as "no drain is running" with the reason, and no process is
  ever signalled. A second `athena drain` while one is running is refused. New: `athena drain-status` (exit 0
  running, 2 not running; `--json`), `athena drain-stop --wait [--timeout SECS]` (the same stop at the next job
  boundary, then waits until the drain has exited, with a progress line every 30 seconds and no limit unless
  `--timeout` is given), and `athena drain-restart --budget USD [--rating-threshold N] [--job-limit N]
  [--timeout SECS]`, which rebuilds with `./setup.sh` first (a failed build leaves the running drain alone and
  starts nothing), asks the running drain to stop and waits for it to exit, builds again if the old drain landed
  code meanwhile and left the installed binary behind the checkout, starts the new drain in the background in its
  own process group (output in `drain.log` in the state directory) and prints the pid and build it started. A
  stopped drain does not keep its remaining limits, so `drain-restart` takes them as `drain` does. Not
  an exact detach: the new drain is not in its own session.
- A drain now refuses to start when its build is older than the landed code, and dispatches nothing. The check
  is the one `athena status` already shows as a stale-build line (a change under `crates/`, `xtask/`,
  `Cargo.toml`, `Cargo.lock` or `setup.sh` since the build's commit), which other commands still only print as a
  warning; the refusal names both commits and says to run `./setup.sh`. A drain that replaces itself after its own
  rebuild keeps its pid and its pending stop. Estimate, not measured: about 5% of drain starts are newly refused.
  One-time transition: a drain started by a build from before the pid file existed has no pid file, so
  `drain-status` says no drain is running and `drain-restart` cannot see it (it says so, writes no stop file and
  starts a new drain beside it). Before the first restart after upgrading, run `athena drain-stop` and let that
  drain finish. Tested on Linux; the macOS `ps` path is covered only by a test of its output parser. The tracked
  resume command for interrupted jobs is a separate change and not part of this one.
- Warm target directories owned by build slots (`docs/design/agent-and-build-slots.md`, build job 5). Each
  build slot now owns `<state>/build-slots/<n>/target`, which outlives every job. A local check's
  `CARGO_TARGET_DIR` is linked to its slot's directory for that one command only, so third-party crates stay
  compiled for the next job that wins the slot. After the command, `cargo clean -p` for each workspace member
  removes the workspace crates' output and keeps the rest; if cleaning fails, the slot directory is deleted.
  A slot directory over the new `[drain.pipeline] slot_max_gb` (default 8, at least 1) is deleted and rebuilt cold
  before its next use. Not yet measured: the second build's wall time in a slot; `athena.toml` is unchanged,
  so the smaller-output settings are still a separate step.
- Build slots for local checks (`docs/design/agent-and-build-slots.md`, build job 3). `[drain.pipeline]
  max_check_slots` is now enforced: each local check takes one of that many slots from a counting queue of lock
  files under the state directory (`crates/athena-core/src/slots.rs`), in strict class order with first in first
  out and ageing, and frees it when it ends, including when the job panics or its process dies, with no sweeper.
  A limit of 1 (the default) runs one build at a time, as before. A wait longer than the new `build_wait_s`
  (default 1800) holds the job, not fails it: reason `environment: build slot wait`, no attempt used, resumed by
  a later drain, and reported as its own outcome in the drain (not `environment: low disk`). `build_age_promote_s`
  (default 600) is the wait after which a request moves up one class. A check that waited reads the free disk
  space again before it runs. Each check in `verification.json` carries an optional `queued_s` (old records
  still read), and `athena status` prints a `build wait` line in the throughput section that sums it.
- Read-ahead with one job at a time. `drain_concurrent` with a bound of 1 now reads, and for a hard job plans,
  the next queued items while the current job runs, up to `Steps::read_ahead` of them, so the next job is
  ready when the slot frees. Before, only two or more jobs at once did this. A reading that is refused ahead
  is dropped with a note and is read again, and reported as before, when its item starts. The real steps keep
  `read_ahead` at 0, so `athena drain` is unchanged for now, and `drain` itself still reads each item at its
  turn. The change is in `crates/athena-cli/src/drain.rs`.
- `docs/design/continuous-landing.md` (D155): a design note, nothing built, for throughput review
  `20261105-070420-vq95`, which found landing and rebuild at a median of 440.1 of 464.5 minutes per landed job.
  When the verifier passes, a job joins the one ordered landing queue and its pull request merges automatically
  by the existing REST path; a pending poll stays in the queue within a time limit; the rebuild keeps its lock
  and runs once per batch. The review predicts a saving of 420.0 minutes per landed job (a prediction, not a
  measurement); the note says how the next review measures it and makes the first build job a split of the 440.1
  minutes by phase. `docs/design/async-drain.md` gains two pointer sentences and no renumbering.
- `docs/design/per-job-landing-branches.md`: a design note, nothing built, for throughput review
  `20261108-183648-5eya`, which found landing and rebuild at a median of 1537.1 of 1582.1 minutes per landed
  job. Each job lands as one commit in one pull request cut from current main, not stacked on a long-lived
  local branch. The review predicts a saving of 1530.0 minutes per landed job (a prediction, not a
  measurement); the note says the next review measures it with the per-phase split from its first build job,
  so a concurrent continuous-landing change is separated from this one. It lists the existing code kept and
  changed, the alternatives rejected and the risks. `continuous-landing.md` and `squash-chain-landing.md` gain
  a pointer sentence each.
- `docs/design/warm-baseline-build.md`: a design note on the warm baseline build proposed by throughput review
  `20261029-155931-wfkr`, checked against the records. It lists the CI-first checks flow, the pull-request
  target-cache restore and the 6-shard test job as already present. It splits the review's 14.1-minute checks
  median by path: that window ran about 99 percent of verified jobs locally (4 of 393 reused CI), while in
  November 51 of 59 reused CI (median CI run 583 s, 53 runs); local runs took a median of 18.5 minutes
  (6 runs). It corrects the earlier claim that the median was CI wait and the freshness claim (stable Cargo
  uses file mtimes, so workspace crates rebuild). It scales the 8.0-minute estimate to about 0.6 to 1.1 minutes
  per landed job, does not recommend building the baseline now, and states how the next review splits the
  checks stage by CI versus local.
- The gate now detects the three ways a job's records could be written by hand (design §16.2): a whole job
  written across two commits, one forged commit that lands a job that was dispatched but never closed, and a
  hand-made proposal closed with `athena close`. A new check, `jobs::provenance`, runs for a commit being made
  (the commit-msg hook, Athena's own commits and `athena close`) and judges a job the commit closes against
  the links Athena's writers always leave: a request record received before each reading, the reader
  invocation the reading names, and (when its base commit is held) the defaults hash that `defaults.toml`
  has there; for a landed job also the dispatch fields of `job.json`, hashes equal to the accepted reading's,
  the `brief-producer.md` that `brief_sha256` names, and times in the order of a real run (no non-reader
  invocation before the dispatch, the verifier after the producer, the outcome after the verifier). Each
  refusal names the missing or contradicting record and the command that writes it. No record field is
  added. Limits: records are still unsigned, so a forger who writes every link consistently passes, and a
  forged commit for a dispatched job that carries current timestamps and copies nothing passes (it is caught
  only when records are copied, back-dated or contradict the dispatch). A commit made with `--no-verify`
  is not judged, because the per-pull-request CI check does not run provenance yet (a follow-up). Commits
  already in history, including main after the cutover, and the history walk are not re-judged. A reading
  from a build that recorded no request or reader invocation can no longer be closed with `athena close`.
- A read-only evidence snapshot, written at dispatch, and `athena status --snapshot <dir>`. The producer's
  working copy has no `records/` or history by design, so a check of real records (how many jobs landed, what
  an earlier job's records say) had nothing to read. Dispatch now copies `records/`, `landings/` (the tree's
  and the records branch's) and `history.json` (the base commit and the newest 200 first-parent commits: hash,
  commit time, subject, trailers) to `<state>/jobs/<id>/evidence`, outside the working copy, and locks it
  read-only against every user including root, failing the dispatch if the lock does not hold. The producer and
  verifier briefs name the path and say real-records checks use it (stored briefs carry a `<state>`
  placeholder, so no machine path is committed); the agents' tool policy lets those two roles read it and never
  write it, and the host is given it with `--add-dir`. `athena status --snapshot <dir>` prints the job counts,
  a history summary and the unchanged throughput section from such a directory, with no repository or
  `records/` in the current directory (`--json` too); it conflicts with a job argument.
- The throughput review now flags a slowdown even while a design request is open. Every review that runs
  compares the latest median minutes per landed job with the previous review's and names the stages whose
  median minutes grew, largest first, in the record's note and in the drain line. When the median grew by more
  than 25%, it also queues a high-priority request, built by code and not by the model, that names the stage
  that grew most with its measured and previous minutes; an open request with the title prefix
  `Throughput slowdown: ` holds back another. Cause: the review queued one design request and then did nothing
  until it closed, so a rise from 25.4 to about 60 minutes went unflagged. The previous stage medians are
  rebuilt from the job records, so the `athena.throughput-review/1` schema is unchanged.

### Changed

- `crates/athena-core/src/status.rs` is split into modules and `Athena::status` is shortened. The throughput,
  waste and check-duration code moved to `status/throughput.rs`, and the planning cost, keep rule, later-harm
  and producer-settings code to `status/planning.rs`; both are re-exported, so every `crate::status::` path
  and the status output are unchanged. `status` (268 lines) is now about 130 lines and delegates the job loop
  and the next-step lines to private helpers. Production lines in `status.rs` (total minus `#[cfg(test)]`
  modules): about 2452 before, 1219 after.
- `run` in `crates/athena-cli/src/main.rs` (549 lines, over the 200-line function limit) is now a thin
  dispatcher. The body of each subcommand moved into its own function in the new `crates/athena-cli/src/commands.rs`.
  Output, exit codes and the clap definitions are unchanged.
- `crates/athena-core/src/reading.rs` is split into submodules under `reading/` (`retry`, `topics`, `checks`,
  `outcome`, `terms`, `surveys`, `replay`) to bring it under the code-health size limits. Every item is moved
  unchanged, apart from visibility and the shared imports, and is re-exported, so paths under
  `crate::reading` stay the same.
- `crates/athena-data/src/records.rs` is split into submodules under `records/` (`core`, `introspection`,
  `work`, `throughput`, `plan`) to bring it under the code-health size limits. Every item is moved unchanged
  and re-exported, so all `athena_data::records::*` paths, serde formats and schemas are the same.
- An open earlier throughput design request no longer stops the throughput review. The review runs, asks the
  model, records the proposal, and notes the open request in the record and in `THROUGHPUT.md`; four of seven runs
  on 4 to 6 Nov did nothing for this reason. A proposal recorded without a design request has `request_job` unset.
- The reader brief no longer says a stale earlier attempt "was rejected" or that its changes were discarded: it says
  the job went stale, that the retry merges its kept candidate onto the tip (a clean merge is verified again with no
  producer run, a conflict goes to a producer), and that the retry starts from the base when the candidate cannot be
  merged. The `athena retry` help says the same, the error for a job that cannot be retried now also names a stale
  one, and the README text that listed stale jobs as refused is corrected. The producer brief gains a "Retry"
  section for a stale candidate that conflicts with the tip (`RetrySeed.conflicts`).
- The decision-log guard in `crates/athena-cli/src/decisions.rs` pins the whole log up to D158 (359622 bytes) and
  checks the pin first. A change to those bytes, or a log shorter than them, fails with a message that ends with
  "append at end of file". A new entry past the pin must have the id one greater than the highest before it, or the
  guard fails with the same ending. The rule does not apply inside the pinned bytes.
- The ceiling of `[parallel] max_concurrency` is raised from 8 to 16 (`MAX_CONCURRENCY_CEILING` in
  `athena_data::config`), so the setting accepts 1 to 16 and 17 is refused with an error that says "from 1 to 16".
  `max_in_flight` in `[drain.pipeline]` shares the constant and now also accepts 1 to 16; `max_check_slots` stays
  1 to 8. The `athena drain --help` text reads the constant, so it now says 16. The design notes
  `async-drain.md`, `parallel-jobs.md` and `agent-and-build-slots.md` and the range comment in `athena.toml` state
  the new range; the value `max_concurrency = 2` is unchanged.
- The default `[parallel] max_concurrency` in `athena.toml` is now 2, so `athena drain` runs two independent
  jobs of a plan group at once. The schema range (1 to 8) and the disk check are unchanged. The athena-cli
  test fixture pins the value to 1, so drain tests no longer read the live setting.
- The baseline now waits for the default branch's run when it is still in progress. Right after a landing,
  main's run for the base's content is usually still going, and the baseline made one read, found it
  unfinished, and fell back to a 20-minute local run (`main: no usable CI result ... on main`; 3 of the last
  10 jobs). The lookup of main's tip now reads that run every 20 s (`routing::CI_POLL`) for at most the
  existing `ci_wait_s` and reuses it if it passes. It runs locally, as before, if the run fails, was never
  there (a missing run is not waited for), or is still in progress when the wait runs out. The landed
  candidate's lookup stays one read. No key or default changed. The module doc of `ci_result.rs` and the
  comments in `routing.rs` still describe the baseline lookup as one read with no wait; a later change can
  correct them.
- Per-agent budgets and timeouts in `athena.toml` are lifted, as the owner directed on 4 Nov. Old and new
  values:
  - `[budget]` `reader_usd` 0.50 -> 2.00
  - `[budget]` `producer_usd` 3.00 -> 10.00
  - `[budget]` `verifier_usd` 2.00 -> 5.00
  - `[budget]` `job_usd` 12.00 -> 50.00
  - `[budget]` `producer_timeout_s` 3000 -> 5400
  - `[budget]` `verifier_timeout_s` 2400 -> 3600
  - `[job_plan]` `planner_usd` 0.75 -> 3.00
  - `[job_plan]` `critic_usd` 0.75 -> 3.00
  - `[job_plan]` `max_rounds` 3 -> 5

  `job_usd` of 50.00 covers the 47.00 stage-cap reserve (reader + producer + verifier + max_rounds × (planner +
  critic) = 2 + 10 + 5 + 5 × 6), so admission accepts the job. No keys were added or removed, and no tests or
  code changed; the admission rule is unchanged.

### Fixed

- Landing now refuses, with a clear error, when the working copy is off its branch. Root cause: nothing asked
  before landing whether the working copy was on a branch, so a hand command that detached HEAD in the drain's
  working copy made two landings fail as a missing verification (a stale outcome committed onto the detached
  commit, or `job has no verification` from the pull-request step), and the drain stopped
  (introspection 20261029-045649-k845). `land::refuse_detached` now runs in `Athena::land_or_block` before any
  score, closing commit or stale outcome is built, and the drain's landing step (`RealSteps::land`) runs it
  before the lander, reading the expected branch from the job record (`land::dispatched_from`). The error names
  the detached commit and the dispatch branch and says nothing landed. The drain step also refuses a different
  checked-out branch, naming both. A different branch inside `land_or_block` keeps its stale outcome.
- Attribution checkpoints are now pushed to the remote `athena/records` branch. `athena check --attribution` on
  main and `athena land` wrote the checkpoint commit to the local records branch only, and the next write to
  the records branch (a landing, which first resets the local branch to the remote tip) dropped it, so CI never
  found a checkpoint and replayed in full every time. The checkpoint now goes through the same writer as
  landing records, `RecordsWriter::append_to_remote`: built on the remote tip, pushed with a compare-and-swap
  guard, and rebuilt and retried when another writer moves the branch first. Later landings then fast-forward
  past it, and CI's incremental run judges only the commits and records after it. A check refuses to write a
  checkpoint, and reports `checkpoint_error`, when the records tip it judged is not yet on `origin` (the
  writer's reset would otherwise discard those records and the checkpoint would name a commit the remote lacks)
  or when the push fails; the verdict and exit code are unchanged. `Options` gains a `remote` field, `origin`
  by default. Checkpoints written locally before this change were already dropped and are not recovered; the
  next passing check on main writes a new one.
- A race in the test `status_and_stop_find_the_drain_by_pid_file_when_command_lines_contain_drain`: its stand-in
  drain exited at the stop file, so on a busy machine it could be gone before the waiting `stop_and_wait` call
  looked. The stand-in now also waits for a release file, made once that call has seen it running. A new test
  pins that a stand-in already gone reads as `NotRunning(Dead)`. Test code only; `drain-stop` is unchanged.
- A failed check's record now keeps the failing test section of the log (the `failures:`, `panicked at` and
  `test result: FAILED` lines) with CI post-job cleanup text dropped, instead of the last 200 lines. One
  function, `checks::failure_section`, does this for a local run, a reused CI run's detail and each CI job log.
- An executable is written and run in the same process while a write handle or forked child still holds it, and
  `exec` of a file that any process holds open for writing fails with "Text file busy" (`ETXTBSY`). That is the
  root cause of the flaky test failures that four earlier jobs each guarded only at the last symptom they saw: a
  helper, a call-site scan keyed to three function names, a retry in one test. This change closes the cause at
  every writer found by searching `set_permissions`, `from_mode`, `set_mode`, `set_executable` and `chmod`. The
  last in-process stand-in writer, the `script` helper in the `crates/athena-cli/src/slot_exec.rs` unit tests,
  now goes through `athena_testkit::write_executable` (a file that must not be executable is written with
  `std::fs::write`, which needs no mode change). The scan `no_in_process_exec_writes` now also flags a call to
  a function that sets an execute bit (a wrapper, found by its body and matched by name in the same file, or in
  the same crate when it is `pub`) and an external `chmod` handed to `sh -c`, `.arg(`, `.args(` or a split
  `Command::new(`, with fixtures that fail on each shape and pass on the helper. Production code that runs a
  file it was just handed retries briefly: `athena_agent::procs::retry_busy` (20 retries, 50 ms apart, only on
  `ETXTBSY`) moved there from `claude.rs` and now wraps the run in `checks::run_check`,
  `BinaryChecker::check`, `GhCli::gh`, `run_bounded` and the real-cargo status in `slot_exec`; `xtask` keeps a
  std-only copy for the tool version check and `check_credentials`. The write-bit toggles in `pin.rs`, the core
  and git snapshots, the `0o755` setters in `toolconfig.rs` and `xtask`, and the `0o600` private files in
  `claude.rs` write no stand-in and are unchanged. D163 lists every site.

- Flaky "Text file busy" (`ETXTBSY`) failures in tests that write an executable stand-in and run it. Root cause:
  executable stand-ins were written in-process, with no single helper and no mechanical enumeration of the write
  sites, so each new test could reintroduce the race (a fork in another test thread copies the write handle) and
  one test papered over it with a retry. Fix at the origin: the new std-only dev-dependency crate `athena-testkit`
  holds `athena_testkit::write_executable`, which writes through an `sh` child (`cat > tmp && chmod 755 tmp &&
  mv tmp final`) so the test process never holds the script open for writing. The helper moved there from
  `athena_git::script_writer`, which is deleted; the last in-process writer, the fake `cargo` in
  `crates/athena-cli/tests/slot_exec.rs`, now uses it. The integration test `no_in_process_exec_writes` scans test
  code across the workspace and fails on `set_executable(` wrappers, `set_permissions(`, `from_mode(`,
  `.set_mode(`, `.mode(<mode>)` and a `chmod` child, with planted-violation tests for each. The integration test
  `stand_in_stress` runs 800 write-then-exec cycles with four forking threads: the helper variant must meet no
  busy file, and an in-process control variant prints its busy count. The busy-file retry in the `reading.rs` test
  helper `check_stub` is removed; the production `retry_busy` in `claude.rs` is unchanged. The `athena-agent`
  dev-dependency on `athena-git` is replaced by `athena-testkit` (D160).

- `athena retry` no longer starts the same work twice for an interrupted job. An interrupted job (dispatched,
  no live process) stays dispatched after it is retried, so `athena status` kept telling the user to run
  `athena retry <id>` and a second retry made a second "try again on <id>" job. The check is in `Athena::retry`
  itself: it refuses an interrupted job that already has a retry standing for it, names that retry with its
  state and the next step for it, and records nothing. The retry is found through `job_history`/`retried_job`
  (`retries_by_job` in `reading.rs`), so the "try again on <id>" form is read in one place. A retry closed
  without running (dropped, declined, abandoned, stale) does not count, and rejected, failed and timed-out jobs
  can still be retried more than once. `athena status` shows `retried as <new id>` for such a job (a
  `retried_as` field in `--json`, and a `· retried as <id>` suffix on its line) in place of the `athena retry`
  hint. The drain follows the same rule: when the reader gives no reading for a retry it just recorded, the next
  attempt reads that retry job again instead of retrying the interrupted job a second time. New tests cover a
  container restart, which leaves a registry entry whose process is dead: `status`, `retry` and the drain's
  queue drop the entry, list the job as interrupted and accept it
  (`a_dispatched_job_with_a_dead_registered_process_is_interrupted_and_accepted_by_retry`,
  `a_job_with_a_dead_registered_process_is_listed_and_retried_by_the_drain`). The old job's records are not
  closed or rewritten.
- A pull request whose checks turn green during the landing poll now merges in the same locked step, instead of
  the job ending as `waiting to merge` and being merged about one poll (about 10 minutes) later. This fixes a
  suspected cause, not a confirmed one: when the host refused the merge by its repository rules while a check
  was unfinished, `land_pr` gave up after that one refusal even if the checks went green a few reads later
  inside the same poll. It now keeps reading the checks for what is left of the poll's look budget (the poll
  length and interval are unchanged, and `wait_for_checks` reports its reads in `Waited.looks` so the two share
  one budget) and asks for the merge again on a green read. Red or still-pending checks never reach the
  merge, and a poll that ends pending is still `waiting to merge`. The landing-intent record is written once.
  The code change is shown by `checks_that_turn_green_during_the_poll_after_a_refused_merge_land_in_the_same_run`,
  which on the code before the change ended Open with the merge asked for once (the new
  `checks_still_pending_at_the_end_of_the_poll_after_a_refused_merge_stay_a_wait` read the checks 2 times
  instead of the poll's 4). That shows what the code does for a scripted refusal, not that the host refuses
  this way. Not changed: a check run that is optional but stays unfinished keeps the checks pending for the
  whole poll, so the job still waits with no merge asked for; ending that wait would change the merge gate
  (merge only when every check run has finished). If waiting jobs show that line, it needs its own decision.
- `athena drain` now treats a deferred request in state proposed by what its latest reading shows, so a batch
  runs a request that was asked for (`athena ask --later`, the Steward or Hestia) once its reading passes the
  reading checks, in priority order. Root cause: the item selection (`queued_work`) marked every proposed
  request as read, but a request is proposed as soon as the reader has been run for it, even when no reading
  was stored (the reader failed, or both its readings were refused). Such a request was never read again by
  a batch: a request with no acceptance bullet was refused as an incomplete plan in every batch, and one
  with bullets ended `needs accepting` without being run. Now:
  - a proposed request with no stored reading is queued unread, so the batch reads it in plan order, runs it
    when the reading is accepted, and skips it with the reader's error after two empty reads;
  - a proposed request with a stored reading is run without a second reading only when that reading passes
    the text-only reading checks (`check_reading_text`; the check of the deliverable paths against the
    repository is not repeated); one that fails a check is left for `athena go`;
  - a request that was read again after a settings change and now has a different scope (capability, class
    of work or deliverables) is left for `athena go` in every batch, not only the one that read it again. The
    first batch still reports it `needs accepting` and counts no failure, and it is no longer listed in the
    queue the report ends with. A reading made by `athena correct` is not held back: it stores a correction
    for the reading it replaces, and the re-read after a settings change stores none.

  Unchanged: a stored reading that passes already ran in a batch before this change (a person's `athena go`
  or `athena plan` read it), and still runs without being read again; work decisions' approved jobs
  (`approved_work`) are selected as before, including the changed-scope case. Whether the 42 requests that
  never ran are of the fixed kind (proposed with no stored reading) is not confirmed from this change alone.
  Known cost: a request that stays unreadable now costs a batch twice as many reader calls: 1 to 2 for a
  reader failure, and 2 to 4 for a reading the checks keep refusing (each read already retries a refusal
  once, and the drain reads once more before skipping). They are charged to the batch budget in priority
  order. Findings left for later jobs: the drain's second read after a check refusal is redundant;
  `RealSteps::run` labels every re-read result "scope differs", even a failed re-read; a re-read that fails
  after a settings change stores nothing, so the stale reading is read again in each batch.
- `athena drain` now passes over an item that fails twice instead of stopping the batch. The batch of
  4 Nov 12:39pm UTC, with $43 and 3 job slots left, stopped on job 20261029-160024-80qj, which had failed
  twice on a line the scope guard had neither paused nor flagged. Root cause: two earlier fixes passed over
  an item that failed twice only when the guard had paused or flagged its line, and the drain's item-end
  handler still stopped the whole batch (`repeated failure`) for any other item. After an item's second
  failure the drain now records one `passed over: failed twice; left for the scope guard and Hestia: <last
  reason>` line, leaves the item queued and runs the next item; both failed jobs stay in the job records, so
  the guard and Hestia judge the line as before. The `repeated failure` stop and the report's `failed_item`
  key (`--json`) are removed. A failure whose closing reason says the environment is at fault (the
  producer's login expired, a usage limit was reached, or free disk space is low) still ends the batch,
  because every later item would fail the same way; it is now the `environment` stop. The disk hold, budget,
  job limit, stop request, rebuild and reinstall stops are unchanged.
- Baseline reuse now finds the default branch's CI run. Root cause: the default-branch step asked for a run
  on the base's own content commit, but the default branch holds a different squash commit with the same
  governed content, so the host never had that commit and every job re-ran the baseline locally. The step
  now reads the run of the default branch's tip (the local `origin/<branch>` ref) when the tip's
  governed-content fingerprint equals the base's; a tip with other content runs the baseline locally.
- A criterion that cites Athena's own "fails without the fix" run now counts that run as seen running. Root
  cause: Athena ran each planned demonstration and showed it to the verifier, but did not write it to the
  verification record's checks, so the verdict's seen-running rule (D43) could not count it, and a Behavior
  criterion citing it was forced unmet. Each run is now stored as a check (`fails-without-N`, the plan's
  command, exit code, tests ran, output tail) with a new `revert_for` field listing the criterion numbers it
  demonstrates; the field is absent for ordinary checks and in older records. The record's `passed` is always
  true: the run is not a pass/fail check, a nonzero exit is the expected result, and it never blocks a
  verdict. The record's command, or its name, counts as seen running only for the criteria in `revert_for`,
  only for the candidate's own tree, and only if the run finished. A run that still passed without the fix
  counts the same way (it ran; the verifier judges the result); a run that did not finish counts for nothing.
  Within one such criterion the code cannot tell the "fails without" part from the "passes with" part. The
  carried check lines of a retry read `fails-without-1: revert run (exit code 101)`, and the pull request
  body's "N checks passed" does not count revert runs.
- In `hard` planning mode, a job judged easy is now planned when a Behavior criterion asks for a failing run
  without the fix (for example "a test fails without the fix", "tests fail without the change" or "the new test
  fails on the base"). Root cause: the planning gate looked only at the reading's `hard_reason`, so such a job
  had no plan, Athena never ran its "fails without the fix" demonstration, and the verifier could not observe
  the criterion. The wording is matched on the lowercased, punctuation-free criterion text; Content criteria
  and a bare "never fails" do not count, and the producer model is still chosen by `hard_reason` alone.
  `mode = "all"` and `enabled = false` are unchanged.
- The firstmate study showed Reopened as a state that ends the task, but teardown sends the reopened backlog
  row back to Queued. Root cause: the model gave Reopened the terminal kind and no way out. Reopened is now a
  waiting state with a new transition (t12) to Queued, a new claim (c45) citing the teardown script's Queued
  return, and intro text saying only Done ends the task. Site tests that asserted the old tag or counted
  summaries were adjusted to match.

### Added

- The baseline can now be reused from a green GitHub run instead of being run again on the base commit before
  every job. The base's governed content was usually just tested: by the CI run of the candidate that landed, or
  by the push run on the default branch. Before the baseline checks run, Athena looks, with one read and no
  wait, for a finished green run of `fmt`, `clippy` and `test` for the same governed content, through the same
  resolution the candidate's checks use. First it looks for the run of the landed job's candidate, found from
  the `verification.json` the landing commit carries, and accepted only when the fingerprint recorded there
  equals the base's own fingerprint and the landing changed no workflow file. Then it looks for the run of that
  commit on the default branch (read from the local `origin/HEAD`). A hit makes the baseline a reused record:
  `baseline.json` gains an optional `reused_from` with the run's address (absent when the checks ran here, so
  older files still parse), every check is marked reused and passed, no check runs on this machine, and the job
  prints `ci         baseline reused from <run> for <base>`. When there is no such result (no run, an
  unfinished, red or untrusted one, an unreachable host, a different fingerprint, a landing of more than one
  job, no `origin/HEAD`) or the repository has no GitHub origin, the baseline runs here exactly as before, and
  a `ci         baseline runs locally: <reason>` line says why; a lookup never fails the job. A reused baseline
  holds only passed checks, so it excuses no failure as pre-existing.
- The verifier now sees Athena's recorded "fails without the fix" run. Root cause: the verifier gets no
  producer report and cannot change files, so a criterion that needs a recorded run of the new test failing on
  the old code could never be shown to it, and correct changes were rejected on that alone. After the producer
  finishes, Athena runs each planned demonstration that names a failure without the fix: in a scratch copy of
  the candidate (removed afterwards) the changed non-test files go back to their base versions, the tests
  stay (including inline `#[cfg(test)]` modules and declared test modules), and the named plain `cargo test`
  command runs once per distinct command, at most three. The command, exit code and output tail appear under
  "Checks Athena ran on this tree", with a sentence saying whether the test failed without the fix or still
  passed. The record is not a check and fails nothing; the recorded fmt, clippy and test checks still decide
  the verdict. Files whose tests had to be removed with the revert are named in the record.
- The steward writes a short owner brief into each proposal it raises above its limit: `question` (one yes/no
  line), `if_yes`, `if_no`, `cost`, and `recommendation` with a one-line reason. It is the optional `brief`
  field of a work item, so older records still parse, and a brief with an empty field is refused. The decisions
  page shows these five lines first and puts the rung, source, evidence paths and record link in a collapsed
  section; a proposal without a brief shows its title and "No brief written yet". The page only escapes and
  lays out the stored text. The page's word limit per card is now 160, and the steward prompt limit is 1000
  characters, to fit the brief.
- `cargo run -p xtask -- repin` sets `claude_version` in `athena.toml` to the installed Claude Code's reported
  version, changing nothing else in the file. The pin is still exact; the version-mismatch refusal now names
  both versions and says to run this command (D154).
- The homepage header and the README opening now say who Athena is for (people who want a lazy request
  turned into a traceable commit) and the problem it solves (unreviewed, unaccountable AI edits). The
  homepage Next steps now give a `git clone` command, the prerequisites, and what `athena ask` does.
- An open-questions rule in Athena's own plan checks. Root cause: `plan_findings` let open questions that
  reading the code settles through to the critic (for example whether the `[parallel] max_concurrency` path
  reaches landing, or what old job records look like on the landing branch), and the planner brief did not
  require the planner to settle them by reading code, so critic rounds went to them and jobs
  20261030-013555-f5qm and 20261031-030119-tw3v stopped at the round cap. Now only a question the code cannot
  show may stay open, and it must begin `User:` or `Host:`; any other question, and a prefixed question that
  says the code answers it, is a major finding at `open questions`, so the plan goes back to the planner with
  no critic call and no round used. The planner brief says so, and asks the planner to list every existing
  caller and mode that reaches a changed function (prose only; completeness of a search is not checkable
  without the repository). This refuses more plans: expected 5% of newly refused plans (the reading's
  estimate, not a measurement), and the higher refusal rate is intended, because those plans spent critic
  rounds on questions code could answer.
- A required `dependents` section in every job plan (`PlanOutput`, the stored `JobPlan` record, the planner
  prompt and brief). For each behavior, record, config key, check name or host setting the plan changes, the
  planner lists the code, rules and host settings that read or rely on it, each with a test or a reason it is
  unaffected. Root cause: a plan had to say what it changed but not who relies on it, so four earlier jobs broke
  a reader of a changed behavior that nobody had looked for. `plan_findings` now gives a major finding, so the
  plan goes back to the planner with no critic call, when the section is missing, an entry has a blank name or
  dependent, or an entry has neither a test nor a reason. The critic gains its own question, what else this
  change breaks, and checks the list against a repository search. The CI-reuse case is a replay test: a search
  for `exit_code` in the sources turns up the seen-commands filter in `verify.rs`, and the section is
  incomplete unless it names that rule (the search itself is the planner's and the critic's, a prompt rule,
  not a production check). A plan record stored before the field existed still parses and is not re-checked.
  This refuses more plans than before, every plan without the section: expected 15% of newly refused readings,
  and the higher refusal rate is intended.
- An owner decision briefs page, `decisions.html`, built beside `index.html` by `cargo run -p xtask -- site`
  (`xtask/src/decisions.rs`; style in `docs/conventions/owner-style.md`). It lists the Steward's open
  proposals from the `athena/records` branch, read with `check_record_file`, as short briefs: title, rung,
  source, evidence (or "not recorded"), a recommendation from the raising role's recorded limit ("Decide
  yourself" above it or when the role is not recorded), and a GitHub link to the record at the branch tip.
  It shows no cost, risk or approval wording the proposal does not hold. A brief over 120 words of displayed
  prose, or with no recommendation, is refused and listed as not shown; a checkout without the records branch
  gets a page that says so. The index links to the page.
- The Pages workflow now fetches the `athena/records` branch into `refs/heads/athena/records` before it renders
  the site, because its checkout holds only `main` and the decisions page would otherwise always say the branch
  is missing. A test fails if the fetch is absent or comes after the render step.

### Changed

- Jobs now land only on the branch they were dispatched from. Before, a job landed on whatever branch was
  checked out when it finished, as long as its base commit was an ancestor there, so switching branches
  while a job ran could put its change on the wrong branch. Root cause: the landing decision
  (`land::plan`) checked only the ancestor rule and never compared the branch. Now the job record keeps the
  branch checked out at dispatch (`dispatch_branch`; an empty value means a detached HEAD), and `plan`
  refuses any other checked-out branch before it looks at the base. A job finished on another branch lands
  nothing: it goes stale with a reason that names the dispatch branch when that branch holds the job's
  records, and when it does not, `go` fails with the same reason and writes nothing. A blocked job whose
  retry runs on another branch stays blocked until the dispatch branch is checked out again. A job
  dispatched or finished on a detached HEAD does not land. Jobs dispatched before this change have no
  recorded branch and keep the old rule. This refuses more landings than before, which is intended.
- A reused red CI run now gives the verifier the names of the failing tests and the end of the failing job's
  log. Root cause: `resolve` turned a red run into a bare failed record and `runs_from_record` built the failed
  `test` check with no `failed_tests` and no `output_tail`, and the verifier brief showed neither, so the
  verifier reran the whole suite to find one failing test and ran out of its budget with no verdict. Now
  `run_routed_with_record` asks the CI source for `failure_detail` of a red record (a green record makes no
  log call). The GitHub source reads the log of each failed `test (shard N)` job through the existing `gh`
  client and records, on the failed `test` check, the names from cargo's `failures:` list (the same
  `<binary> <test>` form a local run records) and the last 200 lines of the log, led by a `failing units:
  <package> <selector>` line. Both are redacted before they are recorded, and the tail is capped as a local
  failed check's is. The verifier brief lists the names and the quoted tail and tells the verifier to run only
  those tests (`cargo test -p <crate> <name>`) unless it has a reason to run more. A log that cannot be read, a
  failed redaction or a log with no `failures:` list leaves today's plain failed record. Incomplete lists are
  marked: when names are recorded and a failed shard's log was unread, listed no test, or the shard timed out
  or was cancelled, the list also holds `<job> (log not read)`, `<job> (no failing tests listed)` or `<job>
  (did not finish)`, and a list over 50 names is cut with `(list cut at 50)`. No base has such a name, so a
  partly read set of shards is never judged pre-existing and the brief says to run the whole shard. The
  baseline comparison for a reused red check with names is therefore test by test, like a local one; it can
  only be stricter than the old wholesale check-name rule, which still applies when no names are recorded. No
  record type changes (`CheckRun` already had both fields). Readers of the check record and the brief:
  `verify::is_pre_existing` and `failure_split` (new tests for names on the base, a new name, markers and empty
  names; doc comment updated); `checks::log_entry` (new test: the ui line names the failing tests);
  `verify::check_result_view` and the verifier brief (new tests; local checks render as before);
  `status.rs`, `run/send_back.rs` and the `athena-cli` `status_durations` test only construct a `CheckRun`;
  `reading.rs` clips the carried check output to `CARRIED_CHECK_OUTPUT_BYTES` and `introspect.rs` to
  `TAIL_CAP`, so a longer tail cannot grow them; `athena-context` `outputs.rs` and `lib.rs` do not read either
  field; the `athena-cli` `lifecycle` test bounds the tail of a locally run check, which is unchanged.
- The writer build is removed before the checks free-disk check, and that check applies only just before a
  local check run. Root cause: `check_and_verify` measured the disk before the job's own producer build was
  freed and before the CI result was read, so the job's own build, or a CI result that would have stood in for
  the checks, could hold the job for low disk. Now the build directory is removed first and the gate runs once
  in the check executor, just before the first check that runs here; a green or red CI result, a resumed job
  and a fully skipped route never reach it. A hold there behaves as before: records committed, no outcome, and
  the next drain resumes the job. The dispatch, producer and verifier gates are unchanged.
- The reading check refuses a boundary word only in a deliverable path or a `content` acceptance criterion, the
  places a word can reach a tracked file (D153). Root cause: `check_boundary_and_repo_files` scanned every text
  field, but a reading is a record outside the policy scan and the writer already gets the word list and runs the
  scan on its files (D73), so prose alone was refused and the reader was sent round again (six refusals of one
  request on 2026-10-31 and two of another on 2026-10-30, as stated by the request). The title, summary,
  assumptions, out-of-scope list, defaults, reasons, question, departures and `behavior` criteria are no longer
  scanned, so no reading is newly refused. Alternatives rejected: scanning every criterion, removing the check,
  and exempting single requests. Open gap, named in D153: the title, summary and criterion texts reach landing
  commit messages and the pull request title, which no scan covers; a follow-up could clean them at those sinks.
- The ontology test compares each term in `docs/ontology.toml` with the sources that govern it (D152). Root cause:
  content was checked for structure, not against sources (job 20261017-173508-0wtc seeded it, and job
  20261025-214509-y179 asked for the check), and the check added in job 20261027-054251-33v7 had an unbounded
  file-wide excuse, so it was met by excusing and read nothing for six of seven terms. Now every term lists
  `senses` (a source file, a whole-word marker found on a line naming the term, and a phrase its definition must
  hold); a stale marker, a missing phrase or a term with no checked claim fails; and every line where a source
  defines the term or gives it a role must be covered by a sense, so Hermes with only the tool sense fails against
  the pantheon row. An optional excuse needs one file, a marker and a reason, and is flagged when stale or covering
  more than two lines; the file has none. Alternatives rejected: a prose-only rule, and a measure-first stage. The
  check lives in the ontology test so it runs on every change. Corrected definitions: `planning` (job planning is
  built, turned off by its rule (D135), and runs for hard jobs only (D143)), `Athena` (also the third studied
  instance), `landed` (`merged-unverified`, and identified from records), and `Sri` (owns the requirements).
- CI caches what its setup step installs, so a warm runner restores instead of reinstalling. Two new
  `actions/cache` entries are restored before `./setup.sh --ci` in every job that runs it: gitleaks, keyed on
  runner OS, architecture and `hashFiles('athena.toml')` (the pin lives there); and the athena binary, keyed on
  runner OS, architecture and `hashFiles` of nine globs: `crates/**`, `xtask/**`, `rust-toolchain.toml`,
  `Cargo.toml`, `Cargo.lock`, `athena.toml`, `defaults.toml`, `setup.sh` and `docs/system-facts.md`. That is every
  file the binary is compiled from, including the prompts and `docs/system-facts.md`; other documents
  (`CHANGELOG.md`, `README.md`, the rest of `docs/`) are not in the key. There is no restore-key fallback. The
  list lives once, in `BUILD_INPUT_GLOBS` in `xtask/src/main.rs` (print it with `cargo run -p xtask --
  build-inputs`); the key, the build skip's digest and the policy test all read it. fmt, clippy and test shard 0
  save the entries, on the default branch only and not after an exact hit; history, attribution and pr-head
  restore only. `setup --ci` skips the gitleaks install when the cached copy reports the pinned version, and skips
  the athena build when `--ci` is given, a binary is adopted and a stamp beside it equals the digest of the same
  inputs; each skip is printed. Every other setup removes the stamp, builds, and writes it only after the build
  succeeds, so a plain setup never leaves a stale stamp. The skip runs before the dirty-tree refusal, which a CI
  checkout does not need; a local setup never skips. Xtask policy tests fail if an `athena-bin` key differs from
  the list or misses a file found through `include_str!` and `include_bytes!`, or if a job runs the setup step
  without both restore steps before it. A pull request that changes `crates/` or `xtask/` still rebuilds, because
  only the default branch saves. KNOWN EFFECT: a restored binary reports the source commit of the run that built
  it; the jobs that use it only run read-only checks. The speed-up on GitHub Actions is not measured here; the
  throughput review measures it.
- A producer's work is kept when it reaches its deadline, and `athena retry` resumes from it. At the deadline
  Athena now commits the producer's changed files as a candidate in the repository (the same commit shape as any
  candidate, not on a branch), records it in the job's `candidate.json` and outcome, and closes the job
  `timed_out` with a reason that names the kept candidate (`the producer did not complete: ...; its edits are kept
  as candidate <commit>`). The progress note lists the changed files and a "Still to do" list: the files the plan
  and the reading's deliverables expect that have no change yet. A retry of that job starts its producer from the
  kept candidate, and the producer brief's "Resume" section names the earlier job and candidate and quotes the
  note. No admission rules run at the deadline, because the work is unfinished; the retry's own candidate is
  admitted, checked and verified in full. The work tree is moved aside to a kept directory only when no commit can
  be built, and a job that did that before this change still resumes from its directory. When the files the
  agents see have changed since the timed out job's base, the retry starts from the base, and a pinned study
  keeps nothing.
  Root cause: the deadline path kept only a moved work directory and no record, so the work was not part of the
  job's history and the closing did not name it (jobs lost 3000 s of work on 2026-10-31; D124, alternative c).
  The reader of a retry now sees the files the timed out job changed, so its reading must list them as
  deliverables or put them out of scope, as for a rejected job.
- `xtask test-shard` now balances the CI test shards by recorded time instead of file count. The checked-in
  `xtask/shard-timings.txt` holds the seconds each test unit takes (`<package> <selector> <seconds>` per line);
  units are sorted longest first and each goes to the shard with the least total so far. A unit with no
  recorded time still gets a shard by the old sorted-position rule, so every unit runs in exactly one shard.
  `cargo run -p xtask -- shard-timings` runs every unit locally and rewrites the file; run it after adding or
  reshaping test targets. Reason: in GitHub run 41221582236 shard 4 tested for 5m51s and shard 0 for 46s, so the
  slowest shard set a 9-minute run when an even split is about 2.6 minutes of tests.

- Hestia's requests are capped at high, so urgent orders the queue for the person running Athena again. The
  error review backfill (`athena hestia review --backfill`) made its five top-ranked causes urgent on every run,
  and each new root-cause request was queued urgent; on 2026-10-31 the queue held 13 urgent and 14 high items.
  The five top-ranked causes are now high and the rest normal, a new root-cause request is high, a spec request
  for a speed requirement is high, and a throughput design request is high from 5 minutes saved per landed job
  (there is no urgent step). Urgent stays available to people (`athena priority`, a `Priority: urgent` line),
  and the backfill does not lower a request a person made urgent.
- The error review and the backfill no longer queue again a cause whose request a person closed with
  `athena close`. The cause is queued again, at high, only once a new introspection of it is recorded after the
  close. A request that Hestia closed to queue another in its place, or one that was rejected or failed, does
  not hold the cause back. Root cause: the review treated every closed request that had not landed as if it
  never existed, so a person's close was undone at the next backfill (request gdgv was queued again as 7ym7).

### Fixed

- The decisions page now lists only proposals that wait for the owner: open ones whose rung is above the raising
  role's recorded limit (or whose role has no recorded definition). A proposal the role may change itself is no
  longer listed, and with nothing left the page shows one line, "Nothing waiting for you", in place of "No
  proposals waiting". The page published on 3 Nov still showed decided proposals because it was built by code
  that read work decisions only from the records branch. The records show those decisions (work decisions
  20261027-074524-5j98, 20261030-081855-kh40 and 20261030-081746-a1he, all committed to main), and commit
  3b1f8c1 ("Make the decisions page read approve/reject decisions from main") is the fix for that, in the entry
  just below. This entry adds only the limit filter and the new empty-state line; the new tests for decided
  proposals are regression guards, and only the within-limit assertions fail on the code before this change.
- The decisions page no longer lists proposals that were approved or rejected. Root cause: approve-work and
  reject-work record their decisions under `records/work-decisions/` on main, but the page read work items and
  decisions only from the `athena/records` branch, which holds no decisions, so every proposal looked
  undecided. The page now also reads work decisions from main's tree and drops each proposal they name.
- A batch no longer stops as a repeated failure when an item's second failure paused its line. The drain asked
  whether the line was paused only before each attempt, so the failure that did the pausing went unchecked, the
  item ended as failed, and the batch stopped with money and job slots left. It now asks once more after the
  last failed attempt: the item is passed over with the pause reason (one `passed over` line, no failure
  counted) and the next queued item runs; items that depend on it are held back. An unpaused item that fails
  twice still stops the batch.
- A batch no longer stops as a repeated failure when the failed item's line is flagged and not paused. On 3 Nov
  at 11:13pm UTC a batch stopped with money and job slots left because item 20261103-193428-df2m was flagged
  (T1, T3, T5), not paused. Root cause: the check after the last failed attempt asked only for a pause, and
  `Athena::line_pause` returns pauses only, so a flagged line ended the item as failed. A flagged line still
  dispatches, so the item still gets both attempts; the drain then asks the new `Athena::line_flag` (the stored
  flag, kept only while the line's attempts still reach a flag) and passes the item over with the flag signals
  and reason (one `passed over` line, no failure counted), and the next queued item runs. Nothing is written.
  An item whose line is neither flagged nor paused that fails twice still stops the batch.
- A verifier stopped at its deadline is now its own outcome, `unjudged`, and is rerun once. A first timeout
  reruns the verifier on a fresh snapshot, and the second run's verdict decides; a second timeout leaves the
  criteria unjudged, with the reason "the verifier timed out, so the criteria are unjudged: ..." and evidence
  "unjudged" on each criterion. The verdict is still not a pass, and `athena go` no longer says "ask again with
  the findings in mind" for it. A verifier that errors, could not run or returned no verdict keeps "the
  verifier did not complete" and is not rerun. Root cause: `verification_stage`
  (`crates/athena-core/src/run/verification.rs`) recorded a timeout as the generic `verifier_failure` string,
  and `judge` (`crates/athena-core/src/verify.rs`) failed the verdict on it exactly as for a judged failure,
  so criteria were rejected that nobody had judged (jobs 20261010-154005-jsdj, 20261018-120736-90w3 and
  20261018-133651-1ncn). `VerdictInputs.verifier_failure` is now a `VerifierFailure` with an `Incomplete` and
  a `TimedOut` variant.
- A landed job whose `athena.toml` change the running build cannot read now always ends the drain with the
  reinstall note, whichever other worker stopped the run first, and is never recorded as failed. Root cause:
  a landing never checked that the running build can read the config it lands (a job can add a field together
  with the code that reads it, while the build that keeps running is the older one), and the earlier fix kept
  that fact only as the stop reason, which keeps the first reason found. Under `[parallel]`, another worker's
  stop (a repeated failure, a stop request, a rebuild) hid the reinstall note, and the page was rated against
  the config the build cannot parse. The fact is now kept in the drain state where the landed head is read
  (every `Steps::land` funnels through it): while it is set no rating is taken, and the report ends as
  `reinstall needed` with the note (a failed rebuild keeps its own stop). A rebuild that runs after the
  landing clears it and the pass restarts. `athena land` asks the same question of the merged commit through
  `JobConfig::unreadable_at` and prints the same note to stderr; its exit code is unchanged. Tests cover every
  landing path against every earlier stop and several kinds of unreadable config.
- `athena drain` no longer ends with a false `repeated failure` when a landing adds a key or section to
  `athena.toml` that the running build does not know. The job is recorded as landed, as before. Straight after
  a landing the drain now reads `athena.toml` at the new head; if the running build cannot parse it, the run
  ends with the new stop `reinstall needed` before another item starts, no failure is counted, and the report
  has a note with the parse error that says to reinstall Athena (`./setup.sh`) and run `athena drain` again.
  When the same landing also rebuilt and installed Athena, the run ends as `rebuilt` and carries on. A job that
  does not land twice still ends as `repeated failure`. The stop is listed in `athena drain --help`. Root
  cause: the running build's config schema rejects unknown fields, so the next item's read failed on the landed
  file and was counted as the item's failure; the drain did not tell "the landed config is newer than this
  build" from "the item failed".
- `athena drain` now passes over a queued item whose line the scope guard has paused, before it reads the item,
  and goes on to the next item. It prints one line, `plan  <item> passed over: ...`, that names the line and
  says how to lift the pause and where the pause file is. The item is not a failed attempt, so it no longer
  counts toward the repeated-failure stop; three drains had stopped on such items before any other work, each
  item ending "no outcome, not attempted, line ... is paused" twice. A line paused by an item's own first failed
  attempt is passed over before the retry in the same way. Items that depend on a passed-over item are held back
  with it. `athena plan` lists these items as `held` with the same reason, and does not read them. Root cause:
  the drain read an item before asking whether its line was paused, so the refusal came back as a failed
  attempt. The check uses `Athena::line_pause`, so a stored pause that the records no longer reach holds
  nothing. A real repeated failure of any other item still stops the drain.
- A merge the host refused while a required check was still pending (405 or 422, "Repository rule violations")
  no longer fires D87's signal. The false positive: such a refusal is a wait, but it was logged as a host error
  like any merge refusal, and the signal matched on operation, phase and status alone, so D87 went under review
  although the repository allows merge commits. Root cause: a host-error record could not tell a pending-check
  refusal from a refusal of the merge method. `athena.host-error/1` now has an optional `checks_pending` field,
  written only when true; the client marks the entry of the refused merge call itself (by its id, after a read of
  the checks says pending) and the signal skips a marked record. An unmarked 405 or 422 still fires on the first
  job, and the signal's name is unchanged. Existing `records/` are untouched, and so is the open D87 review;
  older records read and write back unchanged.
- The drain now waits while any check run on the pull request head is queued or in progress, and treats a
  merge the host refuses with "Repository rule violations" while checks are pending as waiting to merge, not
  as a failed landing. Before, it asked the host to merge the rebase-before-landing pull request while its
  history check was still running; the host refused, the drain counted the job as failed and stopped the run,
  and a later `athena land --pr` merged it once every check had finished. Root cause: `classify_checks`
  judged only the required `fmt, clippy, tests` run, so an unfinished optional run read as green and the
  merge was requested too early; the drain then took every refusal for a failure. Now `classify_checks`
  reports pending while any check run is unfinished (a failed required run is still red; a failed optional
  run is still only a note), `land_pr` makes no merge call until every run has completed, and a rule-violation
  refusal followed by pending checks is a report with the checks pending and a warning. The drain shows such
  a job as `waiting to merge`, does not retry it, does not count it as a failure, and goes on to the next
  job; `athena land --pr` merges it later.
- Landing now judges a pull request by the `fmt, clippy, tests` check alone, and the records of a held job
  pass the pull request head check. Root cause of the first: `classify_checks` counted every check run and the
  combined status, so the pull request head check, which fails on every candidate, turned the whole pull
  request red and stopped the drain. Only the check run named `fmt, clippy, tests` (one constant, shared with
  the early-run wait) decides now: failed is red, missing or unfinished is pending, otherwise green. A failed
  optional check or status adds a warning to the landing report, taken from the same read as the verdict (no
  extra API call). A repository whose CI has no job of that name reads as pending and does not land. Root cause
  of the second: `closing_jobs` counted a job with a candidate, no verification and no outcome as a landing, so
  the commit that `hold_for_disk` makes was refused with "without its verification". A held job's records are
  no longer closing records; a finished job's closing records (with an outcome) still need a verification, and
  a commit that changes governed content without landing a job is still refused. Test fakes that returned a
  check run without a name now name it `fmt, clippy, tests` (decision D149).
- The producer's build directory is now removed before the checks start, and a failed check keeps the last
  200 lines of its output. Root cause: the build directory was removed only after every check passed, so a
  job held two full builds (about 20 GB) while the checks compiled in their own directory, and a disk
  allowance of about 40 GB ran out mid-test; and when a check failed, only the last 4096 bytes of its output
  were kept, which often cut off the failing test, so neither a retry nor a person could tell a real failure
  from an environment one. The build directory (`target/produce`) now goes after the disk check that runs
  before the checks and before the first check, whether the checks pass or fail; the candidate and its work
  tree stay. A failed check's record (`output_tail` in the verification) now holds its last 200 lines (with a
  64 KiB ceiling, keeping the end), and the drain's `checks` line names the failing tests, for example
  `test FAILED: athena_core checks::tests::x`, read from the recorded failing tests or the harness's
  `test <name> ... FAILED` lines, and showing only the check name when none are known. A passing check
  still keeps 4 KiB.
- Interrupted jobs no longer keep their build directories, and low disk now holds a job before its producer
  runs. Root cause: a job whose process died stayed dispatched with its `target/` (several gigabytes) until
  someone closed it, and the disk check ran only at dispatch, before the checks and before the verifier, so
  the baseline and the planner could fill the disk and the producer then started on a disk too full to build.
  At the start of `athena drain` and before each run, Athena now removes `target/` of every job that is
  dispatched with no closing record, has no registry entry and whose job lock is free. Work trees, kept
  candidates, resume marks and records stay. A job with a registry entry or a held lock keeps its build
  directory. A new disk check runs after the baseline checks and before the producer; space still short after
  the idle cleanup holds the job as the environment stop `environment: low disk`, with no candidate and no
  resume mark, and the producer is never started. A later drain retries it. `[disk] min_free_gb` is unchanged.
- Checks reused from a green CI run for the candidate commit now count as commands run in the verdict (D43,
  D115), so a behavior criterion citing `cargo fmt`, `cargo clippy` or `cargo test` is no longer marked unmet and
  a passing job is no longer rejected for it. Root cause: `verify::judge` counted only check records with exit
  code 0 as seen running, and a record built from a CI result carries no exit code. Fix in that seen-command rule:
  `CheckRun` has a new optional `reused` field (absent in older records, which load as not reused), set by
  `checks::runs_from_record`, and `judge` counts a passing record that is `reused` and has no exit code, under
  the same guard as a local record (the checks ran on the candidate commit). A failed record, a skipped check, a
  nested-run placeholder, or a record for another commit still does not count.
- A failing check is now compared to the base test by test, so a new failing test is no longer excused by a
  check that already failed on the base. Root cause: the baseline kept one pass/fail bit per check name
  (`Baseline::failed_before` matched by name and `verify::is_pre_existing` used it), with no per-test comparison,
  so a check failing on the base excused every failure in it, including a different new failing test; jobs
  20261017-044408-wcwy and 20261017-182453-a5sf met this (failure class
  `failing-check-blocks-all-criteria-unjudged-no-baseline`). Fix at the comparison: `CheckRun.failed_tests`
  (`crates/athena-data/src/records.rs`, optional, absent in older records) holds `<binary> <test>` names read
  by `checks::failed_test_names` from cargo's `failures:` lists, filled by `run_check` for both the baseline and
  the candidate. `is_pre_existing` excuses a failing check only when every failing test also failed on the base;
  a Minor finding from `judge` lists newly failing tests apart from those already failing on the base. For a
  plain `cargo test`, Athena adds `--no-fail-fast` so every binary runs (the recorded command omits it and a
  failed run's note says so), and a binary that crashed or printed a list shorter than its failed count is
  recorded as `<binary> (did not finish)`, so it counts as new. With no names on either side (timeouts, build
  errors, other runners, reused results, older records) the check-name rule stands. Not covered: a failure from a
  clash with a concurrent config or test change, since the baseline runs on the job's fixed base.
- A design reading with no inventory of the existing code is now refused at reading acceptance. Root cause: no
  inventory of existing code was required before a design reading was accepted, so a design that rebuilds or
  contradicts what the repository already holds was accepted; jobs 20261026-043137-zc0v and
  20261026-065046-0c1d are the design jobs accepted that way. Fix at the reading gate and in the reader brief,
  for the whole design class: `reading::check_design_existing_code` (a `step!` in `refusing_check`, after
  `check_code_survey`) refuses a reading of class `design` that has no `Existing code:` assumption naming a
  `crates/` or `docs/` path the job does not create, or no criterion that requires an existing code section
  that reuses or extends it (a criterion such as "the existing code in section 3 is unchanged" or "no survey
  needed" is refused). It reads only the reading, never the repository, and does not apply to other classes,
  a question or a decline. `READING_RULES` in `athena-context` gets a sixth line that teaches the rule, so a
  correct reading passes on the first read; `refusal_corpus.rs` gets the `design-existing-code` input form and
  four cases. This change refuses more readings; the higher refusal rate is intended: expected 5% of newly
  refused readings, since only design readings are affected.
- The steward's `decisions` source was reported empty (introspection 20261029-135005-vb9w cited decision D84).
  Root cause: nothing is committed under `records/decision-states` or `records/default-expectations` at the head.
  `GitView::workspace` (`crates/athena-core/src/steward.rs`) copies every file `RecordSet::load`
  (`crates/athena-gate/src/records.rs`) reads under `records/` and then makes missing source directories empty,
  so there is no copy fault; the records are written only on a landing signal or by
  `record_default_expectations`, and D84 is text in `docs/decisions.md`, not a record. The source is readable
  whenever such a record is committed; a test in `steward.rs` shows it populated with one and empty without. The
  cause and what would change it are in `docs/records.md`. No file under `records/` was edited.
- Refusal and matching rules are now run against a stored corpus of real request and reading shapes before they
  land, and a plan that adds or changes one must map its input forms to that corpus. Root cause: such rules
  (the parts parser, stems, stop lists and the reading checks) were specified by reasoning and hand-checked on
  a few cases, and nothing executed them against real request and reading shapes before they were planned or
  landed, so gaps (numbered `N.` and `N)` parts, stop-list and stem order, a job cited but not relied on, a
  brand word read as a symbol) surfaced only in critic rounds; jobs 20261029-111202-2bpc and
  20261030-060751-5389 each failed in planning that way (failure class
  `plan-for-new-refusal-rule-untested-against-real-request-shapes-fails-planning-rounds`). Fix at the shared
  gate and the planning rule, not in one job's check: `reading::refusing_check` runs the checks of
  `check_reading_acceptance` in the same order and names the first one that refuses (the latter is now a
  wrapper); `crates/athena-core/tests/refusal_corpus.rs` stores labeled shapes (Steward bullets, `N.` / `N)` /
  `(a)` parts, a request citing rejected jobs, a retry complaint, governance and path cases) with their expected
  outcome; a mechanism test fails when a check has no corpus case in which it refuses; and the planner prompt and
  brief carry the rule. The corpus is the planning-time, refuse-side complement of the verify-time replay of
  accepted readings, which is unchanged. Limit: the mechanism sees `check_*` steps only; a change to the parser,
  a stem list or a stop list is narrowed by pinned bullet counts and a fixed list of input forms, and otherwise
  rests on the planner rule. No refusal rule changed (0% newly refused readings). Recorded as D148.

- A reading that relies on a repo path absent from the snapshot is now refused at reading acceptance. Root
  cause: reading acceptance never compared the reading's references with the snapshot. It checked only the
  deliverable paths, so a reading that said an earlier job's file, role or prompt already exists was accepted
  although that job was queued, unmerged or never produced, and the critic or the producer found the gap later
  (failure class `reading-assumes-prior-job-deliverable-exists-unverified`). Fix: the new
  `reading::check_reading_references`, called last from `check_reading_acceptance`, takes each repo path in the
  summary, the assumptions and the acceptance criteria and refuses one that is not in the base commit's files,
  not a `create` deliverable, and not in a sentence that says it does not exist. The refusal names the path and
  the field and tells the reader to list the artifact as a create deliverable or say it does not exist.
  Globs, placeholders, URLs, absolute paths and slash-less names are not judged, and a replay with no file set
  checks nothing. It is deterministic, keys on no job id and calls no model. Recorded as D147.
- A producer that stopped on an expired login (API error 401) or a usage limit (429) no longer counts as spend
  on its line, and a stored pause is no longer trusted when the attempts no longer reach it. Root cause: the
  scope guard learned why an attempt stopped from a free-text prefix of the closing reason, and two lists of
  environment reasons disagreed (the guard's own `environment:` prefix and `is_environment_reason`, which named
  only low disk and a check timeout). A producer that died on an expired login was closed as `the producer did
  not complete: ...`, matched neither, and was counted as a failure of the work: it raised the retry, cost and
  time signals and paused the line, and nothing checked the pause again. Fix: one classifier,
  `disk::StopCause::of`, which `athena retry` (`resumable_stop`) and the guard (`scope_guard::verdict_of`) both
  use; the producer stage closes an API error 401 or 429 as an environment stop through the same parser
  (`disk::producer_stop_reason`), and older records are read by it too. `Athena::line_pause` and `athena
  status` recompute the signals from the line's attempts under the current rule, with the forecast of the last
  finished attempt, and return a stored pause only while it still holds. The pause file is left as it is.
- A job budget too small for the whole path no longer reaches the repository. Root cause: `[budget] job_usd` was
  never required to cover the reader, every planning round (`max_rounds` of planner plus critic), the producer
  and the verifier, and nothing refused an `athena.toml` that set it too low, so a job started under it stopped
  for budget before any code was written (jobs 20261028-082151-67fa, 20261030-033434-3v30 and
  20261030-151827-48rm, and the others in that failure class). Fix at the origin: `Config::check_budget`
  refuses a `job_usd` below `Config::budget_required`, and admission runs it when a change to `athena.toml` is
  admitted, as its own `configuration` violation naming `[budget] job_usd` and the shortfall. It is not run
  inside `Config::parse`, so a past commit's file still reads when history is walked, and the recovery commands
  still load a short head. The sum of the stage caps now lives in one place (`Config::planning_usd`,
  `critic_usd`, `run_usd`, `budget_required`) and the runtime `budget_reserve` takes every stage from it, so a
  changed cap changes the check and the reserve together. The runtime `preflight` at admission, dispatch, each
  planning round and before the run is unchanged and stays the guard for running jobs.

- Low disk space after a job's candidate is built no longer ends the job `failed`. Cause: the two late disk
  gates (before the checks, before the verifier) closed the job with an `environment: low disk` reason that
  told a person to run `athena retry`, so a full disk counted as a failed attempt for the drain, introspection,
  failure classes and the scope guard. Fix (hold-and-auto-resume): at both gates the job is held, not closed.
  Its records are committed with no score and no outcome, a hold marker records the free and required
  amounts, and `go` returns the low-disk hold. The job stays dispatched with no process, so `athena status`
  shows it as interrupted with its reason and amounts, and nothing counts it as a work failure. The next drain
  pass resumes it from its kept candidate by itself (one new job, one reader call, no planner or producer run)
  and uses no drain attempt; space that stays short holds it again. Idle build directories are still removed
  first, and only those of Athena's own unlocked jobs. The rebuild is skipped only while the main branch has
  changed nothing outside `records/` since the job's base; otherwise the retry plans and produces again. A
  failed write probe at the verifier gate is held the same way, with 0 bytes free. `athena retry` still
  resumes jobs that earlier versions closed failed for this reason. Decision D146.

- The final CI job is named `fmt, clippy, tests` again (its id stays `ci`), the check name branch protection
  requires. Cause: the CI split gave the final job the display name `ci`, so no check named `fmt, clippy, tests`
  was reported and pull request #314 could not merge (HTTP 405, `Required status check "fmt, clippy, tests" is
  expected`). Fix: the display name only; the job id, `needs`, `if: always()` and steps are unchanged, and branch
  protection is not edited. `xtask/tests/ci_shards.rs` now fails unless exactly one job carries that name, it is
  the `ci` job, and it needs `gate`, `fmt`, `clippy` and `test`.
- `athena drain` works the order `athena plan` prints, and says what it passes over. Cause: the drain built its
  plan once, before the first job, and worked that frozen list, while `athena plan` builds it fresh on each run.
  A priority record added while a job ran, a job that ended, or a request queued after the start never reached
  the drain, so a request lowered with `athena priority` could still be dispatched ahead of urgent ones. Its
  skips (refused, held, in a loop) went only to the report's notes, and an item the run never reached got no
  line, so a log could leave out an item that `athena plan` listed first (observed 2026-10-30, where one
  group-1 request was never mentioned). Two more causes were weighed and cannot be told apart from the
  records alone, so they are named here: the drain approves in-limit proposals and adds them to its plan, which
  `athena plan` never does, so the drain can order jobs `athena plan` does not print; and a binary built before
  the dependency rules (a cited job id counted as a dependency) would hold a request that only cites a job id
  (found by reading the history, not reproduced). Fix: after each item (each group under `drain_concurrent`)
  the drain reads the queue again and builds the plan again through the same `Drain::prepare` and
  `Plan::build_with` that `athena plan` uses; `batches_for` only drops what this run has already tried and never
  reorders, so the drain has no ordering of its own. The jobs it approved, the readings it made and the items it
  refused are remembered across plans, so nothing is approved, read or paid for twice. New log line: when a
  planned item is not worked the drain prints one `plan       <id> passed over: <reason>` line, once per run:
  refused, held by a failed dependency, in a loop, not ready (needs accepting), held for disk or budget,
  skipped, over the budget or the job limit, or not reached because the run ended first (naming the path it
  shares with the last group when that is why it waited). `plan::shared_path` names that path by the rule the
  plan groups by.

### Added

- `athena focus "<text>"` records what to work on now, and `athena status` shows it. The command appends an
  `athena.focus/1` record (`records/focus/focus-<n>.json`: `n`, `at`, `text`, and `set_by`, the git user name),
  prints the text, and never rewrites an earlier record: the one with the highest `n` is the current focus.
  `athena focus` with no text prints the current focus, and `athena status` (and `status --json`) gains a
  `focus` line once one is set. A blank text, or a git user name that is unset or blank, is refused before
  anything is committed. The same job adds priority caps so that priority orders work again: `athena.toml`
  gains `[priority_caps]` (`urgent = 3`, `high = 10`, the defaults when the table is absent), declared in
  `crates/athena-data/src/config.rs`. `athena plan` and `athena drain` keep at most that many items urgent and
  high: the excess is demoted one tier (urgent to high, high to normal; an item demoted from urgent counts in
  the high tier and is not demoted again), in memory for that plan only, and each demotion shows as one
  `note        demoted ...` line. No request or priority record is rewritten, and an item whose priority a person
  set with `athena priority` is never demoted, even when such items alone exceed a cap; the other items keep the
  free slots in plan order. The table is left out of the reading digest, so existing readings stay valid.
  (`crates/athena-core/src/plan.rs`: `Plan::build_capped`.)
- The checks stage now uses GitHub's CI result for the candidate. For a repository whose origin is an https URL
  on github.com, `Athena::with_ci_source` (`crates/athena-core/src/run/mod.rs`) picks the CI source and its wait
  together: the push run of the `ci` workflow on the job's CI branch (`athena/ci/<job id>`), read once and then
  every 20 seconds up to the new `[budget] ci_wait_s` (1500 in `athena.toml`, default 1500 when absent, so 76
  reads at most; 0 is one read and no wait). A green run for the candidate SHA stands in for the checks, so the
  local checks are skipped and each recorded check note names the CI run. A red run fails the job and names the
  failing check, and the local checks do not run to hide it. A missing, cancelled, timed-out or unfinished run
  (after the bound), an unreachable service or a candidate that changes a workflow file runs the local checks
  as before. With no GitHub origin (none, a local path, another host, an ssh remote) or in a nested run the
  source is `NoCi`: one read, no wait, no call to `gh`. When the checks came from CI the verifier's input gets
  the `verify::reuse_statement` text for the candidate SHA (run address, SHA and each check's result), as a
  `ci-result` entry that is not a check and fails nothing; a job resumed after its checks passed takes its
  recorded checks and carries no reuse statement. Known cost: a failed push of the CI branch only warns, so the
  wait then runs to its bound before the local checks start; lower `ci_wait_s` to shorten it. Tests drive
  `Athena::go` with a fake `gh::Runner` and sleeper and a recording check executor, so none reaches the network
  or sleeps.
- A plan that calls an external service (GitHub API, CI run, deploy) must now name the state the call needs
  (for example, that a run has completed) and say how the plan checks or waits for it. Root cause: planning
  designed such calls without checking the state they need, and the critic still missed the gap after the last
  round (failure class 20261018-100239-xc20; introspections 20261018-100226-1mfq, 20261026-002830-390w and
  20261026-091638-kqx6). Fix in the prompts: `crates/athena-context/prompts/planner.md` states the rule and
  `crates/athena-context/prompts/critic.md` tells the critic to raise a major finding in round one when a plan
  omits it. The test `external_service_calls_need_a_named_state_and_a_wait` guards the wording; whether the
  agents follow it is prose-only guidance. To keep each frame under 500 estimated tokens, two redundant lines
  were cut (the planner's and critic's closing "structured output" lines, which the contract already states) and
  the snapshot sentences were shortened.
- Each job's candidate is pushed to the branch `athena/ci/<job id>` on `origin` as soon as it is admitted, and
  the branch is deleted when the job closes, whatever the outcome (landed, rejected or failed). The push goes
  through `gh::Remote`, apart from the early pull request's own push to the job's work branch.
  `.github/workflows/ci.yml` now also runs on pushes to `athena/ci/**` (the job named `fmt, clippy, tests` keeps
  its name). A branch left by a killed run is replaced, pinned to the head found, and a failed push or delete
  is one warning line that does not change the job's outcome. With no GitHub origin (none, or not an https URL
  on github.com) nothing is pushed and one log line says the CI branch push is skipped. Nothing reads the CI
  result yet: this only starts the runs. `Remote` gains `delete_branch` (git `push --delete` on `GitRemote`;
  the default returns an error). The tests use recording fakes and never reach the network.
- The drain lands passed jobs through an ordered landing queue (first half of build job A6 in
  `docs/design/async-drain.md`). With `[parallel] max_concurrency` above 1, a worker joins the queue when its run
  passes and only the head takes the landing lock, so jobs land first in, first out in the order their runs
  passed, not the order they started. The head keeps its place through the landing retry (both land calls) and
  every exit gives the place up, a panic included. A worker held back says `drain      <job> waits in the
  landing queue`. It does not rebase: landing itself is unchanged, a landing that fails behaves as before, and
  with one job at a time the drain is unchanged. The rebase before landing is a separate, later change.
- The core of the rebase before landing (second half of build job A6, core part, in
  `crates/athena-core/src/gh/landing.rs`; `Rebase`, `plan_rebase` and `rebase_job_branch` are re-exported from
  `crates/athena-core/src/gh/mod.rs`). `plan_rebase` replays the landing commits stacked on the local branch, one
  at a time, onto origin's main; `rebase_job_branch` fetches main, finds the job's landing commit, takes the
  repository lock and moves the local branch to the result. It never pushes. The result is `Current` (main is
  already in the landing commit), `Moved`, `Conflict` (the job's own landing commit conflicts, so the job is held
  back: nothing lands, nothing moves, no retry, no stop) or `Unchecked` (the fetch failed, the work branch was
  already published at another head, or no landing commit was found). An earlier commit of the stack that
  conflicts is kept as records only: its `records/` paths stay and its code paths are dropped, so no job's
  records leave the branch, and the kept commit carries an `Athena-Records-Only:` line that keeps it from being
  found as that job's landing commit. Earlier unlanded commits that replay cleanly still ride along in the next
  job's pull request, as they do today, and the re-check rule of `docs/design/async-drain.md` section 6 does not
  cover stacked content. A rebased result may differ from the verified content; the re-check is build job 7. The
  drain does not call this yet: `Steps::rebase`, `Athena::rebase_for_landing` and the drain test of a held-back
  head are a follow-up request.

- CI runs fmt, clippy and the tests as parallel jobs, the tests in a matrix of 6 shards, and a final job (id `ci`,
  named `fmt, clippy, tests`) says whether a commit is green. The earlier single job of that name ran everything
  in sequence on one runner
  (about 16 minutes on a cold cache, D125, the earlier measurement). Now `.github/workflows/ci.yml` has: `gate`
  (fingerprint, lookup of an earlier pass and the decision, D121, run once); `fmt`, `clippy` and `test` (needing
  `gate`, skipped when it reused a pass; each with its own target cache key `target-fmt-`, `target-clippy-` and
  `target-test-`; the toolchain and registry keys and the default-branch-only saves are unchanged); `pass`
  (needs all three with the default success condition, so it alone writes and saves the D121 marker and a failed
  shard leaves none); and `ci` (displayed as `fmt, clippy, tests`; needs all of them, `if: always()`, fails
  unless each succeeded, or was skipped because the gate reused a pass). Every job has `timeout-minutes` (ceilings, not measurements). New:
  `cargo run -p xtask -- test-shard <k> <n>` (0-based, `k < n`) runs one of `n` slices of the workspace's test
  targets (each lib, bin and integration-test file, plus one doctest run per library, sorted and dealt out by
  index modulo `n`); `--dry-run` only lists them, for example `cargo run -p xtask -- test-shard 0 6 --dry-run`.
  The `n` shards together run what `cargo test --workspace` runs. The test `xtask/tests/ci_shards.rs` reads
  ci.yml, runs each listed shard with `--dry-run`, and fails unless the shards cover every workspace test target
  exactly once; its oracle comes from `cargo metadata` and is cross-checked against the source files on disk.
  Branch protection needs no change: the final job reports the check named `fmt, clippy, tests`. The
  run time of the new layout is not measured here; the throughput review measures it later. Known effects, for
  that review: (1) `EARLY_RUN_JOB` in `athena-core` names `fmt, clippy, tests`, which the final job carries
  again, so the name mismatch is resolved; what remains is that the final job can finish before the marker is
  saved by `pass`, so a landing run can still miss the cached pass; (2) the six test
  shards share one target cache key and only shard 0 saves it on the default branch, so the saved entry holds
  shard 0's build and the other shards compile some packages cold; the new keys also start cold; (3) each unit
  is a separate `cargo test -p <package>` run, so features may resolve differently from one `--workspace` run.
  The D121 policy tests in `xtask/tests/policy.rs` now read the `gate` and `pass` jobs.
- A required test seam on the demonstration of a behavior criterion, and a planning refusal without it. Root cause
  of the repeated plan failure (jobs 20261018-095726-r3bn, 20261018-113512-gvcs and 20261024-115052-bzw6 stopped at
  planning round 3): a plan demonstration carried no field for the test seam, so the planning flow never required
  naming it, and Athena's own plan check had nothing to test; only the critic, in prose, could notice a seam that
  did not exist. `DemonstrationOutput` and the stored `Demonstration` gain `seam`: the production entry point the
  demonstration calls, the fake or fixture and how it is injected, and either `exists` or the plan step that adds
  it. `admission::plan_findings` gives a major finding, naming the criterion, for a behavior criterion whose seam is
  missing or blank, so the plan goes back to the planner with no critic call (the two mechanical passes). The
  critic, producer and verifier briefs print it as `Test seam:` under each demonstration; the critic still checks
  that the seam exists, which Athena does not. A plan record without `seam` still parses and is written back
  unchanged. More plans are refused by design: those whose behavior criteria name no seam.
- Per-job worktree start and its disk bound (async drain build job 4, `docs/design/async-drain.md` sections 5 and 12
  and decision D145). Each job's producer runs in its own worktree (`jobs/<id>/work`) with its own build directory
  (`jobs/<id>/target/produce`, its `CARGO_TARGET_DIR`). The new `JobWorktree` guard clears both when the producer
  starts, so a killed run's leftover is never seen, and removes both when the run ends by any path (a verdict, a stop
  or an error), where before an error left them behind. The worktree is the producer's isolated one-commit snapshot
  repository, not a linked `git worktree`: a linked one shares the user's history and `records/` with the producer.
  With `[drain.pipeline] max_in_flight` above 1, a start now waits when the disk fits fewer jobs than that. The bound
  is `floor((free - reserve_disk_gb - max_check_slots x T) / (T + S))` (`disk::in_flight_limit`), where `free` counts
  the bytes the other jobs' worktrees and build directories already use as free. T and S are `target_bytes` and
  `source_bytes` of the latest `athena.build-measurement/1` record, which `athena measure-build` writes; with no
  record the design's estimates, 6 GB and 0.2 GB, are used and the hold line says so. A wait is the existing disk
  hold: the job stays queued, `go` returns `LowDisk`, and a later drain starts the same job. With `max_in_flight = 1`
  (the default) nothing changes, and a job is never held while no other job is in flight, since waiting would free
  nothing. The check is a gate, not a lock: two jobs that start at the same instant can both pass.
- The drain's in-flight table (async drain build job 3, `docs/design/async-drain.md` sections 7 and 12 and decision
  D145). The real steps keep a local file, `in-flight.json` in the state directory, with a row of job id, stage and
  worktree for each job being worked. The run reports the stage itself: the new `Athena::go_with_stages` tells a
  `StageSink` when it enters the producer (again on every send-back after a failed self-check), the checks, the
  verifier and the landing, so no output text is matched (`Athena::go` passes a sink that ignores them). A
  rejected job's row waits for its retry, which moves it to the new job, and the retry's producer sets it to
  producer again. The worktree is the producer's live work tree, the new `StateDir::work_dir`
  (`jobs/<id>/work`), which the producer's snapshot also uses, and not the kept work of a timed out job. The row
  is removed when the item's work ends and after a landing. A drain reads the file at its start and notes
  leftover rows in its report without acting on them; a missing file is empty, and a file that cannot be read is
  moved to `in-flight.json.corrupt` and noted. A failed write is a warning line, not a job failure. The new
  `Steps::in_flight` and `Steps::item_over` have defaults that do nothing, so with `max_in_flight = 1` the drain
  behaves as before.
- `athena status` prints a `trend` line (requirement OLY-9-10, mechanism `crates/athena-core/src/class_trend.rs`):
  for each class of work with at least four landed jobs, the median minutes per landed job in the older half
  against the newer half, the classes improving, and, for a class that got worse, the earlier landed job after
  which it rose. The line is absent until a class has enough landed jobs.
- Path-scoped re-check after a rebase in the drain (async drain build job 7, `docs/design/async-drain.md` section 6
  and decision D145). Under the landing lock, before a verified job lands, the drain now asks the new
  `Steps::rebase` what rebasing the job onto the latest main moved. It runs the checks again
  (`Steps::rerun_checks`) only when a path the rebase touched overlaps a path the candidate changed (by the plan's
  rule: a path equals another or lies inside it; `CHANGELOG.md`, `docs/decisions.md` and `README.md` are ignored)
  or is a `Cargo.toml` or `Cargo.lock` at any depth; any other rebase lands with no checks run again. The
  re-check's cap is held against the budget first, and a cap that does not fit ends the run as budget spent
  with no failure counted. A re-check that fails stays owed on the landing retry, so a candidate never lands on
  failed checks; failing it twice ends like any landing that fails twice. The drain counts every rebase that
  moved a branch and every one that needed a re-check, and its summary prints the share as a number, for example
  `rebases: 1 of 2 needed a re-check (measured by candidate paths and any Cargo.toml or Cargo.lock)`; the count is
  kept for the run only and no record is written. The new `Steps` methods have defaults (no rebase, checks pass,
  cap 0), so with `max_in_flight = 1` the drain behaves as before. The real steps keep those defaults, because
  the drain wiring of the landing rebase (`Steps::rebase`, `Athena::rebase_for_landing`, conflict handling)
  does not exist yet, so the share is not measured in a live drain until that wiring lands; the rule and the
  share are shown by tests with scripted steps.
- Read-ahead and the stale-reading re-check in the drain (async drain build job 5, `docs/design/async-drain.md`
  section 4 and decision D145). When more than one job runs at once, `drain_concurrent` now also reads, and for a
  hard job plans, up to `read_ahead` items ahead of the running batch, on one extra thread. An item is read ahead
  only when the paths its plan says it touches are disjoint from every unfinished job of the running batch, by
  the rule the plan groups by (a path equals another or lies inside it; `CHANGELOG.md`, `docs/decisions.md` and
  `README.md` are ignored; unknown paths count as a clash). Reads and plans made ahead hold their caps against the
  budget, start only when a read and a run both fit and the job limit has room, and are run as they are, never
  read a second time. When a job starts, the paths landed since its reading began are compared with the paths
  the reading touches; on a hit the drain notes the reading as stale and asks the new `Steps::recheck`, and
  `Steps::reread` makes a fresh reading if it no longer holds. A reading no landing touched is used as it is.
  The new `Steps` methods (`read_ahead`, `plan_cap`, `plan_ahead`, `recheck`, `reread`) have defaults that turn it
  off, and the real steps keep them, so nothing reads ahead in production until the pipeline settings are wired in
  (build job 10). With `max_in_flight = 1` (a bound of 1, or `athena drain`) the drain is unchanged: no thread is
  added and nothing is read ahead.
- `[drain.pipeline]` config table (async drain build job 2, `docs/design/async-drain.md` sections 11 and 12) in
  `athena-data`: `max_in_flight`, `max_check_slots`, `read_ahead`, `reserve_disk_gb` and `max_conflict_returns`,
  defaulting to 1, 1, 1, 10 and 2 when the table or `[drain]` is absent. `max_in_flight` must be 1 to 8,
  `max_check_slots` 1 to 8, `read_ahead` and `max_conflict_returns` at least 1; unknown keys are refused. Nothing in
  the drain reads the values yet, so with `max_in_flight = 1` the drain behaves as today, and the table does not
  change a reading's config digest.
- `athena measure-build` (async drain build job A1, `docs/design/async-drain.md` section 12 and decision D145):
  builds the workspace cold in two separate git worktrees of HEAD with different target directories and commits an
  `athena.build-measurement/1` record under `records/build-measurements/`: T (bytes of one cold target directory),
  S (bytes of one worktree's tracked files), the wall time of each build, and the `sccache` hit and miss counts of
  each build, or that `sccache` is not installed. The worktrees and target directories are removed on every path,
  and a build failure or unreadable `sccache` counts write no record. The cargo and `sccache` work sits behind the
  `CargoBuilder` trait, so tests use a fake builder. The Hestia sweep (`athena hestia sweep`) runs the measurement
  when no record exists and again when `Cargo.lock` changes, and skips it when free disk is below `[disk]
  min_free_gb`; `athena status` prints the latest as a `build      measurement:` line, or says none exists yet.
  Nothing has been measured by this change: the figures come from the records the command writes. No
  `athena.toml` change; with `max_in_flight = 1` the drain behaves as today.
- D145 accepted, decided by the brain under Sri's delegation on 2026-10-29. `docs/decisions.md` also gains an
  "A1 measurements" entry (design section 12, job 1) that says the numbers come from `athena measure-build` records,
  none of which exists yet, gives T about 6 GB and S about 0.2 GB only as the design's estimates, and says the cause
  of D84's 0 hits was not found.
- `docs/spec.toml` now cites the whole of BRIEF.md, so the brief can be retired as the working copy of the
  requirements. A third layer adds 127 requirements: the opening goals (including "gets measurably faster, cheaper,
  and more correct"), who's who, settings, the operating model O1 to O5, the standards and boundaries, Part 1 items
  A1 to A13, the study items S1 to S7, the deliverables D1 to D3, the order and judging sections, the Olympus
  purpose and the opening of section 4, and every addendum dated before 2026-10-17 (among them 2026-10-12
  "Chunking and parallel work") or after 2026-10-24. The 2026-10-13 "Athena owns acceleration" addendum was already
  cited by `OLY-A-22`. Each new requirement has verbatim quotes and a mechanism, owner and measure; where nothing
  meets one the mechanism is `none`, and the Hestia sweep queues a request for it. Eight new open questions
  (`OQ-4` to `OQ-11`) record where Sri's words conflict, each quoting both sides and none resolving it.
- The spec test is stricter. `xtask/tests/spec.rs` now reads the whole brief and fails when any heading with text
  under it, or any dated addendum, is not the first source heading of a requirement (`coverage_gaps`); the title,
  part and group headings with no text are exempt and pinned by a test. The earlier cut at 2026-10-24 and the two
  pinned late headings are gone. New negative tests remove the requirements of one heading (A6, the 2026-10-12
  chunking addendum, a late addendum, the Goal) and assert that exactly that heading is reported. The floor of
  active requirements, in the spec test and in the Hestia test over the real spec, is raised to 264.
- Every active requirement in `docs/spec.toml` now says how it is met: a `mechanism` (the code path, role or check
  that meets it, or the literal `none`), an `owner` (the role responsible) and a `measure` (how it is shown,
  ending with `status: <label>` for the line of `athena status` that shows it, or `status: not shown` with the
  test that does). `xtask/tests/spec.rs` fails an active requirement that lacks any of the three; a superseded
  one is exempt. The existing requirements are filled from the code, with `none` where nothing meets one, and two
  requirements the spec lacked are added: `OLY-A-22` (Athena gets measurably faster and owns its acceleration,
  met by the throughput review in `hestia.rs`) and `OLY-A-23` (speed comes first), whose brief headings sit
  outside the range the spec test reads, so the test now keeps exactly those two headings citable.
- The Hestia sweep checks the spec (`Athena::spec_review`, run with the other review passes at every drain start
  and in each sweep). It queues one request, built by the shared steward request builder, for each active
  requirement whose mechanism is `none` or whose measure is blank or names a label `athena status` does not
  print. The request is urgent when the requirement is about speed (its measure is shown in the throughput or
  checks section), normal otherwise; an open request that holds the line `Spec requirement: <id>` stops a second
  one, and at most five are queued in one pass, speed first. `athena status` lists the same requirements in its
  next steps, each with its true reason (no mechanism, or a failing measure) and its owner.
- Throughput section in `athena status` and a throughput review (`docs/design/hestia.md` section 12). The section
  is computed from the job records: landed jobs per UTC day, median minutes per landed job over the newest 20 with
  a median per stage (reading, planning, producer, checks, verifier, landing and rebuild), idle time between jobs,
  and the minutes spent on jobs that did not land. The review runs from the drain-start and sweep review passes
  every 10 landings, or when the median minutes per landed job is more than 20% worse than at the previous
  review. A strong model is given the section and `docs/design` and names the biggest bottleneck, the
  architectural change that removes it and the minutes per landed job it expects to save. The top proposal is
  queued as one design request through the steward request builder (none while one is open), at a priority set by
  the expected minutes saved. The prediction is kept in a new record, `athena.throughput-review/1`, and a later
  review records the minutes measured after a change that cites the review beside the prediction.
- `docs/design/async-drain.md` and proposed decision D145: a design for several jobs in flight with read-ahead,
  early producer start in a per-job worktree bounded by disk, one ordered landing queue, background CI and
  self-rebuild waits, and ordered records commits. It states that the build cache is off (D84), computes the disk
  budget and a per-landed-job time target without it, and lists ten build jobs, the first of which measures cache
  hits across worktrees. Design only; no code or config changes.
- `docs/spec.toml` second layer (decision 3C, D144): sourced requirements for BRIEF.md "Project Olympus" sections 7
  to 10, the governing philosophy and the addenda of 2026-10-17 to 2026-10-24, plus three open questions that
  record conflicting words of the owner. `xtask/tests/spec.rs` reads through those addenda, stops before
  2026-10-25, requires coverage of each part, and has negative cases for the new reach.

### Changed

- `[budget] job_usd` in `athena.toml` rose from 8.00 to 12.00. A hard job reads, plans and critiques before the
  producer runs, and a second reading or planning round left less than the planner, producer and verifier caps
  need (2026-10-30: $2.50 spent, $5.50 left, $5.75 needed), so the job stopped before any code was written. The
  per-stage caps are unchanged. A test now pins `job_usd` and checks that the caps summed over two reading and
  two planning rounds fit within it.
- Structure pass job R9: the test modules `critic_soundness_tests` and `produce_and_verify_order_tests` moved
  out of `run/mod.rs` into the new `run/tests.rs`, declared in `mod.rs` as `#[cfg(test)] mod tests;`. No
  behavior change. The test text is unchanged except the `use super::*;` line of each module, which is now
  `use super::super::*;` because the modules sit one level deeper. The `check_seam` test seam stays in
  `mod.rs`, because production code in `checks.rs` reads it. Callers keep their `run::` paths.

- Structure pass job R8 (split step 4): stages S8 to S10 (the verifier's inputs, the verifier run with its one
  rerun, and the redaction and assembly of the verification) and `verifier_snapshot` moved out of
  `run/mod.rs` into the new `run/verification.rs`. No behavior change. In detail:
  - What moved: the end of `check_and_verify`, from `let criteria = ...` to the closing `Ok(closing)`, became
    `Athena::verification_stage`; `verifier_snapshot` moved with its doc comment. The moved text is the same;
    the block was copied as it stood, apart from rustfmt wrapping. `produce_and_verify` body is not edited:
    it was already a driver of the stages in order (57 lines). It gains a doc comment that lists the
    stages in order, so the function with its doc is 67 lines.
    `check_and_verify` now ends with one call to `verification_stage`.
  - Visibility: `verification_stage`, `verifier_snapshot`, the new `Checked` struct and its fields are
    `pub(super)`. No `pub` item changed, so no re-export is needed. `mod.rs` adds `mod verification;` and
    `use verification::Checked;`.
  - New carrier: `Checked` holds what the checks stage hands over: `vsnap`, `prepared`,
    `tool_config_from_base`, `check_runs`, `cleanup`, `replay_record`, `verify_dir`, `capability_env`.
    `closing` goes in by value and comes back in the `Result`.
  - Locals read again inside the stage with the same text: `id`, `jc`, `p`, `c`, `f`, `seq`, `report_gaps`
    and `left_criteria` (from `ctx` and `built`), and `usable_baseline` (a three-line statement that
    `check_and_verify` also keeps for its own use). `check_and_verify` dropped the bindings only the moved
    text used (`f`, `seq`, `report_gaps`, `left_criteria`) and the `mut` on `vsnap`.
  - Early returns: one, the disk gate before the verifier (`return Ok(closing)`, old line 1446 of `mod.rs`,
    now line 143 of `verification.rs`). The caller returns the stage's result unchanged, so no `Flow::Stop`
    pairing is needed. The final `Ok(closing)` is the stage's tail.
  - Caller check, `verifier_snapshot` (Grep over `crates/`): 2 files before (`run/mod.rs` and the unrelated
    test helper of that name in `athena-git/src/snapshot.rs`), 3 after (those two and `run/verification.rs`).
    Its callers are `check_and_verify` (now through the stage) and the rerun inside the stage; both resolve
    unchanged.
  - Caller check, `produce_and_verify` and `check_and_verify`: 1 file before (`run/mod.rs`), 1 after, since
    neither moved. `verification_stage` and `Checked` are new names: 2 files (`run/mod.rs` and
    `run/verification.rs`); the word `Checked` also appears in an unrelated line of `scope_guard.rs`.
  - Tests: no test file or test module changed. The `run::` test list is the same 27 names before and after
    (`cargo test -p athena-core --lib -- --list run::`). `main.rs`, `drain.rs`, `producer.rs`, `checks.rs` and
    the R7 entry below are unchanged.
- Structure pass job R7 (split step 3): `SnapExec` (the struct and its `Exec` impl), `take_baseline` and
  `baseline_checks` moved from `run/mod.rs` into the new `run/checks.rs` (stages S6 and S7). No behavior
  changed: the bodies are the same text. Altered beyond a name: `SnapExec` and its fields, and `take_baseline`,
  are now `pub(super)` so `run/mod.rs` and `run/producer.rs` can reach them, and `take_baseline`'s signature is
  wrapped over several lines by rustfmt. Early returns: `take_baseline` has one `return baseline` (the nested-run
  case, old line 1142, new line 68 of `checks.rs`); it returns a value from the moved method itself, not from
  `produce_and_verify`, so it has no `Flow::Stop` pairing, and the moved text has no other early return except
  the unchanged `?` uses. Caller check (Grep over all `*.rs`): `take_baseline` is called once, at
  `run/producer.rs` line 53, as `self.take_baseline(...)`, which resolves unchanged; `baseline_checks` is called
  only by `take_baseline`; `SnapExec` is constructed once, in `run/mod.rs` (the routed-check step of
  `produce_and_verify`), through a new `use checks::SnapExec;`. The `check_seam` test module stays in
  `run/mod.rs` so test paths are unchanged, and `SnapExec::exec` reads it through `use super::*`. No item that
  was public or used elsewhere moved, so no re-export is needed and `main.rs` and `drain.rs` are untouched. Test
  code is unchanged.
- Structure pass job R6 (split step 2): the candidate build (stage S4, from the snapshot's change list through
  the idle-producer failure) and admission (stage S5, blob copy, temporary index, candidate commit, `admit`,
  and the refusal on violations) of `produce_and_verify` moved from `run/mod.rs` into the new
  `run/candidate.rs` as one method, `candidate_stage`. No behavior change: the statements are the same text,
  and the idle-producer and "admission refused the change:" messages, and the take-and-restore of
  `changed_paths` around `failure`, are unchanged. Altered beyond a name: the two early `return Ok(closing)`
  became `return Ok(Flow::Stop)` (the driver returns `Ok(closing)` on Stop), `closing` is passed as
  `&mut Closing`, the report, gaps, kept-in text and snapshot are parameters, and the method returns the
  candidate commit and fingerprint (`Admitted`); the driver's now unused `jc` binding was removed and the
  `remove_tree(&work)` line stays in the driver. Caller check (Grep over all `*.rs`): `candidate_stage` and
  `Admitted` are new, `pub(super)`, and used only in `run/mod.rs`; no item that was public or used elsewhere
  moved, so no re-export is needed and `main.rs` and `drain.rs` are untouched. Test code is unchanged.
- The throughput section of `athena status` now measures landing and rebuild from the verifier's end to the
  landing record (`landings/`, matched to the job by its job-landing commit), or to the landing outcome if that
  is later. The outcome is set right after verification, so it alone gave about 0.1 minute and hid the CI wait,
  push and merge. `Records` now loads the landing records. A job with no landing record ends at its outcome,
  and the printed basis says so. "Did not land" and idle time use time spent (invocation wall times, measured
  check durations, and for landed jobs the wait for the landing record), not the days a job stayed open: a job
  run for 20 minutes and closed days later counts 20 minutes, and idle time is the gap between merged busy
  intervals. Each figure prints its basis under it; check durations are placed in idle time by estimate (they
  end when the verifier starts).
- Findings from Athena's own plan rules (`plan_findings`, no critic call) now go back to the planner for an
  immediate revision that does not use a planning round and calls no critic, at most twice per round
  (`MAX_MECHANICAL_PASSES`). Only critic reviews count toward `max_rounds`, and the critic's first review is
  round 1. Before, each such finding ended a round: on 2026-10-28 a hard job spent round 1 on a missing
  `fails_without` and round 2 on a grouped command line, so the critic judged the design once, in round 3, and
  its two real findings stopped the job at the cap. A plan that still breaks a rule after two revisions stops
  planning with that finding. Plans and critiques are filed only for critic-reviewed plans and for that final
  stop, so `critique-N` of an accepted job is always the critic's; the mechanical attempts remain as planner
  invocation records.
- Admission (`athena ask`, including `--later`) scans only the request's own text for boundary words, not the
  files the request names. It used to read each named file too, so any request that named `BRIEF.md` was refused:
  the owner's brief is the owner's own words and legitimately uses boundary words (a request to map its
  requirements was refused on 2026-10-29 for words on lines it did not contain). A named file is still scanned
  when a candidate changes it, as before. This supersedes the earlier entry that added the named-file scan; no
  new refusal rule is added, and the word lists are unchanged.
- A check killed at its deadline no longer rejects the job (job 20261026-232434-6wfq was rejected because the
  test check ran past the 900 s limit on a loaded machine). Three parts:
  - `check_timeout_s` in `athena.toml` is 1800 (was 900). The schema and validation in `config.rs` are unchanged.
  - A job whose only new failures are checks killed at the deadline closes as an environment stop, reason
    `environment: check timed out: <check> ran <N>s of <M>s limit; ...`, before the verifier runs, and
    `athena retry` resumes it. A check that fails with its own exit code, or one that fails for real beside a
    timed-out one, is still rejected. A failure that already failed on the base commit does not count either
    way, as in the verdict. `checks::deadline_note`, `checks::timed_out` and `checks::held_for_timeout` decide
    it, and `disk::check_timeout_reason` and `disk::is_environment_reason` name it. A held job writes no check
    record, so the duration is in the closing reason only.
  - `athena status` prints one `checks     test:` line with the median and the slowest `test` check duration
    over the newest 20 jobs that ran one, against the limit, and adds "over 80% of the limit" when the
    slowest is above 80% of it. Checks that did not run (measured as `not run`) are left out. The same
    numbers are in `athena status --json` as `check_durations`.
- Structure pass R5: the baseline, the producer snapshot and the producer loop with its send-back (stages S1
  to S3 of `produce_and_verify`) moved from `run/mod.rs` to the new `run/producer.rs` as three stage methods
  (`baseline_stage`, `producer_snapshot`, `producer_loop`), which `produce_and_verify` calls in that order.
  No behavior change. Bodies are the old text; the only differences are listed here.
  - New types in `producer.rs`: `Flow<T>` (`Go(T)` or `Stop`) and `Reported`, plus `ProducerWork`, which
    carries the S2 values to S3. The design doc names the stop value `Flow::Stop`, the same as the code.
  - Changed lines, each with its reason: `job_dir` is passed as `&Path`, so `&job_dir` became `job_dir` in
    the `take_baseline` call; `&mut closing` became `closing` in the `keep_timed_out_work` call, because
    `closing` is now a `&mut Closing` parameter and clippy rejects the extra borrow; `let mut seq` became a
    `mut seq` parameter of `producer_loop`; `let p`, `let jc` and `let id` are declared again where a stage
    uses them; the grant, composed brief, environment and model are bound from `ProducerWork`; `snapshot`
    and `work` are returned in `Reported` because the later stages read them.
  - Early returns, old line in the base `run/mod.rs` to new line: the producer could not run, 1223 to
    `producer.rs:188`; timed out, 1236 to `producer.rs:201`; did not complete, 1246 to `producer.rs:211`;
    returned no valid report, 1256 to `producer.rs:221`. Each is now `return Ok(Flow::Stop)`, and the driver
    returns `closing` on it (`run/mod.rs:1141`). The S4 idle-producer `return Ok(closing)` (1364 before, 1178
    now) is unchanged. The `baseline   ` ui line (1135 before) is at `producer.rs:60`; the
    `producer   sent back:` line (1326 before) is at `producer.rs:291`.
  - Locals that crossed the S1-S3 seam and what carries them now: `seq` goes into `producer_loop` by value
    and comes back in `Reported.seq` (it was `let mut seq` in the driver; the baseline reads a copy);
    `closing` is `&mut Closing` in `baseline_stage` and `producer_loop`; `report`, `report_gaps`,
    `report_kept_in` and `left_criteria` are `Reported` fields, destructured in the driver under the same
    names; `snapshot` and `work` are `Reported` fields and `ProducerWork` fields; `grant`, `composed`,
    `capability_env` and `model` are `ProducerWork` fields. `attempt_brief`, `send_backs` and `planned` live
    only inside the loop and moved with it.
  - Whole-word searches over `crates/`, counting files that name each, excluding the new `run/producer.rs`
    (which holds the moved text and is the only file added). "Before" is the base tree; "after" is this tree
    without `producer.rs`, so the counts are equal.
    - `report_kept_in`: 1 before, 1 after (`run/mod.rs`); `producer.rs` also names it, as a `Reported` field.
    - `report_gaps`: 2 before, 2 after (`run/mod.rs`, `state.rs`).
    - `left_criteria`: 2 before, 2 after (`run/mod.rs`, `state.rs`).
    - `capability_env`: 5 before, 5 after (`run/mod.rs`, `reading.rs`, `introspect.rs`, `athena-cli/tests/live.rs`,
      `athena-agent/src/env.rs`).
    - `take_baseline`, `keep_timed_out_work`, `PRODUCER_SEND_BACKS`, `planned_paths`,
      `unchanged_planned_files` together: 7 before, 7 after (`run/mod.rs`, `run_pin_tests.rs`,
      `run/send_back.rs`, `outputs.rs`, `briefs.rs`, the CLI test helper, `fake.rs`).
    - New names `Flow`, `ProducerWork` and `Reported`: 0 files before; after, only `producer.rs` and the
      `run/mod.rs` driver that uses them.
    No name is lost from any file outside `producer.rs`.
  - No test line changed. The test run is recorded in the job report.
- Structure pass R4: the Close and land row (`close_dispatched`, `land_or_block`, `retry_landing`,
  `closing_subject`, `landing_body`, `build_text`, `provenance_word`, `branch_suffix`) moved from
  `run/mod.rs` to `run/close.rs`, text unchanged; `closing_subject` and `build_text` are re-exported from
  `run/mod.rs`, so `crate::run` paths are unchanged. No behavior change. Callers found by search over
  `crates/` and `xtask/`: `close_dispatched` is called four times from `dispatch` in `run/mod.rs` and
  calls `land_or_block`, `landing_body` and `closing_subject`; `land_or_block` only from
  `close_dispatched`; `retry_landing` only from `go_job` in `run/mod.rs` (`main.rs` does not name it, and
  `crates/athena-cli/tests/trailer_stop.rs` reaches it through the CLI); `closing_subject` from
  `crates/athena-core/src/manage.rs` as `crate::run::closing_subject`, and inside `close.rs`;
  `landing_body`, `provenance_word` and `branch_suffix` only inside `close.rs`; `build_text` has no caller
  outside its definition. `gh::land_pr` is not called from the moved row: it is reached through
  `Athena::land_pr` in `gh/landing.rs` and in `run_pin_tests.rs`, neither edited. `cost_text` stays in
  `run/mod.rs` because producer, verifier and planning code use it. Moved methods are `pub(super)` only
  where `run/mod.rs` calls them.
- Structure pass R3: the planning code (`stop_planning`, `plan_round`, `planning_round`, `end_round`,
  `RoundEnd`, `findings_line`, `plan_record`, `redacted`, `planning_grant` and its `planning_grant_tests`)
  moved from `run/mod.rs` to `run/planning.rs`, and the pin and reread code (`pin_repo`, `study_pin`,
  `reread_after_configuration_change`) to `run/pin.rs`. No caller outside `run/` named these items, so no
  re-export was needed. No behavior change.
- Structure pass R2: the send-back code (`unmet_criteria`, `left_to_athena`, `send_back_text` and their
  helpers) and its `left_to_athena_tests` moved from `run/mod.rs` to `run/send_back.rs`, re-exported so
  `crate::run` paths are unchanged. No behavior change.

### Fixed

- One budget reserve now covers the whole path of a job, checked before the money is spent. Root cause: the budget
  was checked only per invocation, after reading and planning had already spent, and the reserve it used left out
  the critic and every later planning round, so a job could start with a budget that could not pay for the planning
  rounds it was allowed (jobs 20261028-082151-67fa, 20261030-033434-3v30 and 20261030-151818-2c8g). The new
  `reading::budget_reserve` is the only place that adds the caps, all read from athena.toml: the reader, plus
  `max_rounds` times the planner and critic caps when `[job_plan]` is enabled, plus the producer and the verifier
  (10.00 with the shipped caps). `Athena::preflight` applies it at admission (`ask`, a queued job's read, and a
  read made again with its earlier spend), in `retry` (judged on the new job's own spend, which starts at 0), at
  dispatch before anything is committed (with the planning terms only for a job that will be planned), before each
  planner call and each critic call (counting only the rounds still to run), and after planning. A shortfall is a
  typed `BudgetShort` error that names the shortfall, the reserve and the `[budget] job_usd` line in athena.toml.
  The drain holds such an item: one `item <id> is left queued: ...` note, outcome `budget short`, not a failure, and
  the next item that has the budget still runs. The higher refusal at admission is intended: the shipped
  `job_usd = 12.00` covers the 10.00 reserve, and a job with less is refused before the reader runs. Four existing
  tests got budget or cap numbers only so they still sit near the new reserve (`a_job_over_budget_is_refused_before_its_next_invocation`,
  the cap-between planning test, the budget-runs-out-before-the-rerun test, and a planning test now using 4 rounds
  instead of 5); `drain::Read` gained a `held` field, so two test literals in `tests/drain.rs` set it to false.
- The reader's error is now kept and shown when it gives no usable reading. The commit titled "Read a request (the
  reader failed)" (and the one after a correction) used to drop the error text that `Proposal.reader_error`
  carried; its body now says "The reader gave no usable reading:" and the error, redacted, on one line and cut
  to 1000 characters. `athena drain` prints the same error on its line for the item (`not read: <error>`). A
  queued job whose reader gave no reading used to fail its second attempt too, because `athena go` on such a job
  only printed a hint, so two such results set the "repeated failure" stop and ended the run. A job with no reading
  is now read once more (`athena go` reads it, as it does a queued job, in a commit titled "Read a request again");
  if that read gives none too, the drain skips the item with a note giving the reason and goes on to the next one.
  The skip does not set the "repeated failure" stop; a job that failed after it was read is counted as before.
- Only a job id on a "Depends on" line, and the retry link of a "try again on <job>" request, are now
  dependencies in `athena plan`; a job id cited anywhere else in a request no longer holds the item.
  `reading::plan_entry` took every full job id quoted in the request text as a dependency, so since rejected
  and failed dependencies hold their dependents, any request that cited a failed or rejected job as evidence
  was held for good (29 items, among them urgent fixes and the steward's root-cause requests, which cite the
  failing job by design). `reading::dependency_ids_in` now reads the ids on lines that start with "Depends on"
  (any case, after an optional `>`, list marker or number) plus the retry link; `after <job>`, follow-up
  phrases and other mentions are references the reader still sees but that never hold the item. The held
  reason and the retry rule are unchanged. A request that needs ordering must say `Depends on <job>`.
- A dependency on a rejected or failed job with no landed retry now holds the dependent item. `athena plan`
  and drain treated every dependency outside the open items as met, so a rejected job and a landed one looked
  alike: on 2026-10-30 job 20261029-142858-5c0p, which names 20261029-142853-x4nr (rejected twice, re-asked as
  20261030-013143-as0j), was ordered before its dependency existed. A dependency is now met when the named job
  landed, or when a landed job is linked to it as its retry ("try again on <job>", also through a chain of
  retries). Otherwise (rejected, failed, timed out or stale) the item, and every item that depends on it, is
  left out of the order and listed under the held-back items with a `held` line that names the dependency. The
  retry itself is not held by the job it retries. The rule is `Plan::build_with`, given the jobs' end states
  (`reading::job_history`); `Plan::build` with no history is unchanged. Dropped, declined, abandoned and
  unknown ids still count as met.
- Athena's own writers no longer write words that its admission scan rejects. On 2026-10-29 a steward
  proposal described a recurring duty with a boundary word for the person running Athena, and approving it
  failed at admission, so the proposal could never be worked. The root cause was that each writer copied
  model, record or file text into a request or record without checking it against the scan. One shared check,
  `plain_boundary_text` in `athena-context` (built on the scan's own word lists, and scanning its result
  again), now rewrites each such word to plain wording ("the person running Athena" for the first word in the
  list) and each machine path to `[local path]`. The steward's requests and work item titles, Hestia's error
  review and root-cause requests, the introspection writer's record fields and new classes, and the request
  that `athena approve-work` builds from a proposal all call it before anything is written. A key or file
  path that holds such a word cannot be reworded and is refused with the word named. Tests feed each writer
  a source with a boundary word and check the written text against the scan, and approve-work succeeds on
  such a proposal.
- The firstmate study page was rated 3 of 5 by a newcomer for four gaps: a missing finding id, an early
  study-id paragraph, no short definition of firstmate before its terms, and no install command in Next
  steps. The base already renders all four fixes (consecutive finding ids f1 to f3, the study id under
  "About this page" after the claims, a cited one-sentence definition before "Words used first", and the
  README install command and example request in Next steps), so the study data is unchanged. This change adds
  a test in `xtask/src/site.rs` that fails if the finding ids on the page stop being consecutive, and a note
  in `docs/design/explainer-site.md`.

- The reader's carry-over of an earlier job now includes what the job did. Root cause: `carry` in
  `crates/athena-core/src/reading.rs` and `prior_result_section` in `crates/athena-context/src/briefs.rs`
  copied a retried or followed-up job's request, findings, reading scope and end state, but left out the files
  its candidate changed, the producer's own account of its approach and the measured check results, which the
  job's candidate and verification records already held. `check_prior_result_and_scope` only tested that the
  reading named the job id and gave some deliverable and out-of-scope item, so a retry could name the job and
  still keep or drop its work without saying so. Fix, in all three places: `EarlierAttempt` gains
  `changed_files` (at most 30 as `status path`, with `changed_files_omitted` counting the rest and any path
  that redaction altered), `approach` (the producer's report summary, redacted, about 800 characters) and
  `checks` (one `name: passed|failed (exit code, tests)` line each, no output text); the brief section prints
  them for the retried and the referenced jobs, with a "none recorded for it" line when there is nothing; and
  the check now requires each carried file to be a deliverable (or under a directory deliverable) or to be
  named in an out_of_scope item, as its own path or a directory above it, matched as a whole path token. Prose
  such as a code survey does not count. The fake reader names the earlier job's files in its out_of_scope item,
  so nested retries pass. No record, schema or data file is added, and no prompt file or configuration
  changes. Job 20261027-054209-z7sj, which tried this fix, was dispatched and never verified, with no
  findings recorded; this retry starts from the base commit. This change refuses more readings, and the higher
  refusal rate is intended: expected 5% of newly refused readings, a declared expectation and not a
  measurement, because only retries whose earlier job has a recorded candidate that changed files are
  affected. The replay of accepted readings passes no earlier attempts to the checks, so it cannot observe
  this check.

### Added

- A check of every reading's text against the boundary words, and of its deliverables against the repository's
  files. Root cause: a reading was checked only for the previous result and change scope, the evidence each
  criterion rests on, the code survey and the governance files. Nothing compared its text with the boundary
  word list or its deliverables with the files at the base commit, so a reading that held a banned word, asked
  to modify or delete a file that does not exist, or asked to create a file that already exists was accepted,
  and the fault showed only later in the producer's run or at verification. Fix: `check_boundary_and_repo_files`
  in athena-core, called last from `check_reading_acceptance`, in code and not in a prompt. It scans the title,
  summary, reasons, question, assumptions, out-of-scope items, criteria and default notes, and each
  deliverable path, with the same boundary scan the producer is told to run, and it names the field and the
  word. With the file list at the base commit it also refuses a `modify` or `delete` of a path that is neither
  a file nor a directory with files under it, and a `create` of a path that is already a file. A `modify` of
  `CHANGELOG.md` is allowed when the file is absent, because Athena adds that deliverable itself. The refusal
  goes back to the reader once, as the other refusals do, and no model call is added. `athena check-reading`
  replays a stored reading with no repository, so it checks the words and skips the paths. This change
  refuses more readings, and the higher refusal rate is intended: an estimated 5% of readings are newly
  refused (not measured).
- A reading size gate. Root cause: reading validation never compared a reading's scope with the producer and
  verifier deadlines, so a source with many items produced a reading that no single run could finish. Fix:
  `check_reading_size` in athena-core, called from `build_reading` after the forecast is validated, refuses a
  reading that names a capability when its own `wall_time_s.p50` is greater than `budget.producer_timeout_s`
  or `budget.verifier_timeout_s` (equal is allowed; a decline is not gated). The refusal goes back to the
  reader once, and says to pick one deliverable and name the rest as follow-up requests in `out_of_scope`.
  This change refuses more readings, and the higher refusal rate is intended: an estimated 3% of readings
  (not measured), only those forecasting a median wall time beyond a configured timeout. No config key is
  added and no timeout changes.
- A code survey requirement in reading acceptance. Root cause: the reading stage designed storage, override
  and test seams from a general idea of the feature, without surveying what the records validation accepts or
  where resolution and probing happen in the code (jobs 20261028-055601-hg0n and 20261028-082151-67fa;
  introspections 20261028-055651-dhh0 and 20261028-082240-77as). Fix: `check_code_survey` in athena-core,
  called from `check_reading_acceptance`, refuses a reading of class `code` or `tests` that has a behavior
  criterion and no assumption that starts `Code survey:` and names a `crates/` path. When the reading also
  creates a record or data file under `crates/` (or changes a `records.rs`), the survey must name
  `check_record_file`, `AnyRecord` or a round-trip test; the word allow-list alone does not count. The reader
  brief gains a rule line and `CODE_SURVEY_GUIDE`: write the survey before behavior criteria (entry point and
  order of resolution and probing, the records validation allow-list, how to measure the property directly),
  and write an intended-refusal criterion when a request adds or tightens a refusal rule. This change refuses
  more readings, and the higher refusal rate is intended, so the replay of accepted readings does not hold it.
- One soundness question in the critic's brief and in every change-verification brief (a study's verifier brief
  is unchanged). It asks whether a careful senior engineer would reject the approach as a crude heuristic, a
  special case that should be general, a guess where the code or data could be read, or a rule with obvious
  false positives, and it requires naming each such problem with the simpler or more correct alternative. It
  judges the approach, not style. The text is the code constant `SOUNDNESS_QUESTION`, rendered by both briefs,
  so the two cannot drift. A soundness finding is an ordinary finding: a blocker or major one makes the critic's
  verdict revise and fails the verifier's verdict even when every criterion is met; minor and nit ones change
  neither. Tests with fake critic and verifier outputs pin those verdicts; whether a model raises the finding
  stays its judgment.
- `athena check-reading --request <file> --reading <file>` applies this build's reading rules
  (`check_reading_acceptance`, as a first attempt) to a stored request and reading and prints `accept` or
  `refuse: <reason>`; the exit code is 0 or 2. It needs no repository and calls no model.
- A replay of accepted readings before every verification. After the checks pass, Athena builds `athena` from
  the base and from the candidate, probes both for `check-reading`, runs the newest 50 accepted readings (the
  running job left out) through each, and lists the requests the candidate refuses and the base accepted. More
  than 10% newly refused holds the job: `judge` adds an Athena Blocker finding that names the list, so the
  verdict is fail and the job is rejected, not landed. Exactly 10% is not held, and neither is a candidate
  whose acceptance criteria state it is meant to refuse more (`refuse more`, `higher refusal rate`); the
  replay is recorded in every case. The threshold is the code constant `REPLAY_HOLD_PERCENT`; there is no
  switch to skip it and no flag or diff detection. No model is called. An empty history, a nested run, a fake
  driver, a failed build or a build without the subcommand gives `no replay: <reason>`, never a pass. The
  replay's trees and build directory are removed before the disk gate that precedes the verifier.
- The replay is the typed record `athena.replay/1` at `<job>/replay.json` (window, total, the newly refused
  requests with their reasons, held, intended, or why no replay ran); the records check accepts it, and
  `Records::load` reads it into `JobRecords::replay`. No `replay.md` is written.
- The verifier brief has a "Replay of accepted readings" section: the newly refused count, the total and the
  list (at most 20 requests, each reason cut to 200 characters, then "and N more"), or `no replay: <reason>`.

### Changed

- The replay of accepted readings no longer exempts a candidate for a phrase. Root cause: a candidate whose
  criteria held a phrase such as `refuses more` or `higher refusal rate` was never held (the constant
  `INTENDED_REFUSAL_PHRASES`), so on 2026-10-28 a rule that newly refused 40 of the last 50 accepted readings
  (80%) landed. The phrase list and `criteria_intend_higher_refusal` are removed. A candidate now declares a
  number: a criterion that says `expected N% of newly refused readings` (a whole percent from 0 to 100; the
  first such criterion counts, and a percentage not tied to newly refused readings, such as a quoted example,
  declares nothing). The replay holds it when the measured share is more than the declared share plus 5
  points (exactly 5 points over is not held), and when it declares none it holds it above 10% as before.
  A declared share above 25% also needs a reason: one criterion or `out_of_scope` item that has `because`,
  `now asks` or `new required` and also names past readings or refusals (for example a new required section
  that the reader brief now asks for). Without that reason the declared share is not applied and the 10% limit
  holds; with it, the verifier brief shows the declared share and the reason sentence above the replay list so
  the verifier can judge it. `replay_is_held` takes the declared share (`Option<u32>`) instead of a bool, and
  `replay_declaration_of` reads the same declaration for the gate and for the verifier's view. The stored
  `athena.replay/1` record is unchanged: `intended` now means a declared share applied and the job is not
  held. The verifier brief code is in `crates/athena-context/src/briefs.rs` (`ReplayView`, `replay_section`
  and `CODE_SURVEY_GUIDE`, which now teaches the declared form), and the held-replay finding text in
  `crates/athena-core/src/verify.rs` names the new rule. Tests cover 30% declared with 80% measured (held),
  80% declared with a reason (passes), a phrase without a number (held at 80%, not at exactly 10%), the 5-point
  edge, and the reason in the verifier view.
- Job planning is back on for hard jobs only, and the keep rule now counts later harm as well as landed share
  (D143; `docs/design/job-planning.md` section 9). Planning was turned off on 2026-10-26 because the keep rule
  measured landed share and cost. The next day, job 20261027-054211-a2n5 ran with no planner or critic and landed
  a crude word-matching refusal rule that stopped three drains; landed share counts such a landing as a success.
  `[job_plan]` in `athena.toml` gains `mode`: `"all"` (the default, every change job is planned) or `"hard"`
  (only a job whose reading is marked hard). `athena.toml` now sets `enabled = true` and `mode = "hard"`;
  `enabled = false` stays a full off switch. The marking is the one that already escalates the producer
  (`hard_reason`); the reader's schema now says a job is hard when it adds or changes a rule that can refuse or
  hold work, or changes landing, the history check, records, the run pipeline or the drain. `athena status` adds,
  under the keep rule, one line each for planned and unplanned jobs: how many landings were later cited as the
  cause of a failure (a later introspection's cause), a revert or a fix job (a later request that asks for one
  and names the job id), beside that group's landed share (`keep_rule.later_harm` in `--json`). The counts are
  read from existing records; no record kind was added. The verdict still rests on landed share and cost.
  Tests cover `athena.toml` planning a hard reading and not an ordinary one, the other modes, config parsing,
  and the status counts.

### Fixed

- The scope guard no longer counts an attempt that ended on the environment as a failed attempt, and it forecasts a
  retry that resumes a kept candidate on the stages left. On 2026-10-28 it paused the line of job
  20261028-034820-v3rf after an attempt whose work was complete: it planned, built and passed every check, then
  stopped only because the disk was 0.2 GB short before the verifier. Root cause: `attempt_of` turned every
  closed job that did not land and was not rejected into a failed attempt, so the stop counted toward T1
  (attempts), T2 (planning rounds and plan growth), T5 (minutes) and T3 (cost against the forecast). A job closed
  `failed` with a reason starting `environment:` (low disk today; a usage-limit stop once it is recorded that way)
  is now an `Environment` attempt. T1, T2 and T5 do not count it; T4 still counts only rejections, so a failed
  verification counts as before. T3 drops its spend when its work was kept (it is the last attempt of the line, or
  the next attempt resumed it) and keeps it when the next attempt redid the work. A retry is read as resuming a
  kept candidate when its target stopped in a way `athena retry` resumes and the retry ran no producer; T3 then
  compares its spend with 0.3 of the reading's cost p90 (the verifier's share, an estimate), not the whole job's.
  The pause and flag files show the numbers the signals used. Thresholds, `athena.toml` and the records are
  unchanged. Tests cover an environment stop against a rejection, a resumed retry against a retry that redid
  the work, and a low-disk job run through `ask`, `go` and `retry`.
- A job that passed its own checks no longer fails twice on disk. Once Athena's checks have all passed, the job's
  producer build directory (`target/produce`) is removed before the gate that runs before the verifier; it is
  kept when a check fails. Before, only the idle-job sweep removed it, and that sweep skips the job that asks, so a
  finished build stayed on disk and the job could stop before the verifier with under 10 GB free. A job that
  then stopped planned and built again from scratch on `athena retry`. Now a job records a resume mark (outside
  its job directory) when its candidate is built, and again when its checks have passed. When the job stops for
  an environment cause (`disk::is_environment_reason`) or its process dies, `athena retry` still runs the reader,
  and `athena go` on the new job resumes from the kept candidate at the stage that stopped: no planner and no
  producer run, the candidate rebuilt on the new base, the checks skipped when they had passed on it, then the
  verifier. A rejected job, a failure of the work, and a job closed with `athena close` are not resumed. The
  thresholds of the disk gates are unchanged. Tests count planner and producer invocations in the retry (zero)
  for a low-disk stop at the gate before the verifier and for an interrupted job, and check that `target/produce`
  is gone after passing checks and kept after a failing one.
- The scope guard no longer groups a request into another line of work because its text cites that line's job
  ids. On 2026-10-28 a separate disk-and-resume fix that cited two jobs of a paused line as evidence was refused
  as part of that line. Root cause: `request_records` scanned each request's text for any earlier job id and
  `group_lines` joined the request to every job it found. That link (`RequestRecord::quotes`) is removed. A
  request now joins a line only by the retry link ("try again on <job>") or by the unchanged same-text re-ask;
  a request that cites jobs as evidence starts its own line and is not paused. A follow-up that only mentions
  an earlier job id, without "try again on", is a new line and does not inherit the attempt count.
  `docs/design/scope-guard.md` (sections 5, 12 and 13.1) states the new rule. Tests cover a request citing a
  paused line's jobs (own line, not refused) and a retry of that line (grouped, refused).
- The governance-file rule on a reading no longer refuses a request for using a common word, and a refused
  reading is now read once more at once with the refusal text. Root cause: `check_governance_coverage` required a
  governance path whenever the request contained a word from a table (deploy, config, CI, gate, budgets and the
  like), so ordinary requests were refused, and the reader was never shown why, so the next read failed the same
  way; the rule stopped three drains in a row and refused the reading of its own fix three times. Now
  `GOVERNANCE_BY_KEYWORD` is replaced by `GOVERNANCE_BY_NAMED_PATH`: a path is required only when the request
  names it (`athena.toml`, `defaults.toml`, `setup.sh`, `rust-toolchain.toml`, or `.github/workflows` and a file
  under it) and the reading neither lists and names it nor puts it in `out_of_scope`. A governance file listed
  as a deliverable without a criterion that names it, and the `GOVERNANCE_BY_DELIVERABLE` table, are unchanged.
  `Athena::read_for` (first reads, rereads after a correction, and configuration rereads) runs the reader once
  more when a reading rule refuses its reading (an invalid output, the previous-result and scope check, the
  criteria-evidence check, the governance check). The refusal text goes into the second brief under "Your
  previous reading was refused"; only a second refusal is the failure, and a reader that did not run or finished
  with nothing is not read again. Both invocations are recorded and counted in the job's spend. The reader brief
  also lists each reading rule in one short line ("Reading rules"). No prompt file changed. Tests cover common
  words that are now accepted, a named path that is still refused until covered, the refusal text reaching the
  second read, a second refusal, and the brief's rule lines.
- The verifier no longer starts in an environment that cannot build or write. Root cause: the `[disk]
  min_free_gb` guard ran at dispatch and before the checks, but the checks' builds fill the disk afterwards, so
  nothing covered the point between the checks and the verifier, and a full disk there read as a failure of the
  work. Jobs 20261016-044847-hem1 (`No space left on device`) and 20261026-064950-38jx hit it. The shared disk
  gate (with the idle build-directory cleanup) and a write probe in the verifier's snapshot now run immediately
  before the verifier agent (`disk::verifier_environment_problem`); a problem closes the job as failed with the
  retryable `environment: low disk` reason, the `athena retry` hint and no verification verdict. Tests cover the
  probe, the classification for any job, and a drain run whose free space drops after the checks.
- A plan is now refused when its design edits `athena.toml` or `defaults.toml` without listing a file under
  `crates/athena-data/`. Root cause: the configuration files and the code that parses them (strict on unknown
  fields) are changed separately, and nothing connected a new section to the schema that must accept it before
  plan time, so the mismatch surfaced only at admission or at the landing gate, after production. Jobs
  20261016-071202-q0xy and 20261016-185517-qcrz planned a `[parallel]` table with the schema in the wrong crate or
  missing, and 20261016-200605-xh54 passed verification and was then refused by the landing gate. New
  `athena_gate::config_edits_without_schema` is the other side of the existing `defers_to_schema_test` and shares
  its `SCHEMA_DIR`; `plan::schema_reference_problem` applies it through `reading::plan_entry`, and the refusal
  names the schema file to change (`config.rs` or `defaults.rs`). The check cannot see at plan time whether an
  edit adds a section, so it takes the narrowest sound form: any non-deleted configuration file needs a
  non-deleted path under `crates/athena-data/` beside it. Tests cover the plan rule, the reading path, and
  agreement between the plan rule, admission and the gate.
- A reading is now refused when its outcome needs a governance file it does not cover. Root cause: reading
  acceptance had no mapping from the request's outcome to governance files, so a reading for "publish to GitHub
  Pages" without a workflow, a new configuration section without `athena.toml`, or CI routing without
  `athena.toml` was accepted, and the omission was found only at admission, after the producer had finished. Jobs
  20261014-082328-g6vy, 20261015-014012-akwq, 20261017-044557-3htd and 20261017-114155-ksq0 failed that way. New
  `check_governance_coverage` in `athena-core` (`reading.rs`) runs through `check_reading_acceptance`, for a first
  attempt and a retry alike, with no model call. It reuses admission's `is_governance` and
  `governance_change_is_listed`. It refuses a governance deliverable no criterion names, a deliverable of
  `crates/athena-data/src/config.rs` without `athena.toml`, and a request with a keyword from a small table
  (workflow, deploy, CI, GitHub Pages, routing, checks, classes, budgets, gate, configuration and the like) whose
  governance file is not listed and named, or named in `out_of_scope`. The refusal names each missing path and
  says to list it as a deliverable and name it in a criterion. Tests in `reading.rs` are table-driven over the
  keyword table and cover the refusal, both ways of repairing it, a retry, and requests that are accepted
  unchanged.
- A reading is now refused when an acceptance criterion rests on the producer's own report, summary, claims or
  statement as its evidence. Root cause: criteria were written without a defined list of what the verifier can
  observe (the candidate diff, the repository snapshot, the recorded check output and the commands it may run), and
  nothing compared the evidence a criterion requires with that list, so a criterion such as "the producer's report
  lists the caller-check Grep" was accepted and then could not be judged. Jobs 20261027-004517-gk9e,
  20261027-011733-vrsk, 20261027-012938-yckz, 20261026-232402-6qme and 20261026-232423-hvyb each failed that way.
  New `check_criteria_evidence` in `athena-core` (`reading.rs`) runs next to `check_prior_result_and_scope`, through
  `check_reading_acceptance`, on every reading with a capability, first attempt or retry; the refusal names each
  criterion and says to restate it as a command or Grep the verifier can run, or a file in the snapshot. The
  reader's brief ("What the verifier can run") states the same rule in code-built text, not in a prompt file. Tests in
  `reading.rs` cover each phrase family, ordinary criteria that are accepted, and a first attempt and a retry
  through `Athena::ask` and `Athena::retry` (`run_pin_tests.rs`).
- The previous-result check on a reading now applies only to the job the request continues, and no longer refuses a
  request that cites earlier jobs as evidence. Root cause: the check ran over every job id named in the request
  text, so a root-cause request from the error review, which cites past jobs' introspections, was refused because
  its reading did not restate results the reader had no reason to restate; the drain stopped on it twice. The check
  now covers the retried job (the `previous_job` link) and a job the request says it follows up ("follows up job
  <id>", "follow-up of <id>", "following up on <id>"; `followed_up_ids`, `continued_jobs`). Every other cited job is
  still carried into the reader's brief with its recorded result, and is not checked. A followed-up job is carried
  first, so the limit on carried jobs never drops it. Tests in `reading.rs` cover a root-cause request citing two
  jobs (accepted), a retry that omits the previous job (refused) or names it (accepted), and a follow-up request
  (checked for the followed job only).
- The firstmate study page reads better for a newcomer. Root cause: finding f2 had been removed from
  `findings.json` without renumbering, so the page listed f1, f3, f4; the findings are now f1, f2, f3. The
  paragraph on the study id and the `studies/` folder moved from the header to an "About this page" note after the
  claims. One plain sentence on what firstmate is (`what_is` in `intro.json`, with claim links) now comes before
  "Words used first". Next steps gain the install command `./setup.sh` and the example request
  `athena ask "add a changelog"`, both from the README Quick start. Tests in `xtask/tests/site_page.rs` and
  `xtask/src/site.rs` assert the order and the text.
- `athena drain` no longer works approved steward proposals ahead of the plan. Root cause: the drain approved
  each in-limit proposal before planning, and the job it made had no plan entry, so it kept its place in front of
  every planned item. An old, normal-priority proposal could therefore take the job slots from the urgent requests
  at the head of `athena plan`; in one drain it took both slots and failed twice. The job of an approved proposal
  now gets its plan entry right after the approval and is ordered like any other item: dependency, then
  priority, then rung, then age. Its priority is normal unless a priority record, the job's own words or the
  standing instruction of the role that raised it (a `Priority: <level>` line) say otherwise
  (`plan::proposal_priority`; a priority record wins over the role). The job limit and the budget still apply to the
  approval and the run. Tests cover a drain with one job slot, an in-limit proposal and an urgent queued request
  (the urgent request is worked, the proposal's job stays queued), and the plan's order and priorities for an
  approved proposal.

### Added

- Rendered-page assertions for the firstmate study page. Root cause of repeated rejections: criteria about the
  page's contents were never checked against the built HTML before the verifier saw it. New convention
  (`docs/conventions/rendered-page-assertions.md`, one sentence in the change producer prompt): a producer adds
  assertions on the output of `cargo run -p xtask -- site`, runs them before handover, and a failure blocks it.
  `xtask/tests/site_page.rs` enforces it for the firstmate page (glossary entries and next-step link before the
  first transition card, which model-limit findings are shown, and agent-decided transitions read from
  `trigger_evaluated_by`), with a committed wrong page that must fail each check.

- An early plan-time check that a design names the code it changes. Root cause: the design's references to
  existing code were compared with the repository only at the final verdict, so a design that named no
  existing file, or only files that are not there, was built in full and rejected at the end, in three jobs.
  `plan::code_reference_problem` now runs in `reading::plan_entry` for a read request and sets
  `PlanEntry::code_problem`; `PlanEntry::missing` then reports "existing code it changes or reuses", so
  `Plan::build` refuses the item before production with a reason that says what is missing. A design passes when
  at least one listed file exists at the base commit or when every listed file is one it creates (wholly new
  code); the `CHANGELOG.md` Athena adds itself does not count. The queued item
  reading-or-provenance-mismatch-caught-only-at-final-verdict has the same cause; this check covers its reading
  half and the item stays open for the provenance half.
- The reader's brief now shows the token headroom of every prompt set. Root cause: the brief never said how
  many tokens each composed set had left, so readings planned growth in shared prompt files (the verifier,
  reader and producer frames) that overran a budget, in three jobs. `athena_context::headroom_rows` computes,
  with `compose` and the existing budgets, each set's component ids, estimated tokens, budget and tokens left;
  `reader_brief` lists them under "Prompt token headroom" and says an edit to a shared file costs every set that
  includes it. A budgets test ties the rows to the budgets test figures. See D141.
- A stall watchdog in the agent driver. Root cause: the driver enforced only a fixed deadline (1800s for the
  producer) and tracked no progress, so a stalled agent burned the whole deadline before anyone learned of
  it. The driver loop in `athena-agent` now records the last line seen on the agent's stream and ends the run
  as a timed-out outcome, with the detail `no progress for Ns (stalled)`, when none appears for a third of the
  timeout (600s at 1800s), never less than 60s. The existing kept-work and retry handling then applies.
  Tests run a silent agent and a slow but steady one.
- Planned demonstrations now have to name their test seam. Root cause: the planning stage never required a
  demonstration to name the production entry point, its guards, the seam, fake or fixture and how it is
  injected, and whether that seam exists today, so a plan could demonstrate a criterion with a double that
  holds the logic under test. It is fixed in the planning stage, not at one job: the planner prompt and the
  Report section of the planner brief require it, and the critic prompt raises a major finding when a
  demonstration names no seam, names one the code does not provide, or tests only a double. A unit test in
  `athena-context` checks the three texts. The token budgets are unchanged; the planner and critic lines in
  `docs/system-facts.md` now read 806 and 783 of 1300, and the planner prompt was shortened to stay under the
  500-token frame guard in `lib.rs`.
- Planning now follows the owner's stated priority, and a check proves it. Root cause: a priority stated in a
  BRIEF.md addendum was never an input to plan ordering (only a `Priority:` line or an `athena priority`
  record was), so such work was ordered by default rung and age, and nothing compared the built order with
  the priorities. A request that serves an addendum with a `Priority: <level>` line, or one that says its
  work ranks above all other work or is a top priority, is now ranked at least that high (an explicit
  priority record is left alone). `Plan::priority_violations` checks a built order and names every item
  planned after one of lower effective priority; `athena drain` prints each as a note.
- The reading of a retried or follow-up job now has to reflect the previous result and state the change scope,
  and a check refuses a reading that does not. Root cause: the reader brief carried an earlier job's findings,
  criteria and deliverables, but not where the job ended, its verdict, or its out-of-scope items, and nothing
  required the reading to use any of it, so a reading could drop an earlier finding or widen the scope without
  notice (seven introspections recorded this). The brief has a new section, "Previous result and change scope",
  for a "try again on" retry and for each earlier job the request names by id: end state, verdict, number of
  findings, and the deliverables and out-of-scope items of that job's last reading. The scope is stated even
  when the earlier job had no reading. New `check_prior_result_and_scope` in `athena-core` (`reading.rs`) runs
  on every reading made for such a job. It refuses a reading that does not name each earlier job's id in its
  summary, assumptions or criteria (the previous result), or that lists no deliverable or no out-of-scope item
  (the change scope), and the error names which of the two is missing. A first-attempt job, a declined reading
  and a reading that asks a question are not checked. The refusal is reported like any invalid reading, so the
  user corrects and the reader reads again. The brief section states the rule (the reader prompt is at its
  token budget, so the rule is not repeated there). The fake reader and the scope
  guard test reader now name the earlier job and give an out-of-scope item. Overlap with the queued item
  `reading-omits-prior-verifier-finding-or-end-state`: this covers its end-state half (end state and verdict are
  carried and must be reflected) and its refusal check in code, and it covers the prior-finding half only by
  carrying the findings and requiring the reading to name the job. What is left: a check that each unmet
  criterion, blocker and major finding appears in the reading as its own criterion or a stated reason for
  leaving it out. This job does not edit or close that item.
- A candidate that leaves a planned file unchanged is now caught before verification starts. Before the
  candidate is built, Athena compares the producer's change list with the accepted plan's files and the
  reading's expected deliverables. A listed file that was not changed, and that the producer's report does not
  explain in its new `unchanged_planned_files` field (a path and a reason each), is sent back in the same
  one send-back as unmet criteria, which names each path. If it is still unexplained after that, it is passed to
  the verifier among the producer-report gaps, so it is no longer found only at the end. The producer brief
  now says that listed files must be changed or explained. Two earlier jobs on branch next5 were rejected
  for test files under `crates/athena-cli/tests` that were never changed. The fake producer and the CLI test
  harness now explain the listed files they do not edit. Tests are in `run_pin_tests.rs`. The missed time
  target is a separate item and is unchanged.
- Banned boundary words are now caught before the work starts, not only after it. The job brief tells the
  producer to run `cargo test -p xtask --test policy` on its changed files before it finishes and to reword any
  banned word that scan finds; a word list in the brief had not been enough on its own. And `athena ask`
  (including `--later`) now runs the same scan, from the same word lists, on the request text and on every file
  the request names that exists in the repository. If it finds a banned word it refuses the request, lists each
  place as `source:line: word`, and records nothing; reword the request (or the named file) and ask again.
  Athena never edits the request text itself.
- Athena now runs the error review backfill and the evidence-label derivation on its own, at the start of every
  `athena drain` (before the queue is read) and in every `athena hestia sweep`, and prints one summary line for
  each. Both are idempotent, so a second drain or sweep over unchanged records writes nothing. A pass that fails
  says so in its line and does not stop the drain or the sweep. `athena hestia review --backfill` and
  `athena score-jev --derive` stay available. The recurrence-after-prevention label is now stable: its basis
  states the threshold (at least 5 closed jobs) instead of the live count of closed jobs, so a rerun after more
  jobs close no longer writes a fresh copy of the label. This supersedes request 20261026-224929-6erm.
- `athena drain` rebuilds and re-executes Athena after it lands a change to its own code. A landing that touched
  `crates/`, `xtask/`, `Cargo.toml`, `Cargo.lock` or `setup.sh` runs the steps of `./setup.sh` in the checkout
  (build from the landed tree, install the binary) before the next job starts, once however many landings
  there were; the pass then ends as `rebuilt` and the newly installed binary is run as `athena drain` with the
  remaining budget and job limit (and the same rating threshold), so an unattended run goes on across its own
  landings and no longer fails on a config field the old binary does not know. If the rebuild fails the run
  stops as `rebuild failed` and prints the build output; the landing stands and the rest stays queued. A stop
  asked for with `athena drain-stop` wins over the restart, and a run with no budget or job limit left ends as
  that instead. Landings that touch only other paths (`docs/`, `records/`, `studies/`) rebuild nothing.
- `athena status` and every command that runs agents (`go`, `drain`, `audit`, `audience`) print one line when the
  installed binary's build commit is older than `HEAD` for `crates/`, `xtask/`, `Cargo.toml`, `Cargo.lock` and
  `setup.sh` (`stale_build` in the status JSON): a stale binary is no longer silent. Changes to `docs/` or
  `records/` never trigger it, and neither does a build that names no commit.
- `athena hestia review --backfill` runs the error review over the backlog, which the review after each new
  introspection never saw. Once, and safe to repeat: a repeated cause in a stage that `athena.toml` switches off
  (the planner and the critic, while `[job_plan]` is off) is skipped as dormant; an open request that addresses a
  cause (it cites the introspections, or names the failure class or repeats the cause) is queued again through
  the shared steward request builder, with acceptance, files and the introspection ids, and the old request is
  closed with a reason; any other cause gets a new root-cause request through the same builder. The five
  highest-ranked causes (most occurrences, then most recent) are urgent and the rest normal; a queued request that
  already covers a cause only has its priority set. It prints what it queued, re-queued and skipped, and why
  (`--json` for the same as data); a second run changes nothing. `athena status` now lists each repeated cause
  with its request, and lists dormant causes in a section of their own (`dormant_causes` in the JSON).
- Hestia's error review: introspections are now read together, not one job at a time. After a recorded
  introspection is committed, Athena groups it with the earlier ones by cause (the failure class, from the class
  registry or Jev's class answer; the cause text when no registry class places it). When a cause has occurred in
  two or more distinct jobs and no open or landed request cites it, Athena queues one urgent root-cause request
  through the shared steward request builder, citing the introspection ids; a third occurrence queues nothing
  while that request is open or has landed. `athena status` lists the open repeated causes with their counts and
  the request that addresses each (`repeated_causes` in the JSON). See `docs/design/hestia.md` section 11.
- The scope guard counts attempts per line of work across retries and re-asks. A request that repeats the words
  of an earlier request that was not accepted joins that request's line, as a "try again on <job>" retry
  already did, so a request asked again under a new job id no longer starts the count at one. Thresholds are
  unchanged.
- A design for a no-behavior-change structure pass on `gh.rs` and `run.rs`: `docs/design/structure-pass.md`
  names the modules each file would split into, what moves into each with measured line counts, the order of
  move jobs (each sized for one producer run, caller-heavy ones last), the named stages `produce_and_verify`
  would split into, and how each move is shown to change nothing. D138 records it as proposed. Design only; no
  code moved.
- A characterization test for the order `produce_and_verify` works in (structure pass job R0). A fake job goes
  through `Athena::go` and the test asserts the order of the UI lines (dispatch, baseline, producer,
  candidate, checks, verifier) and the invocation numbers (reading 1, producer 2, verifier 3, with the
  baseline recorded as taken before invocation 2). It fails if the baseline is taken after the producer.
  Test only; no behavior change.
- Class labels derived from evidence, so `athena score-jev` has labeled cases without anyone's opinion (BRIEF.md
  addendum of 2026-10-25: the labels come from what happened afterwards). `athena score-jev --derive` reads the
  records and appends `athena.class-label/1` records with `labeled_by: evidence` and a `basis` that cites the
  records it rests on, from three kinds of later event: the retry that followed the introspection's proposed
  request landed or failed for the same class (`retry-outcome`); an accepted prevention for the class landed and
  the class then kept recurring or stopped over at least 5 closed jobs (`recurrence-after-prevention`); a
  finding of the job's critic, or of its verifier, shares enough words with the cause to name it
  (`same-cause-findings`; the verifier's blocker and major findings do not count for a rejection or a failure,
  because the introspection was written from them). A case with no evidence stays unlabeled, kinds that name
  different classes leave it unlabeled, and a label from a person or a stronger model always beats an evidence
  label, whichever is newer. Derivation only adds records and a rerun adds none. `score-jev` now states how many
  counting labels come from evidence, per kind, and how many a review overrode. `ClassLabel` gains an optional
  `basis`; labels without it still read. See D137.
- The model and the effort level of every agent invocation are explicit. `athena.toml` `[models]` gains
  `reader_effort`, `producer_effort` and `verifier_effort` (one of `low`, `medium`, `high`, `xhigh`, `max`;
  anything else is refused when the file is read; a file without them reads as `medium`), and the hard-job
  producer setting `hard_producer_model` and `hard_producer_effort`. The claude driver passes `--effort` next to
  `--model`, and every invocation record carries `effort` beside `model` (optional, so older records still
  load). The reader's output gains `hard_reason`: a one-sentence reason, or null. A reading that judges its job
  hard (it changes landing, the history check or records, say) gets the hard producer setting; the reading
  records `hard_reason` and the escalated `producer_effort`, and an ordinary reading records neither.
  `athena status` shows, for each producer model and effort, the first-pass verification rate, the landed share
  and the cost per landed job (`n/a` when nothing landed), as `producer_settings` in `--json`. This absorbs
  request 20261013-042934-a1j8 (record each invocation's effort level). The planner and critic roles are
  not configured, because job planning is off. See D136.
- The producer brief now carries a "Recurring failure classes" section, built from the recorded introspections
  and the class registry. It lists the classes seen in at least 3 distinct jobs, each with its title, its case
  count and the prevention the newest case proposed, quoted as data and not instructions. It lists at most 5,
  most cases first, cuts each text to 300 characters and says how many qualifying classes were left out. With
  none qualifying, or without records, the section is absent. The planner, critic and reader briefs are unchanged.
- `athena status` evaluates the job-planning keep rule (job-planning.md section 9, D110) and shows it. Over
  planned jobs that were dispatched (a job stopped in planning counts as not landed) it prints the landed share
  against the 64% baseline, cost per landed job (all cost of those jobs over landed ones) and the first-round
  accept rate, with a `BREACH` line carrying the numbers when the share is below the baseline. Below 100 planned
  jobs a share under 64% is a breach (the rule states 30; the early rule continues to 100); at 100 or more the
  rule reads keep (72% or more with at most $2.50 a landed job), turn off (64% or less) or inconclusive.
  `athena status --json` carries the same measures and verdict as `keep_rule`. The rule only reports; it does
  not change `athena.toml`.
- The planner and the critic get a generated history file, `HISTORY.txt`, in their read-only snapshot: the last
  200 commits of the base commit's first-parent history, newest first, each with its short hash, date, subject and
  changed paths. Paths under `records/` and `athena-exclude` paths are left out, and so is a commit that changed
  only such paths. The snapshot still has no git repository, and their grants are unchanged (Read, Grep and Glob;
  no Bash, no git command, no writes). Both briefs name the file and say what it holds. New
  `SnapshotRepo::PlainWithHistory` and `Git::log_history`. See D134.
- A planning stop at the round cap can be resumed. When a job fails because its plan still needed revising in
  the last planning round, its round-3 `job-plan` and `critique` records are the kept plan and findings, and
  `athena retry` of that job starts the planner from them: one revision round that answers every finding, then
  the critic, instead of a fresh plan. The retry's first `job-plan` record carries `resumed_from`, the job it
  resumed from (an optional field; older records parse as before). A retry of a job that stopped for any other
  reason (a reject, a misread reading, a timeout, a failed verification) still plans fresh. The round cap and
  the critic's grading are unchanged. For a resumed job, round 1 is the revision, so its first-round counts in
  `athena status` read that round as a revision of the kept plan.
- `athena status` shows planning rounds and planning cost per landed job, before and after, measured from
  the records. Each figure is a mean over the whole retry chain behind a landed job (the rounds and the planner
  and critic cost of every job it retried, counted once at the landed job), with the landed job's own figures
  beside it. "After" means since the first resumed planning, named by its job and dispatch time; it is empty
  until a plan resumes.
- Athena writes no `Athena-` commit trailers after C0 (D111 job 7 part 1b). When `athena.toml` at a commit's
  parent names `[history] cutover_job`, the commit writer (`Committer::build_commit_in`, and the staged
  intervention commit) strips them; the per-commit gate accepts such commits by the records they add; the
  landed-commit lookup, the squash text, `retry_landing` (no trailer search, no `Athena-Verified-Content`),
  the status trace and the auditor read a post-C0 job from its records and landing record. With no
  `cutover_job` nothing changes.
- Introspection records gain a post-mortem field and a planning-stopped marker. Jev's call has a third
  question, "What one piece of context, if the agent had read it, would have prevented this?", answered from a
  fixed list (`system-facts-line`, `failure-class`, `brief-assembly`, `vocabulary-term`, `spec-fix`,
  `structure`, `none`) and stored as `jev.context_prevention`; an answer that is not on the list is stored as an
  error and blocks nothing. The question is optional in the Jev reply parser, so a reply without it still
  returns the failure-class and is-repeat answers. `planning_stopped` is set on the record of a job that failed
  in planning. Both fields are omitted when empty, so older records read unchanged. Decision D130 is accepted.

### Fixed

- A retry seeded from a kept candidate whose producer adds nothing now goes on with the seeded candidate,
  instead of failing as "the producer made no change". The kept candidate had already done the work (job
  20261027-011733-vrsk moved the Transport items in the seed and the producer correctly changed nothing), so
  the complete candidate never reached the checks and the verifier. Root cause: the idle-producer check in
  `run.rs` also failed a seeded work tree that was unchanged since the seed, though its change list against the
  base was not empty. It now fails only when that change list is empty, so the seeded candidate goes on to
  admission, the checks and the verifier as usual; an unseeded run, or a retry whose seed equals the base,
  with no change still fails as "the producer made no change". Supersedes the sentence in the tree-seeded
  retry entry below and D117 item 5; see D139 in `docs/decisions.md`. Tests in
  `crates/athena-cli/tests/retry.rs`:
  `a_seeded_retry_that_changes_nothing_goes_on_with_the_seeded_candidate` and
  `an_unseeded_run_whose_producer_changes_nothing_still_fails`.
- Every request Athena writes for itself on the steward channel can now be scheduled by `athena plan`. The
  structural-pass, design-review, introspection follow-up and blind-spot writers had no `Acceptance:` bullets,
  so `athena plan` refused them ("the plan lacks acceptance"). They are now built by one shared builder,
  `StewardRequest` in `steward.rs`, which cannot be built without at least one `- ` acceptance bullet and a
  `Files:` line, and which checks its text with the same parse `athena plan` uses
  (`request_text_acceptance` and `request_text_touches` in `reading.rs`, extracted from `plan_entry` with no
  change in behavior). A structural pass lists one bullet per breached limit with the measured numbers, no
  behavior change with the existing tests passing, and fmt, clippy and test passing. The design review no
  longer uses dash or numbered body lines, which would have been read as acceptance. A test runs every writer
  through the plan parse.
- The code-health hook's dedupe is tested to treat a closed structural pass (rejected, failed, abandoned or
  landed) as not open: after a pass is closed, the next landing queues a new one for a file still over its
  limits. A pass that is still open continues to suppress a duplicate.
- A retry now carries the previous attempt's blocker and major findings in both paths. The unseeded retry (one
  that starts from the base) had no findings at all in its producer brief, and the seeded one listed them
  unlabelled. Both now show a "Findings you must address" block, built from one shared formatter, holding every
  blocker and major finding of the retried job's final verification. No "resolved" state is invented:
  findings have none, so none is left out for having been fixed in a later round.

### Changed

- `crates/athena-core/src/run.rs` became `crates/athena-core/src/run/mod.rs` (structure pass job R1), so later
  jobs can add submodules beside it. The `run` module path is unchanged. The only text edits are the two test
  `include_str!` paths, which gain one `../`. No behavior change.
- Structure pass job G8 (`docs/design/structure-pass.md`): the test modules of
  `crates/athena-core/src/gh/mod.rs` move out of it. `mod tests` (with its nested `records_flow`) moves to
  `gh/tests.rs`, and `mod after_merge_tests` moves to `gh/after_merge_tests.rs`. `gh/mod.rs` now holds only
  `#[cfg(test)] mod tests;` and `#[cfg(test)] mod after_merge_tests;`; its `use` lines, `pub use`
  re-exports and the `early_seam` test seam are unchanged. Both modules keep their names, so a test is still
  `gh::tests::...`, `gh::tests::records_flow::...` or `gh::after_merge_tests::...`, and `use super::*` still
  reaches the same names. The module bodies lose one level of indentation because they are now file-level
  items; rustfmt also re-joined some lines that the lower indent let fit on one line, and no test text
  changed otherwise. The test list from `cargo test --locked -p athena-core -- --list` is the same before and after
  (75 tests under `gh::`). Caller check: `gh::tests` appears 11 times and `gh::after_merge_tests` 0 times
  over `crates/` before and after; every hit is a string in `crates/athena-cli/src/display.rs` or in the
  moved test text, and no code names either module. The two sibling links stay as G7 left them: `early`
  uses `LandPr` and `work_branch` from `landing`, and `pages` uses `Poll` from `landing` while `landing`
  uses `pages` items. No behavior change.
- Structure pass job G7 (`docs/design/structure-pass.md`): the Landing row of
  `crates/athena-core/src/gh/mod.rs` moves unchanged into `crates/athena-core/src/gh/landing.rs`. The moved
  names are `work_branch`, `landed_commit`, `landed_commit_from_records`, `landed_commit_for`,
  `squash_text_for`, `Poll` with its `Debug` impl, `LandPr` with its `Debug` impl, `PrReport`, `land_pr`,
  `confirm_existing_merge`, the private `refusal_text` and `publish`, and the `Athena` methods `land_pr` and
  `after_merge`. `get_args` and the `early_seam` test seam stay in `gh/mod.rs`. `gh/mod.rs` declares
  `mod landing;` and re-exports every public moved name (`LandPr`, `Poll`, `PrReport`,
  `confirm_existing_merge`, `land_pr`, `landed_commit`, `landed_commit_for`, `landed_commit_from_records`,
  `squash_text_for`, `work_branch`), so every path such as `crate::gh::land_pr` is as before and no caller is
  edited. No visibility changes: `replace_early` and `wait_for_checks` were already `pub(super)` and are now
  imported by `landing.rs` from `super::early`; `refusal_text` and `publish` stay private; `after_merge` keeps
  its `pub(crate)`. Import changes in `gh/mod.rs`: the `use early::{replace_early, wait_for_checks}` line is
  gone, and the `crate::pr`, `crate::state`, `crate::Ui`, `anyhow`, `athena_data`, `athena_git` and `std::time`
  imports that only the moved code used are now `#[cfg(test)]` (kept for the tests left there), except those
  no test needs, which are dropped (`GitContent`, `PushRequest`, `check_push`, `clear_early`,
  `load_link_or_adopt_early`, `observe_merge`, `store_link`, `Verdict`, `Athena`, `Context`, `Serialize`).
  `landing.rs` imports only from `crate::pr` and the sibling modules `client`, `early`, `pages`, `records`,
  `remote` and `transport` (through the `super` re-exports, plus `super::early` directly). One dependency
  runs both ways: `early.rs` uses `LandPr` and `work_branch` through the `super` re-export, and `landing.rs`
  calls `replace_early` and `wait_for_checks` from `early.rs`; `LandPr` is the only item `early.rs` takes from
  the landing row. Caller check, per moved name, of the files outside `gh/mod.rs` and `gh/landing.rs` that
  name it: `work_branch`: `gh/early.rs`, `run_pin_tests.rs`, `test_support.rs`; `landed_commit`: `run/mod.rs`,
  `run_pin_tests.rs`, `test_support.rs`, `athena-cli/src/main.rs`, and the cli tests `lifecycle.rs`,
  `trailer_stop.rs`, `history_pr_head.rs`; `landed_commit_for`: the cli test `trailer_stop.rs`;
  `landed_commit_from_records`: none; `squash_text_for`: `test_support.rs`; `Poll`: `gh/pages.rs`,
  `checks.rs`, `run_pin_tests.rs`, `test_support.rs`, `athena-cli/src/wiring.rs`, the cli test
  `external_calls.rs`; `LandPr`: `gh/early.rs`, `run_pin_tests.rs`, `test_support.rs`, `external_calls.rs`;
  `PrReport`: `pr_check.rs`, `run_pin_tests.rs`, `test_support.rs`, `athena-cli/src/display.rs`,
  `athena-cli/src/main.rs`, `external_calls.rs`; `land_pr`: `land.rs`, `run_pin_tests.rs`, `test_support.rs`,
  `athena-cli/src/display.rs`, `main.rs`, `drain.rs`, the cli tests `trailer_stop.rs` and `external_calls.rs`
  (and doc mentions in `code_health.rs` and `gh/records.rs`); `confirm_existing_merge`, `refusal_text`,
  `publish`: none; `Athena::after_merge`: the tests left in `gh/mod.rs`. No behavior change; the list from
  `cargo test -- --list` is the same.
- Structure pass job G4 (`docs/design/structure-pass.md`): the Records-branch writes row of
  `crates/athena-core/src/gh/mod.rs` (`LandingRecords`, `LandingFacts`, `verification_id`, `history_method`,
  `GitLandingRecords` with its impls, `CutoverRun`, `cutover_job_for`, `run_cutover`, `cutover_catch_up` and the
  `ReconcileRecords` impl) moves unchanged into `gh/records.rs`. `gh/mod.rs` re-exports the public names, so
  every path such as `crate::gh::LandingRecords` is as before. Behavior is unchanged; the list from
  `cargo test -- --list` is the same. The only edits to existing code are import lines, and the private
  `GitLandingRecords::commits` is now `pub(super)` so a test left in `gh/mod.rs` can still call it.
- Structure pass job G3 (`docs/design/structure-pass.md`): the Git remote items of
  `crates/athena-core/src/gh/mod.rs` (`Remote`, `GitRemote`) move unchanged into `gh/remote.rs`, and the Pages
  items (`PAGES_WORKFLOW`, `PagesRun`, `PagesHost` and its `GhClient` impl, `PagesReport`, the `PAGES_WAIT_*`
  constants, `watch_pages` and the private `wait_pages_run`) move unchanged into `gh/pages.rs`. `gh/mod.rs`
  re-exports the public names, so every path such as `crate::gh::watch_pages` is as before. Behavior is
  unchanged; the list from `cargo test -- --list` is the same.
- Structure pass job G6 (`docs/design/structure-pass.md`): the Early pull request and CI wait row of
  `crates/athena-core/src/gh/mod.rs` moves unchanged into `crates/athena-core/src/gh/early.rs`. The moved
  names are the private constants `EARLY_RUN_STEP` and `EARLY_RUN_JOB`, `replace_early`,
  `wait_for_early_run`, `Waited`, `name_failure`, `wait_for_checks`, `EarlyPr` with its `Debug` impl,
  `open_early_pr`, `https_github_repository`, and the `Athena` methods `early_pr` and `early_pr_to`.
  `EARLY_RUN_WAIT` stays in `gh/client.rs` beside `PrHost::early_run_wait`, which returns it, so the client
  does not name the early row and no cycle forms; `gh/mod.rs` re-exports it from `client`. `gh/mod.rs` also
  re-exports `EarlyPr` and `open_early_pr`, so every path such
  as `crate::gh::open_early_pr` is as before. These items become `pub(super)` because `land_pr` and `publish`
  stay in `gh/mod.rs` until job G7, and tests there use them: `replace_early`, `wait_for_checks`, `Waited` with
  its three fields (`checks`, `reruns`, `failing_test`), and the constant `EARLY_RUN_JOB`. `EARLY_RUN_STEP`,
  `wait_for_early_run`, `name_failure`, `https_github_repository` and `early_pr_to` stay private;
  `early_pr` keeps its `pub(crate)`. `gh/mod.rs` imports `replace_early` and `wait_for_checks`, and
  `EARLY_RUN_JOB` for its tests, and drops the `crate::pr` imports only the moved code used, except
  `load_early_link` and `store_early`, which stay under `#[cfg(test)]` for its tests. `early.rs` uses
  `remote` and `LandPr` until G7 (see the design note). No behavior
  change; the list from `cargo test -- --list` is the same.
- Structure pass job G5 (`docs/design/structure-pass.md`): the Host API client items of
  `crates/athena-core/src/gh/mod.rs` (`Checks`, `NewPr`, `PrDraft`, `PrHost`, `CiRunState`, `MergeMethod`,
  `MergeMethods`, `GhClient` with its `Host`, `PrHost`, `CiSource` and `CommitHost` impls, `parse_ci_runs`,
  `parse_check_run`, `parse_ci_run`, `parse_merged_pr`, `parse_remote`, `classify_checks`,
  `failing_test_name`, and the constants `CI_WORKFLOW` and `TEST_NAME_LIMIT`) move unchanged into
  `crates/athena-core/src/gh/client.rs`, and `gh/mod.rs` re-exports them, so every path such as
  `crate::gh::GhClient` is as before. Only `GhClient::api` and `repo_path` become `pub(super)`, because
  `gh/pages.rs` and `gh/mod.rs` call them. No behavior change; the list from `cargo test -- --list` is the same.
- Structure pass job G2 (`docs/design/structure-pass.md`): the Transport items of `crates/athena-core/src/gh/mod.rs`
  (`Runner`, `GhCli`, `GhFailure`, `parse_status`, `is_transient`, `transient_text`, `Retry`, `retry_transient`,
  `HttpReply`, `HttpPost`, `CurlHttp`, `HostErrorLog`, and the private `clock_entropy`) move unchanged into
  `crates/athena-core/src/gh/transport.rs`, and `gh/mod.rs` re-exports them, so every path such as
  `crate::gh::Runner` is as before. No behavior change; the list from `cargo test -- --list` is the same.
- First job of the structure pass (G1 of `docs/design/structure-pass.md`): `crates/athena-core/src/gh.rs` is
  renamed to `crates/athena-core/src/gh/mod.rs`, with no line of its code changed, so later jobs can move code
  into files beside it. The decision headers of D87 and D88 in `introspect.rs` now list the directory
  `crates/athena-core/src/gh/` instead of the file `gh.rs`, with a new test that a landing touching a file
  under it selects both. The `WRAPPER` constant in `tests/external_calls_guard.rs` is now that directory prefix,
  so the one place allowed to run `gh` is any file under `gh/`; an outside `gh` call still fails the guard.
  Behavior is unchanged and every public path in `athena_core::gh` is the same. D138 is accepted: module names
  and order approved, R0 approved, all jobs queued now with dependencies, and the guard constant may change to
  the prefix.
- Job planning is turned off (`enabled = false` under `[job_plan]` in `athena.toml`) because the keep rule of
  job-planning.md section 9 (D110) decided it: at 105 planned jobs, 58 landed (55%), at or below the 64%
  baseline, with $3.43 a landed job against the $2.50 guard. The planning code, the resume-from-kept-plan path
  and the status measures are kept, so planning can be turned on again for a new measured trial. See D135. The
  repository-config test now expects planning off with the same caps.
- Tests no longer depend on the machine's real free disk space. The shared CLI test configuration (`test_config`)
  sets `[disk] min_free_gb = 0`, and the guard's own tests set a minimum with `with_min_free_gb` and read their
  free space from simulated values. The environment variable `ATHENA_FREE_BYTES`, when set to a whole number,
  replaces the free-space reading in a spawned `athena` binary; a nested-run test uses it to show 9 GB free
  and still pass, and a control with a 10 GB minimum shows the reading takes effect. The production default
  of 10 GB is unchanged.
- Added the Jev code-health design (`docs/design/jev-code-health.md`): five typed questions asked in one batched
  call per landing, in shadow, on the existing Jev client, fake and `athena score-jev` scorer, scored by later
  breakage and churn. Proposed decision D131. Design only: no code, and the build jobs are not queued.
- Added the context and knowledge engineer design (`docs/design/context-engineer.md`): Hermes owns the craft of
  context efficiency in what Athena writes and gives agents, Hestia keeps it, and the post-mortem extends the
  introspection record. Proposed decision D130. Design only: no code, and the build jobs are not queued.
- Added the Hestia design (`docs/design/hestia.md`), a continuity sweep with Hades's cleanup folded in, and
  proposed decision D129 for it. Design only: no code, and the build jobs are not queued.
- The producer self-check no longer sends a report back over a criterion the producer left to Athena's
  checks. A criterion that names `cargo fmt`, `cargo clippy` or the full `cargo test` (with no `-p`, `--lib`
  or similar scope) and whose evidence starts with "left to Athena's checks" is passed to the verifier, which
  judges it from the recorded checks; a failed recorded check still fails the job. Targeted-test and content
  criteria that are unmet or omitted still go back. The producer brief now says how to mark such a criterion.
  Before, the producer could not run the full suite, so its report showed these criteria unmet and cost a
  send-back.
- `athena retry` now starts the producer from the rejected candidate, not the base, when a job was rejected
  although every check passed, no criterion was unmet, and every blocking (blocker or major) finding cites
  only documentation or other non-code files (Markdown, a CHANGELOG, or anything under `docs/`). Before, such
  a rejection redid all the code. A finding that cites a code or configuration file (or no recognizable
  path), a failed check, an unmet behavior criterion, a request/reading mismatch, or a rejection with no
  blocking finding at all still retries from the base. Minor and nit findings are ignored.
- The full `cargo test --locked` runs faster with no change in behavior. The secret scanner
  (`Gitleaks::scan_text`) remembers its findings for identical text within one process, keyed by the
  gitleaks binary, the generated configuration and the exact text (at most 256 entries, texts up to 64 KiB,
  successful scans only), so the same text is no longer scanned again. `run_check` polls a running check
  after 5 ms at first, doubling up to the old 200 ms, so a short check is noticed sooner. Completion,
  deadline and kill-switch handling are unchanged. `docs/decisions.md` (D126) records the reasoning and the measured test times (about 651 s before, about 392 s after).

### Added

- A code-health check after every landing (`crates/athena-core/src/code_health.rs`, decision D132). It measures
  each Rust source file's production lines (test modules excluded) and longest function with `syn`, counts landings
  in the last 7 days and failure citations, and queues one structural-pass request for each file over a limit
  (2000 lines, 200-line functions, or 1500 lines with 5 landings in a week) unless one is open. Every 10 landings
  after a new `athena.code-health-baseline/1` record it queues a self-contained, high-priority design review.
  The check runs in `Athena::land_pr` and `note_finished`, and `athena status` shows the table and the test suite's
  run time.
- The Hestia sweep skeleton (job 1 of `docs/design/hestia.md`) and the accepted decision D129. `athena hestia sweep`
  runs Hestia's checks and commits the report as an `athena.hestia-sweep/1` record at
  `records/hestia-sweeps/<YYYY-MM>/<id>.json`; `athena hestia last` prints the newest report, or says "no sweep
  recorded" when there is none. The report lists every check with how many things it looked at and how many
  findings it reported, even when that is 0, and each finding has a check id, subject, evidence, age and state.
  A check that fails to run does not stop the sweep: its error becomes a finding for that check and the check is
  marked as failed, so it never looks clean. The command is the settled trigger; a hook at the end of
  `athena drain` is deferred and no timer is built (D129). No checks ship yet, so a sweep now reports "no checks
  registered"; the checks come in later jobs. D129 is now accepted, decided by the brain under Sri's delegation
  (BRIEF.md addenda of 2026-10-23 to 2026-10-26).
- Scope guard job 5, the running-line watcher. After each attempt of a line of work finishes, `athena go`
  evaluates the signals T1 to T5 and records a flag or a pause under `<state root>/scope/`, keyed by the first
  request id of the line. A pause names the signal, the numbers that tripped it and what would lift it (a
  measurement, or a narrowed request for T4). `athena go` and `athena retry` refuse a new attempt on a paused
  line, and `athena status` lists flagged and paused lines with their signals. The T3 forecast p90 is
  `forecasts.reader.cost_usd.p90()` from the job's reading. Nothing running is stopped, and a pause is lifted
  by deleting its file. See `docs/design/scope-guard.md` section 13.1.
- Scope guard job 1: `athena_core::scope_guard`, pure functions with no I/O that group job records into lines
  of work and compute the thrash signals T1 to T5 of `docs/design/scope-guard.md` section 5, with replay tests
  for the trailer, test-suite speedup, prompt-budget and cut A cases. D127 is now accepted, decided by the
  brain under Sri's delegation, with two changes: escalations go to whoever holds Sri's delegation, and the
  build order starts with jobs 1 and 5 (rules only) before value scoring and the model scorer.
- A design for the scope guard, `docs/design/scope-guard.md`, and a proposed decision, D127 in
  `docs/decisions.md`. Artemis (boundaries) owns a role that weighs improvement work's value against expected
  cost before it is queued, and watches running lines of work for thrash, with Demeter supplying the cost
  view. Design only; no code, and nothing is stopped yet.
- Free disk space is checked before a job is dispatched and before its checks. The new `[disk] min_free_gb`
  setting in `athena.toml` (default 10, defined in `config.rs`, so `athena.toml` needs no change and the
  setting does not move a reading's configuration digest) is the minimum. When space is below it, Athena first
  removes the `target/` directory of closed and idle jobs (never one whose job lock is held, and never source
  files or records). At dispatch, if space is still low the job is held: it stays queued, is not rejected, and
  shows the status `environment: low disk` with the free and required amounts in `athena status`, in the
  `athena go` error and in the `athena drain` report; `drain` does not count it as a failure and a later run
  picks up the same job. Before the checks, space that is still low fails the job with the retryable reason
  `environment: low disk` (use `athena retry`), and no hold is left. The user frees space and runs the job
  again.
- A producer that reaches its deadline no longer loses its work. The invocation now ends `timed_out` (new
  `InvocationOutcome::TimedOut`; the kill switch and a dead parent stay `killed`) and the job closes with the
  new outcome state `timed_out` (`OutcomeState::TimedOut`), not `failed`. The outcome reason and the invocation
  detail keep the deadline text, such as "deadline of 1800s reached". Athena moves the job's work tree to
  `kept/<job>/work` in the state directory before it removes the job directory, and commits a progress note,
  `records/jobs/<month>/<job>/progress-note.md`, that lists the changed files against the base. `athena retry`
  and "try again on <job>" accept a timed out job; the new producer starts from the kept files (a copy laid over
  a fresh base snapshot) and its brief gains a "Resume" section quoting the note. When the visible base changed
  since the timed out job, or the job was a pinned study, the retry starts from the base as before. The kept
  work is removed when the retry closes. `athena status` and the job lists show `timed_out` apart from
  `failed`, and `athena drain` retries a timed out job as it does a rejected or failed one. Records written
  before this change (`killed` invocations, `failed` outcomes) read unchanged. Only the producer stage is
  covered; verifier deadlines and the deadline length are unchanged.
- `docs/system-facts.md`: a short, sourced list of facts about how Athena runs that the code cannot show (host
  merge rules, what each role's copy holds, prompt budgets and current sizes, the request format `athena plan`
  parses, what `land` lands, where records live, remotes, CI caches, the early pull request). The planner and
  critic briefs carry it whole in a "System facts" section (`SYSTEM_FACTS` in `athena-context`). The budgets
  test `system_facts_budgets_match_computed` fails when a budget or size recorded in the file differs from the
  computed one, and `system_facts_drift_is_rejected` shows a doctored value is refused. Prompt budgets are
  unchanged.
- `athena land --pr` waits for the early commit's CI run to finish before it replaces the early head with the
  landing commit, so the landing run finds the cached pass. The race it closes: on PR #180 the early run passed
  at 10:46:49 but the landing run had started at 10:45:15 and ran the full 16 minutes. The wait looks at the
  commit's workflow runs every 20 seconds, for at most 10 minutes (`PrHost::early_run_wait`), then pushes
  anyway. A failed run, no runs, or an unreadable reply stop the wait at once and the push and merge go on as
  before. The wait covers all runs of the commit (the host reply carries no workflow name). The report gains
  one warning line saying how many seconds it waited and why it stopped. The landing time after this change is
  still to be measured: it is recorded here, with its PR number and run timestamps, once a real landing has
  been observed.
- An `urgent` priority above `high` in plan order, a new `athena priority <job> <level>` command and a guard on
  `docs/decisions.md` (D122). The command appends an `athena.priority/1` record (`priority-<n>.json`) for a queued
  request; the request is not rewritten, and plan and status both prefer the latest priority record over a
  `Priority:` line in its words (`Priority: urgent` now parses). A dependency still comes before its dependent
  whatever the priority. The reader may mark a request urgent, with a required `urgent_reason`, when doing it makes
  Athena faster or cuts wasted time; the rule is the field's description in the reading schema, so `reader.md`
  does not grow. Readings gain an optional `urgent_reason`. A test in `decisions.rs` parses the log, checks every
  entry has a Provenance bullet and ids ascend, and pins the earlier bytes so entries are only appended.
- Verification start in `athena go` opens or updates the job's pull request, so CI caches by the candidate's
  fingerprint while the verifier works. The candidate is pushed to the job's own `athena/<job>` branch and the
  pull request is opened (or, when one is already linked, its branch moved) through the host seam. It never
  merges. A missing origin, or one that is not an https URL on github.com, is skipped quietly with no output;
  a failure on a GitHub remote is non-fatal and prints one `warning:` line, and the job's outcome is the same
  as without the step. `athena land --pr` reuses the early pull request (no second one is opened): it replaces
  the early head, and only that head, with the landing commit through a pinned replace
  (`Remote::replace`, behind `check_replace`), then judges the head and merges guarded with the landing commit
  as before. The early facts are kept beside the job's directory, which `go` removes when it finishes.
  `Athena::go` and the CLI call sites are unchanged.
- The 'fmt, clippy, tests' CI job reuses its own earlier pass for unchanged governed content (D121).
  `cargo run -p xtask -- fingerprint` prints athena-git's governed-content fingerprint of `HEAD` (it ignores
  `records/` and owner paths), and `xtask ci-cache check|mark|report` hold the decisions. `ci.yml` looks up
  `ci-pass-<fingerprint>` with `actions/cache` before setup; a marker naming the fingerprint skips setup and the
  checks and reports the fingerprint and matched key in the log and step summary; otherwise the full job runs and
  the marker is saved only after the checks pass, on pull-request branches too (GitHub keeps those entries on
  their branch; the shared toolchain, registry and target caches are still saved only from the default branch).
  `xtask` now depends on `athena-git` (`docs/architecture.md` updated). Landing median before: 15.4 minutes over 33
  jobs, 2026-10-23 to 25; the figure after is not yet measured.
- A shared test fixture for the records-history cutover (D111, D120): `athena_core::test_support`, compiled
  only for tests and the `test-support` feature of `athena-core`. `CutoverFixture::build` makes a scratch
  repository with a bare remote and this history, all through Athena's own writers: a bootstrap commit; one job
  read, dispatched, verified and landed the old way by `ask` and `go` (with its trailers and no landing record);
  then the cutover job, whose change sets `[history] cutover_job`, landed through `gh::land_pr` with the real
  records sink, so the landing intent, landing record, import with manifest and legacy-exempt record are on
  `athena/records`. Only the host is faked. `athena-cli`'s `tests/common/mod.rs` has `cutover_fixture()` and
  `athena_check()`; `tests/cutover_fixture.rs` pins the shape and runs `athena check --history` and
  `athena check --attribution` on it. The trailer job and job 7 part 2 reuse it from `athena-cli` tests with
  those helpers, and from `athena-core` tests by passing their own capabilities and scripts in a `CutoverSpec`.
  The module text explains how. No production behavior changes.
- The records-history cutover (job 7, part 1, of `docs/design/records-history.md`, sections 4 and 10, D111,
  D119). `athena.toml` `[history]` gains an optional `cutover_job`; `C0` is the host commit of that job's landing
  record on `athena/records`. When `athena land --pr` lands that job, after the landing record it imports
  `records/` at `C0` (one commit with `import-manifest.json`, checked by a self-check) and writes the
  legacy-exempt record from `[history] exempt`. The reconcile step that `athena land` and `athena status` run
  first repeats this when the landing is on the branch but the import is not, and writes nothing the second time.
  `athena check --history` judges commits up to and including `C0` by the old rules and later commits only by the
  attribution check, once the branch shows the import; before that it behaves as it did and prints a note that the
  cutover is pending. The required CI job keeps its name, "the full history", and fetches `athena/records` before
  the check (not on pull requests). Commit-message trailers are still written.
- Request priority. A line `Priority: high`, `Priority: normal` or `Priority: low` (any case) in a request's
  words sets its priority; no such line means normal. `athena plan` and `athena drain` order by dependencies
  first, then priority, then rung, then age, so a newer high-priority request runs before older normal ones
  (D118). A high request's prerequisites are pulled forward with it. `athena plan` prints a `priority` line for
  every item, and `athena status` marks a request that is not normal with `priority high` or `priority low`.
  Requests with no priority line keep today's order.
- Incremental attribution checking with checkpoint records (job 6 of `docs/design/records-history.md`, section
  9, D111). A passing `athena check --attribution` (on the main branch, with `CI` unset and no
  `--no-checkpoint`) and `athena land` after its landing record append a `checkpoint` record to the local
  `athena/records` with the records writer. It names the last passing main commit, the records tip it was
  judged against, and the check version (`CHECK_VERSION`). It is never pushed by the check. A later check
  judges only main's commits and the records added since the newest checkpoint (newest in records-branch
  first-parent order); intents and landings are still looked up across the whole records tip, because a
  checkpoint can fall between a landing's intent and its landing. It runs a full replay, and says why, when
  there is no checkpoint, the check version differs, or the checkpoint names a commit that is not on main.
  `--full-replay` ignores checkpoints, judges everything and fails if the newest checkpoint names a commit
  the replay fails or one that is not on main. A failing check, or one with a pending commit, writes no
  checkpoint. CI never writes one: the workflow token stays `contents: read` and the check writes nothing
  when `CI` is set; its attribution job runs the incremental check on pushes and `--full-replay` on the
  weekly schedule. Every run prints the mode, seconds taken, and the commits and records judged (text and
  `--json`). New in `athena-git`: `audit_history_since`, `newest_added_under`, `files_added_between`.
  Timing, **measured on the synthetic fixture** of 200 landings (one commit, one intent record and one
  landing record each; test `attribution::tests::timing_on_synthetic_200_landings`, debug build, one run on
  this machine): full replay 1.731 s (200 commits, 400 records); incremental run after one more landing
  0.145 s (1 commit, 2 records). Seconds vary by machine and are printed, never asserted. The timing on this
  repository itself is taken after landing, outside this change.
- The legacy rule of the attribution check (job 5, part 2 of `docs/design/records-history.md`, sections 4
  and 10, D111): `athena_gate::legacy::check_attribution_with_legacy`. For main's commits up to and
  including a cutover commit `C0`, the existing history check judges them, with its exempt list read from
  `legacy-exempt.json` on `athena/records` instead of `athena.toml`'s `[history] exempt`
  (`check_history_with_exempt`; `check_history` is unchanged). Commits after `C0` keep the records-only rule.
  `C0` is a caller-supplied parameter; nothing chooses it, and no command or CI job calls the rule yet.
  `legacy_exempt_record` builds the record from `athena.toml`'s seven exempt entries and the reasons in its
  comments, and `legacy_exempt_change` the change that would write it; nothing is written to the branch. A
  records history in which `legacy-exempt.json` changed is a finding, and the records writer refuses an
  added entry.
- `athena check --attribution`, the records-only attribution check on main (job 5, part 1 of
  `docs/design/records-history.md`, sections 5.2, 6 and 10, D111). It reads only `athena/records` (the local
  branch, else `origin/athena/records`) and main's first-parent commits, never a commit message. Starting at
  the commit the earliest landing-intent expects as its base (the anchor, not itself judged), each later
  commit must be named as `host_commit` by a landing whose intent matches it (head tree equals the commit's
  tree, expected base equals its parent). A commit with a matching intent and no landing passes as pending
  for 15 minutes from the intent and then fails; any other commit fails as unattributed, and its sha is
  printed. A missing records branch, no landing-intent, an unparseable record, diverged local and remote
  records refs, and a records commit that drops or changes a file of its predecessor (not a fast-forward)
  are findings too. Exit 2 on a finding. It conflicts with `--history` and `--pr-head`. A new `attribution`
  job in `.github/workflows/ci.yml` runs it on pushes to main and on schedule after
  `git fetch origin athena/records:athena/records`; it does not block merging. Code:
  `athena_gate::attribution`, `athena_git::records_branch::{resolve_tip, audit_history}`.
- `athena check --pr-head <base> <head>`, the pre-merge check on a pull request (job 4, part 1 of
  `docs/design/records-history.md`). It passes only when every commit between the base and the head is a
  verified job landing whose prediction (the accepted reading) was recorded before the work, a declared
  intervention made before the last landing, or a records-only commit, and the head's governed content equals
  what the last landing verified. Otherwise it exits 2 and prints each offending commit's sha and the reason;
  all offending commits are listed, not only the first. A declared intervention after the last landing fails,
  because a squash of it is not a valid landing until the cutover. A new `pr-head` job in
  `.github/workflows/ci.yml` runs it on pull requests; it does not block merging yet and becomes required at
  the cutover (job 7). Classification is `land::classify_commit`, the per-commit step of `land::pr_commits`
  (whose results and messages are unchanged); `athena_gate::invariant::prediction_problem` is now public so the
  check applies the same prediction-order rule as the gate. Tests: `crates/athena-core/src/pr_check.rs`.
- A retry starts the producer from the rejected candidate, not the base, when every check of the rejected job
  passed and every unmet criterion is a content criterion; the producer is sent only the verifier's findings.
  Any other rejection (a failed check, an unmet or unverified behavior criterion, no candidate tree, a failed
  or interrupted job, a reading mismatch, admission violations) still starts from the base, and so does a
  retry after other work landed (a path outside `records/` differs between the rejected job's base and the
  retry's prediction commit), because the old candidate would undo that work. Root cause: the retry always
  rebuilt the producer's snapshot from the base, redoing code that had passed every check.
  The new candidate is still its change list against the original base, then admission, fingerprint, the full
  checks and the verifier, so landing is unchanged. A seeded producer that changes nothing fails as "the
  producer made no change". Earlier CHANGELOG or decision text that says a retry always starts from the base
  is superseded by this entry and by D117 in `docs/decisions.md`. Callers and writers touched, with the test
  that covers each:
  - `qualifies_for_tree_retry` and `tree_retry_seed` (new, `crates/athena-core/src/reading.rs`):
    `only_a_rejection_with_every_check_passed_and_content_criteria_unmet_qualifies` and
    `the_seed_is_found_from_the_request_and_carries_redacted_findings`.
  - `Athena::tree_seed` and `Athena::dispatch` (`run.rs`, the seed and the brief):
    `a_content_only_rejection_retries_from_the_rejected_tree` and `a_changed_base_retries_from_the_base`.
  - `Athena::produce_and_verify` (`run.rs`, the snapshot and the empty-candidate test):
    `a_content_only_rejection_retries_from_the_rejected_tree` (full checks, verifier, landing) and
    `a_seeded_retry_that_changes_nothing_fails_as_an_empty_candidate`; the base-start cases are
    `a_failed_check_retries_from_the_base`, `an_unmet_behavior_criterion_retries_from_the_base` and
    `a_failed_job_retries_from_the_base` (all in `crates/athena-cli/tests/retry.rs`).
  - `Snapshot::create` with the new `SnapshotRepo::BaseThenTree`, and `Snapshot::unchanged_since_seed`
    (`crates/athena-git/src/snapshot.rs`): `a_seeded_snapshot_diffs_against_the_base_and_notices_an_untouched_seed`
    and `a_snapshot_without_a_seed_is_never_unchanged_since_seed`.
  - `producer_brief` (a retry section and a working-directory paragraph) and `reader_brief` (the base-start
    sentence is now conditional), in `crates/athena-context/src/briefs.rs`:
    `a_seeded_producer_brief_carries_the_findings_and_says_the_work_starts_from_the_candidate`,
    `an_unseeded_producer_brief_is_a_base_snapshot_without_a_retry_section` and
    `reader_briefs_carry_the_earlier_reading_corrections_and_the_discard_notice`.
  - Doc text only: the retry paragraph of `README.md` and the retry item of `crates/athena-cli/src/drain.rs`.
  - Commands run: `cargo test --locked -p athena-git seed`, `cargo test --locked -p athena-context`,
    `cargo test --locked -p athena-core --lib -- only_a_rejection the_seed_is_found`,
    `cargo test --locked -p athena-cli --test retry`, `cargo fmt --all --check` and
    `cargo clippy --all-targets --locked -- -D warnings` (all passed), and `cargo test --locked --no-fail-fast`
    on the whole workspace. That run had two failures, both caused by this change and both fixed: the backtest
    of `docs/decisions.md` (a bare "supersedes" phrase in the new decision) and
    `retrying_a_retry_carries_the_original_request_redacted` in `crates/athena-cli/tests/lifecycle.rs`, whose
    second attempt wrote the same file content as the seeded tree and so, correctly, failed as an empty
    candidate; its second attempt now writes different content. After the fixes,
    `cargo test --locked -p athena-cli --test backtest` and the lifecycle test named above passed; the whole
    suite was not run a second time.
- `LandingCommit` in `crates/athena-data/src/history.rs` has a required `kind` (`job_landing`,
  `declared_intervention`, `records_only`). `job` and `verification` are now optional and omitted when absent;
  `Landing::validate` requires both for `job_landing` and refuses them for the other two kinds. `GitLandingRecords`
  sets the kind of each commit from its content (see "Changed" below).
- The reconcile step of `docs/design/records-history.md` §8.1 (D111, job 3 part 2), in
  `crates/athena-core/src/reconcile.rs`. `athena land` and `athena status` run it first. It walks main's
  first-parent commits after the later of the last landing record and the first landing intent's expected base,
  and for each commit that no landing record or declared intervention names: (1) a landing intent whose head
  tree equals the commit's tree and whose expected base is the commit's parent gives the landing record, with no
  host call (the repair of a crash between the host's merge and the landing record); (2) else the host is asked
  which pull request merged the commit, and the landing is written only if a landing intent records that pull
  request and head; (3) else the commit is reported as unattributed and nothing is written. A host that is
  unavailable, or names no pull request, gives unattributed; Athena never guesses. With no records branch, or
  no landing intent on it, it does nothing and says so. It never fails the command: `athena status` shows the
  findings (and in `--json`), `athena land` prints them before it goes on. Known gap: a crashed landing that a
  later landing has already passed lies before the bound and is not repaired. A pull request merged with no
  landing intent stays unattributed. A rebase that replays several commits leaves the other commits
  unattributed. Declared interventions are read from `declared-interventions/` on the records branch, which
  nothing writes yet.
- `athena land --pr` now writes the records of `docs/design/records-history.md` §5.2, §5.3 and §6.1 (D111, job 3
  part 1). `gh::land_pr` writes a landing-intent record (PR number, head sha and tree, the remote default
  branch's tip as expected base, job ids) to `athena/records` on the remote **before** asking the host to merge,
  and a landing record (host commit, merge method, each commit with tree, job and verification, intent id)
  **after** the merge is confirmed. The landing's records commit takes the pull request's head as second
  parent. Every commit between the remote base and the PR head is classified from its content (see "Changed"
  below); one that no record covers is an error naming its sha, and nothing is recorded. A merge the host did not confirm writes no
  landing and adds a warning to the report that names the intent; reconciliation (§8.1, job 3 part 2)
  repairs it, see the entry above. `GitLandingRecords::for_remote` builds the real sink and `Athena::land_pr` always uses it.
  `RecordsWriter` gained `append_to_remote` (built on the remote tip, pushed with an expected-tip guard,
  local branch moved only after the push, bounded retry) and `sync_from` (reset the local branch to the
  remote). `PrHost::merge` now returns the merge method used, and `PrReport` has a `warnings` list.
- `records_import` in `athena-core` (`crates/athena-core/src/records_import.rs`): the importer of
  `docs/design/records-history.md` §4 and §10 item 2 (D111, job 2). It copies every file under `records/` at a
  commit `C0` into one commit on `athena/records` with `import-manifest.json` (each path, its blob id and
  SHA-256), then re-reads the commit and fails on a missing, changed or extra file or a count mismatch. A
  second import is refused. It exists and is tested on scratch repositories; it is not wired into the
  pipeline, the CLI or CI, and has not yet been run against main.
- `host_rules` in `athena-core`: a read-only check of the host rules that `docs/design/records-history.md` §3
  requires, as the confirmation named in §10 item 1 (D111, part 3 of job 1). It reads
  `repos/{owner}/{repo}/rules/branches/{branch}` with a plain GET for `athena/records` and `main`, and reports
  force-push forbidden, deletion forbidden and up-to-date required as in force, not in force, or unknown (a
  failed call or unreadable reply). It sees rulesets only; classic branch protection is not visible through
  that view. It changes no host setting and is not yet wired into a command.

### Fixed

- The wait before the landing push now waits only for the early candidate's `fmt, clippy, tests` check run.
  It used to stop at the first failed workflow run, but the candidate's history and pull-request-head jobs
  always fail (a candidate is not a landing), so it never waited for the job the cache serves and the landing
  ran the full suite again. That job completing ends the wait; that job failing, or being absent, pushes at
  once; the other jobs' results are ignored. The step and the bound are unchanged.
- `athena check --history` after the cutover no longer fails every pull request. On a head that main does not
  hold, a pull request's own commits after `C0` (the range from the merge base with main to the head) are judged
  by the pre-merge rule (records only, a declared intervention, or a job landing whose verification is in its
  tree), and only main's commits are judged by the attribution rule, which needs a landing record. Before this,
  the whole range went to attribution, so PR #175 failed the required "the full history" check with 50
  violations, each "no landing record names it and no landing-intent matches its tree". A head that is main or
  part of it, and a checkout with no main or no usable merge base (a note says so), are judged as before. The
  pre-merge rule now lives once, in `athena_gate::invariant::classify_pre_merge`; `land::pr_commits` calls it
  and its messages are unchanged. The CI history job fetches `main` and `athena/records` on pull requests too.

### Changed

- The producer deadline `producer_timeout_s` in `athena.toml` rises from 1800 to 3000 seconds. Six producer runs
  since 2026-10-24 hit the 1800 s deadline and lost all their work, several while doing legitimate work whose
  targeted test builds take 5 to 10 minutes (as reported). Splitting jobs, a faster suite and keeping work on
  timeout are queued. See D124.
- CI (`.github/workflows/ci.yml`) runs a push only for `main`, not for every branch, so a pull request branch gets one
  run per commit: the `pull_request` run, in the pull request's own cache scope. Before, each commit also ran a push
  run that missed the cached pass; on PR #185 the two push runs each took the full 16 minutes and landing waited
  17m51s (timings from the request). Pushes to other branches, including `athena/records`, no longer start CI. The
  `pull_request`, `workflow_dispatch` and weekly schedule triggers are unchanged. See D125.
- `land::pr_commits` classifies each commit of a pull request (`remote_base..head`) from its content, not from
  an `Athena-Job` trailer (`docs/design/records-history.md` §5.3). Each commit is judged against its first
  parent under the first parent's exclusion rules, by the first rule that applies: it adds a job's closing
  records, as `athena_gate::invariant::closing_jobs` finds them, so it is a `job_landing` carrying that job and
  its verification id (the job's `verification.json` must be in the tree; the closing records of more than one
  job are refused); else it adds `records/interventions/<month>/<id>.json`, so it is a `declared_intervention`;
  else, if the governed fingerprint changed, it is refused; else it is `records_only`. The error names the
  commit's sha. `PrCommit` now carries `kind`, `job` and `verification`; `LandingIntent` still needs at least one
  job, so a pull request with no `job_landing` commit gets an error and no intent. Root cause: the old rule
  trusted a line in the commit message that nothing checked, and a records-only commit (reading, dispatch,
  introspection, owner path, or a blocked job's records) carries none, so a range holding one could never be
  recorded. The gate already decides which commits land a job from the records they add, and
  `closing_jobs` (now `pub`) is the single source of truth for that, so there is no second rule to drift.
  `athena_gate::invariant::added_interventions` is the content-only twin of the gate's trailer check for
  declared interventions; the gate's own check is unchanged.

  Callers of `pr_commits` and writers of landing records, each with what covers it:
  - `gh.rs` `GitLandingRecords::commits` (the only caller of `pr_commits`; `intent` and `landing` both use it):
    now maps `PrCommit` to `LandingCommit` and validates each. Covered by `land::tests::*` (classification and
    refusals), `gh::tests::records_flow::commits_carry_their_kind_job_and_verification_and_pass_validation`,
    `records_flow::a_pull_request_that_lands_no_job_has_no_intent`,
    `records_flow::a_governed_commit_no_record_covers_is_named_and_nothing_is_recorded_or_merged`, and
    `records_flow::land_pr_writes_the_intent_then_the_landing_with_the_head_as_second_parent`.
  - `reconcile.rs`, which writes landing records through `GitLandingRecords`: no production change; its test
    fixture `World::pr_head` now builds a real job-landing commit, one job per pull request. Covered by
    `reconcile::tests::*`.
  - `crates/athena-cli/tests/reconcile.rs`: the fixture's pull request head was a commit with only a trailer; it
    is now one shared helper, `pr_head`, that builds a real job-landing commit. Covered by the two tests in that
    file.
  - `run.rs` `retry_landing`: no change. It does not call `pr_commits` and writes no landing record; it retries
    the local landing of a blocked job and adds `outcome-landed.json`. The commit shape it produces is the one
    `land::tests::a_blocked_outcome_is_records_only_and_the_later_landed_outcome_is_the_landing` covers.
  - `crates/athena-cli/src/drain.rs` `PrLander`: no change, for the same reason; it lands through
    `Athena::land_pr`, which reaches `pr_commits` only through `GitLandingRecords::commits`.
  - `athena-gate` `invariant.rs`: `closing_jobs` made `pub`, `added_interventions` added; covered by
    `invariant::tests::added_interventions_lists_the_records_a_commit_adds_whatever_its_message_says` and the
    existing gate landing tests.

  Commands run: `cargo test -p athena-core land::`, `cargo test -p athena-core gh::`,
  `cargo test -p athena-core reconcile::`, `cargo test -p athena-core`, `cargo test -p athena-cli --test
  reconcile`, `cargo test -p athena-gate`, `cargo clippy --all-targets --locked -- -D warnings`,
  `cargo fmt --all --check`, and `cargo test --locked`.
- The producer brief gains a "criteria_check: copy the line" section listing every accepted criterion as a bare
  line, with the instruction to report one entry per criterion, in order, with evidence, including criteria
  already satisfied (D116). First reports retyped criteria from memory and drifted from the wording
  `unmet_criteria` matches, so most producers were sent back once. The send-back text is now `send_back_text` in
  `athena-core` and says to copy the line; the shared producer prompt line is shorter. The send-back rate before
  the change could not be measured (records absent from the producer's copy), and no job has run since.

- The change verifier prompt now says each recorded fmt, clippy or test check it cites goes in that criterion's
  commands list, exactly as shown under "Checks Athena ran on this tree", and that quoting it only in evidence
  text is not enough. Reason: job 20261024-033935-c4w4 quoted its checks in evidence text with an empty commands
  list, and D43 (`verify.rs`) reads only the commands list, so the criterion was rejected. Some unrelated
  wording in the same prompt was shortened to stay inside the verifier's token budget. No code change.
- A cited command now counts as seen running if the verifier ran it, or Athena ran and recorded it on the same
  candidate tree and it passed (D115, amending D43). A failed record, a record for another tree, and a
  placeholder with no exit code still leave the command unseen. Reason: job 20261024-033933-ta60 was rejected on
  "cargo test passes for the workspace" while Athena's own test run on that candidate had passed. `judge` takes
  `candidate_tree` and `checks_tree`; unit tests cover the passing, failed and other-tree cases.
- The producer is no longer required to run the full suite (D113, amending D95 and D103). The producer prompt
  says to run targeted tests (`cargo test -p <crate> <filter>`) while working, that Athena runs fmt, clippy and
  the full suite on the candidate, and that the producer runs the full suite at most once. `produce_and_verify`
  sends a report back only for unmet or unreported acceptance criteria; the `producer-report-gaps` note no longer
  tells the verifier to run the suite. Reason: a run takes 9 to 11 minutes, and job nvbb ran the suite six times
  and hit its 1800 s deadline. Athena's own checks on the candidate and the verdict logic are unchanged. The fake
  producer reports no checks, and the lifecycle and job_plan tests cover the new behavior.

### Added

- `athena-git` gains `records_branch`, the writer of the `athena/records` branch (§8.2, D111, build job 1 of
  `docs/design/records-history.md` section 10). It appends opaque files keyed by path as one commit, built on
  the tip it read and published with `git update-ref <ref> <new> <expected>`, a compare-and-swap, so every
  update is a fast-forward. A rejected swap re-reads the tip, re-checks the files and retries, up to 8
  attempts, then returns a `Contended` error. The first commit is an orphan. The branch is append-only: a
  changed, deleted or renamed path is refused, and the same bytes at an existing path are a no-op that returns
  the current tip. Nothing calls the writer yet. Tests cover two threads writing at once, a deterministic stale
  tip with replay, the refusals, orphan history and the attempt bound.
- `athena-data` gains the six record types of the records branch, schema and validation only (D111, build job 1
  of `docs/design/records-history.md` section 10): landing-intent, landing, intervention (declared), checkpoint,
  legacy-exempt and import-manifest, in the new `history` module. Each has a schema tag, unknown fields denied,
  and a `validate` that rejects empty required fields and any sha that is not 40 lowercase hex. The declared
  intervention uses `athena.declared-intervention/1` so it does not collide with the existing
  `athena.intervention/1`. The writer and the host-rules check are later jobs; nothing reads or writes the
  records branch yet, and `records/` on main and the history check are unchanged.

- `docs/spec.toml`, the first layer of the cohesive spec (D114): sourced requirements for BRIEF.md "Project
  Olympus" sections 1 to 6, each with verbatim quotes under their headings, and `xtask/tests/spec.rs`, which
  fails on a quote not found under its heading, a duplicate id, a missing `supersedes` target, a requirement
  without a source, or an uncovered R1 to R8 or section 1 to 5 (enforcement row M33). Sections 7 to 10, the
  governing philosophy and the 2026-10-17 addenda follow in a second job.

- The change verifier prompt now tells verifiers to cite the recorded fmt, clippy and test results under "Checks
  Athena ran on this tree" instead of rerunning the full suite, and to run a check only if its record is missing or
  failed. On 2026-10-18 verifiers rerunning the full suite (about 11 minutes) timed out.
- A `mistake` intervention category (`athena intervene --category mistake`). `athena status` and `athena audit`
  (and their JSON) count mistakes per class of work and per cause, in a `mistakes` field apart from
  `interventions_by_category`, and list the prevention (a check, knowledge, or a design change) proposed for
  each cause; mistakes with the same cause share one proposal. Introspecting a mistake asks the model for the
  check or knowledge that would have prevented it. Records with category `other` whose text starts `Mistake:`
  count as mistakes too and are not rewritten. `athena audit` prints the mistake report even when no job audit
  is produced.
- Closing a job deletes its directory, build cache included (11 to 12 GB each), on every closing path (landed,
  failed, rejected, abandoned, a close of an interrupted job, a close while blocked), and prints the space
  reclaimed, for example `reclaimed 11.4 GB`. A removal that fails prints `warning: could not remove <path>`
  and no reclaimed line, instead of passing silently; the close still succeeds. A running or blocked job keeps
  its directory. Sharing one target directory across jobs was considered and not adopted (decision D112).
- `docs/design/records-history.md` and decision D111: a design (no code) for moving Athena's records onto
  their own history, a separate-root branch in the repository, with migration by copy, attribution of main's
  commits from records alone, and an eight-job build plan.
- D111 accepted under Sri's delegation (`BRIEF.md` addenda of 2026-10-23), with three changes: the history is
  the branch `athena/records` with its own root, not the custom ref `refs/athena/records`, so the host can forbid
  force-pushes and deletion and a plain clone carries it; a new section lists the readers of `records/` and how
  each reads from the branch after the cutover (job 7); and the pre-merge status is stated to depend on the host
  requiring branches to be up to date before merging. Open points filled: pending window 15 minutes, cutover
  after build job 6, two weeks between job 7 and job 8.
- Before the producer starts, Athena runs the capability's configured checks on the base commit and records
  each one's name, pass or fail, exit code and bounded redacted output tail in a new per-job record,
  `athena.baseline/1` (`baseline.json`). A check that fails, times out or cannot start is recorded as failed
  and never stops the job. The baseline is recorded only: verification judges as before, and part 2 will use
  the record at verification.
- Verification now uses the baseline. A check that already failed on the job's base commit and fails again is
  marked pre-existing in its note in `verification.json`; it no longer rejects the job. A check that passed
  on the base, or has no baseline entry, still rejects it, and a missing, empty or could-not-run baseline
  excuses nothing.

- `athena land --pr` no longer gives up at the first red check. It waits until the failed workflow runs
  complete (GitHub refuses to re-run a run in progress), re-runs the failed jobs once with
  `rerun-failed-jobs`, and waits again, within about twice the old wait. Green then merges as before when
  `merge_via_rest` is on; red or pending after the re-run merges nothing and is never re-run again. The
  report names the failing test (from the failed job's log), in the text and in `--json` (`failing_test`,
  `reruns`), whether or not a re-run happened. See `docs/design/native-pr-landing.md` §5.8.

### Fixed

- `athena land --pr` now judges the checks of the pull request's current head and guards the merge with
  that head. Before, it judged the job's own commit and force-replaced a different remote head with it, so
  after a fix was pushed to PR #149 (job 20261018-145008-k7fq) land kept reporting the old commit's failure
  though the new head was green. The replace path is removed: nothing can overwrite a newer head. Until the
  records-history build (D111) lands, a squash of a landing plus any later commit is not a valid landing
  (squash 02837e0 broke the history check), so land refuses when the head is anything other than the job's
  landing commit, declared intervention or not. The refusal names the head's check state, each extra commit
  and why, merges nothing and exits nonzero.

- When one check fails, the verifier now still runs, so every acceptance criterion gets its own result in the
  verification record instead of none. The final verdict still fails on that check.

- Job planning no longer crashes `athena go` when a plan lists a directory. The first planned job
  (20261017-204355-358k) listed `docs/`; `Git::show_file` checked existence with `git cat-file -e`, which
  succeeds for a tree, and then read it as a blob, failing with `git cat-file blob <base>:docs/ failed`.
  `show_file` now returns `None` for anything that is not a blob, so no caller can crash on a directory.
  Athena's plan checks also give a major finding, which sends the plan back to the planner, for a planned path
  that is empty, absolute, contains `..`, ends in `/`, or is a directory in the base. `[job_plan]` is
  enabled again in `athena.toml`; it had been turned off by hand after the crash.

### Changed

- Job planning is on for this repository (job 5b of `docs/design/job-planning.md`). `athena.toml` now has
  `[job_plan]` with `enabled = true`, planner and critic caps of $0.75 each, 600 s timeouts and at most 3
  rounds, so a change job gets a planner and a critic before its producer. Set `enabled = false` to turn it
  off. Decision D110 in `docs/decisions.md` records the alternatives, the keep rule and the reversal. Tests
  that need the unplanned path strip the section (test-only edits in `crates/athena-cli/tests/common/mod.rs`,
  `crates/athena-data/src/config.rs` and `crates/athena-core/src/run_pin_tests.rs`).
- The firstmate explainer page answers the open newcomer findings. "Agent" is firstmate's own deciding AI and
  "worker" is the separate AI tool that does a task, and the page says that "decided by agent" means the
  former; no agent-decided trigger names another decider's event (the t4 trigger now only says the agent runs
  teardown, and the landing is a code-checked guard). The t10 card explains why a yolo merge is drawn Ready to
  Ready while t4 reaches Done, citing claims c12, c13 and c29. The `terminal-success` tag shows as "ends the
  task" and the states lead-in explains Reopened. Finding f2 is removed and the `model-limit` and
  `could-not-run` finding tags get plain labels. "In scope" is defined in the start terms and the glossary
  (the cited instruction gives no test for it, and the page says so). A "Next step" link near the top points
  to the Next steps section. `xtask/src/site.rs` has tests for each.

### Added

- Job planning in `athena status`, and a recovery fix (job 5a of `docs/design/job-planning.md`). A job that went
  through planning shows "plan accepted r<n>" or "plan stopped r<n>" on its status line, the summary shows how
  many planned jobs the first round accepted and stopped, `athena status <job>` lists each round with its
  verdict and findings, and `status <job> --json` carries the plans and critiques. A job that was not planned
  prints and serializes exactly as before. `athena close` no longer adds a "missing producer" invocation for a
  job whose process died during planning: it records the planner and critic invocations it has and nothing for
  the producer, which never started. A job with no trace of any invocation still gets the missing producer.
- The revise and stop paths of job planning, and Athena's own checks on a plan (job 4 of
  `docs/design/job-planning.md`). Planning now runs up to `[job_plan] max_rounds` rounds (default 3). A revise
  sends the planner a revision brief that quotes the previous plan and every finding. Reject, a critic that
  judges the reading misread the request, or a revise in the last round stops the job: it fails through
  `failure()` with the reason "planning stopped before any code was written:" and the findings, with every
  plan and critique committed and no producer or verifier run. A job stopped in planning scores its
  `verification_passes` event as unknown, not as a failed verification (review finding F11); the scoring rule
  is in `athena-score`. A retry's carry quotes the findings of the last critique that stopped the job, not
  only the outcome reason (F11). Before each critic call, `admission::plan_findings` checks the plan at no
  model cost: one demonstration per criterion; for a behavior criterion, `fails_without` and a command the
  verifier's grant allows (`athena_agent::policy::evaluate`); files to modify exist and files to create do
  not; a governance file must be listed and named (`governance_change_is_listed`) or the finding is major;
  any other path outside the reading's deliverables is a minor finding. A major finding writes an Athena
  critique with no critic invocation and sends the plan back. A critic that accepts while holding a major
  finding is treated as a revise, as `verify::judge` does. `crates/athena-cli/tests/job_plan.rs` covers each
  path with scripted planner and critic turns.
- The verifier receives an accepted plan's demonstrations and planned files (job 3b of
  `docs/design/job-planning.md`). When a job has an accepted plan, `produce_and_verify` builds the verifier's
  brief with `verifier_brief_with_plan` from `VerifierPlan::from_plan`, for both the stored
  `brief-verifier.md` and the live brief, and `verification.json` lists "planned demonstrations and files"
  among its inputs. The plan's approach, decision reasons and rejected options never reach the verifier (review
  finding F5). Without a plan the brief and inputs are unchanged. `crates/athena-cli/tests/job_plan.rs` now
  proves the accept path end to end: roles run reader, planner, critic, producer, verifier; the producer's
  prompt holds the planned files and demonstration commands, with its section hash matching the plan record;
  and the verifier's brief holds the demonstrations and files but none of the reasoning.
- The planning round, threaded through dispatch behind `[job_plan] enabled = true` (job 3a of
  `docs/design/job-planning.md`). For a capability that does not pin a repository, `dispatch` runs one planner
  and one critic invocation after the prediction commit and before the producer, accept only: a critic that
  revises or rejects fails the job with "planning stopped before any code was written" (revising is job 4). The
  round seeds the `Closing` that `produce_and_verify` now continues from, so the invocations are numbered
  reader, planner, critic, producer, verifier, and the landing commit holds `job-plan-1.json`,
  `critique-1.json` and every invocation record (review finding F1). `spent` is recomputed after planning, so
  the producer-and-verifier budget check counts what planning cost, and a job left too little stops before
  the producer naming the budget. The producer's prompt is `brief-producer.md` plus the rendered plan section
  (`producer_prompt_with_plan`), the send-back is built from that same prompt, and the plan record's
  `producer_section_sha256` is the hash of that section (F6). With `[job_plan]` absent or off, and for a
  study, roles and records are unchanged.
- The planner and critic prompts, schemas and briefs (job 2 of `docs/design/job-planning.md`), as pure functions
  that nothing calls yet, so behavior does not change. `prompts/planner.md` and `prompts/critic.md` are
  registered as `PLANNER_FRAME` and `CRITIC_FRAME`. `outputs.rs` gains `PlanOutput` and `CriticOutput`
  (`plan_schema`, `critic_schema`), which forbid extra properties at every level; the critic's verdict is
  `accept`, `revise` or `reject`. `briefs.rs` gains `planner_brief` (a revision quotes the previous plan and
  every finding), `critic_brief` (the demonstrations and Athena's findings, nothing of the planner's cost or
  commands), `render_plan_section` (the producer's deterministic "Job plan (accepted, round r)" section) and
  `verifier_brief_with_plan`, which adds only the demonstrations and the planned file list, never the approach,
  reasons or rejected options (review finding F5). `verifier_brief` is unchanged and a test pins its output.
- The schema for job planning (job 1 of `docs/design/job-planning.md`), with no change in behavior. Records
  `athena.job-plan/1` (`<job>/job-plan-<round>.json`) and `athena.critique/1` (`<job>/critique-<round>.json`),
  documented in `docs/records.md`; roles `planner` and `critic` for invocation records; `FindingSource::Critic`
  (review finding F10); and an optional `[job_plan]` section of `athena.toml` (`enabled`, false by default,
  `max_rounds`, `planner_usd`, `critic_usd` and two timeouts) that nothing reads yet. A round-0 record, and a
  critique that accepts while holding a blocker or major finding, are refused. The section is left out of the
  serialized configuration when absent and reset in `reading_inputs`, and a test pins the digest of this
  repository's `athena.toml` computed before the change, so no reading's `config_sha256` moves (F16). The fake
  driver gained a planner that gives one demonstration per criterion and a critic that accepts, and the
  exhaustive role matches in `retry.rs` and `common/mod.rs` gained arms (F15). Where the code differs from the
  design: the design says Athena decides the critique's verdict, so the record keeps both `agent_verdict` and
  `final_verdict`; a critique's `invocation_seq` may be null for a round Athena's own checks ended; and
  `Records::load` files plans and critiques under `JobRecords.plans` and `JobRecords.critiques`, which the
  design did not name. `athena.toml` and `defaults.toml` are unchanged.
- An independent review of `docs/design/job-planning.md`, `docs/design/reviews/job-planning-review-1.md`. It
  checks the design's code claims against the source, the order and size of its five build jobs, and the keep
  rule, and ends with the verdict "build after the listed fixes" (0 High, 11 Medium, 10 Low findings).
- A small shared vocabulary, `docs/ontology.toml`, with seven terms that caused misreads (planning, job,
  Athena, Hermes, product versus system, landed, Sri). Each has a definition, the misread behind it, sources
  and relations. `crates/athena-cli/tests/ontology.rs` checks that sources exist, relation targets are defined
  and terms are unique. See D109 in `docs/decisions.md`.

### Changed

- An interrupted job can be retried and is drained. A job that was dispatched, has no closing record and has
  no process working on it (a machine restart killed it) is accepted by `athena retry`, which carries its
  original request without needing a verification or outcome record; a job whose process is still running is
  refused with "is running". `athena drain` lists such a job as work (on the drained channels only), retries
  it as its first attempt and runs the retry, and does not list it again once a retry names it. The
  `athena status` next step and the `athena go` message for an interrupted job name `athena retry` beside
  `athena close`.
- Generated commit subjects and job titles are cut at word boundaries, not mid-word. The intervention
  commit subject, a reading's title and the title fallback from the request share one helper,
  `truncate_at_word`, still at 72 characters; a single word longer than that is hard-cut. This fixes n4 of
  `docs/design/reviews/athena-v0-acceptance-1.md`.
- Scoring rules are versioned. A score's `rules` string names its version, `v1` (a cost known only as a bound
  is never provisional) or `v2` (it is, the current version); new scores are written under `v2`. The commit
  gate recomputes each score under the version it records instead of demanding the latest rules, and still
  refuses a score whose rules string is no known version. This lets `athena check --history` pass on scores
  written before the bound-only cost rule, with no record edited. See D108 in `docs/decisions.md`.
- A producer stopped by the kill switch is recorded as `killed`, not `error`, even when the child died
  before the driver's own check; and a `cost_usd` quantity score whose execution cost is only a bound is
  marked `provisional` (new `provisional` field, defaulting to false for older `score.json` records), left
  out of aggregates and out of the reference's history. This fixes m8 of
  `docs/design/reviews/athena-v0-acceptance-1.md`.
- The explainer page, after a newcomer's 4/5 rating. "Start here" now has a "Words used first" list that
  defines captain, yolo, green, red, local-only landing and home before they are used; the Glossary gains
  green, red and home and is sorted alphabetically by the generator; each design-choice card (ra1 to ra6)
  has a short title (`rationale_titles` in the study's `intro.json`); the lede explains the study id; claims
  are listed in numeric order and a claim lists each source location once. The sorting and de-duplication are
  in `xtask/src/site.rs`, so they hold for any study, and generator tests cover them.

### Fixed

- `athena audit` of a landed job whose candidate commit is missing (candidate commits are not in a fresh
  clone) read nothing: the auditor got an empty `outcome/` folder, yet the model call was paid for and an
  audit was recorded. The auditor now reads the changed files from the candidate commit if it exists, else
  from the commit on the current branch whose message has the trailer `Athena-Job: <job id>` (the squash
  commit that landed the job). If the job changed files and none can be read, `athena audit` stops before any
  model call with an error naming the job and the commits tried, and records nothing. `athena-git` gains
  `Git::commit_exists`; `Git::show_file` is unchanged.

### Added

- The auditor role and `athena audit [JOB]`. A model judges a job's real outcome (its request, how it ended,
  and the files it changed as they stood in its commit) against `BRIEF.md` and the owner's goals, never
  against the job's own acceptance criteria, which it is not given. It reads with `Read`, `Grep` and `Glob`
  only. The report is a summary and findings, each citing its evidence; a finding with no evidence refuses
  the report, and the paid invocation is still recorded. A good report is recorded as `athena.audit/1` at
  `records/audits/<YYYY-MM>/<id>.json`, beside the auditor's invocation and role definition; `athena audit`
  prints the findings and the invocation record's path, and `athena status` shows the latest audit. The
  auditor's prompt is protected from jobs only by being a fixed constant (`AUDITOR_PROMPT`); the warden
  request will enforce that by mechanism, and until then the protection is prose-only.
- Routing of the checks by the plan's job kind (item 5 of `docs/design/ci-routing.md` section 10), in
  `athena-core::routing`, called from the job run. The path rule `skip_when_only` still decides what is
  skipped, so a docs, design or study job that changes Rust, `Cargo.toml` or `Cargo.lock` still runs `fmt` and
  `clippy`; a `config` job, or one with a missing or unrecognised kind, never has a check skipped; `test`
  always runs. Kinds other than `build` read a CI result for the candidate SHA through `resolve` (a result for
  another SHA is ignored, a red one fails without a local rerun); a `build` job never reuses a result and is
  flagged as needing the workflow's own run. The run path has no CI result to read yet, so checks still run
  locally; no speedup is claimed.
- CI result reuse keyed by commit SHA (item 4 of `docs/design/ci-routing.md` section 10), in
  `athena-core::ci_result`: a record of the run address, full SHA, per-check conclusions and duration; a result
  for another SHA is ignored; a missing, unfinished, cancelled, skipped or timed-out run, or a green run with a
  workflow file changed, falls back to running the three checks locally once; a red run is a failure and is not
  hidden by the fallback; with no result from either, the outcome is blocked with a named reason. Athena reads
  the record from the platform API (`gh.rs`); the verifier does not. Not yet called from a job run; no
  speedup is claimed.

### Fixed

- Main's "full history" check passes again. Commit `39962ed` (the squash of PR #130) carried two jobs'
  landings, `20261010-154004-60r4` (its PR #129 was closed unmerged) and `20261017-121143-sg0j`, and the chain
  between them is broken, so the check failed on it. `39962ed` is added to `[history] exempt` in `athena.toml`
  with a comment, the same remedy as `ee4b0dd` (D66) and `f2a8453` (D70). Its content skips the invariant; each
  job's own records still get the per-record checks. The chain-landing check itself is unchanged.

- The verifier is told that `records/`, private files and history are absent from its snapshot by design, and
  that their absence is not a finding. Root cause: the verifier prompt named the absent paths but did not say
  their absence was expected, and the verifier brief did not mention them at all, so a verifier could report a
  missing `records/` as a defect. Both now say it, worded as the producer and reader prompts word it. A unit
  test in `crates/athena-context/src/briefs.rs` asserts the brief's statement.

- Drain works its queue after an `athena.toml` change that does not bear on a reading. Root cause, two faults:
  a reading was valid only for the raw bytes of `athena.toml`, so changing `[parallel] max_concurrency` read
  every proposed item again; and when that reading needed accepting, drain recorded "no outcome" and then ran
  `athena retry` on a job that was still proposed ("only a rejected or failed job can be tried again"), which
  counted as a second failure and stopped the drain as "repeated failure". Now a reading is valid for the
  parsed settings that bear on it (`Config::reading_inputs`: everything but `[parallel]` and `[landing]`) and
  the bytes of `defaults.toml`; when a relevant change forces a new reading, `athena go` with `--yes` and drain
  accept it and run the job if its capability, class of work and deliverables are unchanged
  (`reading::same_scope`); a changed scope leaves the item queued as "needs accepting" with the reason, not as a
  failure; and drain tries `athena retry` only after a rejected or failed run. Readings made before this
  change are read again once, because the stored configuration hash now covers the parsed inputs.

- A request's ladder rung comes from what it serves in BRIEF.md and the owner's addenda, not a word list.
  Root cause: `reading::infer_rung` took any touched path, the `change` capability or a word such as "code" or
  "ci" as Implementation, so nearly every request got that rung and age alone ordered the plan, which put the
  2026-10-16 speed priorities last. Now `Lookup` carries the brief's sections (`reading::brief_topics`); a request
  sharing at least two significant words with a requirement heading or an addendum ranks as a brief requirement,
  and a word such as "fix a bug" is no rung alone. Alternatives rejected: a model-chosen rung, and keeping the
  word list. Decision D107.

- Plan grouping ignores the shared append-only files `CHANGELOG.md`, `docs/decisions.md` and `README.md`
  (`docs/design/parallel-jobs.md` section 9). Root cause: `plan.rs` `disjoint` counted them as touched paths, and
  almost every item touches `CHANGELOG.md`, so every parallel group was one item. An item whose only paths are
  shared files is still not grouped. The landing check is unchanged. Decision D106.

### Added

- A bounded parallel drain. `athena drain` runs the independent items of one plan group (no dependency, disjoint
  touched paths) at once, up to the new `[parallel] max_concurrency` in `athena.toml`. The default is 1, which
  is the previous one-job-at-a-time drain, with the same order and retry rules; the schema ceiling is 8. The
  `[parallel]` section in `athena.toml` and its `Parallel` field in `crates/athena-data/src/config.rs` land in
  this one change, and a test (`the_real_athena_toml_parses_with_its_parallel_section`) parses the repository's
  real `athena.toml` through `Config`; the section is set to 1, so it changes no behavior until the user raises
  it. Landing and rating stay one at a time; a failure or refusal stops no sibling already in flight; a stop
  starts no further job; model-call caps in flight are held against the budget. A worker panic is not isolated.
  **Trait changes:** `jev::Evaluate` and `gh::HttpPost` now require `Send + Sync`, so the Athena handle can be
  shared by workers; `RealSteps` takes `Sync` UI and lander references. Two tests that used `[parallel]` as an
  example of an unknown section now use another name. Not built: multi-job `athena go` and the `--pr` phase of
  `docs/design/parallel-jobs.md`.
- CI cache layers and a wall-time baseline command (`docs/design/ci-routing.md` build-plan items 2 and 3).
  `cargo run --locked -p xtask -- walltime` reads job records and prints the median and p90 of
  dispatch-to-outcome time per job kind, with failed and rejected jobs reported separately, a caveat when fewer
  than 20 jobs exist, and an explicit `UNAVAILABLE` when the records lack timestamps (tests in
  `xtask/tests/walltime.rs`). `docs/design/ci-routing-baseline.md` records the "before" figures with each marked
  measured, given or estimate, and how to compute "after". **Governance path changed: `.github/workflows/ci.yml`**
  now restores toolchain, registry and target caches keyed on `rust-toolchain.toml` and `Cargo.lock`
  (`actions/cache` pinned by SHA), saves them only on the default branch, and reports exact, restore key or
  miss; the jobs, their commands and the permissions are unchanged. The design is still not accepted and its
  review is unchanged. Not built: the SHA-keyed result reuse and local fallback (item 4), per-kind routing (5),
  the after comparison (6), the README and decisions entry (7), per-phase timestamps, and `timeout-minutes`.

### Changed

- The landing gate and admission judge a changed `athena.toml` or `defaults.toml` by the candidate's schema
  without building candidate code on the host. Root cause: the landing gate parsed the file with the running
  Athena's compiled schema, so a commit adding a section together with its schema field was refused (job
  20261016-200605-xh54), and the earlier admission fix compiled the candidate's `athena-data` on the host. Now
  `crates/athena-data/tests/repo_config.rs` parses the repository's two files with that crate's own schema; it
  runs in the candidate's own `cargo test`. When a commit changes `crates/athena-data/`, both checks skip
  their parse and rely on that test (one shared rule, `athena_gate::defers_to_schema_test`); otherwise they
  parse with the running schema, which is then the parent's. The host-side builder in admission is removed.
  Design note in `docs/design/roles-and-ladder.md`. Tests in `athena-gate` (`content.rs`) and `athena-core`
  (`admission.rs`).
- Admission judges (superseded by the entry above: the host build was removed) a changed `athena.toml` or `defaults.toml` by the candidate's own schema. Root cause: the
  `configuration` rule parsed the file with the running Athena's compiled `Config`, so a job that added a
  section and its schema field together was always refused with `unknown field` (jobs 20261016-071202-q0xy and
  20261016-185517-qcrz, `[parallel]`). When the candidate changes `crates/athena-data/`, admission now writes
  that crate, the root `Cargo.toml` and `Cargo.lock` from the candidate commit to a temporary directory,
  builds a small checker against it offline and runs it on the file; a checker that cannot be built or run is a
  `configuration` violation carrying the real message. Without a schema change the running schema still
  judges. Landing (`athena_gate::config_at`) still parses with the running binary, so a landed schema change
  takes effect for the next run only once Athena is rebuilt. Tests in `admission.rs`.
- A request that `athena plan` has read stays in the plan and in `athena drain`'s queue. Root cause:
  `steward::queued_work` listed only requests in state queued, so reading one (state proposed) dropped it from
  the plan, from the next `athena plan` ("nothing is open") and from drain. It now lists the open requests of
  the drained channels in state queued or proposed, marked read when proposed; drain runs a read one without
  reading it again and lists a job once when a work decision also approved it. A declined, running,
  dispatched or closed request, and one on another channel, stay out. Also, `athena plan --budget` now
  reserves only the reader's cap for a read, not the read plus a run that plan never makes, so the default
  `--budget 2` reads with the shipped caps; drain still reserves the read plus the run.
- Planning no longer fills fields by default. Root cause: plan entries took the first line of an unread request
  as its acceptance and defaulted the rung to Implementation, so the refusal gate almost never fired. Now
  acceptance comes only from explicit bullets or a reading's criteria, the rung from a proposal or from
  evidence in the request or reading (else flagged), and open questions are filled by lookup (a touched path
  that does not exist, a referenced job not in the records). A flagged item names what is missing and why.
  Drain's planning pass reads an unread request whose own words leave the plan incomplete (within the budget
  and job limit) and plans it again from the reading, so a vague request is refused with a reason and a
  specifiable one runs, instead of unread requests being refused and left queued. The pass is deterministic
  code, not a model call; `plan::trace` and `GapLog` are still not wired to the records. Touched outside
  `plan.rs`, `reading.rs` and `drain.rs`: `display.rs` (refusal reason, `athena plan` output) and `main.rs`
  (the `plan` command and drain's help). See D105.
- `athena drain` plans before it works: the open requests are fleshed out (goal, ladder rung, acceptance, open
  questions, dependencies, touched paths) and planned together, and drain works them in plan order (higher rung
  first, a dependent after what it needs, age as the tiebreak) instead of oldest first. The report shows the
  plan's parallel groups; drain still runs one job at a time. A request whose plan lacks a goal, rung or
  acceptance is refused and reported. Why: the owner's 2026-10-16 addendum asks for planning first and for
  open initiatives to be planned together. See D105.
- `athena drain` now also works requests deferred with `athena ask --later` (channel `cli`), not only the
  steward's. Why: those requests were listed as open work but no command that works the queue took them. The
  selection is one channel-set filter in `steward::queued_work`; ordering and retry are unchanged. See D104.

### Added

- `athena plan [--budget USD] [--json]` prints the coordinated plan without working anything: order, parallel
  groups, each item's goal, rung, acceptance, open questions, dependencies and touched paths, then the flagged
  items with reasons; it says so when nothing is open. It runs the same planning pass as drain, including the
  reading of underspecified unread requests, capped by `--budget` (default $2; 0 reads nothing).
- `docs/design/ci-routing.md`: a design, planned first, for moving checks to CI with per-job routing, warm
  caches, one check run per commit SHA reused by the verifier, unchanged verification strength, and wall time
  per verified result measured before and after. Design only; review 1 is requested
  (`docs/design/reviews/ci-routing-review-1.md`) and not done. Why: the owner's 2026-10-16 addendum asks to move
  compute to CI with intelligent routing.
- `athena drain-stop` asks a running drain to stop at the next job boundary: the job in progress is finished,
  landed and rated, no further job starts, and drain ends with the new stop reason `stop requested` (exit code
  2). Why: the only way to end a drain was to kill it mid-job. See D105.
- The plan-stage audit, first slice (`athena_core::plan`): each logged gap is traced to a stage (reading,
  decomposition, assumptions, criteria, outcome check) and a check says whether later gaps of a stage fell after
  it was changed. Reading gaps from records automatically is follow-up.
- `athena status` lists interventions that call for follow-up under open work (`open_interventions` in the JSON,
  a `follow-up` line in text, and a command in `next`), each until a later request job's text names its record
  id. Why: the acceptance review (m6) found that status only counted interventions, so a fresh reader had to
  open records to find them. Interventions Athena observed itself are not listed.
- The drain's page source check now judges the study's model against the pinned code. The checker traces each
  state, transition, counter and rule of `model.json` through the source and compares the page's rules with
  each other, and reports a new problem kind `behavior` that fails the check and holds back "target met". Why:
  the check scored the page 4 against an independent reader's 3 four times, and the reader found a reopened
  item shown as finished (the source returns it to Queued), a counter that missed a failed close freeing the
  place, and a red-PR rule contradicting a waiver. Prompt `source-check.prompt` is now version 2. See D100.
- The firstmate study (`studies/firstmate-work-handling`) now records, each with a cited path and quote from the
  pinned source: teardown reopening a backlog item that is still an open captain call instead of closing it;
  firstmate merging green work itself when yolo is on, and not when it is off; that only a recorded PR or a
  cleanup frees a worker place; and the separate handling of local-only ships, scouts, relaunches and
  secondmates. The explainer page built from it shows three new transitions and a sixth state.
- `athena close <job> --why "..." --allow-legacy-usage` closes an interrupted job whose already committed
  invocation record fails `usage records reconcile` (for example, one written before the usage fix below), which
  used to leave the job impossible to close or retry. The closing commit is gated under `Scope::CommitLegacyUsage`,
  which excuses only invocation records unchanged from the parent commit; new invocation records and all outcomes
  are still reconciled. The closing outcome's totals are summed from the job's real invocation records, the
  legacy record is not modified, and the command prints each record it let through. Without the flag the refusal
  message names the flag. See decision D101. Tests: `closing_a_job_with_a_legacy_usage_record_needs_the_flag_and_names_the_record`
  (`crates/athena-cli/tests/lifecycle.rs`) and `legacy_invocations_are_excused_but_new_records_are_not`
  (`crates/athena-gate/src/reconcile.rs`).

### Fixed

- A producer whose report is still incomplete after the one send-back no longer fails the job when it left
  changes: the change goes to the verifier, which is told which criteria were unmet or unreported and whether the
  full test result was missing, and judges them itself. Only a run that leaves no change fails. The root cause
  was the send-back's give-up policy (`produce_and_verify` in `crates/athena-core/src/run.rs`), which failed
  finished work over a report gap: in job 20261016-005953-582g the producer had done the work, but its second
  report covered 3 of 5 criteria. The number of send-backs is unchanged. See decision D103. Tests are in
  `crates/athena-cli/tests/lifecycle.rs` and `crates/athena-core/src/run_pin_tests.rs`.
- A study job now reads exactly the commit its study's `pin.json` names. The rule: an existing study's
  `studies/<id>/pin.json` overrides `repo_ref`; athena.toml's `repo_ref` is used only for a new study (no
  pin.json for the repository). The cause: the core's pinning step (`pin_repo` in `crates/athena-core/src/run.rs`)
  resolved only the configured `repo_ref` (`main`), so job 20261015-201650-cyvb mounted fc8972cd while the
  study pin said 6407052f, and the producer cited newer code under the old label. With several studies for one
  repository the request must name one study id, otherwise the job stops; a pin.json sha that is not a full
  40-hex id, or a pin that does not resolve to that sha, stops the job before dispatch naming the study. The
  existing study is not re-pinned. See decision D102. Tests are in `crates/athena-core/src/run_pin_tests.rs`.
- Locking a snapshot no longer fails intermittently with `Spawn(NotFound)`. The root cause: the recursive
  permission walk in `crates/athena-git/src/snapshot.rs` (`set_tree_writable`) listed a directory and then
  examined each entry, and a transient file git had just written under `.git` could vanish in between; the
  walk now treats a vanished entry as already handled (other errors still propagate). Snapshot git commands
  also set `gc.auto=0`, `gc.autoDetach=false` and `maintenance.auto=false` so no background housekeeping runs.
  The regression test `a_walk_survives_entries_removed_after_the_directory_was_listed` removes entries
  mid-walk deterministically. The race itself was not reproduced.
- An invocation's recorded tokens are now the requested model's `modelUsage` tokens, the same quantity the
  gate's `usage records reconcile` rule compares. Before, the record took the result event's top-level
  `usage`, which also counts subagents, so a verified job could be refused at landing. The root cause was two
  definitions of what an invocation used. `athena_agent::claude::output_from_result` builds the output (top-level
  usage is the fallback only when `modelUsage` has no entry for the model). End-to-end tests in
  `crates/athena-core/src/invocation.rs` run a result event through parsing, the record and `check_invocation`:
  one with a subagent passes, and
  `a_result_whose_totals_disagree_with_model_usage_is_flagged_end_to_end` builds its record from an event whose
  reported cost disagrees with `modelUsage` and asserts a Reconciliation violation (it fails with the cost check
  disabled). The gate had no legacy exception to remove. The `modelUsage` definition: an invocation's tokens
  are the requested model's `modelUsage` entry. So the end-to-end negative test covers only the cost
  disagreement (`total_cost_usd` against the `costUSD` sum); a token disagreement cannot arise through the
  parser, and it is not claimed to be covered end to end.

### Added

- Three standing defaults in `defaults.toml`, applying to every class: `outcome-check` (the outcome is the check
  behind the work; a fresh model reader rates audience-facing results as a newcomer, and below 4 of 5 blocks
  completion), `no-empty-success` (an empty queue or finished list is never success alone) and `thrash-stop`
  (the same item failing twice stops the loop and reports thrashing). The reader prompt now tells the reader
  to record applicable ones as acceptance criteria without asking, unless the request says otherwise. Tests in
  `crates/athena-data/src/defaults.rs` and `crates/athena-context/src/briefs.rs` show an explainer-page request
  receives them. Prose-only: no loop code computes the rating or detects thrashing yet.
- A `behavior-evidence` default in `defaults.toml`: acceptance criteria check the requested behavior happening,
  not that types, files or wiring exist, and a protection or denial test shows the action succeeding as root
  before the protection, then refused, and fails rather than skips if the environment cannot enforce it. A unit
  test in `crates/athena-data/src/defaults.rs` pins the rendered line, and `docs/design/defaults-loop.md` §3.7
  gives two worked examples (a read-only request, and a role that calls a model). The reader sees the rule's
  first sentence, which pushed its set over 1,930 tokens, so the reader budget in
  `crates/athena-context/src/lib.rs` is now 2,000 (`docs/decisions.md` D25 records it). The reader prompt
  itself is unchanged.

### Changed

- `athena drain` now counts only outcome-changing landings and checks all page text against the source before
  it says "target met" (`docs/decisions.md` D100). Root cause: the earlier source check read only `model.json`
  for self-consistency, so a wrong statement in `claims.json`, the intro, its transition or a glossary entry
  never held drain back, and landings that touched only other files could still end a run on a rating of a page
  that had not changed. Now "target met" needs (1) a landing in the run whose changed paths include `studies/`,
  the site generator (`xtask/`) or the publish workflow, else the report says the landing did not change the
  outcome; and (2) a model-backed check of every page text file in every study (all but `pin.json` and
  `validation.json`, so a text file added later is covered) against the pinned source, which fails on a
  contradicted or omitted statement and names it (`Athena::check_study_text` in `crates/athena-core/src/pin.rs`,
  run as the verifier role). The self-consistency check stays as a floor. The source check is a model call
  per study: the verifier's cap times the study count must fit `--budget`, or drain stops as "budget spent",
  and its cost is added to the spend. `Stop::TargetMet`, the module docs, `athena drain --help` and the README
  state both rules.

- `athena drain` no longer stops on "target met" from the audience rating alone, and the places-held counter in
  the firstmate study is corrected. Root cause: the stop depended on a rating by a reader who sees only the
  page, who cannot detect a wrong fact; the page said so wrongly for the work-slot counter (`changed_by` listed
  the spawn and the ready-PR report but not cleanup, while the retry on t2 and claim c3 say a place is freed
  when a worker records its ready PR or is cleaned up). Now a rating at the target ends the run only when a
  model-free check of the study models also passes (`model_contradictions` in
  `crates/athena-cli/src/drain.rs`: a counter named in a retry's changes must list a transition for taking a
  place and one for each way it is freed). When the check fails, drain keeps running and its report says the
  check held it back. `model.json` now lists t1, t3 and t4, and `intro.json` says a place is freed only by a
  recorded PR or a cleanup (citing c3). The check is a floor: it finds a model that contradicts itself, not
  every wrong fact; the pinned source stays the authority.

- The explainer site now introduces Athena and firstmate to a newcomer. Root cause: the generator
  (`xtask/src/site.rs`) and `intro.json` assumed a reader who already knew firstmate and studies, so the page
  never named Athena, put the glossary first, printed sources as plain text, and showed an internal field name
  in a finding. Now the title and opening say what Athena is, what a study is and why this one was made; the
  firstmate definition says its workers are AI coding agents and who uses it; the glossary follows the main
  sections; the repository and each claim source link to the pinned commit on GitHub; a Next steps section
  links to Athena and firstmate; and finding f2 is in plain language.

- The verifier's snapshot now refuses writes even from root. Root cause: the verifier ran in a snapshot that
  only its tool policy protected, so a command it ran as root could change HEAD or the work tree, and the
  change was only detected afterwards and counted as a blocker against the work. Now the grant's write deny
  (`crates/athena-agent/src/policy.rs`, tested for every write tool and command) is joined by a lock the
  core takes around the verifier's run (`Snapshot::lock`: write bits removed everywhere, plus the immutable
  attribute through `chattr` where the process may set it). The lock is probed and fails loudly if a write
  still works. If the verifier still changed its snapshot, the core discards that verdict, reruns the verifier
  once on a freshly created snapshot, and records a system fault (a minor finding) instead of a blocker
  against the work. If the budget cannot pay for the rerun, the job's reason reports the budget; if the rerun
  changes the snapshot too, the verifier is recorded as not having completed.

### Fixed

- `athena drain` now approves in-limit proposals and works approved jobs. Root cause: the drain's queue view
  listed every open proposal as waiting for a person, including ones on a rung the raising role may change
  itself (such as the implementation rung), and it never looked at the job that `approve-work` creates, which
  stayed in state proposed with nobody to run it. Now `work_decisions::split_open` separates proposals by the
  raising role's recorded limit, `steward::approved_work` lists approved jobs still in state proposed, and
  drain approves the first kind (`Athena::approve_in_limit`, guarded by the budget and the job limit), then
  runs and lands those jobs without reading them twice. Proposals above the limit, or from an unknown role,
  still wait for a person, and drain never rejects. The module docs, `athena drain --help`, the README and
  `docs/design/roles-and-ladder.md` say so.
- The producer self-check no longer fails producers on wording, and keeps the report that failed it. Root
  cause: a criterion counted as reported only if its text equalled the accepted text exactly, so a leading
  number, a `[behavior]` tag, different case, extra spaces or a trailing full stop failed even a plain
  "cargo test passes", and the failing report was recorded nowhere, so jobs failed with no way to tell
  whether the producer or the check was wrong. Now `unmet_criteria` (`crates/athena-core/src/run.rs`) ignores
  those differences but still lists a criterion that is missing, not marked met, or worded differently. The
  redacted report is kept in the `detail` of the attempt's invocation record, for the first attempt and the
  send-back, and the failure reason names that record.
- The firstmate explainer page now states the failure and limit behaviour the claims already record, and drops
  wording no claim supports. No new claim was added; every fact below reuses a claim in
  `studies/firstmate-work-handling/claims.json`, whose quote is in the pinned firstmate source at the path and
  lines given. A new "When things go wrong, and what is not limited" list in Start here (`intro.json` `limits`)
  and the transition summaries say:
  - a spawn that cannot take the project lock exits 1 and does not wait (c7, `bin/fm-spawn.sh` 3186-3192);
  - an unreadable capacity declaration exits 1 (c4, `bin/fm-spawn.sh` 3173-3176), while a full capacity exits 75
    (c3, `bin/fm-spawn.sh` 194-197 and 3201-3203);
  - a failed relaunch restores the prior durable record (c19, `docs/agent-control.md` 150);
  - no relaunch bound was found (c20, `bin/fm-control.sh` 134) and no bound on deferrals (c9, `AGENTS.md` 369,
    `bin/fm-spawn.sh` 3202); no retry limit is stated for a failed close (c14, `bin/fm-teardown.sh` 22-23);
  - the retry of a failed close is the next session start (c14, c15, `bin/fm-backlog-transition-lib.sh` 19), and
    the cited text names no other, so a close is not replayed until a session starts (an inference from those
    two claims, worded as such);
  - merge authority is the configured merge authority, and with yolo off the captain approves every PR merge and
    local-only landing (c11, `AGENTS.md` 229-230 and 234), with no deadline stated for the captain.
  Glossary: `exit 1` is added and says only what c4 and c7 support; `ship` now says what c10
  (`docs/architecture.md` 371-372) and c12 (`docs/architecture.md` 416) state; `captain` no longer carries words
  no claim states. Transitions t5, t7 and t8 have guard `none` with a placeholder evaluator `agent`; the renderer
  now shows "No guard applies" and names no checker. Corrected in `intro.json`, `model.json` and `findings.json`
  (f2), and the renderer in `xtask/src/site.rs`.
- Limit of the check: the study's source-quote test runs only when `pinned-source/` is mounted. In a checkout
  without it, the test is skipped, so it does not always check the quotes against the pinned commit.

- Building the explainer page no longer writes into the work tree, so a verifier's snapshot stays unchanged.
  `cargo run -p xtask -- site` now writes to `site/` in the cargo target directory (`$CARGO_TARGET_DIR`, else
  `target/site`), and refuses an `--out` inside the repository root other than under the target directory.
  The Pages workflow uploads `target/site`.

### Added

- `athena drain --budget <usd> [--rating-threshold N] [--job-limit N] [--json]`. It works the steward's queue
  itself, so the queue no longer has to be run, landed and rated by hand: for each queued steward request it
  reads and runs the job, lands it through the pull-request path of `athena land --pr` (only a merged, verified
  pull request counts as landed), and then rates the live explainer page. A rating counts toward the target only
  when it was taken after a landing in this run; a run that landed nothing says the page is unchanged and never
  reports `target met`. Stop reasons: `target met`, `budget spent`, `repeated failure` (the same item failed
  twice; it is named), `queue empty` (not success) and `job limit`. Before every model call, including the
  re-reading of a retry, the money spent so far plus the call's cap must fit the budget. Open proposals that
  need a person are listed as waiting and are never accepted, approved or landed. The budget, threshold and job
  limit are command-line flags; there is no new `athena.toml` key (D98). The report, as text or `--json`,
  gives the stop reason, each job with its outcome, cost and landing, the total spent, the latest rating
  against the target and whether it followed a landing, and what is still queued or waiting.
- A Pages watch after a merge. When `athena land --pr` lands a pull request, it finds the `pages.yml` run for the
  merged commit, waits for it for about ten minutes, and re-runs it once through the `gh` wrapper if it timed
  out or was cancelled. Each step is reported; a second failure is reported and not re-run, and a Pages problem
  never undoes the landing (D97).
- A criteria check before verification. The producer's report gains a required `criteria_check` list: one entry
  per accepted acceptance criterion, with the criterion's exact text, a status of `met` or `unmet`, and its
  evidence. In the producer loop, a criterion marked `unmet` or missing from the list goes back to the
  producer, in the same working directory, with every such criterion named in one brief; the send-back budget
  is the one the full-test check already uses, so one round covers both problems. A criterion still unmet or
  missing after it fails the job before the verifier runs. Athena checks that the list is complete and has
  no unmet entry; it does not judge whether the evidence is true. A pinned study is checked too when it has
  criteria. Records made earlier have no `criteria_check` and still read. Lifecycle tests cover an unmet
  criterion that is sent back and fixed before the verifier's first run, one still unmet after the send-back,
  and one missing from the list.
- An `audience` role beside the steward, and `athena audience` to run it. It fetches the live explainer page
  (or `--url`), has a model read it as a newcomer (or `--reader`), and records an `athena.audience-rating/1`
  record at `records/audience-ratings/<YYYY-MM>/<id>.json`: a rating from 1 to 5 and findings that each cite
  their evidence. A rating outside 1 to 5 and a finding with no source are refused. The role only reads and
  records. The steward's brief and `athena status` show the latest rating and its findings, and a rating of 2
  or lower queues a proposal work item that cites the rating. The role is defined in code
  (`athena_data::roles::audience`); `athena.toml` and the agent tool policy are unchanged. Tests cover the
  role, the record, and a run with the fake agent over a stub page. See `docs/design/audience-role.md`.
- `athena approve-work <id>` and `athena reject-work <id> --why "..."` decide a steward proposal (a work item
  of kind `proposal`) by its id. `athena status` now lists open proposals with their ids. Approving was
  impossible before: the work item only cites its evidence by reference into `records/`, which readers cannot
  see, so asking Athena to do the work item gave a blind reading. The approved request is now built from the
  work item: its title, rung and source, and the content of each cited job, file, directory or commit copied
  into the text. The decision is recorded as an append-only `athena.work-decision/1` record, since work items
  are never edited; an item with a decision is no longer open, and a second decision, an unknown id and an
  empty reason are refused. Tests cover the record's round trip, the inlined request, both decisions and the
  refusals.

### Changed

- The introspection of a rejected or failed job now includes why the verification failed. Before, the model saw
  only the outcome's one-line reason, so rejections were grouped by that line and not by cause. The event's
  `what` now lists each unmet acceptance criterion, each blocker or major finding (severity, summary,
  location), and, under a separate "Failed checks" heading, each failed check with the end of its output.
  Lists are capped (8 entries, 400 characters per item, 600 per output tail); a job with no verification or a
  passing one is unchanged, and a failed verdict with no detail says so. The text is read from the job's stored
  `verification.json` and is not redacted again (the check output was redacted when stored). The system prompt
  now says criteria and checks differ. Tests call `event_of_job` on stored records, and a fake-model test checks
  the prompt for a rejected job.
- Agents now receive `GH_TOKEN`, `GITHUB_TOKEN`, `GH_HOST` and `GH_ENTERPRISE_TOKEN` when set (D96). The
  steward's `gh` failed because an agent's environment held no GitHub variable. The owner should export a
  read-only token before running Athena; without one the `github` blind spot is still reported. A test in
  `env.rs` covers set, unset and empty values.
- The reader frame now has the reader check whether the outcome needs `athena.toml`, `defaults.toml` or a
  workflow file, and list and name it, so admission does not refuse the reading later. The producer frame tells
  the producer to stop and report, not edit, a governance file the reading does not list. Both are guidance;
  admission stays the enforcement. Tests cover the frame wording and a workflow path under
  `governance_change_is_listed`.
- Candidate admission now parses a changed `athena.toml` and `defaults.toml` with the gate's own parsers
  (`Config::parse`, `DefaultsModel::parse`). A file with an unknown field fails the job with a
  `configuration` finding before the landing commit is built, instead of only at landing. Tests cover an
  unknown field in each file, parsing files, and a candidate that touches neither.
- The producer must run the full `cargo test --locked` before it finishes, for every change including docs,
  TOML and data-only ones (D95). Policy and config tests read tracked non-Rust files, so such a change can
  fail them. The producer frame says so and no longer says the producer "may" run the checks. In code,
  `produce_and_verify` sends a report whose `checks_run` lacks that command, or shows it `not-run`, back to the
  producer once, with a "Sent back" section in its brief; a second miss fails the job before verification. A
  pinned study is exempt. The producer token budget rises from 1,100 to 1,300 because the study and change
  producers share the frame. The fake producer now reports a passing `cargo test --locked`, and the lifecycle
  tests cover the send-back, the bound, a missing check, and a `fail` result going on to verification.
  Superseded by D113: the producer is no longer required to run the full suite, and a missing result is no
  longer sent back.
- The steward now calls a model (row A9-1 stays Partial). `steward::run` starts an agent with the stored
  `STEWARD_PROMPT` as its system prompt, in a read-only workspace of the code, a copy of `records/`, and a
  `GIT-LOG.txt` of the last 200 commit subjects, and records the invocation (role, usage, cost) as a
  `steward` role record kept apart from jobs. The agent reports structured work items; Athena validates them
  and routes every item through `decide()`: a rung at or below the limit queues a request, a higher one only
  a proposal with its evidence. Each unreadable source, GitHub included, is a blind spot keyed on the
  source's stable name, never on error text, so repeats are not queued twice; a key already in the records is
  skipped. The old failure counting is now an input to the agent. The steward role is version 2. A run that
  queues nothing makes no commit, and a nested run makes no model call. The tool policy gains an allow-list
  for `gh` reads: `-f`/`-F` in any form (`-ftitle=x`), `--field`, `--raw-field`, `--input`, any method but
  GET, graphql, and every unlisted flag are denied, with tests. `AgentDriver` is now `Send + Sync` and
  `Athena.driver` an `Arc`, so the background thread can use it. Limits: the agent sees recent commit
  subjects and a one-commit snapshot, not the full history; it borrows the verifier's model and budget; and
  it has not been run against the real driver.
- A job may not mark its own requirement rows Covered, and the verifier checks cited documents (D94, from job
  20261014-174815-7bf8). `judge()` now compares `docs/design/requirements-map.md` at the base with the
  candidate and adds a major, Athena-sourced finding for each row that moved to Covered or was added Covered,
  so the verdict is not pass. The producer prompt states the rule. The verifier prompt says to read a document
  the request cites and compare the change with it; falling short is a request-reading mismatch. That second
  rule is prose-only, because the repository cannot tell which documents a request cites. Rows A9-1 (the
  steward never calls a model) and A10-1 (cost and yield tracking, reshaping and retiring are not built) are
  back to Partial, and the strategy view counts follow.
- A request's goal now survives to the verdict. The reader prompt names the request's audience, requires one
  acceptance criterion that audience can check, forbids listing the request's own goal as out of scope, and
  tells the reader to read the output a request is about first. The producer prompt treats the criteria as a
  floor and serves the goal. The verifier prompt judges user-facing output as its audience would. A non-empty
  `request_reading_mismatch` now adds a major finding in `judge()`, so the verdict is not pass. The reader
  token budget rises from 1,800 to 1,930 (measured 1,927; D93).

### Added

- Roles and a first role, the steward (rows A9-1 and A10-1). `athena.role/1` records a role: name, version,
  goal, prompt, cadence in finished tasks, and the highest rung it may change itself. `athena.work-item/1`
  records work a role queued, naming its source and citing evidence by reference, with a kind (including
  `blind-spot`) and the requirement rung it concerns. `Ladder` orders five rungs (owner goals, brief
  requirements, design decisions, defaults and conventions, implementation), and `may_change` lets a role
  change a rung itself only at or below its limit and never in the top two. The steward starts in the
  background when the fifth finished task (landed or rejected) is counted, reads the records in place, queues
  a work item for each repeated failure and for each thing it could not read, applies a change on a rung it
  may change by queueing a request, and queues anything above its limit as a proposal with evidence. The
  design note is `docs/design/roles-and-ladder.md`.
- The explainer page is easier for a newcomer to follow: a cited plain-language lead-in under States,
  Counters, Transitions and Why it is built this way; a one-line summary at the top of each transition card;
  an explanation of the two deciders, agent and code; and glossary entries for the state names, the
  places-held counter, exit 75, PR and session start. The text is in `studies/firstmate-work-handling/intro.json`
  (`leadins`, `deciders`, `summaries`), not in `model.json`, whose schema rejects unknown fields. Each new
  sentence cites claim ids, and the renderer rejects an uncited one or a transition with no summary.
- The explainer page opens with a "Start here" section for readers new to firstmate: what it is, a walk-through
  of one piece of work, and a glossary of the page's terms. The text is in
  `studies/firstmate-work-handling/intro.json`; each sentence cites claim ids, and the renderer rejects an
  uncited one.
- `cargo run -p xtask -- site [--out <dir>]` renders the explainer page for the firstmate work-handling
  study to `site/index.html` (gitignored): one self-contained HTML file with inline CSS, a responsive layout
  and a dark theme. All text comes from the study JSON, is HTML-escaped, and cites claim ids; the page states
  the pinned firstmate commit. A new workflow, `.github/workflows/pages.yml`, builds it on pushes to `main`
  and deploys it to GitHub Pages. The repository owner must set Pages source to GitHub Actions once. The
  design note is `docs/design/explainer-site.md`.
- `docs/design/socratic-review.md`: a design (no code) for a plan review between reading and dispatch, for the
  `BRIEF.md` addendum "2026-10-14: Socratic questions". Six fixed question kinds, an answer ladder (facts, then
  Jev, then at most two user questions), recording, defaults-loop feedback, failure origin, honest acceptance,
  alternatives and cost. It is grounded in D87, 9gwv, 16zf, nem8, 8qkc, m1bs, the four reader-budget retries and
  the PR #59 claim. It is for review before anything is built.
- `athena strategy` (read-only, `--json`): coverage per goal (rows, covered, partial, not covered, and the
  not-covered rows) computed from `docs/design/requirements-map.md`, with goal membership read from the goal
  lists of `docs/design/strategy-view.md`. An ID in a goal but not in the map, or a map row in no goal, is an
  error (exit 2). A test fails when the view's "Coverage at a glance" table differs from the computed counts,
  so the strategic view cannot go stale unnoticed. The view's intro no longer calls the counts hand-counted.

### Changed

- The pinned Claude Code version is 2.1.299, up from 2.1.296. The pin is `claude_version` in `athena.toml`;
  the README, the design's setup and pin table, and D03 name the new pin. Root cause: the version was written
  into several current-state docs and a fixture, so each had to change with the pin. Historical review records
  keep 2.1.296 as the version they tested.
- The verifier prompt now says its working directory is a snapshot without records/, owner files or history, so
  anything it ran there is a result about the snapshot only. It must say so in evidence and findings when a
  command depends on absent paths, and never present such a run as a result on the real repository (the false
  claim that reached main in PR #59). Root cause: the prompt never told the verifier what its snapshot lacked.
  A unit test pins the wording; the rule itself stays prose.
- The requirements map, strategy view and roadmap are brought up to date. The map gains four rows for the
  addenda of 2026-10-13 and 2026-10-14 (AD-12 root causes, AD-13 introspection on every correction, AD-14
  decision sets and knowing when a decision is not working, AD-15 common sense over rigid rules), all partial,
  making 128 rows. Five rows move from not covered to partial against what landed (A2-4, A5-5, A6-4, AD-4,
  AD-5), each citing the changelog entry and file that justify it; other rows were re-read and their evidence
  cells updated. The strategy view's coverage table is recounted from the map's tables (20 covered, 67 partial,
  41 not covered) and its "What to do next" is now a numbered list of steps with what blocks each. The roadmap
  counts and step rows agree (108 partial and uncovered rows; AD-12 to AD-14 in RM-4, AD-15 in RM-13). Docs only.

### Added

- `athena review <introspection-id>`, the writer of class labels that `athena score-jev` needs (it counts only
  introspections a reviewer labeled, and no command recorded a review). It shows the introspection (what
  happened, class, cause, prevention, Jev's shadow answer, or that Jev was not asked or failed) and commits an
  `athena.class-label/1` record in the same call: `--right` (the recorded class), `--class <id>` (another
  registry class) or `--new-class <name> --description "..."` (also writes a proposed `athena.failure-class/1`
  record in the same commit), with an optional one-line `--note` and `--json`. `ClassLabel` gains an optional
  `note` (absent from the JSON when not given; older records still parse). `labeled_by` is `person`. A review
  never edits the introspection; reviewing again adds a newer label, which the newest-wins rule already handles,
  and the command says so. An unknown or ambiguous id, an unknown class, no verdict or two, `--right` on an
  introspection with no class, and a multi-line note are errors that write nothing. `athena status` shows the
  number of unreviewed introspections and, when it is above zero, a `next` line that points at `athena review`;
  the count and `labeled::build` share one definition (`labeled::unreviewed`).
- The labeled set and Jev scoring, step 6 of the build order in `docs/design/defaults-loop.md` section 12
  (sections 10.2 to 10.4), as a read-only command: `athena score-jev [--cut <time>] [--json]`. A new record,
  `athena.class-label/1`, holds a reviewer's class for one introspection (a registry id or none, who labeled it:
  `person` or `stronger-model`, and optionally whether it repeats); `athena review` (below) writes it. `labeled.rs` in
  `athena-core` builds the labeled set from introspections that have a label and a stored Jev answer, counting
  those left out (unreviewed, no Jev answer, Jev call failed). It scores the stored failure-class probabilities
  by Brier score against two references (always `none`, word overlap), reports skill over the better one, top-1
  accuracy and the false-match rate on `none` labels, splits by time, and gives the 95% interval only when the
  test size meets the section 10.4 rule, otherwise "no bound was computed". The promotion verdict covers items 1
  to 3; items 4 to 7 are shown as not evaluated. With fewer than 10 test cases (an estimate) it says "too few
  labeled cases" and gives no score and no verdict. The module never opens a file for writing (a test asserts
  it). Not built: set membership, signal match, cluster, confidence, prose and cost scoring, and the live
  shadow run. The run over the real `records/` follows landing.
- The Jev client and a shape-faithful fake, step 5 of the build order in `docs/design/defaults-loop.md` section
  12 (decision D92). `crates/athena-core/src/jev.rs` builds `POST /v1/evaluate` with `{model:
  "typesafe-ai/jev", state, questions}`, several questions per call (`choice` with described options, or
  `boolean`), and parses the answers (`choice`, `probabilities`, `confidence`; or the `probability` of true),
  `usage` and the gateway's cost string. A refusal from the chat endpoint is a build error and is not retried;
  auth and other 4xx errors are not retried; 500, 502, 503, 504, timeouts and resets are, through the retry
  loop of `gh.rs` (now `retry_transient`) over a new `HttpPost` transport (`CurlHttp`, the `curl` program, no new
  crate). The key comes only from `AI_GATEWAY_API_KEY` and is never printed or recorded. `FakeJev` returns the
  same typed reply and is the only Jev used outside the ignored live test. After a rejected or failed job, a
  correction or an intervention, Athena asks Jev the failure-class question (a choice over the registry ids plus
  `new`) and the is-repeat question (a boolean) in one call, in shadow, when `Athena::jev` is set (tests; the
  command line only with `ATHENA_JEV_SHADOW=1`). Both answers, the usage and the cost are stored in the optional
  `jev` field of `athena.introspection/1`, which older records lack; a failed call is stored as an error. Jev
  never changes the recorded class, status or any outcome. `athena status` shows the answers. Live facts are not
  checked here (no network); the live test is ignored by default.
- Defaults proposals, step 3 of the build order in `docs/design/defaults-loop.md` section 12. A new record,
  `athena.defaults-proposal/1`, holds a proposed default: id, `kind` (`add` or `amend`), statement, `applies_to`,
  the version bump (`from`, and `to` = `from + 1`), the introspections it cites with their jobs, a `status`
  (`pending`, `accepted` with the job, `rejected` with a reason, or `withdrawn`) and the hash of the candidate
  `defaults.toml`. A status change is a new record. `athena propose` groups the recorded introspections by failure
  class and writes a pending proposal when a class spans at least 3 distinct jobs (`REPEAT_THRESHOLD`, a constant
  in code; repeats within one job count once). Code drafts the statement from the class and its cases' cause text;
  no language model and no Jev is used, so assumptions, signals and probabilities are not recorded. Each proposal
  is checked before it is written: the candidate `defaults.toml` is built in memory and must parse with
  `DefaultsModel::parse`, the id is unique among the model and the pending proposals, the version is the base plus
  one, and every cited record is later than the decision's start (the evidence-after-decision rule). `athena
  status` and `--json` list open proposals with id, kind, statement, version bump and source records, and omit
  rejected and accepted ones. `athena accept-proposal <id>` submits the ordinary job "apply defaults proposal
  <id>", which lists `defaults.toml` as a deliverable and is read and verified like any request; Athena never
  writes `defaults.toml`, and a test asserts the module's code has no write call. `athena check-proposal <id>
  --candidate <file>` is the apply check: id and statement equal the proposal, the version is the base plus one,
  no other entry changed, and the file parses. `athena reject-proposal <id> --why "..."` records the reason and
  suppresses the class until 3 more distinct jobs have cases newer than the rejection.
- `athena retry <job>` (`docs/design/defaults-loop.md` section 3.5, build order step 2). It retries a rejected or
  failed job from that job's introspection record: the reader's brief gains a "Why it happened" section with the
  cause, the prevention and the proposed next request, and lists the earlier cases of the same class (id, job,
  one line on what happened, and the prevention each proposed, shown as already tried). The original request and
  the accepted corrections are carried as before. The reading is shown as `ask` shows it, with `--yes` and
  `--json`, and nothing runs until the user accepts. A job with no usable introspection falls back to
  `athena ask "try again on <job>"` and says so on standard error. The earlier cases are the ids the
  introspection stored; no class matching is repeated. The section also appears for a typed "try again on <job>",
  since the two share one code path.
- One bounded-retry wrapper for every call to GitHub. The audit found a single call site, `GhCli` in
  `crates/athena-core/src/gh.rs` (the only place that runs `gh`; no HTTP client is used in `crates/`), and the
  retry loop already in `GhClient` (the 5xx retry) is now the wrapper. A call is made at most 3 times. Transient
  means an HTTP 5xx of 500, 502, 503 or 504, a timeout, or a connection reset (the last two read from `gh`'s
  text, since it gives no status for them). A 4xx, an auth error (401, 403, "not logged in") and anything
  else fails on the first attempt. The wait doubles with each failure and adds up to half again as jitter
  taken from the clock. Each retry prints one line on standard error with the call, the status or failure
  kind and the attempt number; the last failure's error names the call, the status and the attempt count. The
  stored `HostError` record is unchanged. A test (`crates/athena-core/tests/external_calls_guard.rs`) scans
  `crates/` and fails when code outside the wrapper runs `gh` or names an HTTP client. Tests in
  `crates/athena-cli/tests/external_calls.rs` inject a one-off and a persistent 500 into each GitHub-calling
  operation and into the `land --pr` flow. Git, the `claude` binary and the tool downloads in `xtask` are not
  covered.
- Introspection, step 1 of the build order in `docs/design/defaults-loop.md` section 12. After every job that
  ends `rejected` or `failed`, every correction of a reading (or answer to its question) and every other
  intervention, Athena records one `athena.introspection/1` without being asked: what happened, the failure
  class, earlier cases in the same class, the cause beyond this instance, what would have prevented the class,
  and a proposed next request. A language model writes the prose and no Jev is called, so the class and the
  prevention kind are marked as not from Jev. New classes are added to the class registry (a store of
  `athena.failure-class/1` records, never a repository file) as `proposed`, with an id assigned by code.
  The reading code passes the model only the stored fields section 3.3 lists, narrows earlier cases by class of
  work and category, caps them at 5, and drops and logs any returned id that was not on the list it passed in. A
  cause that restates what happened (equal after normalising) is flagged and the record rated failed. A failed
  introspection is recorded as failed, never blocks the job, and is not itself introspected. `athena status
  <job>` prints the introspection and `--json` includes it. The records reader, the typed decision headers, the
  evidence-after-decision rule and the citation validation moved from `athena backtest` to
  `athena_core::introspect` and exist once; the backtest re-exports them and its output is unchanged. Step 1 is
  built; the run over the real `records/` follows landing, because the agents' copies leave `records/` out.
  Host-error and landing triggers, retry-from-record and proposals are later steps.

- Fix: the backtest's introspection record was tied to one kind of evidence (the fired run's intervention
  events), so D87 under review through the derived host-error record of ar1x built none. It is now built from the
  earliest valid citation of whichever signal fired: an intervention, or for a derived host-error record its
  source intervention. Observed host-error records have no intervention and are not sources. A decision under
  review with no introspection record is now a finding (condition `d`) naming the decision. Tests copy the
  ar1x intervention and its derived record.

- Backtest evidence now postdates the decision and each citation is validated. A decision starts at the first
  commit that introduced its id heading (`## D87 `), found with `git log -S`, not its current full heading text.
  `athena backtest` counts only records later than that start and fails (condition `e`) on any cited record that
  does not exist, does not match the signal, or is not later than the start. `derive_host_error` now derives only
  when the HTTP code is tied to the refusal of the merge itself ("GitHub refused a merge commit (HTTP 405)"); a
  code from another failure ("the push failed with HTTP 422") derives nothing, and a full stop inside a number
  or version no longer cuts the text. Tests use fixture records with the text and times of interventions kn3q,
  qk2d and ar1x and show D87 under review citing only ar1x.

- Derived host-error records. The 405 that falsified D87 (PR #41, job 9h2j) predates host-error records and
  exists only in the text of intervention `20261013-192156-ar1x`. `athena.host-error/1` gains `derived` and
  `source_intervention` (absent on observed records; validation rejects a derived record without a source).
  `derive_host_error` in `crates/athena-core/src/watcher.rs` derives a record from an intervention whose text has
  `HTTP <code>` (100 to 599) and the word merge, and a job. `athena backtest` holds them in memory (nothing is
  written under `records/`), lists them apart from observed records, labels them derived and not observed by the
  client, and cites the source intervention when one fires D87.

- Fix: D87's intervention signal in `athena backtest` matched class `docs`; it now matches class `code`, as
  `docs/design/decision-sets.md` §9 revised it.
- Decision-sets design §8 step 4, without the brief component and set selection. The root cause of two problems
  seen on 2026-10-13 and 2026-10-14 was that the host client threw away the HTTP status of a refused call:
  - `athena.host-error/1` (status code, operation, phase, a closed message class; no host text), written by the
    host client in `crates/athena-core/src/gh.rs` for every refused call. A 5xx of 500, 502, 503 or 504 is
    repeated up to three calls in all, each refusal recorded, and only the last one reaches the user (the `athena
    land --pr` run of job w4cj that needed a manual rerun after an HTTP 500). Other statuses, 405 and 404
    included, are recorded once and not repeated.
  - `crates/athena-core/src/watcher.rs`: the landing trigger and exact matching. D87's hard signal (operation
    `merge`, status 405 or 422, phase `landing`, one job) is loaded and checked against the record vocabulary;
    `athena land --pr` runs the watcher at the end of every run, so the HTTP 405 of job 9h2j (PR #41) puts D87
    under review on its first occurrence. The watcher reads host-error records only: a record cited by an earlier
    state record is not evaluated twice and an introspection is never an input.
  - `athena.decision-state/1` (append-only, folded to the current state) and `athena.default-expectations/1`
    (record type, writer and reader only; `defaults.toml` is unchanged).
  - `athena backtest` reads host-error records and reports D87 under review, with the record id cited, when one
    shows a refused merge; the decision view gains `under_review`.
  - Held back: the brief component for the decision-state fold (it needs step 3 set selection), and clearing a
    review. `docs/records.md` and the design §8 describe what was built.
- A typed, read-only decision view (`crates/athena-cli/src/decisions.rs`) of every entry of `docs/decisions.md`
  (id, status, `superseded_by`, `amended_by`), and `docs/decision-links.toml`, the committed list of the log's 24
  supersession and amend hits with their confirmed status (D11 by D39 at line 322 is `amended`). Decision-sets
  design §8 step 2 is marked built. No brief, default or decision text changes.

### Changed

- `athena backtest` condition (a) compares the parsed hits with the confirmed list in both directions instead of
  a hard-coded pair list, so it passes on the real log.
- The non-Rust file check (M20) now aims at its intent, that all code is Rust: it flags code in another language
  by extension or `#!` line and allows data and documents anywhere, so a JSON test fixture no longer needs a
  ledger entry. A named allow-list holds `setup.sh` and the CI workflow with their reasons. `docs/non-rust-files.md`
  describes the new rule; the test is renamed `every_tracked_file_is_rust_or_data_or_an_allowed_exception`, with
  `a_stray_script_is_flagged` as its blocking test.
- Decision-sets design records the first `athena backtest` result (failed): the supersession parse had 24 hits and
  one unexpected partial revision (D11 by D39), now decided as `amended_by`; D87's hand-change signal found 0 jobs
  because it named class `docs` and is revised to class `code` (job 9h2j, PR #41, HTTP 405). New design rules: a
  host error that falsifies an assumption puts a decision under review on first occurrence while soft signals need
  repeats, signal values are validated against the record vocabulary, and a rule that rejects work meeting its
  intent is a failure signal (`BRIEF.md` addendum 2026-10-14). Review 1 gets a matching addendum. Design only.
- Decision-sets and defaults-loop designs revised to apply the eight changes of section 6 of review 1: sets reach
  the reader only through capped code-side narrowing, with a runtime per-job set-size check named as a build item;
  over-budget refusal is described as a test; a default's assumptions and signals get a typed record keyed by
  default id; host errors get a record with a status field and landing becomes a watcher trigger; one evidence
  rule and a corrected D87 example; a closed class vocabulary, `decisions_matched`, a no-recursion rule and the
  under-review state as a hashed brief component; one boolean question per decision with the probability of the true
  option as threshold; labeled set, scoring and promotion for set membership and signal match; and the small
  corrections. D90 gets a dated note for its stale section reference. Design only; no code changes.

### Added

- `athena backtest`: the read-only backtest of decisions D87 and D88 (review 1, section 5). It defines the typed
  header for those two decisions, parses the supersession phrases of `docs/decisions.md`, reads job outcomes and
  interventions from `records/` in Athena code, runs D87's exact-match hand-change signal, builds one
  introspection record for the earliest matching event, and reports pass or a finding with its reason (exit 2).
  Its tests write their `records/` fixtures into a temporary directory and remove it; no fixture files are
  committed.
- Review 1 of the decision-sets design together with the introspection step of the defaults-loop design
  (`docs/design/reviews/decision-sets-review-1.md`): fit across introspection records, the defaults loop, typed
  decisions and failure signals; claims checked against code; Jev usage checked against `POST /v1/evaluate`; the
  smallest first build; verdict accept with changes. Review only; neither design is edited.
- Decision-sets design (`docs/design/decision-sets.md`, D91): typed decision fields (kind, scope, status,
  source, enforcement), sets computed by scope and applied to role briefs within their token budgets, per-decision
  assumptions and failure signals that put a decision under review, the D87 merge refusal as the worked example,
  the fit with the defaults loop and Jev, and a migration plan. Design only; nothing is built.
- Every change reading now lists `CHANGELOG.md` as a deliverable, added in code by `ensure_changelog` in
  `athena-core`'s `reading.rs` together with a `changelog` default that cites BRIEF.md's "tagged releases and a
  changelog". Nothing is added when the file is already listed or when the reading is a study or a decline. The
  verifier brief gains a scope section: the deliverables list is the single statement of scope, and a changed file
  outside it is the scope finding, judged against the list and not against how a criterion is worded. No text of
  the acceptance criteria is matched.

### Fixed

- Piping input to a child process no longer deadlocks once the child's output outgrows the pipe buffer. Writing
  all of stdin before reading stdout blocked both sides; `athena_git::output_with_stdin` now writes stdin on its
  own thread while output is drained, and `Git::exit` and the gitleaks runner use it. The repository-policy test
  helper in `xtask` does the same locally, since `xtask` may not depend on `athena-git`. A broken pipe from a
  child that exits early is tolerated.

### Changed

- The defaults-loop design (`docs/design/defaults-loop.md`) is revised to apply review 1: Jev only answers
  typed questions and a language model drafts, R2 is a counter-example and the loop is gated on records, the
  `POST /v1/evaluate` shape and the probability and confidence signals are defined, the reader budget counts
  the first sentence and entry count, and the promotion criterion computes its test size. Introspection on
  every correction, intervention, rejection and failure is added as a first-class step, with Athena code
  reading past records and passing a filtered summary. D90 and D26's count are updated to match. Design only.
- Review 2 of the revised parallel-jobs design (`docs/design/reviews/parallel-jobs-review-2.md`) confirms the
  answers to review 1's F1-F8 as resolved against the source and the native pull-request landing design, and
  finds one High problem (the launcher's landing queue does not match the children's local landing) and five
  smaller ones. Verdict: accept with changes. The review does not edit the design; the next entry records the
  revision that answers it.
- `docs/design/parallel-jobs.md` is revised again to answer review 2 (N1-N6), N1 first: local landing stays in
  each child process and is ordered by the repository lock, and `land --pr` becomes a second phase run per
  landed job, so the earlier launcher landing queue and the claim that a rebuild precedes the next landing
  check are removed. Section 9 rules 1 and 2 take effect with the build, and serializing jobs that name the
  same file is the working rule until then. Children report `locked`, `refused`, `error` and `reread` in a
  `result` field instead of the launcher parsing message text, and the `--json` text now gives the `reread`
  fields. An open pull request gives exit 2 in a multi-job run, on purpose. The `--all` default warns of the
  cost of likely-stale jobs and asks for confirmation, and declared paths are read from
  `Reading.deliverables`. Design only; the build is a later job.
- `docs/design/parallel-jobs.md` is revised to answer review 1 (F1-F8): jobs run as one child process each,
  each lands through its own pull request by squash with the local branch rebuilt after each landing, a job
  whose base is behind is stale until re-verified on request, duplicate refs are rejected up front, the
  worst-case spend is printed, and shared append-only files are written only by a docs job that runs alone.
  Design only; the build is a later job.

### Added

- `athena land --pr` works on repositories that allow only squash merges (D88, which supersedes the
  merge-commit decision of D87 at the owner's, Sri's, choice). The REST merge reads `allow_merge_commit`,
  `allow_squash_merge` and `allow_rebase_merge` from the host and requests the first allowed method in the
  order merge, squash, rebase; with none allowed it fails with an error naming the flags. A squash carries a
  message built from the job's landed commit: its title, and the trailers in the last paragraph with exactly
  one `Athena-Job`, so `athena check --history` passes on main. After a squash (or rebase) is seen merged,
  Athena rebuilds the local branch on the merged commit by replaying the commits after the job's landed
  commit (`Git::replay`, `Athena::resync_onto_merge`), so later landed jobs, records and hand work are kept
  and the next pull request opens clean. A conflict stops the rebuild and leaves the branch unchanged.
- A `root-cause` default in `defaults.toml`: fix the fault where it originates, name an out-of-scope cause
  and propose the fix, and describe the root cause in the change. The reader now sees a compact rendering of
  the defaults (the first sentence of each statement); producer and verifier briefs still get the full text.
- `athena land <job> --pr` (`athena-core::gh`): pushes the job's branch (through the push guard, never forced),
  opens a pull request, waits for green checks and stores the link in the job's state directory. The host
  client runs only `gh api` with REST paths. The new setting `[landing] merge_via_rest` (off when absent)
  decides whether Athena asks the host to merge once the checks are green; with it off the command stops at an
  open pull request, and running it again after the merge finds the merge by pull request number and lands the
  job on a matching fingerprint, or marks it `merged-unverified`. Red or pending checks never trigger a merge.
- `athena-core::pr`, slice 1 of native pull-request landing (D86): a pull request link store in the job's state
  directory, a push guard (the job's own branch only, fast-forward only, no force option), and a
  merged-content check that finds the merge by pull request number and returns "merged but not verified" when
  the fingerprint differs. A library only: no command and no host calls yet.

### Fixed

- `athena land --pr` run again after the merge no longer fails with `not a tree object` until a manual
  `git fetch`: the merged-content check fetches the merged commit from `origin` first (`Git::ensure_commit`;
  the object only, no branch or ref moves). When the job's pull request link exists, the host is asked about
  the merge before the landed commit is required on the current branch, so a merged job is confirmed even if
  its landed commit is not on this branch. A job with no link and no landed commit still reports `not landed
  on this branch`. (D87 also recorded merge commits as the landing shape; D88 replaces that.)
- `athena land --pr` now pushes the job's locally landed commit (the one with the `Athena-Job` trailer and
  the records) instead of the bare candidate or a synthetic records commit, and says so and pushes nothing
  when the job is not landed locally. A rerun on an open pull request whose stored head differs replaces
  `athena/<job>` with one atomic conditional-force `git push` (`Git::push_if_remote_at`) that holds only if
  the remote still has the head Athena just read; the pull request is reused and the stored head updated.
  A remote head missing, unknown locally, or an ancestry check that errors is reported and nothing is pushed;
  no other branch can be replaced. The design is in `docs/design/native-pr-landing.md`.
- `athena land --pr` opens the pull request against the repository's default branch as the host reports it,
  not the local branch (a local branch missing on the remote made the host answer HTTP 422, and a detached
  HEAD stopped the command). The pushed `athena/<job>` branch is now the verified candidate plus a commit
  that adds the job's records from the local history, so merging it lands the verification and outcome too.
  The checks are read on, and the link stores, that pushed commit. The merge opt-in is unchanged.
- Trying again on a failed job that was itself a retry now carries the accepted corrections of every job in
  the retry chain (oldest first, redacted) into the reader brief, as it does for a rejected job.

### Changed

- This repository's `athena.toml` now sets `[landing] merge_via_rest = true`, so `athena land --pr` asks the
  host to merge once the checks are green. The default in code stays off; the test for it now runs on a
  config with the landing table removed and separately asserts that this repository turns the merge on.
- The native pull-request landing design is revised again for review 3, findings N1-N4 (D86): the exact
  merged-content comparison and the `merged-unverified` state, the link kept in the state directory in both
  modes, the stealth body, branch name and leak check, and the per-job checks for a stealth squash.
- The native pull-request landing design (`docs/design/native-pr-landing.md`) is revised to answer review 2,
  findings F1-F8 (D85): a landed job is found from records and a stored pull request number, not from
  trailers; one pull request per job; a pre-report merged-content check; no model `Co-Authored-By` in stealth
  mode; four new open questions with the assumptions taken. Docs only; the roadmap is not edited.
- sccache is removed from `athena.toml` (D84, reversing D80). The user reported 0 hits over 4 jobs; the cause
  could not be reproduced because the producer cannot run `sccache --show-stats`, so no hit count was
  measured. The `[tools.sccache]` pin and the `RUSTC_WRAPPER`, `SCCACHE_DIR` and `CARGO_INCREMENTAL` keys are
  gone from the change and study capabilities; builds are cold again. Optional pin support in setup stays.
  Tests in `config.rs` pin the absence.
- The roadmap (`docs/design/roadmap.md`) is reordered so acceleration comes first (D83). A new step RM-0
  follows the 2026-10-13 addendum "Athena owns acceleration" (`BRIEF.md:494-496`) and covers the sccache
  cache (the user reports 0 hits; not measured here), concurrent jobs including collisions on `CHANGELOG.md`
  and `docs/decisions.md`, native pull-request landing, and timings fed back. The old RM-8 rows and AD-11 moved
  into it, and RM-8 no longer exists. The firstmate study (RM-6) is stated to run alongside RM-0. The strategy
  view and requirements map point to the new order. Docs only; no code changed.
- `./setup.sh --ci` no longer builds sccache. CI sets no `RUSTC_WRAPPER`, so the build only added minutes to
  each CI job. Setup without `--ci` still installs the pinned sccache (D81).

### Added

- A retry now carries more into the reader's "Earlier attempt" section: the retried job's final reading
  (summary, acceptance criteria, deliverables), the corrections and answers the user gave to it, and a
  sentence saying the attempt's changes were discarded and are not in the repository the reader sees. All of it
  is redacted. A job with no reading or no corrections omits those parts. A retry of a retry still carries the
  original request (D82).
- A requirements map (`docs/design/requirements-map.md`), a strategy view (`docs/design/strategy-view.md`)
  and a roadmap (`docs/design/roadmap.md`). The map has a row, with an ID, for every requirement in
  `BRIEF.md` (124 rows) and marks each covered, partial or not covered. Each row either quotes the brief or
  paraphrases it, as the map's *Wording* section says. Only `BRIEF.md`, which this work does not edit, is
  cited by line; every file edited together with the map is cited by heading or quote, so no citation can
  drift. The strategy view groups the rows into eight goals with their coverage, and the roadmap orders the
  next steps for the partial and uncovered rows, each linked to row IDs. No code changed.
- Warm builds with sccache (D80). `athena.toml` now pins `[tools.sccache]` at `0.10.0`, and the change and
  study capabilities set `RUSTC_WRAPPER` to `{athena_home}/tools/sccache/0.10.0/bin/sccache`, `SCCACHE_DIR` to
  `{athena_home}/sccache` and `CARGO_INCREMENTAL` to `0`. `CARGO_TARGET_DIR` and `CARGO_TERM_COLOR` are
  unchanged. This is the step D79 deferred. The `config.rs` tests that assumed no pin now read the pin from
  `athena.toml` and strip it to test the optional case. The speedup is not measured.
- Optional sccache support in configuration and setup (D79). `[tools.sccache]` in `athena.toml` may hold a
  `version` and nothing else; it is absent today, so every existing `athena.toml` still parses. When it is
  present, `cargo run -p xtask -- setup` runs `cargo install --locked --version <v>` into
  `<athena_home>/tools/sccache/<v>`, skips that when the binary is already there, and stops with a message
  if the install fails. Environment values in a capability's `env` may use `{athena_home}`, and
  `paths::sccache_binary` derives the binary path from the one pinned version. `athena.toml` itself is not
  changed in this entry: it sets no pin and no `RUSTC_WRAPPER`, and a later job does that. Unit tests cover
  these; no real sccache install was run.
- Checks can be skipped for prose-only changes. A check in `athena.toml` may carry `skip_when_only`, a list
  of path patterns (`dir/`, `*.ext` at any depth, or an exact path). The runner skips the check, with a
  "not run" note in its record, only when the change is not empty and every changed path matches. Absent
  means the check always runs (row M31 of `docs/enforcement.md`). `athena.toml` now sets the key on the
  change capability's fmt and clippy checks only, with `docs/` and `*.md`, so a prose-only change skips
  them. The test check never skips: `xtask/tests/policy.rs` reads `docs/*.md` and scans every tracked
  file, so a prose change can fail a test.
- Study briefs carry the pin Athena resolved. The producer and verifier briefs of a job that pins a
  repository gain a "Pinned source" section with the url, ref and full SHA from the job record; other
  briefs are unchanged. The producer brief's rule against citing commit hashes now bars only hashes made
  during verification and says to cite the pinned instance as given.
- The first study, `studies/firstmate-work-handling/` (D78): firstmate's work handling at the commit the user
  pinned, as typed records (pin, claims, rationales, model, findings, validation). Every claim carries the
  full pinned SHA, a path and line range, and a verbatim quote, and is tagged `[mechanism]` or
  `[prose-only]`. Kept tests in `athena-cap-study` validate the study against the mounted `pinned-source/`
  tree, including the wrong-SHA and quote-mismatch rules; `docs/non-rust-files.md` lists the JSON files.
- A study job's repository is pinned by the core (D75). Before the prediction commit, `athena go` resolves
  the `repo_url` and `repo_ref` in `[capabilities.study]` to a full commit id through a `Pinner` (the real one
  uses `git`), records URL, ref and commit in a new optional `pin` field of the job record, and mounts the
  tree read-only (file permissions) at `pinned-source/` for the producer and the verifier. The change
  capability never pins. `athena.toml` gains the two keys as a commented example; set them to run a study.
- The study capability is registered in the `athena` binary, so the reader can pick `study` and the core can
  run it. Containment, the run step and publishing are not built.
- `athena.toml` sets `repo_url` and `repo_ref` in `[capabilities.study]` to the firstmate repository on
  `main`, the first study instance (D77). The pin tests' `config()` helper strips any existing keys before
  adding its own. This is a governance file change; it governs later jobs only.
- `athena.toml` gains a `[capabilities.study]` section with the same commands, environment and checks (fmt,
  clippy, test) as the change capability, so a study job's grants and gates come from configuration. This is a
  governance file change; the section governs later jobs only.

### Fixed

- The squash check forms its chain from landed jobs only (D74). A rejected job whose records shipped in the
  squash was counted as a link, so its landed retry looked like a fork ("both follow") and later jobs like
  invalid landings. A rejected job is now left out, and a chain head may name it as its previous job.
  Landed jobs that fork are still refused.
- The history check no longer refuses an intervention's re-score in a squash as not following from the job's
  records (D71). It recomputed the closing score from the whole squashed tree, so it counted interventions
  made after the closing score and resolved `user_intervenes` to true early; the recorded score differed in
  that event's `outcome`, `provisional` and `brier`. It now counts only interventions made at or before the
  score's own time. A forged re-score is still refused.
- The history check exempts the squash of PR #14, 5a73478, as decided in D76. It changes `records/` but names
  no job; the exemption is a configuration entry in `athena.toml`, with no code change.

### Added

- The producer brief lists the words the boundary scan (M19) rejects, in a section before the checks (D73).
  A test fails if that list differs from the scanner's.

- A design for native pull-request landing, including a stealth mode that keeps Athena's records out of a
  repository the user does not own (D72, `docs/design/native-pr-landing.md`). Design only; no code or rule
  changes.

- The gate lands a squash of a chain of verified jobs (D69, now accepted). A commit that adds the closing
  records of several jobs passes when their `athena.candidate/2` records form one chain: ordered by
  `previous_job`, the head starting from the parent's content, each job starting where the previous one ended,
  and the last job holding the landed content. Every job still passes every per-job landing check. The
  commit is refused if a job is `athena.candidate/1`, the chain forks or has a gap, a job changes a
  `.gitattributes`, or the commit has more than one parent. `jobs::check` accepts every job of a chain, the
  history walk records every one, and a single-job landing is as strict as before. `docs/enforcement.md`
  (new row M30), design §7.3, and the squash-chain design are updated; no `[history] exempt` entry was added.

- New `athena.candidate/2` record, and the core now writes it: `base_fingerprint` (the fingerprint of the base
  commit's tree) and `previous_job` (the latest job landed in the base commit's history, absent if none).
  `athena.candidate/1` still parses. This is the record and core half of the squash-chain landing design
  (D69); the gate's chain landing rule, the jobs and history changes, and the "implemented" markings are the
  next job, so the gate still refuses a commit that lands more than one job.

- The squash-chain landing design answers its review 2 (Appendix B): the core derives `previous_job` as the
  latest landed job in the base commit's history, a partly landed chain with one job left is judged by the
  single-job rule and a landed predecessor (even `/1`) is found at the parent, the merge-commit message is
  documented, and the schema work names `AnyRecord`, the schema-name table, and its consumers. D69 is amended
  and stays proposed. Documentation only; the build is a later job.

- Review 2 of the squash-chain landing design (`docs/design/reviews/squash-chain-landing-review-2.md`)
  confirms the answers to review 1 and reports one major and three minor findings, chiefly that the design does
  not say where `previous_job` comes from. Documentation only; the design is unchanged.

- The squash-chain landing design answers its review 1: the chain order is recorded (`previous_job`), the
  schema is `athena.candidate/2`, chains that change classification rules or land on a merge commit are
  refused, the security claim is narrowed to accidental mismatches, and a response appendix and a larger test
  list are added. D69 is amended. Documentation only; still a proposal.

- Design `docs/design/squash-chain-landing.md` and decision D69 propose how a squash merge of a chain of
  verified jobs can land without an exemption: a chain-aware landing rule linked by a new
  `base_fingerprint`. It is a proposal only; no code, configuration, or records changed.

- A commit on `[history] exempt` now also excuses the job records it adds (D68, after D66 and D67): the
  history check no longer reports a landed outcome or a score in that commit. Later commits are still judged.

- Decision D66 proposes a remedy for main's history check failing on a squash that carries several jobs:
  stop squashing multi-job pull requests, and excuse the one existing commit with a `[history] exempt`
  entry. It is a proposal only; no code or configuration changed.

- `athena ask "try again on <job>"` now also retries a job that failed (for example one refused at admission,
  which has no verification). Its recorded outcome reason is carried into the reader's "Earlier attempt"
  section as a finding (redacted), and the section says whether the job failed or was rejected. Other
  states (landed, stale, in flight) are still refused, now with a message saying only rejected or failed
  jobs can be tried again.

- `athena ask "try again on <job>"` retries a rejected job. The reader's brief gains an "Earlier attempt"
  section with that job's request and its final verification's findings (redacted); the new job's own
  request stays as typed. A job that is not rejected, or is unknown, is refused with an error naming it.

- "Try again on <job>" and job references now also carry each failed check's name, command, exit code and
  output tail (redacted, at most 1 KiB each, the end kept) in the reader's brief, after the findings and
  reasons, so a retry can see why a check failed.

- A request that names a job by its full id anywhere in its text now shows the reader that job's request and
  final verification findings (redacted, any job state) in a "Referenced jobs" section of the reader's brief.
  At most three jobs are carried, and an id matching no job is ignored. "try again on" is unchanged.

- Independent review 1 of the study capability M1 design
  (`docs/design/reviews/study-capability-m1-review-1.md`): approve with changes, 7 major findings, answered
  checks 1–8 of the design's §9. The design's status line links to it. No code changed.

- The study capability M1 design is revised to answer all 17 findings of review 1, with a response appendix
  and the review's eight decisions settled (D64). Evidence rules are non-waivable, citations and runs are
  tied to the pin, containment and redaction join the run step, and the model gains guards decided by agents,
  unhandled failures, and retry changes. A re-check is required before building. No code changed.

- Review 2 of the revised study capability M1 design
  (`docs/design/reviews/study-capability-m1-review-2.md`): checks every review-1 finding and decision against
  the revision and approves with named changes (3 minor, 1 nit). The design's status line and §9 link to it.
  No code changed.

- New crate `athena-cap-study`: the validation core of the study capability. It defines the typed
  `study.*/1` records and the `study.model/1` work-handling model, implements the eighteen validation rules of
  the design's §5.4 as pure functions (eight evidence rules that no waiver clears, ten model rules that only a
  user-written waiver citing a user intervention clears), looks up git through a trait with an in-memory
  fixture, and implements the `Capability` trait with its prompts. It is not registered in the CLI and runs no
  studied system. The design gains the review-2 changes (R2-m1 to R2-m3). Scope call recorded as D65.

### Fixed

- `athena ask "try again on <job>"` on a job that was itself a retry now shows the reader the original
  request (followed back through the chain of retries, redacted) plus the retried job's own findings. Before,
  the brief carried only the retry phrase as the earlier request. A broken or cyclic chain falls back to the
  last request reached. A bare "try again on" is refused with "say which job to try again on".

### Changed

- Behavior-criterion evidence (D43) now matches a cited command against whole simple commands inside the
  commands the verifier ran (split on `&&`, `||`, `;`, `|`, outside quotes, whitespace collapsed), so a
  command run in a chain or piped to `tail` counts as seen (D63). A different argument, filter, or package,
  or a command never run, is still unseen and leaves the criterion unmet.

- The study capability M1 design (`docs/design/study-capability-m1.md`) now says how to confirm its
  `BRIEF.md` line citations (by quoted passage, with no commit pinned). Citations were re-checked against
  `BRIEF.md`; its cross-references all resolve. No code changed.

- The governed-content invariant and `athena check --history` now accept a landing that was squash-merged
  or rebase-merged, as well as a merge commit. A landing is identified by the job records the commit adds,
  not by `Athena-*` trailers or by the prediction commit being an ancestor. "Prediction before work" is
  proved from the records: the accepted reading must be recorded before the dispatch and before every
  producer and verifier invocation. A trailer that contradicts the records still refuses the landing;
  `Athena-Prediction` is no longer checked, and the `prediction` rule no longer reports. A second landing
  of a job is found from the parent's records and the history walk, not from trailers. See design §7.3.

- `athena check --history` now reads `[history] exempt` from the tip's `athena.toml`, so an entry added
  after the commit it names takes effect. Before, each commit was judged by its parent's list, which could
  never hold such an entry. An entry still must be a full commit id already in history, so it cannot cover
  a later commit. Per-commit checks are unchanged.

- `[history] exempt` in `athena.toml` now excuses the squash commit ee4b0dd, which carried several jobs'
  landings and fails the landing check, so the history check no longer judges that commit's content. This is the user's
  choice of option (a) in D66, recorded as D67. Its content skips the invariant; its jobs' records still get
  the per-record checks. Stopping multi-job squashes (option c) is not yet adopted.

- `[history] exempt` in `athena.toml` now excuses f2a8453, the squash of PR #9, so the history check no longer
  judges that commit. Most of PR #9's jobs predate `athena.candidate/2`, so the chain landing rule (D69)
  cannot link them. Recorded as D70, following D67 and D68.

## [0.1.0]

The first version: the v0 walking skeleton. It takes one request, runs one job through a sub-agent,
verifies the result with a separate agent, and lands one traceable commit with secret scanning on.

### Added

- A Rust workspace split into focused crates, with the dependency direction documented in
  `docs/architecture.md` and checked by a test: `athena-data`, `athena-score`, `athena-git`,
  `athena-gate`, `athena-context`, `athena-agent`, `athena-core`, `athena-cap-change`, `athena-cli`,
  and `xtask`.
- The `athena` command: `ask`, `correct`, `go`, `close`, `status`, `intervene`, `restart`, `check`,
  `stop`, and `start`. Every command accepts `--json`. `athena --version` prints the package version
  and the commit the binary was built from.
- The request flow. A reader turns a request into a reading: a summary, acceptance criteria,
  deliverables, and forecasts. The user accepts it with Enter or corrects it in one line. A producer
  then makes the change in a detached snapshot, Athena runs the checks (fmt, clippy, tests), and a
  separate verifier judges the exact candidate.
- Landing. A change that passes is committed once, with its records, and the branch moves by
  fast-forward only. A change that fails is closed with its findings.
- The `change` capability, the only kind of work v0 can do.
- Records. Jobs, predictions, interventions, restarts, and scores are stored as plain JSON under
  `records/`, documented in `docs/records.md`. Unknown fields are rejected when records are read.
- A commit gate that every commit passes. It scans for secrets with gitleaks, checks that records are
  valid and append-only, and checks size and personal data.
- Scoring of predictions with proper scoring rules (Brier, log-scale weighted interval score,
  and a summed deliverable score), compared against a reference forecast.
- Cost and token capture for every model call made through Claude Code.
- `setup.sh`, an idempotent, version-pinned setup. It reads its versions from `athena.toml` and
  `rust-toolchain.toml`, checks downloads against pinned SHA-256 sums, and never stores credentials.
- Documentation: `README.md`, `BRIEF.md` (the requirements), `docs/architecture.md`,
  `docs/design/athena-v0.md`, `docs/decisions.md`, `docs/enforcement.md`, `docs/records.md`, and
  `docs/non-rust-files.md`.
