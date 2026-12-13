# Job 20261107-231406-s3sm: Keep priority on cut-off retries and allow raising it when dispatched

## Request (verbatim)

> When a container restart or another environment stop cuts off a job, put its retry back in the queue with the original item's priority. Place it ahead of any not-yet-started item with equal or lower priority. Allow a priority change on any item that is not currently running, including items marked dispatched. Acceptance: (1) a test cuts off an urgent job while older normal items are queued, and the drain and the plan both pick the retry first; (2) a test shows that raising the priority of a dispatched but cut-off item succeeds and moves it in the plan; (3) the plan output shows each item's priority and whether it is resumed work; (4) the order of items that were never cut off is unchanged.
> 
> Acceptance:
> - The change is made as described: A job cut off by a container restart comes back without its original priority, and its priority cannot be raised, so urgent work waits behind old normal items
> - No unrelated behavior changes; the existing tests pass
> - fmt, clippy and test pass
> 
> Files: records/introspections/2026-11/20261107-121702-2t2d.json

## Reading (accepted by the user)

A job cut off by a container restart is retried with its original priority and is placed ahead of not-yet-started items of equal or lower priority. `athena priority` accepts any non-running item, including dispatched ones. The plan output shows each item's priority and whether it is resumed work. The audience is the operator reading `athena plan` and the drain that dispatches in plan order.

Assumptions:
- Code survey: read crates/athena-core/src/reading.rs (`set_priority` accepts only JobState::Queued), crates/athena-core/src/steward.rs (`queued_work` and `interrupted_work`, each sorted by received_at and job id with no priority), crates/athena-core/src/plan.rs (Priority, PlanEntry, `priority_violations`, ordering by priority then ladder then age), crates/athena-core/src/store.rs (`priority()` on a job), crates/athena-cli/src/drain.rs (an interrupted job is retried through `athena retry`, which makes a new job whose request text carries no priority), crates/athena-cli/src/display.rs (plan item and status priority lines). Entry point: the drain lists queued_work and interrupted_work, then orders by plan. The record validation allow-list already accepts Priority records, and no new record file is added, so `check_record_file` and `AnyRecord` need no change.
- Cause as read: the retry is a new job with a new request text, so the original priority (a Priority record or a line in the words of the interrupted job) is not inherited. `set_priority` rejects a Dispatched job. Fix: the retry takes the retried job's effective priority, and `set_priority` accepts any job that is not running (and not closed).
- Term resumed work: a job that is a retry of a cut-off dispatched job, or a cut-off dispatched job awaiting retry. Term priority: the Priority level high/normal/low from plan.rs. Ordering rule: a retry goes ahead of not-yet-started items of equal or lower priority, and stays behind strictly higher-priority items.
- Environment: the status check reads the local records of this repository's working copy and the commit times from `git log` (read only, no network, no push). They are the real records and an independent source for the landing-time range.
- Field meaning: no existing field is reused for a new meaning. The priority record is the existing PriorityRecord (job, n, at, priority), and plan output gains a displayed resumed marker only.
- Consumers: none found for a config change; no config file is changed. athena.toml, defaults.toml and workflows are not changed.
- The plan figures module crates/athena-core/src/status/planning.rs is not expected to change; the criterion on real records guards that status figures do not move.

## Acceptance criteria

1. [behavior] A new test, run with `cargo test`, records an urgent (high) job as dispatched, cuts it off (no closing record, no running process), queues older normal items, and asserts that both the drain's work list (`athena_core::steward` / crates/athena-cli/src/drain.rs) and the plan pick the retry first. The test fails if the retry does not inherit the original priority.
2. [behavior] A new test, run with `cargo test`, raises the priority of a dispatched but cut-off item with `set_priority` and asserts it succeeds and the item moves in the plan. The same test asserts that a running item is still refused, and that a closed item is refused.
3. [behavior] A new test, run with `cargo test`, renders the plan output (crates/athena-cli/src/display.rs) and asserts each item line shows its priority and a resumed marker for resumed work only. Items that are not resumed show no such marker.
4. [behavior] A new test, run with `cargo test`, builds a queue with no cut-off items and asserts the order is identical to the order before the change (priority, then age). The existing plan.rs and drain tests also pass unchanged.
5. [behavior] Run `cargo run -p athena-cli -- status --snapshot <evidence directory>` on the real records. The landing time it prints is within the expected range taken from the commit times in `git log` (landing commit gaps in history), and is the same as before the change, since landing figures are not touched.
6. [content] The doc comments in crates/athena-core/src/reading.rs (`set_priority`) and the drain module docs in crates/athena-cli/src/drain.rs say that a cut-off retry keeps the original priority and that any non-running open item can be given a priority. The change records itself in CHANGELOG.md.
7. [behavior] cargo fmt --check, cargo clippy and cargo test pass, shown by the recorded check output on the final tree (D115).

## Expected deliverables

- crates/athena-core/src/reading.rs (modify)
- crates/athena-core/src/steward.rs (modify)
- crates/athena-core/src/plan.rs (modify)
- crates/athena-core/src/store.rs (modify)
- crates/athena-cli/src/drain.rs (modify)
- crates/athena-cli/src/display.rs (modify)
- crates/athena-cli/tests/drain.rs (modify)
- crates/athena-cli/tests/retry.rs (modify)
- CHANGELOG.md (modify)

## Out of scope

- Changing any priority levels, the ladder, or tier caps
- Changing records/ or the named introspection record file (read only as the source of the report)
- Changing athena.toml, defaults.toml or workflows
- Changing how landing time and other status figures are computed

## User defaults that apply

- outcome-check: The outcome is the check behind the work, not the activity done. For audience-facing quality, a fresh model reader that took no part in the work rates the live result as a newcomer, and a rating below 4 of 5 blocks completion. Prose-only: no loop code computes the rating yet. Here: Criteria check the order the drain and plan pick, not just that fields exist.
- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: fmt, clippy and test criteria plus new tests.
- behavior-evidence: Acceptance criteria must check the requested behavior happening, not that types, files or wiring exist. A protection or denial test first shows the action succeeds without the protection, as the same user and in the same environment the real component runs as (root), then shows the action is refused. It fails, not skips or passes silently, if the environment cannot enforce the protection; a file mode that root bypasses is not proof. Worked examples are in docs/design/defaults-loop.md section 3.7. Here: Each behavior criterion names a test run with cargo test.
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

37 more qualifying classes are left out.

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

- path: <state>/jobs/20261107-231406-s3sm/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261107-231406-s3sm/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## What the verifier sees

The verifier sees only the candidate diff, in a fresh snapshot. It does not see your commands, output, or reasoning. Evidence for a behavior criterion must cite commands the verifier can run itself in that snapshot; your own git status and git diff runs do not count as evidence. Commit hashes made during verification do not exist in the real history, so never pin or cite a commit hash made during verification in code, docs, or design-revision text (BRIEF.md included); describe the content instead. The one exception is the pinned instance: when the brief has a "Pinned source" section, cite its url, ref and SHA as given.

## Make your evidence checkable

Every acceptance criterion must be checkable from the snapshot, the diff or the commands the verifier runs, never from the producer's report or change description, which the verifier does not see. Prefer a test in your change that shows the property. Add a new file for evidence only when a deliverable or a criterion names it. Your report is still where you state what you ran or read; the rule only means the verifier does not rely on it. If a criterion can be shown only from your report, report it unmet and begin its evidence with `not checkable by the verifier`; do not invent a file.

## How the verifier checks each criterion

The verifier sees only the diff and the commands it runs itself. Before you report, check each criterion yourself the way its line below says, and give that evidence in its criteria_check entry. This is guidance: nothing here refuses or holds your work.

Criterion 1: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.
Criterion 2: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.
Criterion 3: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.
Criterion 4: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.
Criterion 5: a command that ran: cite the exact command the verifier can run in a fresh snapshot, and what it printed.
Criterion 6: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 7: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.

## criteria_check: copy the line

Report exactly one criteria_check entry per acceptance criterion, in the order below, including criteria that were already satisfied before you began. For each entry copy the line below as the entry's criterion text, character for character; do not retype, shorten, merge or reword it. Give its status (met or unmet) and your evidence: what you read or ran. A criterion with no entry is sent back.

A criterion that only Athena's own recorded checks can show (cargo fmt --check, cargo clippy, the full or workspace cargo test) is not yours to run: report it with evidence that starts with "left to Athena's checks" and it is not sent back; the verifier judges it from the recorded checks. Targeted-test criteria and every other criterion must still be reported met with evidence of what you ran or read.

A new test, run with `cargo test`, records an urgent (high) job as dispatched, cuts it off (no closing record, no running process), queues older normal items, and asserts that both the drain's work list (`athena_core::steward` / crates/athena-cli/src/drain.rs) and the plan pick the retry first. The test fails if the retry does not inherit the original priority.
A new test, run with `cargo test`, raises the priority of a dispatched but cut-off item with `set_priority` and asserts it succeeds and the item moves in the plan. The same test asserts that a running item is still refused, and that a closed item is refused.
A new test, run with `cargo test`, renders the plan output (crates/athena-cli/src/display.rs) and asserts each item line shows its priority and a resumed marker for resumed work only. Items that are not resumed show no such marker.
A new test, run with `cargo test`, builds a queue with no cut-off items and asserts the order is identical to the order before the change (priority, then age). The existing plan.rs and drain tests also pass unchanged.
Run `cargo run -p athena-cli -- status --snapshot <evidence directory>` on the real records. The landing time it prints is within the expected range taken from the commit times in `git log` (landing commit gaps in history), and is the same as before the change, since landing figures are not touched.
The doc comments in crates/athena-core/src/reading.rs (`set_priority`) and the drain module docs in crates/athena-cli/src/drain.rs say that a cut-off retry keeps the original priority and that any non-running open item can be given a priority. The change records itself in CHANGELOG.md.
cargo fmt --check, cargo clippy and cargo test pass, shown by the recorded check output on the final tree (D115).

## Planned files left unchanged

Every file in the plan and in the expected deliverables must be changed, or you must say why it needs no change. Before you report, compare your edits with those lists. For each listed file you did not change, either change it now or add an entry to `unchanged_planned_files` in your report with its path and the reason. A listed file that is neither changed nor explained is sent back once, then flagged to the verifier as a gap.

## Checks before the verifier

After you report, Athena usually runs the configured checks (fmt, clippy and the test suite) on your work before the verifier does. A check that fails there, and did not already fail on the base, is sent back to you once, with its command, exit status and output tail, in the same send-back as any unmet criteria. A check still failing after that send-back goes to the verifier as flagged, and the verifier's own run of the checks is the verdict. The run is skipped, with a line saying so, when disk space is low, when no build slot is free, when it hits an error, or when your change holds check-tool configuration, which verification replaces with the base's.

Athena also runs each behavior criterion that names real records and gives a `status --snapshot` command, on your work tree, and records the command and its output for the verifier. It sends you back only when a line that holds the criterion's phrase prints a figure outside the stated range, or a parenthesised list of three or more job ids that all show the same value; other output is only recorded. Do not change what a command prints to satisfy this check.

## If you leave the tree unchanged

A run that leaves the tree unchanged still fails. Set `no_change` in your report, and Athena records it as the job's failure reason: `already_done` with the evidence (the file and symbol you found in place), `blocked` with the blocker, or `gave_up` with the reason. Set it to null when you changed files.

## Report

End with the producer report as your structured output.
