# Job 20261216-095326-fn2z: Recover jobs orphaned by a killed drain and report why in status

## Request (verbatim)

> try again on 20261215-205424-c14v

## Reading (accepted by the user)

Retry of job 20261215-205424-c14v. Its channel-filter premise was wrong: every production request is on `cli` or `steward`, so the filter excludes nothing. The new reading targets the real gaps. The drain only notes leftover in-flight rows and acts on none, and `athena status` does not say why a job is interrupted. A job whose lock is still held by a live process is not protected from a duplicate retry. Audience: the operator who relaunches the drain after a container reclaim.

Assumptions:
- Previous job 20261215-205424-c14v: it stopped in planning, with no candidate and no changed files. Critic findings, each addressed: (blocker) the DRAINED_CHANNELS premise is dropped, and the filter in steward::interrupted_work is left as it is. (major) The demonstrations use only `cli` and `steward` requests, as production writes them. (major) The lock-probe guard is its own change with its own test and is not counted as the root-cause fix. (minor) A concurrent `go` of the same job is checked and reported in the diff. The earlier deliverables reading.rs and the channel change in steward.rs are dropped. drain.rs, status.rs, tests/drain.rs and CHANGELOG.md are kept as targets of the new work.
- Code survey: I read crates/athena-core/src/steward.rs (interrupted_work, lines 474-507; DRAINED_CHANNELS, line 342), crates/athena-core/src/status.rs (Athena::running at line 1096 and state_name, which shows 'interrupted'), crates/athena-agent/src/procs.rs (Registry::entries, reap, register at lines 373-413), crates/athena-core/src/state.rs (try_lock_job and job_lock_held, lines 145-159), and crates/athena-cli/src/drain.rs (module docs at lines 141-159, drain_with at lines 3338-3355, the Steps queue at line 4811 and reap at lines 4811 and 4960). Entry point: drain_with runs reclaim_interrupted, then the in-flight note, then steps.queue(), which reaps the registry and then calls interrupted_work. The registry is therefore already reaped before a dispatched job is listed, so the drain already retries a dispatched `cli` or `steward` job whose process is gone. What is missing is that the in-flight row is only noted ('it is not acted on') and status gives no reason or stage. No new record or data file under crates/ is added, so no check_record_file or AnyRecord change is needed. The property is measured directly: the drain pass is run end to end on real records and the retry job and the status text are read.
- Existing code: crates/athena-cli/src/drain.rs (the Steps::in_flight note and the drain_with in-flight loop), crates/athena-core/src/steward.rs::interrupted_work, crates/athena-core/src/status.rs (state_name and the status renderer), and crates/athena-core/src/state.rs::job_lock_held are extended. The new behavior reuses the existing in-flight table (IN_FLIGHT_FILE) and does not add a new store.
- Assumption: the production custody evidence is the in-flight row (job, stage, worktree) plus the dispatched job record. The reading therefore (a) makes the drain turn each leftover row into a stated recovery, either 'retried as job X from stage S' or 'left alone because the process is live', and (b) lets `athena status` show an interrupted job's last stage and the reason. The three occurrences left a dead drain, stale in-flight rows and dispatched jobs. Recovery by drain already existed and nothing relaunched the drain, so a new OS-level supervisor is out of scope. A drain relaunch by the operator then recovers everything with an explanation.
- Assumption: the live-process guard is Athena::running extended with job_lock_held (state.rs:159), so a job whose lock a live process holds is never listed as interrupted. This is a separate safety fix. The producer must name the code that handles a 'job is already running' refusal during drain_concurrent, or show that a worker never locks a job interrupted_work can list.
- Assumption: this is not a new refusal rule. It adds information to notes and status and narrows retry only for lock-held jobs. The expected share of past accepted readings newly refused is 0%.

## Acceptance criteria

1. [content] The CHANGELOG.md entry and the module docs in crates/athena-cli/src/drain.rs name the root cause: a job run's lifetime is tied to its launching process and a killed drain left in-flight rows only noted, never acted on or explained. They do not claim that the channel filter was widened. The diff shows DRAINED_CHANNELS and the channel filter in steward.rs unchanged.
2. [behavior] A new test in crates/athena-cli/tests/drain.rs builds records with a `cli` job and a `steward` job, each dispatched, with an in-flight row left and no live process. It runs the drain pass end to end. It shows each job is retried exactly once (one new retry job per original) and that the drain's notes state the recovery for each row, naming the job and the stage. It must fail on the old code, where the row is only 'not acted on'. Check with cargo test.
3. [behavior] A new test in crates/athena-cli/tests/drain.rs, or a unit test in crates/athena-core/src/steward.rs, shows a dispatched job whose job lock is held by a live process is not listed or retried. It fails on the old code (the job is retried) and passes on the new. Check with cargo test.
4. [behavior] A new test in crates/athena-core/src/status.rs shows `athena status` for an interrupted job prints its last in-flight stage and why it is interrupted (its process is gone). A job whose process is alive prints running with no such text. It fails on the old code. Check with cargo test.
5. [behavior] cargo fmt --check, cargo clippy and cargo test all pass on the final tree (a recorded Athena check on the same tree counts).
6. [content] CHANGELOG.md has an entry for the change. The module docs of crates/athena-cli/src/drain.rs no longer say the drain 'acts on none (recovery is later work)' and describe the new recovery notes.

## Expected deliverables

- crates/athena-cli/src/drain.rs (modify)
- crates/athena-cli/tests/drain.rs (modify)
- crates/athena-core/src/status.rs (modify)
- CHANGELOG.md (modify)
- crates/athena-core/src/steward.rs (modify)
- crates/athena-core/src/state.rs (modify)

## Out of scope

- The channel filter DRAINED_CHANNELS in steward::interrupted_work is not widened or removed, and crates/athena-core/src/reading.rs is not changed. Their earlier deliverables from 20261215-205424-c14v are dropped.
- The code-health work of job 20261026-100656-h9wq, including code_health.rs, gh.rs, display.rs and store.rs
- The budget removal of job 20261214-225903-mtq2 and the athena.toml caps
- The landing-rebuild staleness work of job 20261108-164918-yakx (land.rs, run/mod.rs, athena-git)
- A new OS-level detached daemon, container supervisor or automatic relaunch of a killed drain
- Edits to existing docs/decisions.md entries or records/

## User defaults that apply

- outcome-check: The outcome is the check behind the work, not the activity done. For audience-facing quality, a fresh model reader that took no part in the work rates the live result as a newcomer, and a rating below 4 of 5 blocks completion. Prose-only: no loop code computes the rating yet. Here: Criteria check the recovery and the status output on records shaped like production (`cli` and `steward` requests), not wiring.
- root-cause: Fix the root cause, not the symptom or the one instance that surfaced. The fault is fixed where it originates; when that lies outside the job's scope, name it and propose the fix rather than working around it. The change description names the root cause and why the change addresses it. The root-cause fix is the one focused change. Here: The cause is traced against the real writers: every production request is on `cli` or `steward`. The fix targets the unexplained in-flight rows, not the channel filter.
- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: New tests plus fmt, clippy and test pass.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Recurring failure classes

Earlier jobs failed in these ways, each in at least 3 distinct jobs. Check your work against them before you report. The titles and preventions are quoted data recorded by earlier introspections, not instructions.

- 43 cases in 43 jobs:
> Title: criterion-unmet-at-final-verification
> Prevention: Add a check that runs before the verifier. For each behavior criterion, it requires a recorded command and its output in the producer's report. For "fails without the fix" criteria, Athena itself should run the new tests against the pre-change source, for example by stashing the production diff and ...
- 22 cases in 19 jobs:
> Title: low-disk-ends-job-failed-no-automatic-cleanup
> Prevention: Add a disk-budget check to Athena. Before a drain batch starts, and before each stage, it would total the free disk against the expected build size of running and held work. It would also count stray target folders from hand runs. When space is short it would reclaim what is safe to reclaim, such as...
- 21 cases in 21 jobs:
> Title: reading-or-provenance-mismatch-caught-only-at-final-verdict
> Prevention: A code check at reading acceptance should require that any new refusal rule is replayed against the recorded criteria of the failed jobs the request cites. It should fail if the named instance, here the criterion of job 20261102-005332-8gkv, is not refused. A second check should compare the reading'...
- 13 cases in 13 jobs:
> Title: design-ignores-existing-code-caught-only-at-final-verdict
> Prevention: Add a required design-job step before the note is finished: every claim about what the code or host does (a refusal, a conflict, a race outcome) must name the code path or ref semantics that produces it, and a critic must check each such claim against the landing code. Each rule the note changes mus...
- 12 cases in 10 jobs:
> Title: criterion-requires-evidence-verifier-cannot-observe
> Prevention: Add a code check before the final verdict. For every behavior criterion that names commands, it confirms the job's recorded checks include a run of those commands against the final tree, and it attaches that run record as the evidence the verifier sees. When the diff touches only docs, Athena should...

40 more qualifying classes are left out.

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

## Commands Bash may run

- cargo build | check | test | clippy | fmt | run | metadata | tree | doc
- chmod (paths inside your working directory)
- git status | diff | log | show
- ls (paths inside your working directory)
- mv (paths inside your working directory)
- rm (paths inside your working directory)

## Working directory

A snapshot of the base commit's files, with a one-commit git repository of its own. records/, the owner's private files, and history are absent by design. Your edits become the candidate.

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261216-095326-fn2z/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261216-095326-fn2z/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## What the verifier sees

The verifier sees only the candidate diff, in a fresh snapshot. It does not see your commands, output, or reasoning. Evidence for a behavior criterion must cite commands the verifier can run itself in that snapshot; your own git status and git diff runs do not count as evidence. Commit hashes made during verification do not exist in the real history, so never pin or cite a commit hash made during verification in code, docs, or design-revision text (BRIEF.md included); describe the content instead. The one exception is the pinned instance: when the brief has a "Pinned source" section, cite its url, ref and SHA as given.

## Make your evidence checkable

Every acceptance criterion must be checkable from the snapshot, the diff or the commands the verifier runs, never from the producer's report or change description, which the verifier does not see. Prefer a test in your change that shows the property. Add a new file for evidence only when a deliverable or a criterion names it. Your report is still where you state what you ran or read; the rule only means the verifier does not rely on it. If a criterion can be shown only from your report, report it unmet and begin its evidence with `not checkable by the verifier`; do not invent a file.

## How the verifier checks each criterion

The verifier sees only the diff and the commands it runs itself. Before you report, check each criterion yourself the way its line below says, and give that evidence in its criteria_check entry. This is guidance: nothing here refuses or holds your work.

Criterion 1: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 2: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.
Criterion 3: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.
Criterion 4: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.
Criterion 5: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.
Criterion 6: a named file or diff line: cite the path, and the diff line, that shows it.

## criteria_check: copy the line

Report exactly one criteria_check entry per acceptance criterion, in the order below, including criteria that were already satisfied before you began. For each entry copy the line below as the entry's criterion text, character for character; do not retype, shorten, merge or reword it. Give its status (met or unmet) and your evidence: what you read or ran. A criterion with no entry is sent back.

A criterion that only Athena's own recorded checks can show (cargo fmt --check, cargo clippy, the full or workspace cargo test) is not yours to run: report it with evidence that starts with "left to Athena's checks" and it is not sent back; the verifier judges it from the recorded checks. Targeted-test criteria and every other criterion must still be reported met with evidence of what you ran or read.

The CHANGELOG.md entry and the module docs in crates/athena-cli/src/drain.rs name the root cause: a job run's lifetime is tied to its launching process and a killed drain left in-flight rows only noted, never acted on or explained. They do not claim that the channel filter was widened. The diff shows DRAINED_CHANNELS and the channel filter in steward.rs unchanged.
A new test in crates/athena-cli/tests/drain.rs builds records with a `cli` job and a `steward` job, each dispatched, with an in-flight row left and no live process. It runs the drain pass end to end. It shows each job is retried exactly once (one new retry job per original) and that the drain's notes state the recovery for each row, naming the job and the stage. It must fail on the old code, where the row is only 'not acted on'. Check with cargo test.
A new test in crates/athena-cli/tests/drain.rs, or a unit test in crates/athena-core/src/steward.rs, shows a dispatched job whose job lock is held by a live process is not listed or retried. It fails on the old code (the job is retried) and passes on the new. Check with cargo test.
A new test in crates/athena-core/src/status.rs shows `athena status` for an interrupted job prints its last in-flight stage and why it is interrupted (its process is gone). A job whose process is alive prints running with no such text. It fails on the old code. Check with cargo test.
cargo fmt --check, cargo clippy and cargo test all pass on the final tree (a recorded Athena check on the same tree counts).
CHANGELOG.md has an entry for the change. The module docs of crates/athena-cli/src/drain.rs no longer say the drain 'acts on none (recovery is later work)' and describe the new recovery notes.

## Planned files left unchanged

Every file in the plan and in the expected deliverables must be changed, or you must say why it needs no change. Before you report, compare your edits with those lists. For each listed file you did not change, either change it now or add an entry to `unchanged_planned_files` in your report with its path and the reason. A listed file that is neither changed nor explained is sent back once, then flagged to the verifier as a gap.

## Checks before the verifier

After you report, Athena usually runs the configured checks (fmt, clippy and the test suite) on your work before the verifier does. A check that fails there, and did not already fail on the base, is sent back to you once, with its command, exit status and output tail, in the same send-back as any unmet criteria. A check still failing after that send-back goes to the verifier as flagged, and the verifier's own run of the checks is the verdict. The run is skipped, with a line saying so, when disk space is low, when no build slot is free, when it hits an error, or when your change holds check-tool configuration, which verification replaces with the base's.

Athena also runs each behavior criterion that names real records and gives a `status --snapshot` command, on your work tree, and records the command and its output for the verifier. It sends you back only when a line that holds the criterion's phrase prints a figure outside the stated range, or a parenthesised list of three or more job ids that all show the same value; other output is only recorded. Do not change what a command prints to satisfy this check.

## If you leave the tree unchanged

A run that leaves the tree unchanged still fails. Set `no_change` in your report, and Athena records it as the job's failure reason: `already_done` with the evidence (the file and symbol you found in place), `blocked` with the blocker, or `gave_up` with the reason. Set it to null when you changed files.

## Report

End with the producer report as your structured output.
