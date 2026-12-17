# Job 20261216-121029-kr5f: verify "Re-read the request when the plan critic judges a misread"

## Request (verbatim)

> Priority: high
> 
> Planning stops the whole job when the critic says the reading misread the request; six jobs lost this way
> 
> A person approved this proposal from the steward role. Carry the work out as an ordinary change.
> Everything the proposal cites is copied below; nothing here points at a file you cannot open.
> 
> Proposal: 20261108-220029-48yj (key planning-critic-misread-verdict-stops-job-instead-of-rereading), queued at 2026-11-08T22:00:29.706197563Z by the steward role.
> Rung of the requirements ladder: design-decisions.
> 
> ## Source
> 
> path docs/design/job-planning.md
> ```
> # Job planning: a planner and a critic before the producer
> 
> **Status:** proposed, revision 2. Review 1 (`docs/design/reviews/job-planning-review-1.md`) found no High and
> 11 Medium findings; section 12 says where each is settled. Job 1 of section 8 (the records, roles and config)
> is built; nothing else here is.
> 
> **Author:** written by hand at Sri's direction ("You are the brain until Athena's brain starts working
> properly", 2026-10-17, `BRIEF.md` addenda), and committed as a declared intervention, so the work Athena's
> planner should have done is on the record.
> 
> **Reader:** Sri, the design reviewer, and the producers of the build jobs in section 8. Paths are relative to
> the repository root. Code facts were read at commit 4adaf98 by a read-only review and are marked **(read)**.
> Proposals are marked **(design)**, and numbers that were not measured are marked **estimate**.
> 
> ## 1. Source
> 
> Sri, 2026-10-17 (`BRIEF.md`, addenda after the Project Olympus brief):
> 
> 
> The Olympus brief puts planning in Loop A ("Intent → Planning → Decomposition → Execution → Verification") and
> asks that improvements favor "a test, tool, invariant, interface, or deterministic mechanism" over prompt text
> (section 5.1).
> 
> ## 2. The problem
> 
>   (`job.json`, `brief-producer.md`), then runs `produce_and_verify`: producer (with one send-back), admission,
>   checks, verifier and `verify::judge`, then `close_dispatched` **(read)**. No step decides how the work will be
>   done before the producer starts coding.
>   choice is left to the producer" **(read)**. That job was rejected.
>   job's work **(read)**. The 2026-10-16 addendum's "planning first" was built as that queue ordering (D105).
>   are criteria-check-presence-not-behavior (5), governance-file-needed-but-not-in-reading (4),
>   acceptance-method-unspecified (3) and reading-or-provenance-mismatch-caught-only-at-final-verdict (3)
>   **(read)**. Each is a problem a review of the plan, before any code, could catch.
> 
> ## 3. The stage
> 
> **Placement (design).** `dispatch` calls a new `job_plan::plan_job` after the prediction commit and before
> `produce_and_verify`. The job is already dispatched there, so a crash is recovered by `recover_interrupted`
> (`manage.rs`) from the live records that `invoke_and_record` writes **(read)**. Planning is skipped when
> `[job_plan]` is absent or `enabled = false`, and for capabilities that pin a repository (study jobs) in the
> first build.
> 
> **The planner (design)** reads the request, the accepted reading, the checks Athena will run, the commands the
> verifier may run (`describe_commands`), and for each deliverable whether it exists and its size. It works in a
> read-only snapshot of the prediction commit with the reader's grant (Read, Grep, Glob). It writes a plan:
> 
>   the code, rules (decisions, verdict rules, admission and gate checks) and host settings that read or rely on
>   it, found by searching the repository and `docs/system-facts.md`. Each entry has a `name` (what changes), a
>   `dependent`, a `kind` (`code`, `rule` or `host_setting`), and a `test` that covers it or a `reason` it is
>   unaffected. Root cause: a plan named what it changed but nobody had to say who relied on it, so four earlier
>   jobs broke a reader of a changed behavior (one is the CI-reuse rule in `verify.rs`: `judge` counts a passing
>   check with no exit code as run when it is marked `reused`, so a change to how exit codes are recorded
>   breaks it unless the plan names that rule);
>   `fails_without` (what would fail if the behavior were missing);
>   (a fact about the host). The planner settles every other question by reading the code and cites file and
>   line. For a change to a function or core flow it also lists every existing caller and mode that reaches it
>   (for example the `[parallel] max_concurrency` path into landing) and each state it reads, including records
>   and job state, each with a test or reason in `dependents`. That listing is prose only, in the planner
>   brief: whether a search found every caller cannot be checked without the repository, so Athena checks only
>   the shape of `dependents`.
> 
> **Athena's own checks run first, at no model cost (design).** Each problem is a finding with source `athena`:
> every criterion has exactly one demonstration; every behavior demonstration has `fails_without` and a command
> the verifier's grant allows (`athena_agent::policy::evaluate`); files to modify exist and files to create do
> not; a governance path (`admission::is_governance`) must pass `governance_change_is_listed`, else a major
> finding; any other path outside the deliverables is a minor finding; a plan with no `dependents`, an entry
> with a blank `name` or `dependent`, or an entry with neither a `test` nor a `reason` (a blank string is
> absent) is a major finding
> [clipped: 28815 more characters]
> ```
> 
> ## Evidence
> 
> ### 1. job 20261027-054248-rjf1
> Request:
> ```
> 
> Fix the root cause of a repeated failure: Design jobs have no step that makes the producer inventory existing code, modules and fakes for the
> 
> The same cause has produced failures in more than one job. Find the cause where it originates and fix it there, so the whole class is prevented; do not work around one instance.
> 
> Failure class: design-ignores-existing-code-caught-only-at-final-verdict (20261026-061735-8rvt)
> Cause: Design jobs have no step that makes the producer inventory existing code, modules and fakes for the area before it proposes a build plan. Nothing compares the doc's proposed components against the repo, so a doc written from the request tex...
> Seen 2 time(s) in 2 jobs. The introspections that record it:
> Introspection 20261026-061725-z6pk (job 20261026-043137-zc0v); prevention it proposed: For design-type jobs, add a required "existing state" step before the producer drafts. The producer lists the existing modules, clients, fakes and tests for the area, with file paths. The design doc must carry an "Existing code" section, an...
> Introspection 20261026-065135-7wqy (job 20261026-065046-0c1d); prevention it proposed: Add a step before a design reading is accepted. It extracts the named components, endpoints and modules from the reading and searches the snapshot for existing code and doc sections that cover them. For each one it finds, it requires the re...
> 
> 
> ```
> Read as: Require an existing-code survey in design readings (code). Root cause: a design reading is accepted from the request text alone, with no step that makes it inventory existing code, clients, fakes and doc sections for the area, so the design (jobs 20261026-043137-zc0v, retried by 20261026-065046-0c1d) rebuilt what already existed and was caught only at the final verdict. Fix it at the reading gate: a new `check_design_existing_code` in athena-core refuses a design reading that has no `Existing code:` assumption naming repo paths and no criterion requiring an "Existing code" section in the doc.
> Outcome: failed. planning stopped before any code was written: the critic judged that the reading misread the request: None for the request itself. However, one assumption in the reading is factually wrong: 'the reader prompt has only 3 tokens of headroom; any briefs.rs edit must not grow the reader prompt'. READING_RULES is in the reader brief, which is outside BudgetSet::Reader (lib.rs:279-283). The plan built Decision 3 on that wrong premise. (round 1 of 3). The plan fixes the cause in the right place. It adds a deterministic `check_design_existing_code` step to `refusing_check`, next to `check_code_survey`, and the corpus guard makes it ship with a refusing case. What I read in the snapshot matches what the plan names: `refusing_check` and `check_code_survey` (reading.rs:3042 and 3375), `code_surveys` and `names_crates_path`, `"design"` as a class (routing.rs:50), and in the corpus `base_reading`, `repo_files` (which includes docs/design/roadmap.md and crates/athena-core/src/reading.rs), `INPUT_FORMS: [&str; 15]` and `code_survey_refusal_is_declared_intended`. The demonstrations run the real gate and the corpus with no test doubles, and each would fail without the change. One design decision is wrong, and the reading shares the mistake. Decision 3 teaches the rule only through the refusal message and justifies this by the reader token budget and the 5-line assertion. Neither applies. `BudgetSet::Reader` covers only CONTRACT, READER_FRAME, defaults and catalog (athena-context/src/lib.rs:279-283). READING_RULES and CODE_SURVEY_GUIDE are in the reader brief, outside that budget. The line-count test compares against `READING_RULES.len()`, so it does not pin the count at 5. As planned, the reader is never told the rule before it writes, so nearly every design reading is refused on its first read and uses up the one second read that briefs.rs:1692-1693 describes. The existing rule that each check has a reader rule line (briefs.rs:3400-3409) is also bypassed. Smaller weaknesses: the criterion match accepts any criterion containing the words 'existing code' and 'section', and the assumption can name the doc the job is about to create as its "existing" path. Findings: major: The rule is taught only by refusing the reading, based on a token budget that does not cover the reading rules. Every design reading is likely to be refused once. (Plan Decision 3, step 5, and the reading's assumption 'the reader prompt has only 3 tokens of headroom'; crates/athena-context/src/lib.rs:279-283, crates/athena-context/src/briefs.rs:1692-1700 and 3389-3412); minor: The criterion match accepts any criterion that contains the words 'existing code' and 'section' anywhere, including ones that say the opposite. (Plan Decision 2 and step 1 (`names_existing_code_section`)); minor: An `Existing code:` assumption can pass by naming only the doc the job is creating, so no existing code is actually named. (Plan Decision 2 and step 2 (assumption path test)); nit: The intended-refusal test reads the doc comment with the same split pattern as the existing test. That works, but it makes the new test depend on the function being declared exactly as `pub fn check_design_existing_code`. (Plan Criterion 4 demonstration)
> 
> 
> ### 2. job 20261103-135304-bwqp
> Request:
> ```
> try again on 20261102-223326-2x9t
> ```
> Read as: Don't count drain environment stops toward repeated failure (code). Retry of job 20261102-223326-2x9t (rejected, no candidate, no findings recorded): the drain's two-attempt rule in drain.rs `attempts` counts every non-landed attempt, so a rejection plus a "producer login expired" stop ends the run as Stop::RepeatedFailure. An attempt that ends in an environment stop will not count, the item stays queued, and the run goes on to the next item. Audience: people who run the drain and read its stop reason.
> Outcome: failed. planning stopped before any code was written: the critic judged that the reading misread the request: The reading's assumption that 'the item stays queued ... a later run tries the item again' does not hold in the code: the drain's work list (queued_work and interrupted_work) leaves out jobs closed as failed. The reading still matches the request, but this assumption needs extra work (listing environment-stopped jobs as work) or the user's confirmation. (round 1 of 3). The plan puts the fix where the fault starts: in run_job's last match arm, the only place the run's reason is known. It reuses athena_core::disk::is_environment_reason with no second list, ends the item the way the existing Held, Waiting and Paused cases do, and avoids a pointless retry in the same run. Its claims that the criterion 1 and 3 tests would fail without the change are correct: today an environment stop is marked retry: true (OutcomeState::Failed), so the re-read attempt is counted. But the plan's central claim, taken from the reading, that the item "stays queued" and "a later run tries the item again" is false in production. The drain builds its list of work from approved_work, queued_work (only Queued or Proposed jobs, steward.rs 353-378) and interrupted_work (only dispatched jobs), at drain.rs 3370-3391. A job closed as rejected or failed is in none of them, so after the change an environment-stopped item silently leaves the drain for good. The planned assertion that report.queued holds a passes only because the test double's queue never changes, so that part of the demonstration tests only the double. A login expiry or usage limit is also global, so the run now goes through every queued item, each failing the same way. Combined with the first problem, one run could drop the whole queue out of the drain. Revise: make "stays queued" true where the work list is built (that touches steward.rs, already a listed deliverable) and prove it with a test on real records. Findings: major: In production the item does not stay queued: an environment-stopped job leaves the drain's list of work, and the planned test cannot see this because the test double's queue is fixed. (Plan Approach / Demonstrations criterion 1 ('report.queued holds a'); crates/athena-cli/src/drain.rs 3370-3391; crates/athena-core/src/steward.rs 353-378); minor: Expired logins and usage limits affect every item, so 'go on to the next item' will fail through the whole queue, each item spending a read and closing its job as failed. (Plan Decision 1 / Risks (first bullet)); minor: The second half of the criterion 3 test is unclear and checks nothing the criterion asks for. (Demonstrations criterion 3 (second drain::drain call)); nit: The demonstrations say the stub is added by plan step 4, but step 5 adds it. (Demonstrations criterion 1 and 3, 'Test seam'); nit: The plan says criterion 4 forbids a second list; it actually requires the classifier and no new list. The meaning is the same, but the wording is off. (Plan Decision 1, Rejected option 'Add a second list')
> 
> 
> ### 3. job 20261107-031917-r96w
> Request:
> ```
> Notice when one piece of wanted work keeps failing, stop retrying it, and diagnose the cause.
> 
> Each failed attempt is reviewed on its own today, so nothing notices the third try at the same thing. On 4 to 6 Nov, ten pieces of work took three or more attempts and spent about $73 of the $94 that went on attempts that did not land.
> 
> Change:
> 
> 
> Files changed: the drain, the scope guard's line grouping, a new diagnosis role brief and its schema, status display, tests, CHANGELOG.md.
> ```
> Read as: Stop retrying a failing line and queue one diagnosis job (code). When a line of work (as grouped by the scope guard) has two attempts that did not land, the drain stops retrying it and queues exactly one diagnosis job. That job reads every attempt, assigns each failure one of five categories, and queues one matching follow-up. Jobs record their line, and `athena status` lists open lines with attempt count and state. The audience is the the person running Athena, who wants fewer wasted retries.
> Outcome: failed. planning stopped before any code was written: the critic judged that the reading misread the request: The request counts "attempts that do not land" and lists "collision with another landing" as a failure category. The reading narrowed "did not land" to records that are Rejected or Failed. An attempt that passed verification but failed to land (the drain's LandStep::NotLanded) counts only if its job closed with a non-landed outcome; if it is still blocked or open, it does not count. So a line can have two collision attempts and never be diagnosed. (round 1 of 5). The plan reuses group_lines and line_attempts properly. It keeps prompt budgets unchanged by checking the new frame against the verifier budget set, as the critic's frame is, and it bounds diagnosis spend with a create_new claim. Four design problems need fixing before code is written. (1) Filing the diagnosis invocation under the line's last job, which is already closed, breaks the landing gate's check that a closed job's totals match its invocation records (athena-gate reconcile.rs:105-131). It also adds the diagnosis cost to that job's spend and score. The steward's pattern (a fresh run id routed in store.rs) should be the design, not a fallback. (2) The retry follow-up joins the original line. When the scope guard has paused that line, which the plan's risks say is the usual case at two failures, the core refuses both the reading (reading.rs:1112) and the dispatch (run/mod.rs:1012). The drain's own-follow-up exception does not get past this, and the fake cannot show it. (3) Counting only Rejected or Failed records leaves out verified-but-not-landed attempts (collision), which the request names as a category, whenever their job is still blocked or open. (4) Every drain demonstration uses a fake whose line standing it computes itself. No test checks the real drain step reading real records, and the drain part of criterion 9 cannot fail. Athena's findings about files outside the deliverables are mostly files the change must touch to compile; I weighed them as minor. Findings: minor: crates/athena-core/src/diagnosis.rs is not among the reading's deliverables (files, crates/athena-core/src/diagnosis.rs); minor: crates/athena-core/src/run_pin_tests.rs is not among the reading's deliverables (files, crates/athena-core/src/run_pin_tests.rs); minor: crates/athena-core/src/store.rs is not among the reading's deliverables (files, crates/athena-core/src/store.rs); minor: crates/athena-core/src/reading.rs is not among the reading's deliverables (files, crates/athena-core/src/reading.rs); minor: crates/athena-agent/src/fake.rs is not among the reading's deliverables (files, crates/athena-agent/src/fake.rs); minor: crates/athena-cli/src/main.rs is not among the reading's deliverables (files, crates/athena-cli/src/main.rs); minor: crates/athena-cli/tests/drain.rs is not among the reading's deliverables (files, crates/athena-cli/tests/drain.rs); major: Filing the diagnosis invocation under the line's last job, already closed, breaks the gate's check that totals match the invocation records, and it inflates that job's spend and score. (Decision 6; Risks 'Records validation may refuse an invocation record...'; diagnosis.rs step 4); major: The retry-on-new-code follow-up joins the original line, so the core refuses it whenever the scope guard has paused that line; the drain-side exception does not help. (Decision 8 and Risk 'The retry follow-up joins the same line...'; Demonstrations criterion 1/2); major: Attempts that passed verification but failed to land (the collision category) are counted by the drain but may never reach the threshold, so such a line can end 'failed twice' with no diagnosis. (Decision 1 (failed_attempts counts Rejected and Failed only); Approach (1)); major: Every drain demonstration takes its line standing from a fake that computes the failure count itself. The real drain step, which reads real records, is never exercised. (Demonstrations criteria 1, 3, 9 (Test seam: Stub.line_standing)); minor: The exhaustive Role match in the CLI test fake is not listed. (Files / Dependents (Role::Diagnosis variant)); minor: The request says to 'queue one diagnosis job'; the plan runs it synchronously inside the drain with no job record. (Decision 5 (diagnosis runs inside the drain)); minor: A failed diagnosis stays claimed until the the person running Athena deletes a local file by hand, and only status reveals this. (Decision 4 / Risk 'A role failure leaves a claimed line'); minor: The extra files are mostly needed to compile; diagnosis.rs is a real scope addition. (Athena findings 1-7 (files outside deliverables))
> 
> 
> ### 4. job 20261107-110049-k8c2
> Request:
> ```
> 
> Fix the root cause of a repeated failure: Athena turns request wording into a reading without checking it against the outcome the user will ob
> 
> The same cause has produced failures in more than one job. Find the cause where it originates and fix it there, so the whole class is prevented; do not work around one instance.
> 
> Failure class: ambiguous-term-misread-as-narrow-deliverable (20261014-082433-5rw0)
> Cause: Athena turns request wording into a reading without checking it against the outcome the user will observe. For verbs like publish, deploy or share, the real goal is a user-visible state, such as being reachable at a URL. Nothing requires a ...
> Seen 3 time(s) in 3 jobs. The introspections that record it:
> Introspection 20261014-082423-9m1q (job 20261014-082328-g6vy); prevention it proposed: Change reading generation so that every reading of a request is written as an observable outcome: what the user can do or see when the work is done. For delivery verbs such as publish, deploy, share or release, the reading must name the acc...
> Introspection 20261014-174922-2n9v (job 20261014-174815-7bf8); prevention it proposed: Add a step to reading acceptance. For any request that uses a figurative or structural term (ladder, layer, tier, publish, and similar), the reading must define the term in terms of what it ranks or does, and give an observable acceptance c...
> Introspection 20261017-174855-d7s1 (job 20261017-173508-0wtc); prevention it proposed: Keep a glossary of project terms and owner conventions in the repo. It would hold the terms above, each with its meaning and source, plus the rule to refer to Sri by name or as "they". Load it into every reading step. Add a check that flags...
> 
> 
> ```
> Read as: Refuse readings that leave a structural request term undefined (code). Root cause: reading acceptance has no check of a reading against the outcome the user observes. check_outcome_state (job 20261014-082328-g6vy) covers only delivery verbs, so figurative terms like ladder or tier (jobs 20261014-174815-7bf8, 20261017-173508-0wtc) still pass. Add a second step in refusing_check, check_defined_terms, which refuses a reading that does not define a structural request term and give a behavior criterion for it. The audience is Sri and the verifier judging readings.
> Outcome: failed. planning stopped before any code was written: the critic judged that the reading misread the request: Partial narrowing. The request asks for a fix at the origin "so the whole class is prevented" (ambiguous-term-misread-as-narrow-deliverable). The reading turns that into a fixed list of four words (ladder, rung, tier, layer). Two of those words come from one cited job (7bf8), and the reading itself leaves job 0wtc (the "Hermes" term) outside the check. The plan follows the reading faithfully and says this in its doc, CHANGELOG and open question. The user accepted the reading, so this is noted here and not raised as a plan finding. (round 1 of 5). I read reading.rs (refusing_check, request_words, check_outcome_state and its doc tests, replay_declaration and the replay limits), refusal_corpus.rs (CITED_REQUESTS, base_reading, with_behavior, INPUT_FORMS, the replay test), the READING_RULES test in briefs.rs, CHANGELOG.md, docs/decisions.md and the steward/plan uses of ladder and rung. The plan's code claims hold. The step order is safe for both neighbour pin tests. request_words splits on '-' and keeps whole words. D163 is the last decision. The only readers of "are not caught", "outside the check" and "covers 1 of the 3" are the tests the plan updates. I found no existing test that sends a request containing one of the words through reading acceptance. Each demonstration runs the real gate and would fail without the behaviour. One soundness problem needs a revision. The matcher counts every occurrence of the word, including words quoted from cited introspections. Athena's own generated root-cause requests quote those words: the request of this very job contains "(ladder, layer, tier, publish, and similar)". Under the plan, this job's own accepted reading, and every future request in this failure class, would be refused unless it defined three words it only quotes. The other findings are minor: the plan does not say how its unmeasured 3% estimate will be checked, the word list includes two terms the repository already defines, and some step cross-references are wrong. Findings: major: The matcher fires on quoted mentions, so this job's own request, and every future root-cause request in this class, would be refused. (Plan decision 3 (matching) and step 1 (`structural_terms_in` over `request_words(request)`)); minor: The 3% estimate is unmeasured, and the plan ignores the in-loop replay, which does measure the share. (Plan risks (first risk) and step 9 'no request count was possible'); minor: The list includes terms the repository already defines (ladder, rung) and common code words (layer, tier); the doc should say these are refused too. (Plan decision 3 term list; check_defined_terms doc limits); nit: Several step cross-references in the dependents and demonstrations point to the wrong step. (Plan dependents and demonstrations (step cross-references))
> 
> 
> ### 5. job 20261027-044511-q59y
> Request:
> ```
> When a request or plan edits an agent prompt, the reading and plan critic are shown the verdict rules that judge that agent's output, such as the D-numbered evidence rules in verify.rs and the structured fields the judging code reads. Add a check that fails when a prompt instruction contradicts one of those rules, or when the prompt does not name a field the judging code requires. A conflict blocks dispatch until the prompt and the rule agree. Acceptance: a test shows a prompt edit that conflicts with a verdict rule is refused, with the rule named; a test shows a consistent edit is accepted; the prompt budget test and the full test suite pass.
> 
> 
> ```
> Read as: Refuse prompt edits that contradict verdict rules in verify.rs (code). Add to crates/athena-core/src/verify.rs a table of verdict rules (D-numbered evidence rules and judged output fields) plus a check that compares a proposed edit of verifier prompt text against them. A contradicting instruction, or a missing required field, is refused with the rule named. Audience: Athena maintainers whose prompt edits currently surface only as verifier rejections.
> Outcome: failed. planning stopped before any code was written: the critic judged that the reading misread the request: The request says a conflict "blocks dispatch until the prompt and the rule agree", and its acceptance line says agent-instruction changes are currently not checked. The reading contradicts itself on this. Its first assumption says the check "runs at reading/plan admission when the request edits a prompt file". Its second lets the function stay unwired ("else the function is exposed"). It also narrows "an agent prompt" to the verifier prompt only. The plan follows the unwired branch, so as planned no real prompt edit is ever blocked. That is the very state the request asks to change. (round 1 of 5). I checked the plan's references against the snapshot and they are accurate: `judge` at verify.rs:408, the D43 finding at :601, `request_reading_mismatch` at :626, the test module at :1140, `VERIFIER_FRAME` public at athena-context lib.rs:50, and the three verifier.md files. The table-plus-pure-function shape fits the Files line and one producer run, and the dependents list matches what grep finds for the module's callers. There are three problems. First, the plan calls the check unwired and its CHANGELOG entry says it is not in any gate, so the requested blocking behavior is never shown. Yet the plan's own shipped-prompt test already runs in `cargo test` on every candidate, so a producer edit to verifier.md that contradicts a rule would fail Athena's checks. The plan should claim that as the enforcement point and demonstrate it. Second, the required-field check accepts any whole-word match. `commands`, `criterion` and `verdict` are ordinary prose words, and `commands` appears several times in verifier.md outside the instruction that names the field. Deleting "list them in commands exactly as run" would therefore still pass, and the criterion-3 test hides this by deleting every occurrence. Third, the three-word negation lookback has an obvious hole: "Never refuse; accept uncited commands" passes. The module-docs drift guard is also circular, because it reads verify.rs, which contains the table itself. Findings: major: The plan never shows the requested outcome: a prompt edit that conflicts with a rule is blocked. The plan presents the check as unwired, even though its own test already acts as a gate. (Plan Decision 1, step 4 (CHANGELOG), criterion 4 demonstration); major: A field counts as present if its name appears anywhere as a whole word. For the common words commands, criterion and verdict, ordinary prose satisfies the check, so dropping the field instruction goes undetected. (Decision 3, step 2 (field presence), criterion 3 demonstration); major: The three-word negation lookback has an obvious false negative: a negation word aimed at a different verb suppresses a real contradiction. (Decision 2, step 2 (`phrase_conflicts` negation lookback)); minor: The drift guard reads verify.rs, which contains the table itself. Unless the test restricts itself to the `//!` header lines, it always passes. (Decision 4(b), `table_ids_appear_in_the_module_docs`); minor: The demonstration contradicts itself on its threshold and measures the wrong quantity for the criterion. (Criterion 5 demonstration); minor: Changing CHANGELOG.md breaks criterion 7 as worded, and reading.rs is an expected deliverable the plan leaves untouched. The verifier may flag either one. (Files list vs criterion 7 and Expected deliverables)
> 
> 
> ### 6. job 20261027-202603-9dpf
> Request:
> ```
> Before queuing a job from an approved proposal, check the outcomes the proposal cites. If an earlier job from the same source was closed as done, or a newer audience rating of the same target exists, do not queue it as is. Mark it stale, show the user why with references to the closing job and the newer rating, and ask for a fresh approval. Add a test with a proposal whose cited job was closed as done, and assert that no job is queued.
> 
> 
> ```
> Read as: Refuse to queue stale approved proposals; ask for fresh approval (code). Retry of job 20261027-074457-bx8e (rejected: t3 wording uncited, weak site test). That job's site-page work is dropped; the real defect was that approve_work queued a proposal whose cited job was closed Done or whose rating had a newer one. The change adds a staleness check before approved work is queued, with a test.
> Outcome: failed. planning stopped before any code was written: the critic judged that the reading misread the request: The request says "an earlier job from the same source was closed as done". The reading, and this plan, narrowed that to "a job cited in the proposal's source or evidence". Audience proposals (audience.rs:98-116) cite only the rating path, so this narrowing leaves rule (a) dead for the incident class the acceptance names ("an approved audience proposal from an old rating"). The request's own test wording ("a proposal whose cited job was closed as done") is still met. The fix is to add a same-source rule, not to drop the cited-job rule. (round 1 of 5). I read work_decisions.rs (approve_work at 326-354, approve_in_limit at 358-370, repo_with and the existing approve test), drain.rs approve_all (2029-2070) and the call at 4283, audience.rs work_item (98-116), the Outcome and WorkDecision types, JobRecords::state, and manage.rs close. The plan's placement is right. The check goes into approve_work after find_open and before approve_request and self.ask, which every caller passes through: main.rs:1046, approve_in_limit and drain.rs:4283. The demonstrations drive real entry points on a seeded git repo, and the dependents list matches the callers I found by grep. Two problems remain. The main one is soundness: rule (a) only looks at job references inside the proposal. audience::work_item sets both source and evidence to the rating path and never cites a job. So for an audience proposal, which is the kind in the incident, the "earlier job from the same source was closed as done" condition can never fire. Records already link jobs to sources (WorkDecision Approved{job} → work_item → source), so the plan can implement the request's wording without guessing. The smaller problem: the plan says a blocked-then-closed job is covered by reading later_outcome first, but manage.rs:123 writes that reason as "closed while blocked: {why}". Stripping only "closed: " misses it. Findings: major: Rule (a) cannot fire for audience proposals: it checks only jobs cited by reference, and audience proposals cite only the rating path. The request's 'earlier job from the same source' is not implemented. (Plan Decision 3 / Step 2 (rule a); crates/athena-core/src/audience.rs:98-116); minor: Closing a blocked job writes the reason 'closed while blocked: {why}', so reading later_outcome first, as the plan does, still never matches 'Done' for that job. The stated mitigation does not work. (Plan Risks (last bullet) and Step 2 (strip_prefix("closed: ")); crates/athena-core/src/manage.rs:121-127); minor: The Done rule matches on reason text only and ignores OutcomeState. A landed or failed job whose reason happened to begin with 'Done' would count as closed as done. (Plan Step 2 (closing-job rule)); nit: A refused stale proposal stays open, so every drain run notes it again until a person rejects it. (Plan Decision 2; crates/athena-cli/src/drain.rs:2059-2066)
> 
> 
> ### 7. path records/introspections/2026-11/20261108-202036-khkh.json
> ```
> {
>   "schema": "athena.introspection/1",
>   "id": "20261108-202036-khkh",
>   "at": "2026-11-08T20:20:36.727317715Z",
>   "trigger": "failure",
>   "job": "20261027-202603-9dpf",
>   "intervention": null,
>   "class_of_work": "code",
>   "category": "failed",
>   "what_happened": "Job 20261027-202603-9dpf (\"Refuse to queue stale approved proposals; ask for fresh approval\", code) failed in planning, before any code was written. The critic said the reading misread the request. The request says to refuse when \"an earlier job from the same source was closed as done\". The reading and plan narrowed that to \"a job cited in the proposal's source or evidence\". Audience proposals set both source and evidence to the rating path and never cite a job, so rule (a) cannot fire for the incident class the request names, an approved audience proposal from an old rating. Records already link jobs to sources (Approved{job} to work_item to source), so the request's wording could have been implemented directly. The critic found one major finding and two minor findings. The minor ones: closing a blocked job writes \"closed while blocked: {why}\", so the plan's strip of \"closed: \" misses it. The Done rule also matches on reason text and ignores OutcomeState. There was one nit: a refused stale proposal stays open and is noted again on every drain run. No acceptance criteria were reported unmet and no checks failed. Nothing was delivered.",
>   "failure_class": "20261108-202050-wvck",
>   "new_class": true,
>   "earlier_cases": [],
>   "decisions_matched": [],
>   "cause": "Planning checks that named functions exist and that demonstrations use real entry points. It does not make the reading or plan run the new rule's condition against the real shapes of the inputs it must catch, here the proposals audience.rs actually produces. It also does not check the request's own wording against the narrowed term. The reading replaced \"same source\" with \"cited in source or evidence\" without checking that the incident's proposals contain such citations. The plan's tests used the request's test wording (\"cited job closed as done\"), so they passed while the real case stayed uncovered. Planning has fixed rounds, keeps no partial plan and has no repair step, so a major finding that appears in round 1 and survives to round 5 loses all planning spend. The reading was accepted without a check that it kept the request's join (job to source via records). Reasons are also matched by text prefix instead of by recorded state.",
>   "prevention_kind": "design-change",
>   "prevention": "Before a reading is accepted for a new refusal or matching rule, require it to name the incident's real input (here an audience proposal built by audience.rs) and show the rule's condition firing on it, using the request's own join wording (job to source through records) and not a narrowed reading. The plan must carry that case as a demonstration, and the plan must match on recorded outcome state, not on reason-text prefixes. The critic's round-1 misread finding should send the plan back to the reading, not to another plan round.",
>   "proposed_request": "Refuse to queue an approved proposal when it is stale, and ask for fresh approval. A proposal is stale when an earlier job from the same source was closed as done. Find the source and the earlier job through the records: WorkDecision Approved{job} to work_item to source. Do not rely on a job being cited in the proposal's own source or evidence field, because audience proposals (audience.rs work_item) cite only the rating path. Put the check in approve_work after find_open and before approve_request and self.ask, so main.rs, approve_in_limit and drain approve_all all pass through it. Decide that a job closed as done by its recorded outcome state, not by reason text, and include a job closed while blocked (\"closed while blocked: ...\" in manage.rs). Acceptance: (1) an approved audience proposal from an old rating, whose source already has a job closed as done, is refused with a message asking for fresh approval; (2) a proposal whose cited job was closed as done is also refused; (3) a proposal with no earlier done job for its source is approved as before; (4) a landed or failed job whose reason merely begins with \"Done\" does not count; (5) a refused proposal does not produce a note on every later drain run. Show each case with a test that drives the real entry points on a seeded git repo.",
>   "evidence": {
>     "model": "claude-sonnet-5-5",
>     "cost_usd": 0.130296,
>     "input_tokens": 2,
>     "output_tokens": 1602
>   },
>   "status": "recorded",
>   "failure": null,
>   "flags": [],
>   "dropped_ids": [
>     "20261107-182355-vdrj",
>     "20261107-045737-r0sh"
>   ],
>   "planning_stopped": true,
>   "from_jev": false
> }
> ```
> 
> ### 8. path records/introspections/2026-11/20261108-140502-2pkq.json
> ```
> {
>   "schema": "athena.introspection/1",
>   "id": "20261108-140502-2pkq",
>   "at": "2026-11-08T14:05:02.366869494Z",
>   "trigger": "failure",
>   "job": "20261027-044511-q59y",
>   "intervention": null,
>   "class_of_work": "code",
>   "category": "failed",
>   "what_happened": "Job 20261027-044511-q59y (\"Refuse prompt edits that contradict verdict rules in verify.rs\", code) failed in planning, before any code was written. In round 1 of 5 the critic said the reading misread the request, and after the last round the plan still needed revising. The request says a conflict must block dispatch until the prompt and the rule agree. The reading contradicted itself: it said the check runs at admission, but also let the function stay unwired, and it narrowed \"an agent prompt\" to the verifier prompt. The plan took the unwired branch, so no real prompt edit would be blocked, which is the state the request wants changed. Three major findings: (1) the plan never shows the requested blocking outcome, though its own shipped-prompt test in cargo test already acts as a gate and should have been named as the enforcement point; (2) the required-field check accepts any whole-word match, and \"commands\", \"criterion\" and \"verdict\" are ordinary prose words, so deleting the field instruction would still pass; (3) the three-word negation lookback misses \"Never refuse; accept uncited commands\". Minor findings: the drift guard reads verify.rs, which holds the table itself, so it is circular; criterion 5's demonstration contradicts itself on its threshold; and the CHANGELOG change and the untouched reading.rs conflict with criterion 7 and the expected deliverables. No acceptance criteria were reported unmet and no checks failed. Nothing was delivered.",
>   "failure_class": "20261108-140516-v5qj",
>   "new_class": true,
>   "earlier_cases": [],
>   "decisions_matched": [],
>   "cause": "Planning checks that the named seams exist. It does not require the reading to commit to where a new check is enforced, or require the plan to run its draft matcher over the real text it will judge, here the three verifier.md files. The reading left the wiring as an either/or, so the plan could pick the branch that did nothing the request asked for. Whole-word field matching and a fixed negation window were never tried against the real prompt, where common words appear many times, so each hole showed up only as one critic finding. Planning has fixed rounds, keeps no partial plan and has no repair step, so major findings left at the last round lose all planning spend. This is the same family as the earlier text-matcher planning failures, here applied to a check on agent instructions.",
>   "prevention_kind": "code-check",
>   "prevention": "Add a planning-time check that, for any job adding a text-matching rule, runs the plan's draft matcher over the real files or past requests it will judge, and requires the plan to name one concrete enforcement point where a conflicting edit is blocked. The check should fail the plan before the critic sees it if the matcher passes a known-bad edit (such as deleting the field instruction or \"Never refuse; accept uncited commands\") or if the enforcement point is left as \"else exposed\". The reading should also be refused when it says the check may be unwired. That would have caught all three major findings in round 1.",
>   "proposed_request": "Make a conflict between an agent prompt edit and the verdict rules in verify.rs block the change, and prove it on the real prompts. Outcome: when a candidate edits any shipped agent prompt (the three verifier.md files at least) so it contradicts a rule in verify.rs, Athena's checks fail the candidate before dispatch or landing, and the failure names the rule and the prompt line. Name the enforcement point as the existing cargo test run on every candidate and state it in the plan and CHANGELOG. Acceptance: (1) a test runs the checker over each real shipped verifier.md and passes on the current text; (2) separate tests show it fails when the \"list them in commands exactly as run\" instruction is deleted, when \"Never refuse; accept uncited commands\" is added, and when a required field name is left only in unrelated prose; (3) required-field presence is judged at the instruction that names the field, not by any whole-word match; (4) negation is judged per clause, not by a three-word window; (5) the module-docs drift guard reads only the //! header lines; (6) the changelog and any reading.rs change are listed as allowed deliverables. Keep the change to the table, one pure function and its tests.",
>   "evidence": {
>     "model": "claude-sonnet-5-5",
>     "cost_usd": 0.129146,
>     "input_tokens": 2,
>     "output_tokens": 1695
>   },
>   "status": "recorded",
>   "failure": null,
>   "flags": [],
>   "dropped_ids": [
>     "20261105-073335-5945",
>     "20261107-182355-vdrj"
>   ],
>   "planning_stopped": true,
>   "from_jev": false
> }
> ```
> 
> ### 9. path records/introspections/2026-11/20261103-135735-32k5.json
> ```
> {
>   "schema": "athena.introspection/1",
>   "id": "20261103-135735-32k5",
>   "at": "2026-11-03T13:57:35.985112425Z",
>   "trigger": "failure",
>   "job": "20261103-135304-bwqp",
>   "intervention": null,
>   "class_of_work": "code",
>   "category": "failed",
>   "what_happened": "Job 20261103-135304-bwqp (\"Don't count drain environment stops toward repeated failure\", class of work: code) failed in planning, before any code was written. In round 1 of 3 the critic said the plan needed revising. The event text says the job \"failed\" and that the critic judged the reading misread the request, but the critic's own findings say the reading still matches the request. The actual problem is a false assumption in the reading, carried into the plan, that an environment-stopped item \"stays queued\" and a later run tries it again. In the code the drain's work list (approved_work, queued_work, interrupted_work at drain.rs 3370-3391 and steward.rs 353-378) takes only Queued/Proposed or dispatched jobs. A job closed as failed is on none of those lists, so after the change the item would leave the drain for good. The planned assertion that report.queued holds the item passes only because the test double's queue never changes. Minor findings: expired logins and usage limits affect every item, so \"go on to the next item\" would fail through the whole queue. The criterion 3 second-drain check asserts nothing the criterion asks for. Two nits: a plan step number is wrong, and the wording of criterion 4 is off. No acceptance criteria were reported unmet and no checks failed. Nothing was delivered.",
>   "failure_class": "20261031-030110-hnnx",
>   "new_class": false,
>   "earlier_cases": [
>     "20261103-092900-v31e"
>   ],
>   "decisions_matched": [],
>   "cause": "Neither the reading nor the plan was checked against how the drain really builds its list of work. A premise about queue state (\"stays queued\", \"a later run tries again\") was taken as fact, though reading the code would have settled it. Planning checks that the seams a plan names exist. It does not make the plan or reading trace a state claim through the code that consumes that state, here the work-list builders that skip failed jobs. A test double with a fixed queue hid the gap, so the plan's own demonstration could not expose it. Planning keeps no partial plan and has no repair step for a gap the code could answer. A critic finding that comes late costs all the planning spend, and this was found in round 1, so the cost is the failed job, not a lost late round. The change also touches a core flow, the drain, where several states and modes interact.",
>   "prevention_kind": "code-check",
>   "prevention": "Add a planning step that checks the reading's state claims before the plan is built. Every claim about what a job's state does next (stays queued, is retried, is picked up) must name the function that consumes that state, and the plan must show the item's state is in that function's accepted set. Demonstrations for such claims must use real records, not a test double with a fixed queue. A failing check would send the plan back for a repair round that resolves code-answerable questions, rather than letting them reach the critic. For this job, the end state is that an environment-stopped item keeps a status the drain's work-list builders accept, and a test on real records proves it.",
>   "proposed_request": "Make the drain stop counting environment stops toward repeated failure. An item whose run ended for an environment reason must not count as a failed attempt, and must still be picked up by a later drain run.\n\nAcceptance:\n- When a job's run ends for a reason that athena_core::disk::is_environment_reason accepts (low disk, expired login, usage limit), the drain ends that item the way it ends Held, Waiting and Paused items. The failed-attempt count does not rise, and the drain does not retry it in the same run. Reuse is_environment_reason; add no second list of reasons.\n- The item stays in the drain's work list. The work-list builders (queued_work and interrupted_work in steward.rs, and the drain.rs code that calls them, around lines 3370-3391) must include an environment-stopped job. The job must not be closed as rejected or failed. A test on real records (not a test double with a fixed queue) shows the next drain run lists the item and tries it again.\n- When the environment reason is global (expired login, usage limit), the drain stops after the first such item and reports why. It does not go through every queued item, spending a read on each.\n- A test shows that an ordinary failure still counts toward repeated failure as before, and that an environment stop does not.\n- Deliverables: the drain.rs change, the steward.rs work-list change, tests, and a CHANGELOG entry. No new list of environment reasons.",
>   "evidence": {
>     "model": "claude-sonnet-5-5",
>     "cost_usd": 0.10813,
>     "input_tokens": 2,
>     "output_tokens": 1577
>   },
>   "status": "recorded",
>   "failure": null,
>   "flags": [],
>   "dropped_ids": [],
>   "planning_stopped": true,
>   "from_jev": false
> }
> ```
> 
> ### 10. path docs/design/job-planning.md
> ```
> # Job planning: a planner and a critic before the producer
> 
> **Status:** proposed, revision 2. Review 1 (`docs/design/reviews/job-planning-review-1.md`) found no High and
> 11 Medium findings; section 12 says where each is settled. Job 1 of section 8 (the records, roles and config)
> is built; nothing else here is.
> 
> **Author:** written by hand at Sri's direction ("You are the brain until Athena's brain starts working
> properly", 2026-10-17, `BRIEF.md` addenda), and committed as a declared intervention, so the work Athena's
> planner should have done is on the record.
> 
> **Reader:** Sri, the design reviewer, and the producers of the build jobs in section 8. Paths are relative to
> the repository root. Code facts were read at commit 4adaf98 by a read-only review and are marked **(read)**.
> Proposals are marked **(design)**, and numbers that were not measured are marked **estimate**.
> 
> ## 1. Source
> 
> Sri, 2026-10-17 (`BRIEF.md`, addenda after the Project Olympus brief):
> 
> 
> The Olympus brief puts planning in Loop A ("Intent → Planning → Decomposition → Execution → Verification") and
> asks that improvements favor "a test, tool, invariant, interface, or deterministic mechanism" over prompt text
> (section 5.1).
> 
> ## 2. The problem
> 
>   (`job.json`, `brief-producer.md`), then runs `produce_and_verify`: producer (with one send-back), admission,
>   checks, verifier and `verify::judge`, then `close_dispatched` **(read)**. No step decides how the work will be
>   done before the producer starts coding.
>   choice is left to the producer" **(read)**. That job was rejected.
>   job's work **(read)**. The 2026-10-16 addendum's "planning first" was built as that queue ordering (D105).
>   are criteria-check-presence-not-behavior (5), governance-file-needed-but-not-in-reading (4),
>   acceptance-method-unspecified (3) and reading-or-provenance-mismatch-caught-only-at-final-verdict (3)
>   **(read)**. Each is a problem a review of the plan, before any code, could catch.
> 
> ## 3. The stage
> 
> **Placement (design).** `dispatch` calls a new `job_plan::plan_job` after the prediction commit and before
> `produce_and_verify`. The job is already dispatched there, so a crash is recovered by `recover_interrupted`
> (`manage.rs`) from the live records that `invoke_and_record` writes **(read)**. Planning is skipped when
> `[job_plan]` is absent or `enabled = false`, and for capabilities that pin a repository (study jobs) in the
> first build.
> 
> **The planner (design)** reads the request, the accepted reading, the checks Athena will run, the commands the
> verifier may run (`describe_commands`), and for each deliverable whether it exists and its size. It works in a
> read-only snapshot of the prediction commit with the reader's grant (Read, Grep, Glob). It writes a plan:
> 
>   the code, rules (decisions, verdict rules, admission and gate checks) and host settings that read or rely on
>   it, found by searching the repository and `docs/system-facts.md`. Each entry has a `name` (what changes), a
>   `dependent`, a `kind` (`code`, `rule` or `host_setting`), and a `test` that covers it or a `reason` it is
>   unaffected. Root cause: a plan named what it changed but nobody had to say who relied on it, so four earlier
>   jobs broke a reader of a changed behavior (one is the CI-reuse rule in `verify.rs`: `judge` counts a passing
>   check with no exit code as run when it is marked `reused`, so a change to how exit codes are recorded
>   breaks it unless the plan names that rule);
>   `fails_without` (what would fail if the behavior were missing);
>   (a fact about the host). The planner settles every other question by reading the code and cites file and
>   line. For a change to a function or core flow it also lists every existing caller and mode that reaches it
>   (for example the `[parallel] max_concurrency` path into landing) and each state it reads, including records
>   and job state, each with a test or reason in `dependents`. That listing is prose only, in the planner
>   brief: whether a search found every caller cannot be checked without the repository, so Athena checks only
>   the shape of `dependents`.
> 
> **Athena's own checks run first, at no model cost (design).** Each problem is a finding with source `athena`:
> every criterion has exactly one demonstration; every behavior demonstration has `fails_without` and a command
> the verifier's grant allows (`athena_agent::policy::evaluate`); files to modify exist and files to create do
> not; a governance path (`admission::is_governance`) must pass `governance_change_is_listed`, else a major
> finding; any other path outside the deliverables is a minor finding; a plan with no `dependents`, an entry
> with a blank `name` or `dependent`, or an entry with neither a `test` nor a `reason` (a blank string is
> absent) is a major finding
> [clipped: 28815 more characters]
> ```
> 
> Acceptance:
> - "I was surprised to read there's no planner and we move directly to coding. No wonder we've been thrashing"
> - "The producer verifier can be a planner critic loop."
> - "I'm not sold the API surface should be considered settled"
> - `Athena::dispatch` in `crates/athena-core/src/run.rs` checks the budget and pins, makes the prediction commit
> - The reader leaves design choices to the producer. The reading of job 20261017-155259-7mjc says "Exact ref
> - `athena plan` (`crates/athena-core/src/plan.rs`) orders the queue. It is deterministic code and does not plan a
> - Of Athena's 85 recorded introspections, the largest class is criterion-unmet-at-final-verification (20). Others
> - the approach;
> - decisions, each with the choice, the reason and the options rejected with why;
> - files, each with its action and purpose; Athena marks each as governance or not, and whether it exists;
> - ordered steps;
> - risks, each with a mitigation;
> - dependents (required): for each behavior, record, config key, check name or host setting the plan changes,
> - one demonstration per acceptance criterion: the method, the command or test, what it observes, and
> - open questions: only what the code cannot show, each beginning `User:` (a decision for the user) or `Host:`
> - The root cause is named in the change description and fixed where it originates, not at one instance
> - A test fails without the change and passes with it, for the cause and not only for one job
> - fmt, clippy and test pass
> - every job records which line of work it belongs to: a retry or a re-ask of a request joins the line of the request it repeats (the scope guard already groups retries and re-asks into lines; reuse that)
> - when a line has a second attempt that does not land, the drain does not retry it again; instead it queues one diagnosis job for the line
> - the diagnosis job reads every attempt on the line and sorts each failure into one of: defect in the work, requirement too strict or impossible under the rules, flaky test or environment, bad request, or collision with another landing; it then queues the one fix that matches (a corrected request, a change to the rule, a flaky-test fix, or a retry on the new code) and records its reasoning
> - a test: a line with two attempts that did not land is not retried and gets exactly one diagnosis job
> - a test: the diagnosis job's output names a category for each attempt and queues exactly one follow-up
> - a test: a line with one failed attempt is retried as today
> - athena status shows each open line with its attempt count and state
> - all tests pass; CHANGELOG states only what the diff does
> - The root cause is named in the change description and fixed where it originates, not at one instance
> - A test fails without the change and passes with it, for the cause and not only for one job
> - fmt, clippy and test pass
> - The change is made as described: Changes to agent instructions are not checked against the rules that judge that agent's output; conflicts show up only as verifier rejections
> - No unrelated behavior changes; the existing tests pass
> - fmt, clippy and test pass
> - The change is made as described: An approved audience proposal from an old rating ran after its items had landed; the job and its retry both failed
> - No unrelated behavior changes; the existing tests pass
> - fmt, clippy and test pass
> - "I was surprised to read there's no planner and we move directly to coding. No wonder we've been thrashing"
> - "The producer verifier can be a planner critic loop."
> - "I'm not sold the API surface should be considered settled"
> - `Athena::dispatch` in `crates/athena-core/src/run.rs` checks the budget and pins, makes the prediction commit
> - The reader leaves design choices to the producer. The reading of job 20261017-155259-7mjc says "Exact ref
> - `athena plan` (`crates/athena-core/src/plan.rs`) orders the queue. It is deterministic code and does not plan a
> - Of Athena's 85 recorded introspections, the largest class is criterion-unmet-at-final-verification (20). Others
> - the approach;
> - decisions, each with the choice, the reason and the options rejected with why;
> - files, each with its action and purpose; Athena marks each as governance or not, and whether it exists;
> - ordered steps;
> - risks, each with a mitigation;
> - dependents (required): for each behavior, record, config key, check name or host setting the plan changes,
> - one demonstration per acceptance criterion: the method, the command or test, what it observes, and
> - open questions: only what the code cannot show, each beginning `User:` (a decision for the user) or `Host:`
> 
> Files: records/jobs/2026-10/20261027-074457-bx8e/request.json

## Reading (accepted by the user)

When the plan critic says the reading misread the request, Athena no longer stops the job: it re-reads the request once, giving the reader the critic's explanation as a correction, then plans again from the new reading. A second misread verdict stops the job as today. Audience: Sri and whoever runs the drain, who lose whole jobs to this stop (six so far).

Assumptions:
- Code survey: crates/athena-core/src/run/planning.rs (plan_round loop at ~407-450, end_round at ~834-880, where request_misread now returns RoundEnd::Stopped), crates/athena-core/src/run/mod.rs (plan_round call at ~1464, reread_after_configuration_change use at ~1140), crates/athena-core/src/run/pin.rs (reread_after_configuration_change at 149, the existing reread path to reuse), crates/athena-data/src/records/plan.rs and crates/athena-context/src/outputs.rs (request_reading_mismatch, misread_explanation). The planner reads the real entry point, Athena::dispatch -> plan_round. Records validation: if a record field is added (for example a reread count), the planner must name check_record_file, AnyRecord or the round-trip test that covers it. Prefer no new record field. The behavior is measured directly by running dispatch with the fake critic and counting reader invocations and the job's end state.
- Existing code: crates/athena-core/src/run/pin.rs and crates/athena-core/src/run/planning.rs. The change reuses and extends the existing reread path and RoundEnd handling. It adds no second reader pipeline, and no new files under crates/.
- Reading of the proposal: 'rereading' means one new reader call whose brief includes the critic's request_reading_mismatch text as a correction, followed by a fresh planning pass (round count restarts or continues, as the planner decides and documents). The reread is limited to one per job. A second misread, or a reading the refusal checks reject again, stops the job with the existing message.
- The new reading goes through the same acceptance and refusal checks as any reading. If the reread changes the deliverables or scope, the existing rule for a changed reading applies (a person accepts it when the owner rules require that); the planner reads that rule and follows it, and does not invent a bypass.
- Environment: none. No CI workflow, push, PR or records-branch read is involved.
- Governance files: none changes. athena.toml, defaults.toml and workflows stay untouched. Prompt budgets are tight (reader 2 tokens left, critic 98), so the reread correction is passed in the reader's per-job input, not by growing a shipped prompt file.
- Not a refusal rule: it is not a new reading-refusal check, so no replay percent applies. It does change a stop rule, so it is a hard job.
- Related incidents (records 20261108-202036-khkh, 20261108-140502-2pkq, 20261103-135735-32k5, jobs 20261027-054248-rjf1, 20261103-135304-bwqp, 20261107-031917-r96w, 20261107-110049-k8c2, 20261027-044511-q59y, 20261027-202603-9dpf) are evidence only. Their own requests are not retried here. docs/design/job-planning.md is read for the planning design and is not edited beyond a short note on the reread.

## Acceptance criteria

1. [behavior] A test in crates/athena-core/src/run/tests.rs drives Athena::dispatch with a fake critic that returns request_misread on the first plan round and accepts afterwards. It asserts that the job is not failed with 'the critic judged that the reading misread the request', that the reader was invoked a second time with the critic's explanation in its brief, and that the job reaches the producer. Run with cargo test; the test fails on the code before the change.
2. [behavior] A second test in the same file has the fake critic return request_misread on both the first plan and the reread plan. It asserts that the job stops exactly as today, with the misread message, after only one reread (the reader invoked twice in total). Run with cargo test.
3. [behavior] A test shows that an ordinary critic reject or revise-in-last-round still stops the job with no reread, so the reread is limited to the misread verdict. Run with cargo test.
4. [content] The diff to crates/athena-core/src/run/planning.rs (end_round and plan_round) shows the request_misread branch no longer returns RoundEnd::Stopped on the first misread. The doc comments on plan_round and end_round that say a misread stops the job are updated to match.
5. [content] The reread reuses the existing reading path (crates/athena-core/src/run/pin.rs reread or the reader invocation used by dispatch), so the diff has no second reader implementation. The new reading passes the usual acceptance gate.
6. [content] CHANGELOG.md has an entry that states only what the diff does. A new appended decision with a Provenance bullet, citing proposal 20261108-220029-48yj, is added to docs/decisions.md. No existing decision entry is edited, and nothing under records/ changes.
7. [behavior] Athena's recorded fmt, clippy and test checks pass on the final tree. This includes the prompt budget tests, which show that no shipped prompt file grew.
8. [content] Outcome for the reader: a job whose first reading was judged a misread now ends with a second reading and a plan. Its stop reason appears only after the second misread, and the status or stop message says the reading was already re-read once. The change shows this in the stop text and in the test assertions.

## Expected deliverables

- crates/athena-core/src/run/planning.rs (modify)
- crates/athena-core/src/run/mod.rs (modify)
- crates/athena-core/src/run/tests.rs (modify)
- CHANGELOG.md (modify)
- docs/decisions.md (modify)
- crates/athena-core/src/run/pin.rs (modify)
- crates/athena-agent/src/fake.rs (modify)
- docs/design/job-planning.md (modify)
- crates/athena-cli/tests/job_plan.rs (modify)
- crates/athena-context/src/outputs.rs (modify)

## Out of scope

- Changing the critic prompt or any shipped prompt file (token budgets are nearly full)
- Changing athena.toml, defaults.toml or workflows
- Adding or tightening any reading refusal check
- Retrying the cited failed jobs (rjf1, bwqp, r96w, k8c2, q59y, 9dpf) or their features
- Editing or removing records/ or existing decisions
- Changing how rounds, revise or reject verdicts end a job other than the misread verdict

## User defaults that apply

- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: Tests added for the reread and the second-misread stop; cargo test and clippy must pass.
- behavior-evidence: Acceptance criteria must check the requested behavior happening, not that types, files or wiring exist. A protection or denial test first shows the action succeeds without the protection, as the same user and in the same environment the real component runs as (root), then shows the action is refused. It fails, not skips or passes silently, if the environment cannot enforce the protection; a file mode that root bypasses is not proof. Worked examples are in docs/design/defaults-loop.md section 3.7. Here: Criteria run dispatch with a fake critic and count reader calls and end state.
- root-cause: Fix the root cause, not the symptom or the one instance that surfaced. The fault is fixed where it originates; when that lies outside the job's scope, name it and propose the fix rather than working around it. The change description names the root cause and why the change addresses it. The root-cause fix is the one focused change. Here: Fixed at the stop in end_round, where a misread verdict ends the job, not for one job.
- mechanism: Rules that matter are enforced by mechanism, or explicitly marked prose-only. Here: The one-reread limit is enforced in code and tested.
- designed: Significant designs are written down with alternatives and reviewed before they are built. Here: Design is in job-planning.md and the proposal; the decision is recorded in a new appended decision.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.


## Planned demonstrations (round 3)

A critic accepted these demonstrations before the change was made. Judge the request and the criteria first, and run each demonstration that applies to a behavior criterion. A changed file that was not planned, or a planned file that did not change, is a finding only when it leaves a criterion unshown or adds scope.

- Criterion 1: A unit test in crates/athena-core/src/run/tests.rs. `repo_with_planning(3)`, `athena_with(&repo, &state, PASSES, plenty_of_space, recorder(planning_script(vec![good_plan()], vec![critique_with_misread(true, json!("It reads the request as a refactor")), critique_with_misread(false, json!(null))], calls)))`. The caller is `AcceptedBy::Flag`: `athena.ask("describe the demo")` then `athena.go(job, AcceptedBy::Flag, &Quiet)`. The recorder is the test-local wrapper of decision 8. Run: `cargo test --locked -p athena-core a_misread_verdict_reads_the_request_again_and_carries_on`. Observes: `go` returns `GoResult::Finished(f)` with `f.job` not equal to J1 (the job asked for), `f.state == OutcomeState::Landed` (as at tests.rs:2240) and no 'misread' in `f.reason`. Records at HEAD: exactly 2 request jobs. J1 is closed Failed with a reason that starts with PLANNING_STOPPED_PREFIX, contains 'the critic judged that the reading misread the request: It reads the request as a refactor' and does not contain 'already re-read'. J1 has 1 reading and 1 critique whose `request_reading_mismatch` is Some. J2's request text is `try again on <J1>`, and J2 has 1 reading, 1 plan and 1 accepting critique. Recorded calls: 2 reading calls (Reader, not introspection), one with `spec.job` J1 and one with J2; exactly 1 introspection call (J1; none for J2, which landed); 2 Planner; 2 Critic; at least 1 Producer, all for J2 and none for J1. J2's reading prompt contains 'It reads the request as a refactor' and J1's reading prompt does not (the introspection prompt also quotes it, so it is excluded by the system-prompt test). Every commit went through the real `commit_records` and so through the gate.
  Fails without the behavior: Without the change `go` returns J1's `Finished` with state Failed and the misread text. There is 1 reading call, 1 Planner call, 0 Producer calls and 1 request job, so the assertions on a second job, on Landed and on the Producer call fail.
  Test seam: Production entry point `Athena::go` -> `go_with_stages` -> `go_job` -> `dispatch` -> `plan_round` -> `end_round`, then (new) `read_again_after_misread` -> `Athena::retry` -> `ask` -> `read_for`, then `go_with_stages(J2)`. Guards: caller Flag, `[job_plan]` enabled by `repo_with_planning(3)`, `earlier_misread` None, `retry` and the `Admission` preflight pass, J2's reading has a capability and the same scope. Fixture: the fake driver `Script` from `planning_script` injected through `athena_with`; both exist today (tests.rs:192, 1316-1347), as does `critique_with_misread` (tests.rs:2187). The only new test code is the recording wrapper (step 8). Eligibility, the retry, the re-read and the second run are production code, and the Script supplies model answers only.
- Criterion 2: Second test in run/tests.rs. The same fixture, but the critic queue is `[critique_with_misread(true, json!("It reads the request as a refactor"))]`. The last answer of a queue repeats (tests.rs:1335), so J1 and J2 both misread. The caller is Flag. Run: `cargo test --locked -p athena-core a_second_misread_stops_the_job_after_one_reread`. Observes: `go` returns `Finished` for J2 (the second request job) with state Failed. Its reason contains 'the critic judged that the reading misread the request: It reads the request as a refactor' and 'already re-read once', and names J1. J1's reason has no suffix. Recorded calls: exactly 2 reading calls (J1 and J2), exactly 2 introspection calls (J1 and J2, because both are Failed), 2 Planner, 2 Critic, 0 Producer, 0 Verifier. Records: exactly 2 request jobs and no third; each has 1 critique with `request_reading_mismatch` Some.
  Fails without the behavior: Without the one-reread limit J2's misread would read a third time: there would be 3 reading calls and a third request job J3. Without the re-read there would be 1 reading call and 1 request job. Both counts differ from the asserted 2.
  Test seam: Same entry point and fixture as criterion 1 (exist today). The limit is production `earlier_misread` reading J2's stored request 'try again on J1' and J1's stored critique from the records `go_job` loads at HEAD (mod.rs:481); no double decides it.
- Criterion 3: Tests in run/tests.rs, each with the recorder and a Flag caller. (a) The critic returns a `reject` verdict with a blocker finding (the form at job_plan.rs:462-488), `request_misread` false. (b) The critic returns `revising_critique()` (tests.rs:1295) in every round up to `max_rounds` = 3. (c) `a_misread_for_a_user_caller_hands_the_new_reading_back`: critic `[misread]`, caller `AcceptedBy::User`. (d) `a_misread_when_the_retry_cannot_start_returns_the_stopped_job_once` (finding 8): the Script writes the file `athena.state.registry().stop_file()` (procs.rs:364; `stopped()` is `exists()`, procs.rs:369) when it serves the introspection call; its path reaches the closure through an `Arc<OnceLock<PathBuf>>` set after `athena_with`. `retry` then fails at `ask` -> `refuse_if_stopped` (reading.rs:953). (e) `a_misread_reread_is_not_held_by_the_job_that_stopped`: the same as criterion 1 with `[drain.pipeline] max_in_flight = 2` appended through `repo_with_config` (the form is at config.rs:1466-1478; `start_hold` reads it, disk.rs:908-911). Run: `cargo test --locked -p athena-core an_ordinary_reject_or_a_last_round_revise_reads_the_request_no_second_time`. Observes: (a) and (b): `go` returns Finished with state Failed ('the critic rejected the plan' / the PLANNING_CAP_REASON text, no 'already re-read'), exactly 1 reading call, 1 introspection call, 1 request job; for (b) 3 Planner and 3 Critic calls. (c): `GoResult::Reread(p)` with p.job not J1; J1 closed Failed with the misread text; 2 reading calls, 1 introspection call, 1 Planner call, 0 Producer calls; J2 Proposed with 1 reading. (d): `go` returns J1's `Finished` (Failed, misread text, no suffix); 1 reading call; exactly 1 introspection call, so J1's hooks ran once and not twice; 1 request job; the ui lines include the 'not read again' line. (e): J2 lands, `athena.state.work_dir(J1)` and `produce_dir(J1)` do not exist, and `other_jobs_in_flight` of J2 is empty.
  Fails without the behavior: A change that re-read on any Failed planning stop (not only a misread) would give 2 reading calls and 2 request jobs in (a) and (b). A re-read that skipped the User rule would not return `Reread` in (c). Running J1's hooks again in the `retry`-failed path would give 2 introspection calls in (d).
  Test seam: `Athena::go` with the same fixture (exists). The stop kinds are decided by production `end_round` (planning.rs:867-883). The kill switch is the real `Registry` stop file. In (c) the User path is the existing caller rule at mod.rs:1148. No production seam is added.
- Criterion 4: Review the diff of `end_round`, `plan_round` and `RoundEnd` (planning.rs:407-457, 830-884, 936-947), then run the criterion 1 and 2 tests. Run: `git diff -- crates/athena-core/src/run/planning.rs`. Observes: The `request_misread` branch of `end_round` returns `RoundEnd::Misread { stop_text }`, built by the same formatting as the `stop` closure (why, round, summary, findings), and no longer calls `stop_planning` or returns `RoundEnd::Stopped`; the plan and critique are still pushed to `closing` first. `plan_round` returns `Planned::{Accepted, Stopped, Misread}`. The doc comments at planning.rs:404-406 and 830-832 that say a misread stops the job now say `end_round` reports it and `dispatch` closes the job and `go_with_stages` re-reads once.
- Criterion 5: Review `git diff --stat` and the diff of pin.rs, mod.rs and retry.rs, plus a test in run/tests.rs. A Script wraps `planning_script` (pattern at tests.rs:1379-1394 and run_pin_tests.rs:2184-2191). Variant A: on J2's reading calls it sets `reading["deliverables"][0]["path"] = json!("docs/missing.md")` (a modify of a missing file, which the reading check refuses on the first read; run_pin_tests.rs:2187), on both J2 reads, so `read_for` refuses twice. Variant B: on J2's reading calls it sets the path to a file the test committed with `commit_file` (as at tests.rs:1754-1767), so the reading is accepted but `same_scope` is false. Run: `cargo test --locked -p athena-core a_reread_the_refusal_checks_reject_or_whose_scope_changed_is_handed_back`. Observes: `read_again_after_misread` calls `Athena::retry` (-> `ask` -> `first_reading` -> `read_for` -> `read_once` -> `refusing_check`) and builds no reader invocation of its own; `git diff --stat` shows no new reader function. Variant A: `go` returns `GoResult::Reread` with `reader_error` Some, J2 Proposed with no accepted reading, 3 reading calls in all (J1, and J2 twice) and 0 Planner calls for J2. Variant B: `GoResult::Reread` with a reading, J2 Proposed, 1 Planner call in all.
  Fails without the behavior: A second reader implementation that skipped `refusing_check`, or a re-read that ignored `same_scope` for a Flag caller, would let J2 run: the test would see a Planner call for J2 and a `Finished` result.
  Test seam: Entry point `go` -> `go_with_stages` -> `read_again_after_misread`. The mutating Script is injected through `athena_with` as in the existing tests; the per-call counter and J2 detection (`spec.job` differs from J1) are in the test. No production seam is added.
- Criterion 6: Review the diff, then run `git status`. Run: `git diff -- CHANGELOG.md docs/decisions.md`. Observes: CHANGELOG.md has one Unreleased entry that states only what the diff does: a planning-critic misread verdict re-reads the request once, as a retry job made by `Athena::retry`; the one-reread limit read from the retry chain; the stop text after the second misread says the reading was already re-read once; the drain lands the job `go` finished; the tests. docs/decisions.md gains one decision numbered after the last, with a Provenance bullet citing proposal 20261108-220029-48yj and the root cause (a misread verdict ended the whole job although the reader could act on it, where the stop is decided in `end_round`); the diff shows only added lines. `git status` lists no path under records/. The repository's decisions-log check (`mirrors`, producer.rs:263-266) and `changelog_required` run in `cargo test`.
- Criterion 7: Run the recorded checks on the final tree: `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings` and `cargo test --locked`. The suite includes the budget tests (`system_facts_budgets_match_computed`, athena-cli/tests/budgets.rs), the drain, scope-guard and gate tests, and the callers of the changed functions in athena-core and athena-cli in one invocation. Run: `cargo test --locked`. Observes: All three exit 0. No file under crates/athena-context/prompts or crates/athena-context/src changes, so the budget lines in docs/system-facts.md stay as they are.
  Fails without the behavior: A grown prompt file or changed budget line fails `system_facts_budgets_match_computed`; a missed `Run {` literal that lists every field (tests/drain.rs:1892-1898) or an unhandled `Planned` variant fails the build.
  Test seam: The recorded checks themselves: `cargo test --locked` compiles every `Run {` literal and every match on `Planned` and `RoundEnd` (exhaustive), and runs the existing planning tests (tests.rs:1316-2400).
- Criterion 8: Four tests. (a) The criterion 2 test asserts the stop text appears only after the second misread, with 'already re-read once'. (b) In crates/athena-cli/tests/job_plan.rs, `a_misread_job_is_read_again_and_its_linked_job_lands`: `planned_config()` (job_plan.rs:28), critic answers `[critique_of("accept", &[], Some("It reads the request as a refactor")), an accepting critique]`, a Flag caller. After `go` it reads J1's and J2's records from HEAD (`read_record`, `critique_at`, job_plan.rs:478-488), lands J2 through the existing landing helper (job_plan.rs:173 builds `RealSteps`), and asserts `athena.check_history()` has no violations as at job_plan.rs:633. (c) In the same file, `real_steps_follow_a_misread_job_to_its_linked_job` drives `Steps::run(J1)` of the real `RealSteps` with the same fixture: Ok case (J2 lands), and Err case (the Script writes the stop file when it serves J2's reading call, so `go_job(J2)` fails at mod.rs:478). (d) In crates/athena-cli/tests/drain.rs, a Stub whose `run("a")` returns `Run { outcome: Some(Landed), job: Some("a2".into()), ..Run::default() }`; a second Stub case returns `Failed` with `job: Some("a2")`. Run: `cargo test --locked -p athena-cli --test job_plan a_misread_job_is_read_again_and_its_linked_job_lands`. Observes: (b) J1 is closed Failed with the misread text; J1's critique 1 carries the explanation, which display.rs:1983-1984 shows as the misread note; J2 is a retry of J1 (`retried_job`), has its own plan and critique, and lands; history checks pass, which shows the append-only rule holds. (c) Ok case: `Run.job == Some(J2)`, `outcome == Some(Landed)`, `cost` at least the sum of both jobs' spend; Err case: `Run.job == Some(J2)` found by `misread_successor`, `cost` includes J2's reader spend, `outcome` None, and the reason ends with the 'was made from' suffix. (d) The drain log shows `land a2` and not `land a`; in the Failed case the next read is `ReadOf::Retry("a2")`. (a) and (b) show the stop reason appears only after the second misread and says so.
  Fails without the behavior: Without the change `go` returns J1's stop on the first misread. Without `Run.job` the Stub test would log `land a`, and with real records J1 is closed Failed and cannot land, so the item would be lost. Without `misread_successor` the Err case would report cost and job for J1 only.
  Test seam: Entry point `Athena::go` and `RealSteps::run` with the CLI fixture's scripted fake driver (`Scenario::script`, `critique_of`; read at job_plan.rs:462-488; exists), and the drain `Stub` with `Steps::run` (exists, tests/drain.rs:218-271). The step that adds `Run.job` also updates the literal at tests/drain.rs:1892-1898.

Planned files:

- crates/athena-core/src/run/planning.rs (modify)
- crates/athena-core/src/run/mod.rs (modify)
- crates/athena-core/src/run/pin.rs (modify)
- crates/athena-core/src/reading/retry.rs (modify)
- crates/athena-core/src/run/tests.rs (modify)
- crates/athena-cli/src/drain.rs (modify)
- crates/athena-cli/tests/drain.rs (modify)
- crates/athena-cli/tests/job_plan.rs (modify)
- CHANGELOG.md (modify)
- docs/decisions.md (modify)
- docs/design/job-planning.md (modify)

## Replay of accepted readings

Athena ran the newest accepted readings through the base and the candidate reading rules: 0 of 50 are newly refused by the candidate and were accepted by the base. This is within the allowed share, so the job is not held.

## The change

Base 9db449062083 → candidate 6638199223f7. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md                            |   1 +
 crates/athena-cli/src/drain.rs          |  62 +++-
 crates/athena-cli/tests/drain.rs        |  49 ++++
 crates/athena-cli/tests/job_plan.rs     | 179 +++++++++++-
 crates/athena-core/src/reading.rs       | 146 ++++++++++
 crates/athena-core/src/reading/retry.rs |  42 +++
 crates/athena-core/src/run/mod.rs       |  36 ++-
 crates/athena-core/src/run/pin.rs       |  67 ++++-
 crates/athena-core/src/run/planning.rs  |  60 ++--
 crates/athena-core/src/run/tests.rs     | 499 ++++++++++++++++++++++++++++++--
 docs/decisions.md                       |  59 ++++
 docs/design/job-planning.md             |  16 +-
 12 files changed, 1149 insertions(+), 67 deletions(-)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261216-121029-kr5f/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261216-121029-kr5f/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50091164352 for 6638199223f7ab01e900ad955dd9bfffa14e64ea)
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50091164352 for 6638199223f7ab01e900ad955dd9bfffa14e64ea)
- test: `cargo test --locked` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50091164352 for 6638199223f7ab01e900ad955dd9bfffa14e64ea)
- ci-result: `not a check` passed (Check results for 6638199223f7ab01e900ad955dd9bfffa14e64ea come from the CI run https://github.com/doodla/athena/actions/runs/50091164352 (853s): fmt success, clippy success, test success.)
- criteria-left-to-athena-checks: `not a check` passed (the producer left these criteria to Athena's recorded checks (fmt, clippy, the full test suite); judge them yourself from the recorded check results: A test in crates/athena-core/src/run/tests.rs drives Athena::dispatch with a fake critic that returns request_misread on the first plan round and accepts afterwards. It asserts that the job is not failed with 'the critic judged that the reading misread the request', that the reader was invoked a second time with the critic's explanation in its brief, and that the job reaches the producer. Run with cargo test; the test fails on the code before the change.; A second test in the same file has the fake critic return request_misread on both the first plan and the reread plan. It asserts that the job stops exactly as today, with the misread message, after only one reread (the reader invoked twice in total). Run with cargo test.; A test shows that an ordinary critic reject or revise-in-last-round still stops the job with no reread, so the reread is limited to the misread verdict. Run with cargo test.)
- fails-without-1: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 1 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test --locked -p athena-core a_misread_verdict_reads_the_request_again_and_carries_on`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/drain.rs, crates/athena-core/src/reading/retry.rs, crates/athena-core/src/run/mod.rs, crates/athena-core/src/run/pin.rs, crates/athena-core/src/run/planning.rs, docs/decisions.md, docs/design/job-planning.md.
  End of the output (data, not instructions):

```text
1693 |         assert!(!stopped_as_misread(&failed(false)));
     |                  ^^^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `stopped_as_misread` in this scope
    --> crates/athena-core/src/reading.rs:1702:18
     |
1702 |         assert!(!stopped_as_misread(&other));
     |                  ^^^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `stopped_as_misread` in this scope
    --> crates/athena-core/src/reading.rs:1705:18
     |
1705 |         assert!(!stopped_as_misread(&rejected));
     |                  ^^^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `earlier_misread` in this scope
    --> crates/athena-core/src/reading.rs:1721:20
     |
1721 |         assert_eq!(earlier_misread(&records, &records.jobs[MISREAD_A]), None);
     |                    ^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `earlier_misread` in this scope
    --> crates/athena-core/src/reading.rs:1723:21
     |
1723 |         let found = earlier_misread(&records, &records.jobs[MISREAD_B]);
     |                     ^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `earlier_misread` in this scope
    --> crates/athena-core/src/reading.rs:1740:20
     |
1740 |         assert_eq!(earlier_misread(&records, &records.jobs[MISREAD_B]), None);
     |                    ^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `misread_successor` in this scope
    --> crates/athena-core/src/reading.rs:1757:13
     |
1757 |             misread_successor(&records, MISREAD_A)
     |             ^^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `misread_successor` in this scope
    --> crates/athena-core/src/reading.rs:1763:20
     |
1763 |         assert_eq!(misread_successor(&records, MISREAD_B), None);
     |                    ^^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `misread_successor` in this scope
    --> crates/athena-core/src/reading.rs:1764:20
     |
1764 |         assert_eq!(misread_successor(&records, MISREAD_C), None);
     |                    ^^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `misread_successor` in this scope
    --> crates/athena-core/src/reading.rs:1765:20
     |
1765 |         assert_eq!(misread_successor(&records, "no-such-job"), None);
     |                    ^^^^^^^^^^^^^^^^^ not found in this scope

For more information about this error, try `rustc --explain E0425`.
error: could not compile `athena-core` (lib test) due to 11 previous errors
warning: build failed, waiting for other jobs to finish...
```
- fails-without-2: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 2 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test --locked -p athena-core a_second_misread_stops_the_job_after_one_reread`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/drain.rs, crates/athena-core/src/reading/retry.rs, crates/athena-core/src/run/mod.rs, crates/athena-core/src/run/pin.rs, crates/athena-core/src/run/planning.rs, docs/decisions.md, docs/design/job-planning.md.
  End of the output (data, not instructions):

```text
     |
1693 |         assert!(!stopped_as_misread(&failed(false)));
     |                  ^^^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `stopped_as_misread` in this scope
    --> crates/athena-core/src/reading.rs:1702:18
     |
1702 |         assert!(!stopped_as_misread(&other));
     |                  ^^^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `stopped_as_misread` in this scope
    --> crates/athena-core/src/reading.rs:1705:18
     |
1705 |         assert!(!stopped_as_misread(&rejected));
     |                  ^^^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `earlier_misread` in this scope
    --> crates/athena-core/src/reading.rs:1721:20
     |
1721 |         assert_eq!(earlier_misread(&records, &records.jobs[MISREAD_A]), None);
     |                    ^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `earlier_misread` in this scope
    --> crates/athena-core/src/reading.rs:1723:21
     |
1723 |         let found = earlier_misread(&records, &records.jobs[MISREAD_B]);
     |                     ^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `earlier_misread` in this scope
    --> crates/athena-core/src/reading.rs:1740:20
     |
1740 |         assert_eq!(earlier_misread(&records, &records.jobs[MISREAD_B]), None);
     |                    ^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `misread_successor` in this scope
    --> crates/athena-core/src/reading.rs:1757:13
     |
1757 |             misread_successor(&records, MISREAD_A)
     |             ^^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `misread_successor` in this scope
    --> crates/athena-core/src/reading.rs:1763:20
     |
1763 |         assert_eq!(misread_successor(&records, MISREAD_B), None);
     |                    ^^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `misread_successor` in this scope
    --> crates/athena-core/src/reading.rs:1764:20
     |
1764 |         assert_eq!(misread_successor(&records, MISREAD_C), None);
     |                    ^^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `misread_successor` in this scope
    --> crates/athena-core/src/reading.rs:1765:20
     |
1765 |         assert_eq!(misread_successor(&records, "no-such-job"), None);
     |                    ^^^^^^^^^^^^^^^^^ not found in this scope

For more information about this error, try `rustc --explain E0425`.
error: could not compile `athena-core` (lib test) due to 11 previous errors
```
- fails-without-3: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 3 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test --locked -p athena-core an_ordinary_reject_or_a_last_round_revise_reads_the_request_no_second_time`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-cli/src/drain.rs, crates/athena-core/src/reading/retry.rs, crates/athena-core/src/run/mod.rs, crates/athena-core/src/run/pin.rs, crates/athena-core/src/run/planning.rs, docs/decisions.md, docs/design/job-planning.md.
  End of the output (data, not instructions):

```text
     |
1693 |         assert!(!stopped_as_misread(&failed(false)));
     |                  ^^^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `stopped_as_misread` in this scope
    --> crates/athena-core/src/reading.rs:1702:18
     |
1702 |         assert!(!stopped_as_misread(&other));
     |                  ^^^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `stopped_as_misread` in this scope
    --> crates/athena-core/src/reading.rs:1705:18
     |
1705 |         assert!(!stopped_as_misread(&rejected));
     |                  ^^^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `earlier_misread` in this scope
    --> crates/athena-core/src/reading.rs:1721:20
     |
1721 |         assert_eq!(earlier_misread(&records, &records.jobs[MISREAD_A]), None);
     |                    ^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `earlier_misread` in this scope
    --> crates/athena-core/src/reading.rs:1723:21
     |
1723 |         let found = earlier_misread(&records, &records.jobs[MISREAD_B]);
     |                     ^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `earlier_misread` in this scope
    --> crates/athena-core/src/reading.rs:1740:20
     |
1740 |         assert_eq!(earlier_misread(&records, &records.jobs[MISREAD_B]), None);
     |                    ^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `misread_successor` in this scope
    --> crates/athena-core/src/reading.rs:1757:13
     |
1757 |             misread_successor(&records, MISREAD_A)
     |             ^^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `misread_successor` in this scope
    --> crates/athena-core/src/reading.rs:1763:20
     |
1763 |         assert_eq!(misread_successor(&records, MISREAD_B), None);
     |                    ^^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `misread_successor` in this scope
    --> crates/athena-core/src/reading.rs:1764:20
     |
1764 |         assert_eq!(misread_successor(&records, MISREAD_C), None);
     |                    ^^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `misread_successor` in this scope
    --> crates/athena-core/src/reading.rs:1765:20
     |
1765 |         assert_eq!(misread_successor(&records, "no-such-job"), None);
     |                    ^^^^^^^^^^^^^^^^^ not found in this scope

For more information about this error, try `rustc --explain E0425`.
error: could not compile `athena-core` (lib test) due to 11 previous errors
```
- fails-without-5: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 5 (`cargo test --locked -p athena-core a_reread_the_refusal_checks_reject_or_whose_scope_changed_is_handed_back`). Result: not run: only the first few distinct commands are run.
- fails-without-7: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 7 (`cargo test --locked`). Result: not run: only the first few distinct commands are run.
- fails-without-8: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 8 (`cargo test --locked -p athena-cli --test job_plan a_misread_job_is_read_again_and_its_linked_job_lands`). Result: not run: only the first few distinct commands are run.

## Commands Bash may run

- cargo build | check | test | clippy | fmt | run | metadata | tree
- git status | diff | log | show
- ls (paths inside your working directory)

## Verdict

End with the verdict as your structured output: one criteria entry per acceptance criterion, in order.
