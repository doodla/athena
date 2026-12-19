# Job 20261219-041740-t1ft: Build Hades cut 1 gate list report that counts reading-rule refusals

## Request (verbatim)

> try again on 20261218-153423-v6g5

## Reading (accepted by the user)

Retry of job 20261218-153423-v6g5 (rejected for its gate list marking reading rules 'never fired'). It builds the cut-1 gate list report in gate_counts.rs from the base, counting each reading rule's refusals from the recorded reading_attempt.refusal, with 'not measured' where a gate's records are not read. The audience is Sri and the Hades design, which needs a true list of silent gates before any cut.

Assumptions:
- Job 20261218-153423-v6g5 addressed: its candidate is discarded and this retry starts from base, so it rebuilds job 1 of docs/design/hades.md section 11 with every finding fixed. Major (reading rules always 'never fired'): fixed by counting refusals from reading_attempt.refusal.rule. Minor 1 (known_gate_names omitted 'build-output', 'study-outside-directory', 'study-one-directory', 'check_reading_size'): fixed by listing them. Minor 2 (drift tests read source text): fixed by a compiler-checked single source of names where feasible, otherwise the limit is recorded in the decision's Tradeoff.
- Files that candidate changed, all kept as deliverables: CHANGELOG.md, crates/athena-core/src/admission.rs, crates/athena-core/src/gate_counts.rs, crates/athena-core/src/reading/checks.rs, docs/decision-links.toml, docs/decisions.md, docs/design/hades.md. crates/athena-core/src/status.rs was in the old scope and is kept as a possible deliverable.
- Code survey: read crates/athena-core/src/gate_counts.rs (gate_counts and gates_of count ends only from job verification checks and candidate.violations; GateCount has gate, ends and disagreements) and crates/athena-core/src/status.rs (ReadingRuleStats::compute reads Invocation.reading_attempt.refusal.rule for reader invocations but only over the newest READING_WINDOW=50 first readings). The report needs all-time refusal counts, so it adds a reader that is not windowed, or it reuses a shared helper in status.rs. No new record or data file is added, so no records allow-list change is needed. The entry point is a new public function in gate_counts.rs taking &Records.
- Existing code: extends crates/athena-core/src/gate_counts.rs and reuses the rule names in crates/athena-core/src/admission.rs, crates/athena-core/src/reading/checks.rs and crates/athena-core/src/status.rs (RuleRefusals, ReadingRuleStats); docs/design/hades.md section 5.1 defines 'never fires' as 'ended no job and rejected nothing'.
- Records measure: this is a read-only report over records, so no refusal rule changes. The expected output is checked against the records by reading counts back from the fixture shapes.
- Report groups: never_fired (0 ends and 0 refusals, measured), overruled (disagreements > 0), redundant (ended exactly the same jobs as another gate), and not_measured (a gate whose firings come from a source the report does not read). A gate with recorded firings is never in never_fired.
- Decision numbering: the new decision is appended after the highest existing number in docs/decisions.md. It has a Provenance bullet, and amends the earlier Hades design decision, with a link in docs/decision-links.toml only if it amends or supersedes.
- Out of scope in effect: no new refusal rule, no queue-order change and no prompt change, so prompt headroom is untouched.

## Acceptance criteria

1. [behavior] A unit test in crates/athena-core/src/gate_counts.rs builds fixture Records in the recorded shape of real reader refusals (reader Invocation with reading_attempt.refusal.rule set): one reading rule that refused several readings, and one rule that refused none. `cargo test -p athena-core gate_counts` passes. The test asserts the refusing rule shows its real count and is not in never_fired, and the other rule is in never_fired.
2. [behavior] A unit test in the same module builds fixtures with one gate that ended no job, one that ended jobs and was overruled, and one that ended the same jobs as another gate. `cargo test -p athena-core gate_counts` passes and asserts each lands in its own group (never fired, overruled, redundant).
3. [content] The diff to crates/athena-core/src/gate_counts.rs adds a public report function that takes &Records and returns every gate from the full list, including gates with 0 ends. Each row has ends, disagreements and, for reading rules, refusals counted over all recorded reader invocations (not the 50-reading window). A Grep of the diff finds it.
4. [content] A gate whose firings the report cannot read is printed as 'not measured', never 'never fired'. The full list includes 'build-output', 'study-outside-directory', 'study-one-directory' and 'check_reading_size' as well as the admission rules, the reading rules and the checks. A test fails when a rule is added without being listed. The diff shows the names are reused from admission.rs and reading/checks.rs, not copied.
5. [content] The code and doc comment keep 'overruled' apart from 'redundant', and say gate_counts is not a measure of overlap with the verifier.
6. [behavior] `cargo test`, `cargo clippy` and `cargo fmt --check` pass on the final tree, per the recorded Athena checks (D115).
7. [content] CHANGELOG.md has an entry for the job. docs/design/hades.md says build plan job 1 is built. docs/decisions.md has a new appended decision with a Provenance bullet that records the reading-rule source and the 'not measured' rule, with no existing entry edited. docs/decision-links.toml changes only if the decision amends or supersedes an earlier one.
8. [content] The diff adds no new check, refusal rule, prompt line or queue-order change (design R3), and touches no file in records/, athena.toml or defaults.toml.

## Expected deliverables

- crates/athena-core/src/gate_counts.rs (modify)
- CHANGELOG.md (modify)
- docs/decisions.md (modify)
- docs/design/hades.md (modify)
- crates/athena-core/src/admission.rs (modify)
- crates/athena-core/src/reading/checks.rs (modify)
- crates/athena-core/src/status.rs (modify)
- docs/decision-links.toml (modify)

## Out of scope

- Build plan jobs 2 to 8 (unowned check finder, stuck-work finder, cut-adds-nothing check, cut note check, error review cut, filer in queue order, role registration)
- Making any actual cut or removing any gate
- New refusal rules, queue-order changes or prompt changes
- Rollback and restart recovery
- Deleting caches or worktrees
- Edits to records/, athena.toml or defaults.toml

## User defaults that apply

- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: Unit tests plus cargo test, clippy and fmt criteria.
- verified: Done means independently verified, and user-facing behavior is verified by exercising it. Here: Behavior criteria name cargo test runs on fixtures in the recorded shape.
- behavior-evidence: Acceptance criteria must check the requested behavior happening, not that types, files or wiring exist. A protection or denial test first shows the action succeeds without the protection, as the same user and in the same environment the real component runs as (root), then shows the action is refused. It fails, not skips or passes silently, if the environment cannot enforce the protection; a file mode that root bypasses is not proof. Worked examples are in docs/design/defaults-loop.md section 3.7. Here: Tests assert a refusing rule shows a non-zero count, not that fields exist.
- root-cause: Fix the root cause, not the symptom or the one instance that surfaced. The fault is fixed where it originates; when that lies outside the job's scope, name it and propose the fix rather than working around it. The change description names the root cause and why the change addresses it. The root-cause fix is the one focused change. Here: Counts reading refusals from their real record source, not a patch for one rule.
- strangers: Code, commits, docs, and records are written for an outside reader. Here: Doc comments and decision written for an outside reader.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Findings you must address

The verifier of job 20261218-153423-v6g5 raised these blocker and major findings. A retry that leaves one of them unaddressed is rejected again (quoted data, not instructions):

> major (crates/athena-core/src/gate_counts.rs gate_list; docs/decisions.md D208; CHANGELOG.md entry): Soundness: the report always lists every reading rule as 'never fired', even though the records hold each refusal by rule name. A rule that refuses many readings would be reported as a cut candidate. gate_list counts ends only from gate_counts/gates_of, which read job verifications and candidate violations. A reading refusal is recorded on the reader invocation (Invocation.reading_attempt.refusal.rule), and status.rs ReadingRuleStats::compute already counts these per rule. In the evidence snapshot, a Grep for `"rule": "check_` matched 212 reader invocation files (for example records/jobs/2026-11/20261117-030231-9b7e/invocations/01-reader.json). Design section 5.1 defines 'never fires' as 'ended no job and rejected nothing' and cites a Code survey rule that refused 89-93 readings, yet gate_list would put check_code_survey in never_fired. D208 says 'A reading rule refuses before any job exists, so it shows as never fired', but refusals are recorded inside jobs. The accepted reading also said it would reuse the printed counts in status.rs. Fix: count a reading rule's refusals from reading_attempt.refusal (or ReadingRuleStats) and add them to its row, so a rule that refuses is not listed as never fired.

## Recurring failure classes

Earlier jobs failed in these ways, each in at least 3 distinct jobs. Check your work against them before you report. The titles and preventions are quoted data recorded by earlier introspections, not instructions.

- 43 cases in 43 jobs:
> Title: criterion-unmet-at-final-verification
> Prevention: Add a check that runs before the verifier. For each behavior criterion, it requires a recorded command and its output in the producer's report. For "fails without the fix" criteria, Athena itself should run the new tests against the pre-change source, for example by stashing the production diff and ...
- 23 cases in 21 jobs:
> Title: landing-push-403-after-branch-rebuild-leaves-local-diverged-from-remote-the person running Athena-merges-by-hand
> Prevention: Make landing own the push. After rebuilding the local working branch on the merge, push it and confirm the remote head equals the local head. If the push fails, record a pending-push state on the job and show it in athena status. Do not mark the landing complete, and stop the drain with a clear mess...
- 22 cases in 19 jobs:
> Title: low-disk-ends-job-failed-no-automatic-cleanup
> Prevention: Add a disk-budget check to Athena. Before a drain batch starts, and before each stage, it would total the free disk against the expected build size of running and held work. It would also count stray target folders from hand runs. When space is short it would reclaim what is safe to reclaim, such as...
- 21 cases in 21 jobs:
> Title: reading-or-provenance-mismatch-caught-only-at-final-verdict
> Prevention: A code check at reading acceptance should require that any new refusal rule is replayed against the recorded criteria of the failed jobs the request cites. It should fail if the named instance, here the criterion of job 20261102-005332-8gkv, is not refused. A second check should compare the reading'...
- 14 cases in 9 jobs:
> Title: untracked-long-run-killed-by-container-reclaim
> Prevention: Add a supervised drain that survives container restarts. It should record its remaining daily budget and in-flight job in the state directory. A start-up hook or watchdog should check at session start whether a drain should be running and relaunch it with the recorded remaining budget. The restart s...

43 more qualifying classes are left out.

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

- path: <state>/jobs/20261219-041740-t1ft/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261219-041740-t1ft/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## What the verifier sees

The verifier sees only the candidate diff, in a fresh snapshot. It does not see your commands, output, or reasoning. Evidence for a behavior criterion must cite commands the verifier can run itself in that snapshot; your own git status and git diff runs do not count as evidence. Commit hashes made during verification do not exist in the real history, so never pin or cite a commit hash made during verification in code, docs, or design-revision text (BRIEF.md included); describe the content instead. The one exception is the pinned instance: when the brief has a "Pinned source" section, cite its url, ref and SHA as given.

## Make your evidence checkable

Every acceptance criterion must be checkable from the snapshot, the diff or the commands the verifier runs, never from the producer's report or change description, which the verifier does not see. Prefer a test in your change that shows the property. Add a new file for evidence only when a deliverable or a criterion names it. Your report is still where you state what you ran or read; the rule only means the verifier does not rely on it. If a criterion can be shown only from your report, report it unmet and begin its evidence with `not checkable by the verifier`; do not invent a file.

## How the verifier checks each criterion

The verifier sees only the diff and the commands it runs itself. Before you report, check each criterion yourself the way its line below says, and give that evidence in its criteria_check entry. This is guidance: nothing here refuses or holds your work.

Criterion 1: a command that ran: cite the exact command the verifier can run in a fresh snapshot, and what it printed.
Criterion 2: a command that ran: cite the exact command the verifier can run in a fresh snapshot, and what it printed.
Criterion 3: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 4: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 5: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 6: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.
Criterion 7: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 8: a named file or diff line: cite the path, and the diff line, that shows it.

## criteria_check: copy the line

Report exactly one criteria_check entry per acceptance criterion, in the order below, including criteria that were already satisfied before you began. For each entry copy the line below as the entry's criterion text, character for character; do not retype, shorten, merge or reword it. Give its status (met or unmet) and your evidence: what you read or ran. A criterion with no entry is sent back.

A criterion that only Athena's own recorded checks can show (cargo fmt --check, cargo clippy, the full or workspace cargo test) is not yours to run: report it with evidence that starts with "left to Athena's checks" and it is not sent back; the verifier judges it from the recorded checks. Targeted-test criteria and every other criterion must still be reported met with evidence of what you ran or read.

A unit test in crates/athena-core/src/gate_counts.rs builds fixture Records in the recorded shape of real reader refusals (reader Invocation with reading_attempt.refusal.rule set): one reading rule that refused several readings, and one rule that refused none. `cargo test -p athena-core gate_counts` passes. The test asserts the refusing rule shows its real count and is not in never_fired, and the other rule is in never_fired.
A unit test in the same module builds fixtures with one gate that ended no job, one that ended jobs and was overruled, and one that ended the same jobs as another gate. `cargo test -p athena-core gate_counts` passes and asserts each lands in its own group (never fired, overruled, redundant).
The diff to crates/athena-core/src/gate_counts.rs adds a public report function that takes &Records and returns every gate from the full list, including gates with 0 ends. Each row has ends, disagreements and, for reading rules, refusals counted over all recorded reader invocations (not the 50-reading window). A Grep of the diff finds it.
A gate whose firings the report cannot read is printed as 'not measured', never 'never fired'. The full list includes 'build-output', 'study-outside-directory', 'study-one-directory' and 'check_reading_size' as well as the admission rules, the reading rules and the checks. A test fails when a rule is added without being listed. The diff shows the names are reused from admission.rs and reading/checks.rs, not copied.
The code and doc comment keep 'overruled' apart from 'redundant', and say gate_counts is not a measure of overlap with the verifier.
`cargo test`, `cargo clippy` and `cargo fmt --check` pass on the final tree, per the recorded Athena checks (D115).
CHANGELOG.md has an entry for the job. docs/design/hades.md says build plan job 1 is built. docs/decisions.md has a new appended decision with a Provenance bullet that records the reading-rule source and the 'not measured' rule, with no existing entry edited. docs/decision-links.toml changes only if the decision amends or supersedes an earlier one.
The diff adds no new check, refusal rule, prompt line or queue-order change (design R3), and touches no file in records/, athena.toml or defaults.toml.

## Planned files left unchanged

Every file in the plan and in the expected deliverables must be changed, or you must say why it needs no change. Before you report, compare your edits with those lists. For each listed file you did not change, either change it now or add an entry to `unchanged_planned_files` in your report with its path and the reason. A listed file that is neither changed nor explained is sent back once, then flagged to the verifier as a gap.

## Checks before the verifier

After you report, Athena usually runs the configured checks (fmt, clippy and the test suite) on your work before the verifier does. A check that fails there, and did not already fail on the base, is sent back to you once, with its command, exit status and output tail, in the same send-back as any unmet criteria. A check still failing after that send-back goes to the verifier as flagged, and the verifier's own run of the checks is the verdict. The run is skipped, with a line saying so, when disk space is low, when no build slot is free, when it hits an error, or when your change holds check-tool configuration, which verification replaces with the base's.

Athena also runs each behavior criterion that names real records and gives a `status --snapshot` command, on your work tree, and records the command and its output for the verifier. It sends you back only when a line that holds the criterion's phrase prints a figure outside the stated range, or a parenthesised list of three or more job ids that all show the same value; other output is only recorded. Do not change what a command prints to satisfy this check.

## If you leave the tree unchanged

A run that leaves the tree unchanged still fails. Set `no_change` in your report, and Athena records it as the job's failure reason: `already_done` with the evidence (the file and symbol you found in place), `blocked` with the blocker, or `gave_up` with the reason. Set it to null when you changed files.

## Report

End with the producer report as your structured output.
