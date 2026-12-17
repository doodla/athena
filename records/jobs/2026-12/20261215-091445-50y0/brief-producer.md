# Job 20261215-091445-50y0: Design Hades, the failure and retirement role that cuts

## Request (verbatim)

> Add Hades, the role for failure and retirement. Hades keeps the bitter lesson in mind, and cuts.
> 
> It cuts:
> - checks and sensors that no role owns, that never fire, or that catch nothing the verifier and tests would not;
> - context that does not change outcomes: prompt text, standing instructions, brief sections, docs agents must read, plan length;
> - stuck work: lines awaiting diagnosis after two failed attempts, requests passed over as needing rewording, pull requests never merged. Each is ended with a reason, or handed to Sri.
> 
> Each cut leaves a short note on the owning role's record, so the owner learns which kinds of fixes do not hold. Hades never adds a check or context of its own. Governance checks (permissions, personal data) are cut only with Sri's approval. One cut per job, each with its evidence. Out of scope: rollback and restart recovery. This takes over the cleanup folded into Hestia in docs/design/hestia.md.

## Reading (accepted by the user)

Write the Hades design (docs/design/hades.md) and a new appended decision. The design covers a role that makes one evidenced cut per job (unowned or never-firing checks, context that changes no outcome, stuck work) and leaves a note on the owner's record. It moves the cleanup duty out of Hestia's design, and it changes no code in this job. Audience: Sri and the producers who will build it.

Assumptions:
- Goal and audience: the request is a role design for Sri and for the producers who build it. 'Add Hades' is read as designing and recording the role first (the designed default requires a written design before a significant build). The role's code, prompt set and budget are later jobs listed in hades.md's build plan. If Sri wants the code now, say so, and the job becomes a build job.
- Existing code: docs/design/hestia.md (sections 1, 6, 7 and 11, the error review), docs/design/scope-guard.md, docs/design/context-engineer.md, docs/decisions.md (D127, D129, D130), docs/spec.toml (Hades pantheon entry at line 320), BRIEF.md lines 606 and 1061. crates/athena-core/src/hestia.rs and scope_guard.rs hold the code these docs describe; the job does not edit them.
- Existing code reuse: hades.md must reuse the error review's cause grouping and the scope guard's per-line attempt counting for 'two failed attempts', rather than invent new counters.
- Field meaning: 'the owning role's record' is read as the owner's note stored with the role's records. hades.md must name where that note is stored (an existing record type or a new one marked as a later build job) because the repository has no per-role record today.
- Defined terms: 'job' and 'Sri' are used as the repository defines them. 'Cut' means ending or removing something with a recorded reason, never silently.
- The Hades role will not run until a later job enables it. This job adds no role, so the enabled roles are unchanged.
- Consumers: none found; no config file changes.

## Acceptance criteria

1. [content] docs/design/hades.md exists and states the three cut kinds from the request: (1) checks and sensors that no role owns, never fire, or catch nothing the verifier and tests would not; (2) context that does not change outcomes (prompt text, standing instructions, brief sections, docs agents must read, plan length); (3) stuck work (lines awaiting diagnosis after two failed attempts, requests passed over as needing rewording, pull requests never merged), each ended with a reason or handed to Sri. For each kind it names the evidence that justifies a cut and where that evidence is read from.
2. [content] hades.md states these rules: one cut per job, each with its evidence; each cut leaves a short note on the owning role's record; Hades never adds a check or context of its own; governance checks (permissions, personal data) are cut only with Sri's approval; rollback and restart recovery are out of scope. It says which of the rules are enforced by a named mechanism and which are marked prose-only.
3. [content] hades.md has an Alternatives section (at least: keep Hades folded into Hestia; Hades gating work), a build plan of jobs each sized for one producer run with a check, and a boundary section with Hestia, Artemis (scope guard) and the error review in docs/design/hestia.md section 11. Claims cite files by path, and figures are measured or labeled as estimates.
4. [content] docs/design/hestia.md no longer assigns the cleanup duty to Hestia as a folded-in role: sections 1 and 6 and alternative 3 point to hades.md, and the doc still says Hestia does not gate. A diff line in that file shows this.
5. [content] A new decision is appended at the end of docs/decisions.md with a Provenance bullet, without editing any existing entry. docs/decision-links.toml gets a link only if the new entry amends D129. CHANGELOG.md lists the job.
6. [behavior] An outcome Sri can check: reading hades.md alone, they can say for a given stuck line (for example two failed attempts with no diagnosis) which evidence Hades reads, what its one cut is, who is told and what note is written. Check by running `cargo test`, which includes xtask/tests/spec.rs and the docs-link tests, and which passes on the final tree (Athena's recorded check counts).
7. [behavior] cargo clippy and cargo fmt --check stay clean; a recorded run on the final tree is cited. No file under crates/, athena.toml, defaults.toml or .github/workflows changes.

## Expected deliverables

- docs/design/hades.md (create)
- docs/design/hestia.md (modify)
- docs/decisions.md (modify)
- CHANGELOG.md (modify)
- docs/decision-links.toml (modify)
- docs/spec.toml (modify)

## Out of scope

- Rollback and restart recovery, as the request says.
- Rust code, prompts, the role registry and athena.toml: later jobs from the build plan.
- Cutting any actual check, prompt or request: no cut is made in this job.

## User defaults that apply

- designed: Significant designs are written down with alternatives and reviewed before they are built. Here: Written design with alternatives before any build.
- mechanism: Rules that matter are enforced by mechanism, or explicitly marked prose-only. Here: hades.md marks each rule as mechanism-enforced or prose-only.
- evidence: Claims cite their sources, and numbers are measured or labeled as estimates. Here: Claims cite paths, and numbers are labeled as estimates.
- behavior-evidence: Acceptance criteria must check the requested behavior happening, not that types, files or wiring exist. A protection or denial test first shows the action succeeds without the protection, as the same user and in the same environment the real component runs as (root), then shows the action is refused. It fails, not skips or passes silently, if the environment cannot enforce the protection; a file mode that root bypasses is not proof. Worked examples are in docs/design/defaults-loop.md section 3.7. Here: A criterion checks that the doc lets Sri trace one stuck line, backed by cargo test.
- small: Prefer one focused change; size is a design choice, not a wish list. Here: One design doc and the edits that follow from it.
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
- 14 cases in 12 jobs:
> Title: landing-push-403-after-branch-rebuild-leaves-local-diverged-from-remote-the person running Athena-merges-by-hand
> Prevention: Change the landing so it does not finish with a diverged or unpushed local branch. Before it rebuilds the branch, it should fetch and merge the remote working branch, and it should keep append-only docs by union. It should then push the result and confirm that the remote head contains the landed com...
- 13 cases in 13 jobs:
> Title: design-ignores-existing-code-caught-only-at-final-verdict
> Prevention: Add a required design-job step before the note is finished: every claim about what the code or host does (a refusal, a conflict, a race outcome) must name the code path or ref semantics that produces it, and a critic must check each such claim against the landing code. Each rule the note changes mus...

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

- path: <state>/jobs/20261215-091445-50y0/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261215-091445-50y0/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## What the verifier sees

The verifier sees only the candidate diff, in a fresh snapshot. It does not see your commands, output, or reasoning. Evidence for a behavior criterion must cite commands the verifier can run itself in that snapshot; your own git status and git diff runs do not count as evidence. Commit hashes made during verification do not exist in the real history, so never pin or cite a commit hash made during verification in code, docs, or design-revision text (BRIEF.md included); describe the content instead. The one exception is the pinned instance: when the brief has a "Pinned source" section, cite its url, ref and SHA as given.

## Make your evidence checkable

Every acceptance criterion must be checkable from the snapshot, the diff or the commands the verifier runs, never from the producer's report or change description, which the verifier does not see. Prefer a test in your change that shows the property. Add a new file for evidence only when a deliverable or a criterion names it. Your report is still where you state what you ran or read; the rule only means the verifier does not rely on it. If a criterion can be shown only from your report, report it unmet and begin its evidence with `not checkable by the verifier`; do not invent a file.

## How the verifier checks each criterion

The verifier sees only the diff and the commands it runs itself. Before you report, check each criterion yourself the way its line below says, and give that evidence in its criteria_check entry. This is guidance: nothing here refuses or holds your work.

Criterion 1: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 2: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 3: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 4: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 5: a named file or diff line: cite the path, and the diff line, that shows it.
Criterion 6: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.
Criterion 7: Athena's recorded checks show it (fmt, clippy, the full test suite): begin the evidence with "left to Athena's checks"; the verifier judges it from the recorded checks.

## criteria_check: copy the line

Report exactly one criteria_check entry per acceptance criterion, in the order below, including criteria that were already satisfied before you began. For each entry copy the line below as the entry's criterion text, character for character; do not retype, shorten, merge or reword it. Give its status (met or unmet) and your evidence: what you read or ran. A criterion with no entry is sent back.

A criterion that only Athena's own recorded checks can show (cargo fmt --check, cargo clippy, the full or workspace cargo test) is not yours to run: report it with evidence that starts with "left to Athena's checks" and it is not sent back; the verifier judges it from the recorded checks. Targeted-test criteria and every other criterion must still be reported met with evidence of what you ran or read.

docs/design/hades.md exists and states the three cut kinds from the request: (1) checks and sensors that no role owns, never fire, or catch nothing the verifier and tests would not; (2) context that does not change outcomes (prompt text, standing instructions, brief sections, docs agents must read, plan length); (3) stuck work (lines awaiting diagnosis after two failed attempts, requests passed over as needing rewording, pull requests never merged), each ended with a reason or handed to Sri. For each kind it names the evidence that justifies a cut and where that evidence is read from.
hades.md states these rules: one cut per job, each with its evidence; each cut leaves a short note on the owning role's record; Hades never adds a check or context of its own; governance checks (permissions, personal data) are cut only with Sri's approval; rollback and restart recovery are out of scope. It says which of the rules are enforced by a named mechanism and which are marked prose-only.
hades.md has an Alternatives section (at least: keep Hades folded into Hestia; Hades gating work), a build plan of jobs each sized for one producer run with a check, and a boundary section with Hestia, Artemis (scope guard) and the error review in docs/design/hestia.md section 11. Claims cite files by path, and figures are measured or labeled as estimates.
docs/design/hestia.md no longer assigns the cleanup duty to Hestia as a folded-in role: sections 1 and 6 and alternative 3 point to hades.md, and the doc still says Hestia does not gate. A diff line in that file shows this.
A new decision is appended at the end of docs/decisions.md with a Provenance bullet, without editing any existing entry. docs/decision-links.toml gets a link only if the new entry amends D129. CHANGELOG.md lists the job.
An outcome Sri can check: reading hades.md alone, they can say for a given stuck line (for example two failed attempts with no diagnosis) which evidence Hades reads, what its one cut is, who is told and what note is written. Check by running `cargo test`, which includes xtask/tests/spec.rs and the docs-link tests, and which passes on the final tree (Athena's recorded check counts).
cargo clippy and cargo fmt --check stay clean; a recorded run on the final tree is cited. No file under crates/, athena.toml, defaults.toml or .github/workflows changes.

## Planned files left unchanged

Every file in the plan and in the expected deliverables must be changed, or you must say why it needs no change. Before you report, compare your edits with those lists. For each listed file you did not change, either change it now or add an entry to `unchanged_planned_files` in your report with its path and the reason. A listed file that is neither changed nor explained is sent back once, then flagged to the verifier as a gap.

## Checks before the verifier

After you report, Athena usually runs the configured checks (fmt, clippy and the test suite) on your work before the verifier does. A check that fails there, and did not already fail on the base, is sent back to you once, with its command, exit status and output tail, in the same send-back as any unmet criteria. A check still failing after that send-back goes to the verifier as flagged, and the verifier's own run of the checks is the verdict. The run is skipped, with a line saying so, when disk space is low, when no build slot is free, when it hits an error, or when your change holds check-tool configuration, which verification replaces with the base's.

Athena also runs each behavior criterion that names real records and gives a `status --snapshot` command, on your work tree, and records the command and its output for the verifier. It sends you back only when a line that holds the criterion's phrase prints a figure outside the stated range, or a parenthesised list of three or more job ids that all show the same value; other output is only recorded. Do not change what a command prints to satisfy this check.

## If you leave the tree unchanged

A run that leaves the tree unchanged still fails. Set `no_change` in your report, and Athena records it as the job's failure reason: `already_done` with the evidence (the file and symbol you found in place), `blocked` with the blocker, or `gave_up` with the reason. Set it to null when you changed files.

## Report

End with the producer report as your structured output.
