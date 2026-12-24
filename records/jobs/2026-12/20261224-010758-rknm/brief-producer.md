# Job 20261224-010758-rknm: Link each repeated cause to its fixing job; count only later jobs

## Request (verbatim)

> try again on 20261221-162303-2f9c

## Reading (accepted by the user)

Retry of rejected job 20261221-162303-2f9c. Hestia's repeated-cause review records the job that fixed each cause (found through "try again on" retry lines and the scope guard's superseded close, not only a landed citing request), counts only sightings whose described job ran after that fix landed, reports those as "the fix did not work", and files nothing for a fixed cause with no later sighting. Goal: stop repeat filings like 20261221-021242-9tde; audience: Sri and readers of `athena status`.

Assumptions:
- Previous result, job 20261221-162303-2f9c (rejected, verdict fail): each finding is addressed. (1) Fix link missed the retry-line and superseded-close shape: criterion 1 builds that exact shape. (2) Boundary used the introspection's record date: criterion 2 requires the described job's date. (3) Changelog and design doc misstated the case: criterion 8 requires the recorded facts. (4) status.rs, learning.rs and refusal_corpus.rs were unlisted: now listed as deliverables. (5) One cited id made a request the fix of the whole cause: criterion 4. (6) Reading misread the request: this reading takes the motivating case as a fix landed through a retry line with the citing request closed as superseded.
- All ten files the earlier candidate changed are kept as deliverables; its code was discarded and the producer starts from the base.
- Timeline: crates/athena-core/src/run/mod.rs runs reading (estimate, about 2 min), then planning (estimate, about 8 min), then producer (estimate, about 15 min), then checks (estimate, about 8 min), then verifier (estimate, about 8 min), then landing and rebuild (estimate, about 5 min); order from StageMinutes::named in crates/athena-core/src/status/throughput.rs, and no records are visible to the reader so none of these is measured (athena.toml only gives limits: role timeouts 86400 s, check_timeout_s 14400). The request's figure, 'the checker showed in 2 minutes' that the code already handled the cause, sits in planning (the critic rejecting a 'No change:' plan) and is an unchecked estimate. This reading claims no speed-up of any stage: the new check runs in error_review, after an introspection is recorded and outside the six stages, and its effect is fewer filed jobs, not a shorter stage.
- Code survey: read crates/athena-core/src/hestia.rs (REPEAT_JOBS, AddressingRequest, RepeatedCause, cause_key, addressing_request, closed_by_person, repeated_causes, improvement_of, error_review), crates/athena-core/src/introspect.rs (Event.job, Event.at), crates/athena-core/src/scope_guard.rs (SUPERSEDED_PREFIX at line 99; the close reason written at line 1516), crates/athena-core/src/reading/retry.rs (retried_job) and crates/athena-core/src/status/throughput.rs. Entry point: error_review runs after an introspection is committed and calls try_error_review, which uses repeated_causes; repeated_causes groups by cause_key, then addressing_request resolves the request by substring match of any one introspection id and compares landing with the newest introspection `at`. No new record file is added, so check_record_file and AnyRecord are untouched; the new fields are computed and only serialized for status output. The property is measured directly by asserting repeated_causes output and whether error_review queued a job.
- Existing code: crates/athena-core/src/hestia.rs (RepeatedCause, addressing_request, repeated_causes, error_review), crates/athena-core/src/reading/retry.rs (retried_job), crates/athena-core/src/scope_guard.rs (SUPERSEDED_PREFIX) and crates/athena-cli/src/display.rs (repeated_causes_section) exist and are extended or reused, not replaced.
- Field meaning: the introspection's `job` (crates/athena-core/src/introspect.rs:946, `pub job: Option<JobId>` in 'The stored fields of the event that started an introspection') is the job the introspection describes; its id starts with the job's date and clock reading (for example 20261108-083542), which fits as the date of the failure. `at` (introspect.rs:953) is when the introspection was written and is not used for the boundary. The planner may use the job record's own first timestamp instead if it is available in Records.
- The fix of a cause is the latest landed job reached from a request citing the cause's introspections: the request itself if it landed, the landed end of its 'try again on' line, or the job named in its superseded close. 'Before filing, checks whether the failure still happens on today's code' is read as this records check (a fix exists and no later job shows the cause), not a live build or test run by Hestia.
- A request counts as citing a cause when it was filed for that cause (cites the cause's ids as error_review writes them), not when it mentions one id in passing; the planner picks the exact rule and criterion 4 bounds it.
- The reader sees no records/, so the 21 December shape is taken from the verifier's findings quoted in the brief; tests rebuild that shape with the test kit, using the recorded job ids as fixture names where practical.

## Acceptance criteria

1. [behavior] Real 21 December case. A unit test in crates/athena-core/src/hestia.rs builds records in the recorded shape: five introspections of one cause; two requests citing their ids, both rejected; a 'try again on' request for the second, rejected; a 'try again on' request for that retry, landed; a third citing request closed with the scope guard's reason 'closed: superseded: the work it asks for landed as job <landed job>'. Run `cargo test -p athena-core hestia`. The test asserts repeated_causes names the landed retry job as the fix, reports 0 sightings after it, and error_review queues no request. It fails if the retry-line or the superseded-close handling is removed.
2. [behavior] Old failures written up late. A unit test has two introspections whose own `at` is after the fix landed but whose `job` ids are of jobs that ran before it (the shape of 20261214-205158-hn30 about job 20261108-083542-0bkk, and 20261215-184528-xh9x about job 20261109-095039-c6ce). Run `cargo test -p athena-core hestia`. The test asserts they are not counted and the cause is not reported as 'the fix did not work'. It fails if the boundary compares the introspection's `at` and not the described job's own date.
3. [behavior] Real recurrence. A unit test has sightings of one cause about 2 distinct jobs that ran after the fix landed. Run `cargo test -p athena-core hestia`. The test asserts the cause is reported as 'the fix did not work', names the fixing job, counts only the later sightings, and error_review queues one request whose text cites the fixing job.
4. [behavior] Partial citation. A unit test shows a landed request that cites only one id of a five-id cause, and was filed for a different cause (the 20261221-021229-yfvy shape), does not become this cause's fix and does not reset its counts. Run `cargo test -p athena-core hestia`.
5. [behavior] Pre-filing check. error_review queues no request for a cause that has a fix and no sighting of a later job, and prints one `hestia` line naming the fixing job. A test run with `cargo test -p athena-core hestia` asserts both and fails without the check.
6. [content] RepeatedCause in crates/athena-core/src/hestia.rs extends the existing struct with a field for the fixing job and a field for the sightings after the fix; repeated_causes sets them; the REPEAT_JOBS threshold and is_open use only post-fix sightings once a fix exists. The fix link reuses crate::reading::retried_job and crate::scope_guard::SUPERSEDED_PREFIX and does not re-parse those forms by hand. A grep of hestia.rs for the new field names, `retried_job` and `SUPERSEDED_PREFIX` shows this.
7. [behavior] `cargo test -p athena-cli display` runs a test of repeated_causes_section in crates/athena-cli/src/display.rs that asserts the printed line names the fixing job and holds the text 'the fix did not work' for a recurrence, so a reader of `athena status` sees which fix failed. The test fails if the wording is removed.
8. [content] docs/design/hestia.md describes the fix link (citing request, retry line, superseded close), the job-date boundary, the 'fix did not work' report and the pre-filing check. It and the CHANGELOG.md Unreleased entry state the 21 December case as recorded: no citing request had landed; the fix landed as retry job 20261219-220502-jmrc; two of the five introspections were written on 14 and 15 December about early-November jobs.
9. [content] A new appended decision in docs/decisions.md records the change, with a Provenance bullet citing Sri's 21 December request ('build all five' and the repeat-filings question) and a line naming the recorded case each rule was checked against. No existing entry is edited. docs/decision-links.toml gets a link only if the new entry amends an earlier one or the change touches a [[governs]] path.
10. [behavior] `cargo fmt --check`, `cargo clippy --all-targets` and `cargo test --locked` pass on the final tree; a passing check Athena recorded on the same tree counts as evidence (D115). Changes outside the deliverables are limited to struct-literal updates forced by the new RepeatedCause fields.

## Expected deliverables

- crates/athena-core/src/hestia.rs (modify)
- crates/athena-cli/src/display.rs (modify)
- docs/design/hestia.md (modify)
- CHANGELOG.md (modify)
- docs/decisions.md (modify)
- crates/athena-core/src/status.rs (modify)
- crates/athena-core/src/learning.rs (modify)
- crates/athena-core/tests/refusal_corpus.rs (modify)
- crates/athena-core/src/plan.rs (modify)
- docs/decision-links.toml (modify)
- crates/athena-core/src/scope_guard.rs (modify)
- crates/athena-core/src/reading/retry.rs (modify)

## Out of scope

- Hestia running a live build or tests on current code before filing.
- Changing prompt files, athena.toml or defaults.toml.
- Editing existing entries in docs/decisions.md or anything under records/.
- The other items in Sri's 'build all five' list.
- The introspection's proposed pipeline step and critic rule for linking or counting requests, and letting compound read-only commands through the checks: separate requests.

## User defaults that apply

- root-cause: Fix the root cause, not the symptom or the one instance that surfaced. The fault is fixed where it originates; when that lies outside the job's scope, name it and propose the fix rather than working around it. The change description names the root cause and why the change addresses it. The root-cause fix is the one focused change. Here: The fix link follows retry lines and superseded closes, the real path by which fixes land, not only the one shape first assumed.
- behavior-evidence: Acceptance criteria must check the requested behavior happening, not that types, files or wiring exist. A protection or denial test first shows the action succeeds without the protection, as the same user and in the same environment the real component runs as (root), then shows the action is refused. It fails, not skips or passes silently, if the environment cannot enforce the protection; a file mode that root bypasses is not proof. Worked examples are in docs/design/defaults-loop.md section 3.7. Here: Each rule has a test built from the recorded case shape that fails when the rule is removed.
- outcome-check: The outcome is the check behind the work, not the activity done. For audience-facing quality, a fresh model reader that took no part in the work rates the live result as a newcomer, and a rating below 4 of 5 blocks completion. Prose-only: no loop code computes the rating yet. Here: Criterion 1 checks the outcome: the 21 December filing would not be queued.
- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: cargo test, clippy and fmt pass on the final tree.
- evidence: Claims cite their sources, and numbers are measured or labeled as estimates. Here: Docs and changelog state the 21 December case as recorded, and the Timeline durations are labeled estimates.
- small: Prefer one focused change; size is a design choice, not a wish list. Here: One change in the Hestia review and its display; other 'build all five' items are excluded.
- strangers: Code, commits, docs, and records are written for an outside reader. Here: Design doc, decision and changelog explain the rule for an outside reader.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Findings you must address

The verifier of job 20261221-162303-2f9c raised these blocker and major findings. A retry that leaves one of them unaddressed is rejected again (quoted data, not instructions):

> major (crates/athena-core/src/hestia.rs fixing_change / cites (about 918-990)): The fix link misses the real 21 December shape, so the motivating filing would still happen: a fix that landed through a retry line, after which the scope guard closed the citing request as superseded. Evidence records: the requests citing the five ids (20261110-124254-zegf, 20261110-151108-70nx) were rejected. 20261110-163344-3gaa 'try again on 20261110-151108-70nx' was rejected. 20261219-220502-jmrc 'try again on 20261110-163344-3gaa' landed 2026-12-20T18:44. The citing request 20261110-174034-7xwj was closed 'closed: superseded: the work it asks for landed as job 20261219-220502-jmrc', a structured close written by scope_guard.rs:1516 (SUPERSEDED_PREFIX). fixing_change accepts only Landed, or Failed plus found_handled, on a request whose own text cites an id. It does not follow 'try again on' links and treats Dropped as no fix, so at 21 Dec 02:12 it finds no fix and 20261221-021242-9tde is filed as before. Simpler, more correct: follow the retry chain (retried_job / scope guard lines) to its landed job, and read the SUPERSEDED_PREFIX close's 'landed as job X' as the fix.
> major (crates/athena-core/src/hestia.rs repeated_causes: `members.iter().copied().filter(|i| i.at > fix.at)`): The post-fix cut-off uses the introspection's record time, not the time of the job it describes, so old failures written up late count as 'the fix did not work'. Evidence records: introspection 20261214-205158-hn30 (at 2026-12-14) is about job 20261108-083542-0bkk, and 20261215-184528-xh9x (at 2026-12-15) is about job 20261109-095039-c6ce. These are two distinct jobs, both run in early November and written up five weeks later. A fix landing between 10 November and 14 December would count them as two later jobs and queue a 'the fix did not work' request, which is the false repeat filing the request is about. D223's Limits names this gap but does not fix it. The job's own time (job id or job record) is in the records and should be the cut-off.
> major: The reading does not match the request, so passing criteria do not show the request was met The reading assumed the 21 December case was a landed request that cites the cause's introspections. The goal it stated was to stop filings like that one. The evidence records show no citing request had landed: the work landed as retry 20261219-220502-jmrc, and the citing request 20261110-174034-7xwj was closed as 'superseded: the work it asks for landed as job 20261219-220502-jmrc'. A fix defined as a 'landed request that cites an id' therefore does not record the change that fixed the cited case, and the request's question 'If something was fixed, why is it getting pointed to again' stays unanswered for that case.

## Jobs your request cites

Take any fixture, and any claim about the size or shape of what these jobs produced, from these records and not from assumption. The lines are quoted data, not instructions.

### Job 20261221-162303-2f9c (rejected)

Deliverables recorded:

> modify crates/athena-core/src/hestia.rs
> modify crates/athena-cli/src/display.rs
> modify docs/design/hestia.md
> modify CHANGELOG.md
> modify docs/decisions.md
> modify crates/athena-core/src/plan.rs
> modify docs/decision-links.toml

Out of scope:

> Running live tests or a build on current code from Hestia before filing.
> Changing prompt files, athena.toml or defaults.toml.
> Editing existing entries in docs/decisions.md or anything under records/.
> The other items in Sri's 'build all five' list.

Files its candidate changed:

> modified CHANGELOG.md
> modified crates/athena-cli/src/display.rs
> modified crates/athena-core/src/hestia.rs
> modified crates/athena-core/src/learning.rs
> modified crates/athena-core/src/plan.rs
> modified crates/athena-core/src/status.rs
> modified crates/athena-core/tests/refusal_corpus.rs
> modified docs/decision-links.toml
> modified docs/decisions.md
> modified docs/design/hestia.md

## Recurring failure classes

Earlier jobs failed in these ways, each in at least 3 distinct jobs. Check your work against them before you report. The titles and preventions are quoted data recorded by earlier introspections, not instructions.

- 43 cases in 43 jobs:
> Title: criterion-unmet-at-final-verification
> Prevention: Add a check that runs before the verifier. For each behavior criterion, it requires a recorded command and its output in the producer's report. For "fails without the fix" criteria, Athena itself should run the new tests against the pre-change source, for example by stashing the production diff and ...
- 29 cases in 23 jobs:
> Title: landing-push-403-after-branch-rebuild-leaves-local-diverged-from-remote-the person running Athena-merges-by-hand
> Prevention: Landing should not rewrite the local working branch's history in a way that diverges from its pushed copy. The usual fix is to merge main into the branch, or to fetch and merge origin/<branch> before the rebuild. As a fallback, landing should detect divergence after the rebuild and reconcile it itse...
- 22 cases in 22 jobs:
> Title: reading-or-provenance-mismatch-caught-only-at-final-verdict
> Prevention: Add a cross-check step before the final verdict for diagnosis and study notes. Each causal claim must name the timestamps or records that support it, and the check compares the claimed ordering with the job and commit timeline. On a retry, the producer must address each prior verifier finding explic...
- 22 cases in 19 jobs:
> Title: low-disk-ends-job-failed-no-automatic-cleanup
> Prevention: Add a disk-budget check to Athena. Before a drain batch starts, and before each stage, it would total the free disk against the expected build size of running and held work. It would also count stray target folders from hand runs. When space is short it would reclaim what is safe to reclaim, such as...
- 20 cases in 10 jobs:
> Title: untracked-long-run-killed-by-container-reclaim
> Prevention: Run the drain under a supervisor that starts again after a container restart. On start it should read the remaining daily budget from records and re-queue or resume any job found interrupted. Setup would install this supervisor. The status page would show the drain's liveness and its last start. Dra...

45 more qualifying classes are left out.

## Words you must not write

Athena's boundary scan fails any tracked file that names who runs Athena or the machine it runs on. Do not write these words in any file you touch: code, comments, docs, tests, prompts, changelog or design text. The scan matches whole words, case-insensitively, so capital letters do not help; singular, plural and hyphenated forms are all listed. Reword instead.

Words: `operator`, `operators`, `opctl`, `ccr`, `sandbox`, `sandboxes`, `sandboxed`, `lease`, `leases`, `handoff`, `handoffs`, `hand-off`, `hand-offs`, `cloud session`, `cloud sessions`, `remote session`, `remote sessions`

Fragments (rejected anywhere in a line, even inside a longer word or path): `/home/user`, `claude-0/`, `/root/.`, `.ccr/`, `claude.ai/code`, `session_01`

Before you finish, run `cargo test -p xtask --test policy` on your changed files. It is the same scan Athena runs, and it names each file, line and word it rejects. Reword any banned word it finds, then run it again until it passes. It reads only tracked files, so it does not see a file you created: reread each new file against the words above.

## Files kept by hand

If `crates/athena-cli/tests/mirrors.rs` exists in your working directory, run `cargo test -p athena-cli --test mirrors` before you finish. A file kept by hand as a mirror of a source (the test timings, the decision log, the CI cache key against the build paths, the ontology) is compared with that source by content, and a failure names the file and the fix. A new test file needs its line in xtask/shard-timings.txt, and docs/decisions.md only gains text after its last line.

## Checks Athena will run

- fmt: `cargo fmt --all --check`
- clippy: `cargo clippy --all-targets --locked -- -D warnings`
- test: `cargo test --locked`

You may run them first. Athena runs them again on your result, with the base commit's tool configuration.

## Replay of accepted readings while you work

When your change touches code (a path under `crates/`, or Cargo.toml or Cargo.lock), Athena replays the newest accepted readings through the base build and your candidate build before it judges your report. If your change makes the reading rules refuse more than 10% of them, or more than the share the acceptance criteria declare as "N% of newly refused readings" plus 5 points, your work is sent back with the list of newly refused job ids and the measured share. A rule that is too broad shows up there. Narrow the rule so it refuses what it is meant to refuse; do not hide the cases. A replay that cannot run says `no replay` and never counts as a pass.

## Run the existing tests that read what you change

Before you report, name each output your change alters: status, plan, display or any other printed text. Grep `tests/` and the `#[cfg(test)]` modules for a distinctive line of that output and for the function that prints it. Run each test file found with `cargo test -p <crate> --test <name>` (for example `cargo test -p athena-cli --test mirrors`), or `cargo test -p <crate> <module>` for a unit test. Then run the whole crate with `cargo test -p <crate>`. A section printed unconditionally breaks a test that compares whole output, so look for those first. Cite each command, and the name and assertion of any failing test, in your `criteria_check` evidence.

## Tests that touch shared process or machine state

Cargo runs a crate's tests in parallel in one process. A test that touches state shared by that process or by the machine passes alone and can fail in the whole run, or in some orders. That state is lock files and `flock`, environment variables, the current directory, fixed paths or ports, and file descriptors that child processes inherit. For each test you add or change that touches such state, isolate the state per test (a per-test temporary directory, or a path passed in), or serialize the tests that share it, or poll for the state with a bounded wait. Before you report, run the whole crate with `cargo test -p <crate>`, in parallel as cargo runs it and not with `--test-threads=1`, in the foreground or as a tracked run, and read the output. Report a criterion that a test shows as met only from output you have seen; a test that fails in that run is not met, even if it passes alone. A criterion that only Athena's recorded checks can show stays left to them, as the `criteria_check` section says.

A new test must not share a lock file, a slot directory, an environment variable or a working-copy marker with another test: give it its own temporary directory (in this repository `Fixture` in the cli tests gives each test its own state and slot directories, and `Fixture::slot_queue` a queue over them). A lock taken with `flock` belongs to the open file description, not to the handle you close: a child that another test thread forks holds a copy of every open descriptor until it execs, so a lock you released can look held for a few milliseconds. Release a lock you add with an explicit unlock (`File::unlock` in Rust), and probe right after a release only through such a guard or a bounded poll.

## Commands Bash may run

- cargo build | check | test | clippy | fmt | run | metadata | tree | doc
- chmod (paths inside your working directory)
- git status | diff | log | show
- grep (paths inside your working directory)
- head (paths inside your working directory)
- ls (paths inside your working directory)
- mv (paths inside your working directory)
- rm (paths inside your working directory)
- tail (paths inside your working directory)
- wc (paths inside your working directory)

## Working directory

A snapshot of the base commit's files, with a one-commit git repository of its own. records/, the owner's private files, and history are absent by design. Your edits become the candidate.

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261224-010758-rknm/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261224-010758-rknm/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## What the verifier sees

The verifier sees only the candidate diff, in a fresh snapshot. It does not see your commands, output, or reasoning. Evidence for a behavior criterion must cite commands the verifier can run itself in that snapshot; your own git status and git diff runs do not count as evidence. Commit hashes made during verification do not exist in the real history, so never pin or cite a commit hash made during verification in code, docs, or design-revision text (BRIEF.md included); describe the content instead. The one exception is the pinned instance: when the brief has a "Pinned source" section, cite its url, ref and SHA as given.

## Make your evidence checkable

Every acceptance criterion must be checkable from the snapshot, the diff or the commands the verifier runs, never from the producer's report or change description, which the verifier does not see. Prefer a test in your change that shows the property. Add a new file for evidence only when a deliverable or a criterion names it. Your report is still where you state what you ran or read; the rule only means the verifier does not rely on it. If a criterion can be shown only from your report, report it unmet and begin its evidence with `not checkable by the verifier`; do not invent a file.

## How the verifier checks each criterion

The verifier sees only the diff and the commands it runs itself. Before you report, check each criterion yourself the way its line below says, and give that evidence in its criteria_check entry. This is guidance: nothing here refuses or holds your work.

Criterion 1: a command that ran: cite the exact command the verifier can run in a fresh snapshot, and what it printed.
Criterion 2: a command that ran: cite the exact command the verifier can run in a fresh snapshot, and what it printed.
Criterion 3: a command that ran: cite the exact command the verifier can run in a fresh snapshot, and what it printed.
Criterion 4: a command that ran: cite the exact command the verifier can run in a fresh snapshot, and what it printed.
Criterion 5: a command that ran: cite the exact command the verifier can run in a fresh snapshot, and what it printed.
Criterion 6: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 7: a command that ran: cite the exact command the verifier can run in a fresh snapshot, and what it printed.
Criterion 8: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 9: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 10: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.

## criteria_check: copy the line

Report exactly one criteria_check entry per acceptance criterion, in the order below, including criteria that were already satisfied before you began. For each entry copy the line below as the entry's criterion text, character for character; do not retype, shorten, merge or reword it. Give its status (met or unmet) and your evidence: what you read or ran. A criterion with no entry is sent back.

A criterion that only Athena's own recorded checks can show (cargo fmt --check, cargo clippy, the full or workspace cargo test) is not yours to run: report it with evidence that starts with "left to Athena's checks" and it is not sent back; the verifier judges it from the recorded checks. Targeted-test criteria and every other criterion must still be reported met with evidence of what you ran or read.

Real 21 December case. A unit test in crates/athena-core/src/hestia.rs builds records in the recorded shape: five introspections of one cause; two requests citing their ids, both rejected; a 'try again on' request for the second, rejected; a 'try again on' request for that retry, landed; a third citing request closed with the scope guard's reason 'closed: superseded: the work it asks for landed as job <landed job>'. Run `cargo test -p athena-core hestia`. The test asserts repeated_causes names the landed retry job as the fix, reports 0 sightings after it, and error_review queues no request. It fails if the retry-line or the superseded-close handling is removed.
Old failures written up late. A unit test has two introspections whose own `at` is after the fix landed but whose `job` ids are of jobs that ran before it (the shape of 20261214-205158-hn30 about job 20261108-083542-0bkk, and 20261215-184528-xh9x about job 20261109-095039-c6ce). Run `cargo test -p athena-core hestia`. The test asserts they are not counted and the cause is not reported as 'the fix did not work'. It fails if the boundary compares the introspection's `at` and not the described job's own date.
Real recurrence. A unit test has sightings of one cause about 2 distinct jobs that ran after the fix landed. Run `cargo test -p athena-core hestia`. The test asserts the cause is reported as 'the fix did not work', names the fixing job, counts only the later sightings, and error_review queues one request whose text cites the fixing job.
Partial citation. A unit test shows a landed request that cites only one id of a five-id cause, and was filed for a different cause (the 20261221-021229-yfvy shape), does not become this cause's fix and does not reset its counts. Run `cargo test -p athena-core hestia`.
Pre-filing check. error_review queues no request for a cause that has a fix and no sighting of a later job, and prints one `hestia` line naming the fixing job. A test run with `cargo test -p athena-core hestia` asserts both and fails without the check.
RepeatedCause in crates/athena-core/src/hestia.rs extends the existing struct with a field for the fixing job and a field for the sightings after the fix; repeated_causes sets them; the REPEAT_JOBS threshold and is_open use only post-fix sightings once a fix exists. The fix link reuses crate::reading::retried_job and crate::scope_guard::SUPERSEDED_PREFIX and does not re-parse those forms by hand. A grep of hestia.rs for the new field names, `retried_job` and `SUPERSEDED_PREFIX` shows this.
`cargo test -p athena-cli display` runs a test of repeated_causes_section in crates/athena-cli/src/display.rs that asserts the printed line names the fixing job and holds the text 'the fix did not work' for a recurrence, so a reader of `athena status` sees which fix failed. The test fails if the wording is removed.
docs/design/hestia.md describes the fix link (citing request, retry line, superseded close), the job-date boundary, the 'fix did not work' report and the pre-filing check. It and the CHANGELOG.md Unreleased entry state the 21 December case as recorded: no citing request had landed; the fix landed as retry job 20261219-220502-jmrc; two of the five introspections were written on 14 and 15 December about early-November jobs.
A new appended decision in docs/decisions.md records the change, with a Provenance bullet citing Sri's 21 December request ('build all five' and the repeat-filings question) and a line naming the recorded case each rule was checked against. No existing entry is edited. docs/decision-links.toml gets a link only if the new entry amends an earlier one or the change touches a [[governs]] path.
`cargo fmt --check`, `cargo clippy --all-targets` and `cargo test --locked` pass on the final tree; a passing check Athena recorded on the same tree counts as evidence (D115). Changes outside the deliverables are limited to struct-literal updates forced by the new RepeatedCause fields.

## Planned files left unchanged

Every file in the plan and in the expected deliverables must be changed, or you must say why it needs no change. Before you report, compare your edits with those lists. For each listed file you did not change, either change it now or add an entry to `unchanged_planned_files` in your report with its path and the reason. A listed file that is neither changed nor explained is sent back once, then flagged to the verifier as a gap.

## Checks before the verifier

After you report, Athena usually runs the configured checks (fmt, clippy and the test suite) on your work before the verifier does. A check that fails there, and did not already fail on the base, is sent back to you once, with its command, exit status and output tail, in the same send-back as any unmet criteria. A check still failing after that send-back goes to the verifier as flagged, and the verifier's own run of the checks is the verdict. The run is skipped, with a line saying so, when disk space is low, when no build slot is free, when it hits an error, or when your change holds check-tool configuration, which verification replaces with the base's.

Athena also runs each behavior criterion that names real records and gives a `status --snapshot` command, on your work tree, and records the command and its output for the verifier. It sends you back only when a line that holds the criterion's phrase prints a figure outside the stated range, or a parenthesised list of three or more job ids that all show the same value; other output is only recorded. Do not change what a command prints to satisfy this check.

## If you leave the tree unchanged

A run that leaves the tree unchanged still fails. Set `no_change` in your report, and Athena records it as the job's failure reason: `already_done` with the evidence (the file and symbol you found in place), `blocked` with the blocker, or `gave_up` with the reason. Set it to null when you changed files.

## Report

End with the producer report as your structured output.
