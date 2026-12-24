# Job 20261224-065247-hwwn: Let the planner and critic read the job's evidence snapshot

## Request (verbatim)

> Sri asked whether planning is worth what it costs. The records say plans fail when they are made without the facts. Since 1 December, 21 planned jobs were rejected at the final review. In five of them the plan did not fit the real cases the request was about: 20261108-083542-0bkk, 20261216-154309-22ad, 20261219-070243-0nmx, 20261220-154258-6zfy and 20261221-162303-2f9c. The verifier found each mismatch by reading Athena's own records. The planner and the critic had no access to those records, so they planned on invented examples and agreed with each other. In 20261221-162303-2f9c the critic asked in round 1 whether the plan covered the real case, could not check, and accepted it in round 2.
> 
> What Sri wants: the agents that plan and review a plan can look at the same real evidence the verifier can, before any code is written. Show it with at least one of those five jobs. Afterwards Athena should be able to say from its records whether planned jobs are still rejected for not fitting the real cases, and what planning costs per landed job before and after.

## Reading (accepted by the user)

Agent behavior change for Sri, who judges whether job planning earns its cost: the planner and the plan critic get read-only access to the same evidence snapshot (real records, landings, history.json) that the producer and verifier already read, and their briefs say it is there, before any code is written; shown on job 20261216-154309-22ad. Per Sri's reply, no status report, no rule for classing old rejections, and no new check, gate or marker: the person running Athena measures the effect from the records. Jobs 20261108-083542-0bkk, 20261216-154309-22ad and 20261219-070243-0nmx are evidence cases only; none is retried and none of their candidate work is kept.

Assumptions:
- Goal and audience: Sri asked whether job planning is worth its cost; the result is judged by Sri and by the person running Athena, who will measure rejections and planning cost per landed job from the records by hand. 'Planning' in the request means job planning (planner and critic), not `athena plan` queue ordering.
- Sri's reply to reading 1 takes precedence over the request's last sentence: the before-and-after report in `athena status`, any rule that classes old rejections, and any new check, gate or marker are dropped. Earlier criteria 4 and 5 (status report and its unit tests) are removed and the decision-entry criterion no longer asks for group or marker definitions.
- Previous results: job 20261108-083542-0bkk (separable-changes check keyed on joiner words, circular fixtures), job 20261216-154309-22ad (probe on the wrong branch, D198 guessed where records could be read) and job 20261219-070243-0nmx (Files: lines trusted though Athena's writers fill them from prose) are not retried. Their findings are not fixed one by one here; they no longer apply to this change because all their candidate work is dropped. This change addresses the cause the three share: the planner and critic could not read the records the verifier used to find each mismatch.
- Code survey: read crates/athena-core/src/reading.rs (`agent_spec`, lines 517-584: the entry point for every role's invocation; it sets `Policy::evidence` and `HookSpec::read_dirs` only for Role::Producer and Role::Verifier when the directory exists), crates/athena-core/src/run/mod.rs (line 1313 writes the snapshot with `snapshot::write` at dispatch, before `plan_round` is called at line 1521, so the snapshot already exists when planning runs), crates/athena-core/src/run/planning.rs (`plan_round`, `planning_grant`: Read, Grep, Glob, no writes), crates/athena-context/src/briefs.rs (`evidence_section`, `evidence_placeholder`, used by the producer and verifier briefs only), crates/athena-context/src/briefs/planner.rs (planner and critic briefs), crates/athena-agent/src/policy.rs (`confine` with the evidence root; test `the_evidence_snapshot_may_be_read_by_the_producer_and_the_verifier_and_never_written`). No record type or data file is added, so `check_record_file` and `AnyRecord` are untouched. The property is measured directly: the policy file written for the planner and critic and the brief text sent to them, not a stand-in.
- Existing code: reuse `evidence_section` and `evidence_placeholder` in crates/athena-context/src/briefs.rs, `Policy::evidence` in crates/athena-agent/src/policy.rs, and `snapshot::evidence_dir` in crates/athena-core/src/snapshot.rs; extend the role filter in `agent_spec` (crates/athena-core/src/reading.rs). Nothing new is built for access control.
- Field meaning: `Policy::evidence` is reused for two more roles. Documented meaning (crates/athena-agent/src/policy.rs:43): 'The evidence snapshot: a directory outside the snapshot that may be read, never written.' It fits because the planner and critic get the same read-only reach; the doc comments that say only the producer and verifier have it are updated. No config key is involved.
- Environment: the evidence snapshot is a local read-only directory under the job's state directory (`<state>/jobs/<job>/evidence`), written at dispatch from the base commit; it holds records/, landings/ and history.json. Planner and critic get read permission only, no write, no network, no push or PR.
- The stored planner and critic briefs name the snapshot by the placeholder `<state>/jobs/<job>/evidence`, as the producer and verifier briefs do, so no machine path is committed.
- The planner and critic briefs sit outside the prompt-set budgets (docs/system-facts.md), so the evidence section goes in the briefs, not in planner.md (12 tokens left) or critic.md.
- The demonstration is a test with a fixture shaped like the cited record plus real snapshot paths cited in the decision entry; re-running job 22ad itself is not required.

## Acceptance criteria

1. [behavior] Run `cargo test -p athena-core`: a test drives a planned job through the real planning path (`plan_round` in crates/athena-core/src/run/planning.rs, with the fake agent) and asserts that the policy file written for the planner and for the critic names the job's evidence snapshot as readable and not writable, and that both briefs name its path and say it holds records/, landings/ and history.json. The test fails when `agent_spec` in crates/athena-core/src/reading.rs gives the snapshot only to the producer and verifier.
2. [behavior] Run `cargo test -p athena-agent`: a policy test shows that for the planner and the critic a read inside the evidence snapshot is allowed, a write to it is refused, and a read outside both the working copy and the snapshot is still refused.
3. [behavior] Demonstration on job 20261216-154309-22ad (or another of the five named jobs): run `cargo test -p athena-core` and see a test named for that job whose fixture has the shape of the real records the verifier cited (for 22ad, an introspection under records/introspections/ that names the refused working branch); it asserts the planner and the critic may read that file through their policy. The new entry in docs/decisions.md lists the real snapshot paths for the chosen job, and the verifier confirms with the Read tool that those files exist in this job's evidence snapshot and say what the entry claims.
4. [content] docs/system-facts.md: the 'Plain copy for readers' fact now says the planner and critic can read the job's evidence snapshot (read-only) while their working copy still has no records/; `cargo test -p athena-cli --test budgets` passes, so every prompt set stays inside its budget and the budget lines match.
5. [content] `git diff` shows `planning_grant` in crates/athena-core/src/run/planning.rs still grants only Read, Grep and Glob with no writes, and shows no change to athena.toml or defaults.toml. No reading check is added: expected 0% of newly refused readings.
6. [content] docs/decisions.md gains one new appended entry (no existing entry edited) with a Provenance bullet that states: the cause (planner and critic had no reach to records), the alternatives considered, and that Sri's reply left the before-and-after measurement to the person running Athena, so no report, classing rule, check, gate or marker is added. CHANGELOG.md has an entry for the change. docs/design/job-planning.md describes the new access if it describes what the planner and critic can read.
7. [content] `git diff --stat` shows changes only in the deliverables (CHANGELOG.md included), and none of the dropped candidate work of jobs 20261108-083542-0bkk, 20261216-154309-22ad or 20261219-070243-0nmx (the separable-changes check, the push permission probe, the frontier view) appears in the diff. `git diff` shows no change under crates/athena-core/src/status.rs or crates/athena-core/src/status/ and no new field in a record type.
8. [behavior] The recorded checks fmt, clippy and test pass on the final candidate tree (`cargo fmt --check`, `cargo clippy`, `cargo test`).

## Expected deliverables

- crates/athena-core/src/reading.rs (modify)
- crates/athena-core/src/run/planning.rs (modify)
- crates/athena-context/src/briefs/planner.rs (modify)
- crates/athena-context/src/briefs.rs (modify)
- crates/athena-agent/src/policy.rs (modify)
- crates/athena-core/src/run/tests.rs (modify)
- docs/system-facts.md (modify)
- docs/decisions.md (modify)
- CHANGELOG.md (modify)
- docs/design/job-planning.md (modify)
- crates/athena-agent/src/lib.rs (modify)
- crates/athena-core/src/run/mod.rs (modify)
- crates/athena-core/src/snapshot.rs (modify)

## Out of scope

- The before-and-after report in `athena status` (crates/athena-core/src/status.rs) and any rule or marker that classes old rejections: dropped by Sri's reply; the person running Athena measures it from the records
- Any new reading check, gate, refusal rule or record field
- athena.toml, defaults.toml, .github/workflows/, setup.sh and files under records/
- Prompt files crates/athena-context/prompts/*.md (planner.md has 12 tokens left; the brief carries the text)
- Retrying jobs 20261108-083542-0bkk, 20261216-154309-22ad, 20261219-070243-0nmx, 20261220-154258-6zfy or 20261221-162303-2f9c
- Dropped candidate work of job 20261108-083542-0bkk: its changes to defaults.toml, crates/athena-core/src/reading/checks.rs and crates/athena-core/tests/refusal_corpus.rs, and its separable-changes edits in crates/athena-core/src/reading.rs and CHANGELOG.md (those two files change here only for this job)
- Dropped candidate work of job 20261216-154309-22ad: its changes to crates/athena-core/src/land.rs, crates/athena-core/src/gh/landing.rs, crates/athena-core/src/gh/tests.rs and crates/athena-core/src/test_support.rs, and its D198 entry and CHANGELOG line (docs/decisions.md and CHANGELOG.md change here only for this job)
- Dropped candidate work of job 20261219-070243-0nmx: its changes to crates/athena-cli/src/display.rs, crates/athena-cli/src/drain.rs, crates/athena-cli/src/main.rs, crates/athena-cli/tests/drain.rs, crates/athena-cli/tests/job_plan.rs, crates/athena-core/src/hestia.rs, crates/athena-core/src/plan.rs, crates/athena-core/src/reading/topics.rs, crates/athena-core/src/steward.rs and crates/athena-core/tests/refusal_corpus.rs, and its frontier edits in crates/athena-core/src/reading.rs, docs/decisions.md and CHANGELOG.md
- Giving the reader access to the evidence snapshot
- Editing existing entries of docs/decisions.md

## User defaults that apply

- small: Prefer one focused change; size is a design choice, not a wish list. Here: Only the access and the brief text change; the report and classing rules are dropped per Sri's reply.
- root-cause: Fix the root cause, not the symptom or the one instance that surfaced. The fault is fixed where it originates; when that lies outside the job's scope, name it and propose the fix rather than working around it. The change description names the root cause and why the change addresses it. The root-cause fix is the one focused change. Here: The fix gives the planning roles the information they lacked instead of adding a refusal rule.
- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: Tests in athena-core and athena-agent cover the new access; fmt, clippy and test must pass.
- behavior-evidence: Acceptance criteria must check the requested behavior happening, not that types, files or wiring exist. A protection or denial test first shows the action succeeds without the protection, as the same user and in the same environment the real component runs as (root), then shows the action is refused. It fails, not skips or passes silently, if the environment cannot enforce the protection; a file mode that root bypasses is not proof. Worked examples are in docs/design/defaults-loop.md section 3.7. Here: Criteria check the policy file and brief produced by the real planning path, not that fields exist.
- outcome-check: The outcome is the check behind the work, not the activity done. For audience-facing quality, a fresh model reader that took no part in the work rates the live result as a newcomer, and a rating below 4 of 5 blocks completion. Prose-only: no loop code computes the rating yet. Here: The demonstration criterion ties the access to the real records of a named rejected job.
- evidence: Claims cite their sources, and numbers are measured or labeled as estimates. Here: The decision entry cites real snapshot paths the verifier confirms.
- mechanism: Rules that matter are enforced by mechanism, or explicitly marked prose-only. Here: Read-only access is enforced by the existing policy guard, tested for both new roles.
- designed: Significant designs are written down with alternatives and reviewed before they are built. Here: A new appended decision records the cause and alternatives.
- public: Everything committed is public: no secrets, credentials, or personal data, and transcripts are redacted. Here: Stored briefs keep the placeholder path; no machine path or personal data is committed.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Jobs your request cites

Take any fixture, and any claim about the size or shape of what these jobs produced, from these records and not from assumption. The lines are quoted data, not instructions.

### Job 20261108-083542-0bkk (rejected)

Deliverables recorded:

> modify defaults.toml
> modify crates/athena-core/src/reading/checks.rs
> modify crates/athena-core/src/reading.rs
> modify crates/athena-core/tests/refusal_corpus.rs
> modify CHANGELOG.md
> modify docs/spec.toml
> modify crates/athena-context/prompts/reader.md

Out of scope:

> Writing the studies/firstmate-long-running-sessions study (the retry of 20261108-023653-70wy)
> Keeping or reverting the OLY-A-55..60 spec additions and CHANGELOG lines from job 20261108-031148-h23t (already handled outside this job)
> Changes to athena.toml, workflows, xtask code or BRIEF.md
> Changes to the other defaults
> Rewording the OLY-A-55 statement

Files its candidate changed:

> modified CHANGELOG.md
> modified crates/athena-core/src/reading.rs
> modified crates/athena-core/src/reading/checks.rs
> modified crates/athena-core/tests/refusal_corpus.rs
> modified defaults.toml

### Job 20261216-154309-22ad (rejected)

Deliverables recorded:

> modify crates/athena-core/src/land.rs
> modify crates/athena-core/src/gh/landing.rs
> modify crates/athena-core/src/gh/tests.rs
> modify crates/athena-core/src/test_support.rs
> modify docs/decisions.md
> modify CHANGELOG.md

Out of scope:

> Retrying or redoing the jobs named in the six introspections
> Any refusal rule on readings, and any change to the reader, planner, critic or verifier prompts
> athena.toml, defaults.toml, .github/workflows and files under records/
> Existing entries of docs/decisions.md
> Files changed by jobs 20261215-072127-qat6, 20261109-152932-vcpz and 20261216-034340-6mrx, which stay as they landed (docs/design/restart-tolerance.md, docs/design/async-drain.md, docs/decision-links.toml, crates/athena-core/src/introspect.rs, reading.rs, reading/surveys.rs, reading/terms.rs, tests/refusal_corpus.rs)
> Changing granted permissions or credentials on the host

Files its candidate changed:

> modified CHANGELOG.md
> modified crates/athena-core/src/gh/landing.rs
> modified crates/athena-core/src/gh/tests.rs
> modified crates/athena-core/src/land.rs
> modified crates/athena-core/src/test_support.rs
> modified docs/decisions.md

### Job 20261219-070243-0nmx (rejected)

Deliverables recorded:

> modify crates/athena-cli/src/drain.rs
> modify crates/athena-cli/src/display.rs
> modify crates/athena-cli/src/main.rs
> modify crates/athena-core/src/status.rs
> modify crates/athena-core/src/steward.rs
> modify crates/athena-cli/tests/drain.rs
> modify docs/decisions.md
> modify CHANGELOG.md

Out of scope:

> Changing setup.sh, athena.toml, defaults.toml or .github/workflows/
> Editing or deleting existing records/ entries or docs/decisions.md entries
> Rewriting Sri's requests in BRIEF.md

Files its candidate changed:

> modified CHANGELOG.md
> modified crates/athena-cli/src/display.rs
> modified crates/athena-cli/src/drain.rs
> modified crates/athena-cli/src/main.rs
> modified crates/athena-cli/tests/drain.rs
> modified crates/athena-cli/tests/job_plan.rs
> modified crates/athena-core/src/hestia.rs
> modified crates/athena-core/src/plan.rs
> modified crates/athena-core/src/reading.rs
> modified crates/athena-core/src/reading/topics.rs
> modified crates/athena-core/src/steward.rs
> modified crates/athena-core/tests/refusal_corpus.rs
> modified docs/decisions.md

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

46 more qualifying classes are left out.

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

- path: <state>/jobs/20261224-065247-hwwn/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261224-065247-hwwn/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## What the verifier sees

The verifier sees only the candidate diff, in a fresh snapshot. It does not see your commands, output, or reasoning. Evidence for a behavior criterion must cite commands the verifier can run itself in that snapshot; your own git status and git diff runs do not count as evidence. Commit hashes made during verification do not exist in the real history, so never pin or cite a commit hash made during verification in code, docs, or design-revision text (BRIEF.md included); describe the content instead. The one exception is the pinned instance: when the brief has a "Pinned source" section, cite its url, ref and SHA as given.

## Make your evidence checkable

Every acceptance criterion must be checkable from the snapshot, the diff or the commands the verifier runs, never from the producer's report or change description, which the verifier does not see. Prefer a test in your change that shows the property. Add a new file for evidence only when a deliverable or a criterion names it. Your report is still where you state what you ran or read; the rule only means the verifier does not rely on it. If a criterion can be shown only from your report, report it unmet and begin its evidence with `not checkable by the verifier`; do not invent a file.

## How the verifier checks each criterion

The verifier sees only the diff and the commands it runs itself. Before you report, check each criterion yourself the way its line below says, and give that evidence in its criteria_check entry. This is guidance: nothing here refuses or holds your work.

Criterion 1: a command that ran: cite the exact command the verifier can run in a fresh snapshot, and what it printed.
Criterion 2: a command that ran: cite the exact command the verifier can run in a fresh snapshot, and what it printed.
Criterion 3: a command that ran: cite the exact command the verifier can run in a fresh snapshot, and what it printed.
Criterion 4: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 5: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 6: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 7: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 8: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.

## criteria_check: copy the line

Report exactly one criteria_check entry per acceptance criterion, in the order below, including criteria that were already satisfied before you began. For each entry copy the line below as the entry's criterion text, character for character; do not retype, shorten, merge or reword it. Give its status (met or unmet) and your evidence: what you read or ran. A criterion with no entry is sent back.

A criterion that only Athena's own recorded checks can show (cargo fmt --check, cargo clippy, the full or workspace cargo test) is not yours to run: report it with evidence that starts with "left to Athena's checks" and it is not sent back; the verifier judges it from the recorded checks. Targeted-test criteria and every other criterion must still be reported met with evidence of what you ran or read.

Run `cargo test -p athena-core`: a test drives a planned job through the real planning path (`plan_round` in crates/athena-core/src/run/planning.rs, with the fake agent) and asserts that the policy file written for the planner and for the critic names the job's evidence snapshot as readable and not writable, and that both briefs name its path and say it holds records/, landings/ and history.json. The test fails when `agent_spec` in crates/athena-core/src/reading.rs gives the snapshot only to the producer and verifier.
Run `cargo test -p athena-agent`: a policy test shows that for the planner and the critic a read inside the evidence snapshot is allowed, a write to it is refused, and a read outside both the working copy and the snapshot is still refused.
Demonstration on job 20261216-154309-22ad (or another of the five named jobs): run `cargo test -p athena-core` and see a test named for that job whose fixture has the shape of the real records the verifier cited (for 22ad, an introspection under records/introspections/ that names the refused working branch); it asserts the planner and the critic may read that file through their policy. The new entry in docs/decisions.md lists the real snapshot paths for the chosen job, and the verifier confirms with the Read tool that those files exist in this job's evidence snapshot and say what the entry claims.
docs/system-facts.md: the 'Plain copy for readers' fact now says the planner and critic can read the job's evidence snapshot (read-only) while their working copy still has no records/; `cargo test -p athena-cli --test budgets` passes, so every prompt set stays inside its budget and the budget lines match.
`git diff` shows `planning_grant` in crates/athena-core/src/run/planning.rs still grants only Read, Grep and Glob with no writes, and shows no change to athena.toml or defaults.toml. No reading check is added: expected 0% of newly refused readings.
docs/decisions.md gains one new appended entry (no existing entry edited) with a Provenance bullet that states: the cause (planner and critic had no reach to records), the alternatives considered, and that Sri's reply left the before-and-after measurement to the person running Athena, so no report, classing rule, check, gate or marker is added. CHANGELOG.md has an entry for the change. docs/design/job-planning.md describes the new access if it describes what the planner and critic can read.
`git diff --stat` shows changes only in the deliverables (CHANGELOG.md included), and none of the dropped candidate work of jobs 20261108-083542-0bkk, 20261216-154309-22ad or 20261219-070243-0nmx (the separable-changes check, the push permission probe, the frontier view) appears in the diff. `git diff` shows no change under crates/athena-core/src/status.rs or crates/athena-core/src/status/ and no new field in a record type.
The recorded checks fmt, clippy and test pass on the final candidate tree (`cargo fmt --check`, `cargo clippy`, `cargo test`).

## Planned files left unchanged

Every file in the plan and in the expected deliverables must be changed, or you must say why it needs no change. Before you report, compare your edits with those lists. For each listed file you did not change, either change it now or add an entry to `unchanged_planned_files` in your report with its path and the reason. A listed file that is neither changed nor explained is sent back once, then flagged to the verifier as a gap.

## Checks before the verifier

After you report, Athena usually runs the configured checks (fmt, clippy and the test suite) on your work before the verifier does. A check that fails there, and did not already fail on the base, is sent back to you once, with its command, exit status and output tail, in the same send-back as any unmet criteria. A check still failing after that send-back goes to the verifier as flagged, and the verifier's own run of the checks is the verdict. The run is skipped, with a line saying so, when disk space is low, when no build slot is free, when it hits an error, or when your change holds check-tool configuration, which verification replaces with the base's.

Athena also runs each behavior criterion that names real records and gives a `status --snapshot` command, on your work tree, and records the command and its output for the verifier. It sends you back only when a line that holds the criterion's phrase prints a figure outside the stated range, or a parenthesised list of three or more job ids that all show the same value; other output is only recorded. Do not change what a command prints to satisfy this check.

## If you leave the tree unchanged

A run that leaves the tree unchanged still fails. Set `no_change` in your report, and Athena records it as the job's failure reason: `already_done` with the evidence (the file and symbol you found in place), `blocked` with the blocker, or `gave_up` with the reason. Set it to null when you changed files.

## Report

End with the producer report as your structured output.
