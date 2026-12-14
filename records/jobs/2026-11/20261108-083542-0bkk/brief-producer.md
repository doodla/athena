# Job 20261108-083542-0bkk: Enforce the small default: decline or split bundled requests at reading

## Request (verbatim)

> Enforce the existing `small` default (defaults.toml) when a request is read. If a request, including a retry, asks for two or more changes that could each land on their own (for example a study plus a fix to checks already failing on main, or a ceiling change plus new recording), the reading should decline it with a reason, or propose separate ordered requests, before any planning or producer spend. Acceptance: (1) the `small` default says that separable changes, and inherited check repairs, go to separate jobs; (2) a test replays the request shapes from the cited interventions and job 20261108-031148-h23t and shows each is split or declined; (3) a test shows a single-change request is still read normally; (4) a CHANGELOG entry is added.
> 
> Acceptance:
> - The change is made as described: Requests that bundle two separate changes run as one job; the the person running Athena splits them by hand or the job fails
> - No unrelated behavior changes; the existing tests pass
> - fmt, clippy and test pass
> 
> Files: defaults.toml

## Reading (accepted by the user)

Reword the `small` default in defaults.toml so separable changes and inherited check repairs go to separate jobs, and add a reading check that declines or splits a request bundling two independently landable changes. Job 20261108-031148-h23t (a study retry that also repaired failing spec coverage) is one replayed shape; the audience is the person running Athena, who no longer splits bundles by hand.

Assumptions:
- Code survey: crates/athena-core/src/reading/checks.rs holds the check_* functions (check_prior_result_and_scope at line 33, check_governance_coverage at line 626); crates/athena-core/src/reading.rs wires them with step!(...) in build_reading and holds their unit tests; crates/athena-core/tests/refusal_corpus.rs replays past requests with Expected::Refuse(rule). No new record or data file is added under crates/, so check_record_file and AnyRecord are not touched. The property is measured directly by calling the new check on request text and reading shape.
- Existing code: crates/athena-core/src/reading/checks.rs, crates/athena-core/src/reading.rs and crates/athena-core/tests/refusal_corpus.rs are extended, not replaced; the new check follows the step! pattern of check_scope_limit and check_governance_coverage and reuses the decline path of build_reading (capability null plus decline_reason).
- The request cites interventions but does not list them. I take the request shapes to be: study plus a fix to checks already failing on main, a ceiling change plus new recording, and job 20261108-031148-h23t (a retry whose original request, job 20261108-023653-70wy, was a study, and which also needed a spec-coverage repair). The producer finds the cited interventions in the repository (refusal_corpus.rs, docs/decisions.md) and uses their request text; where it cannot find text, it builds a fixture of that shape and says so in the test comment.
- Job 20261108-031148-h23t is addressed by not redoing its work: its candidate changes (CHANGELOG.md and docs/spec.toml, the OLY-A-55..60 additions) are not kept or altered here, and its blocker, major and minor findings (missing M2 study, missing changelog entry, the OLY-A-55 wording) belong to the separate study retry and are out of scope. Its request shape is the replay case.
- Field meaning: the check keys off the existing reading outputs (deliverables, summary, capability, decline_reason) and request text. It adds no new field or config key; the change is to defaults.toml text only.
- Consumers: defaults.toml is read by the reader prompt (the defaults section) and the defaults loader in athena-core. The producer greps for consumers and notes any prompt token limit. The reader prompt has 2 tokens of headroom, so the reworded `small` statement must be about as long as the current one or the budget test must be considered; the producer keeps the text short.
- The refusal is intended to raise the refusal rate for bundled requests. Expected 5% of newly refused readings on a replay of past readings. Past bundled requests should be refused because the small default now asks that separable changes and inherited check repairs go to separate jobs.
- Heuristic: a request is bundled when it names two or more independent changes (distinct deliverable groups, or an explicit 'plus', 'and also', 'as well as' pairing a change with a repair of checks failing on main). A single change with its own test, changelog and docs stays one job. Exact heuristic details are the producer's call, documented in a code comment.

## Acceptance criteria

1. [content] defaults.toml: the `small` default's statement says that separable changes, and repairs of checks already failing on main (inherited check repairs), go to separate jobs; id, applies_to and source are unchanged, and no other default changes (git diff defaults.toml).
2. [behavior] A new test in crates/athena-core/src/reading.rs or crates/athena-core/tests/refusal_corpus.rs replays the request shapes of the cited interventions and of job 20261108-031148-h23t and asserts each is declined with a reason or split into ordered separate requests before planning. Run `cargo test -p athena-core` and name the new test in the output. The test fails if the new check is removed.
3. [behavior] A new test shows a single-change request, including one with its own test and CHANGELOG entry, is still read normally and passes the new check. Run `cargo test -p athena-core`.
4. [content] The new check is a named function in crates/athena-core/src/reading/checks.rs wired into build_reading in crates/athena-core/src/reading.rs before any planning or producer spend, and a decline records a reason naming the `small` default (Grep for the step! line and the reason text).
5. [content] CHANGELOG.md has a new entry describing the small-default enforcement at reading, naming the declined or split request shapes.
6. [content] Expected 5% of newly refused readings on a replay of past readings; the higher refusal rate is intended. Existing refusal-corpus cases that were accepted still pass, or any changed expectation is justified in the test comment.
7. [behavior] No unrelated behavior changes: existing tests pass. Recorded Athena checks fmt, clippy and test pass on the final tree (cargo fmt --check, cargo clippy, cargo test).

## Expected deliverables

- defaults.toml (modify) (a governance file: allowed because the reading lists it)
- crates/athena-core/src/reading/checks.rs (modify)
- crates/athena-core/src/reading.rs (modify)
- crates/athena-core/tests/refusal_corpus.rs (modify)
- CHANGELOG.md (modify)
- docs/spec.toml (modify)
- crates/athena-context/prompts/reader.md (modify)

## Out of scope

- Writing the studies/firstmate-long-running-sessions study (the retry of 20261108-023653-70wy)
- Keeping or reverting the OLY-A-55..60 spec additions and CHANGELOG lines from job 20261108-031148-h23t (already handled outside this job)
- Changes to athena.toml, workflows, xtask code or BRIEF.md
- Changes to the other defaults
- Rewording the OLY-A-55 statement

## User defaults that apply

- small: Prefer one focused change; size is a design choice, not a wish list. Here: One focused change: the default's wording plus one reading check and its tests.
- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: New tests for the declined and normal cases; fmt, clippy and test are required to pass.
- mechanism: Rules that matter are enforced by mechanism, or explicitly marked prose-only. Here: The rule is enforced by a reading check, not prose only.
- behavior-evidence: Acceptance criteria must check the requested behavior happening, not that types, files or wiring exist. A protection or denial test first shows the action succeeds without the protection, as the same user and in the same environment the real component runs as (root), then shows the action is refused. It fails, not skips or passes silently, if the environment cannot enforce the protection; a file mode that root bypasses is not proof. Worked examples are in docs/design/defaults-loop.md section 3.7. Here: Criteria run replay tests on request shapes rather than checking that wiring exists.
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

- path: <state>/jobs/20261108-083542-0bkk/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261108-083542-0bkk/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## What the verifier sees

The verifier sees only the candidate diff, in a fresh snapshot. It does not see your commands, output, or reasoning. Evidence for a behavior criterion must cite commands the verifier can run itself in that snapshot; your own git status and git diff runs do not count as evidence. Commit hashes made during verification do not exist in the real history, so never pin or cite a commit hash made during verification in code, docs, or design-revision text (BRIEF.md included); describe the content instead. The one exception is the pinned instance: when the brief has a "Pinned source" section, cite its url, ref and SHA as given.

## Make your evidence checkable

Every acceptance criterion must be checkable from the snapshot, the diff or the commands the verifier runs, never from the producer's report or change description, which the verifier does not see. Prefer a test in your change that shows the property. Add a new file for evidence only when a deliverable or a criterion names it. Your report is still where you state what you ran or read; the rule only means the verifier does not rely on it. If a criterion can be shown only from your report, report it unmet and begin its evidence with `not checkable by the verifier`; do not invent a file.

## How the verifier checks each criterion

The verifier sees only the diff and the commands it runs itself. Before you report, check each criterion yourself the way its line below says, and give that evidence in its criteria_check entry. This is guidance: nothing here refuses or holds your work.

Criterion 1: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 2: a command that ran: cite the exact command the verifier can run in a fresh snapshot, and what it printed.
Criterion 3: a command that ran: cite the exact command the verifier can run in a fresh snapshot, and what it printed.
Criterion 4: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 5: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 6: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 7: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.

## criteria_check: copy the line

Report exactly one criteria_check entry per acceptance criterion, in the order below, including criteria that were already satisfied before you began. For each entry copy the line below as the entry's criterion text, character for character; do not retype, shorten, merge or reword it. Give its status (met or unmet) and your evidence: what you read or ran. A criterion with no entry is sent back.

A criterion that only Athena's own recorded checks can show (cargo fmt --check, cargo clippy, the full or workspace cargo test) is not yours to run: report it with evidence that starts with "left to Athena's checks" and it is not sent back; the verifier judges it from the recorded checks. Targeted-test criteria and every other criterion must still be reported met with evidence of what you ran or read.

defaults.toml: the `small` default's statement says that separable changes, and repairs of checks already failing on main (inherited check repairs), go to separate jobs; id, applies_to and source are unchanged, and no other default changes (git diff defaults.toml).
A new test in crates/athena-core/src/reading.rs or crates/athena-core/tests/refusal_corpus.rs replays the request shapes of the cited interventions and of job 20261108-031148-h23t and asserts each is declined with a reason or split into ordered separate requests before planning. Run `cargo test -p athena-core` and name the new test in the output. The test fails if the new check is removed.
A new test shows a single-change request, including one with its own test and CHANGELOG entry, is still read normally and passes the new check. Run `cargo test -p athena-core`.
The new check is a named function in crates/athena-core/src/reading/checks.rs wired into build_reading in crates/athena-core/src/reading.rs before any planning or producer spend, and a decline records a reason naming the `small` default (Grep for the step! line and the reason text).
CHANGELOG.md has a new entry describing the small-default enforcement at reading, naming the declined or split request shapes.
Expected 5% of newly refused readings on a replay of past readings; the higher refusal rate is intended. Existing refusal-corpus cases that were accepted still pass, or any changed expectation is justified in the test comment.
No unrelated behavior changes: existing tests pass. Recorded Athena checks fmt, clippy and test pass on the final tree (cargo fmt --check, cargo clippy, cargo test).

## Planned files left unchanged

Every file in the plan and in the expected deliverables must be changed, or you must say why it needs no change. Before you report, compare your edits with those lists. For each listed file you did not change, either change it now or add an entry to `unchanged_planned_files` in your report with its path and the reason. A listed file that is neither changed nor explained is sent back once, then flagged to the verifier as a gap.

## Checks before the verifier

After you report, Athena usually runs the configured checks (fmt, clippy and the test suite) on your work before the verifier does. A check that fails there, and did not already fail on the base, is sent back to you once, with its command, exit status and output tail, in the same send-back as any unmet criteria. A check still failing after that send-back goes to the verifier as flagged, and the verifier's own run of the checks is the verdict. The run is skipped, with a line saying so, when disk space is low, when no build slot is free, when it hits an error, or when your change holds check-tool configuration, which verification replaces with the base's.

Athena also runs each behavior criterion that names real records and gives a `status --snapshot` command, on your work tree, and records the command and its output for the verifier. It sends you back only when a line that holds the criterion's phrase prints a figure outside the stated range, or a parenthesised list of three or more job ids that all show the same value; other output is only recorded. Do not change what a command prints to satisfy this check.

## If you leave the tree unchanged

A run that leaves the tree unchanged still fails. Set `no_change` in your report, and Athena records it as the job's failure reason: `already_done` with the evidence (the file and symbol you found in place), `blocked` with the blocker, or `gave_up` with the reason. Set it to null when you changed files.

## Report

End with the producer report as your structured output.
