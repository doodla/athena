# Job 20261218-085718-q11n: verify "Retry Hades design doc: one-cut role, D204, hestia.md cleanup"

## Request (verbatim)

> try again on 20261218-000436-q2fw

## Reading (accepted by the user)

Retry of job 20261218-000436-q2fw (rejected: red recorded cargo test on an unrelated flaky disk test, plus doc inconsistencies). Redo the docs-only change: rewrite docs/design/hades.md as the one-cut-per-job role, remove the folded cleanup and split trigger from hestia.md, append D204 amending D129. Audience: Sri and the producers who will build Hades.

Assumptions:
- Retry of job 20261218-000436-q2fw. Finding 'recorded cargo test red on disk::tests::dropping_the_build_folder_... at disk.rs:1405' is addressed by not touching athena-core; the failure is an unrelated flaky test on a docs job, and the retry must run the full check set and cite the recorded results (D43/D115). Finding 'hestia.md build plan still has Hestia deleting and the split trigger' is fixed by editing hestia.md jobs 6 and 10 and the allow-list rule. Finding 'hades.md H5 and alternative 1 claim things hestia.md and hades.md do not state' is fixed by making both documents agree. Finding 'wrong cited path' is fixed by citing crates/athena-core/src/reading/checks.rs for check_reading_acceptance (Grep: line 493). Finding 'Hades closes Sri's request lines without approval' is fixed by making stuck-work closes of requests a proposal to Sri, consistent with hestia.md row 1.
- Prior candidate's seven changed files are all kept as deliverables: CHANGELOG.md, crates/athena-cli/src/decisions.rs, docs/decision-links.toml, docs/decisions.md, docs/design/hades.md, docs/design/hestia.md, docs/spec.toml. The prior work is redone from the base, since the retry starts from base.
- Existing code: docs/design/hestia.md, docs/design/hades.md, docs/decisions.md, docs/decision-links.toml, docs/spec.toml and crates/athena-cli/src/decisions.rs, which hold the cleanup split, decision log, link checks and the test that counts links; the design reuses and extends them.
- Code survey: crates/athena-cli/src/decisions.rs is the only code touched, a test updated for D204's new links; crates/athena-core/src/reading/checks.rs is read only as a cited source and is not edited.
- Environment: none beyond the repository; the job does not touch CI, push or records. The recorded CI check runs on the candidate commit; the disk test failure from the earlier run is pre-existing flakiness, not caused by this change.
- Term ladder: not used; 'cut kinds' means the three kinds of thing Hades cuts: checks and sensors, context, stuck work.
- Prior introspection's prevention (baseline reruns) is a separate Athena code change and is out of scope here; this retry does not propose it as new.
- Hades docs only: no Rust behavior, prompts or config change, so prompt token headroom is not affected.

## Acceptance criteria

1. [content] docs/design/hades.md has an Existing code section that reuses or extends docs/design/hestia.md, docs/decisions.md and crates/athena-cli/src/decisions.rs, names the gate and record sources it reads, and every cited path exists (Grep each path; check_reading_acceptance is cited at crates/athena-core/src/reading/checks.rs).
2. [content] hades.md states the three cut kinds (unowned, never-firing or redundant checks and sensors; context that changes no outcome; stuck work: two failed attempts awaiting diagnosis, requests passed over as needing rewording, never-merged PRs), each with evidence and source file or record; 'never fires' cites a full gate list and overruled gates are kept apart from redundant ones.
3. [content] hades.md states the rules: one cut per job with evidence; a short note on the owning role's record; never adds a check or context; governance checks (permissions, personal data) cut only with Sri's approval; rollback and restart recovery out of scope. Each rule is marked enforced by a named mechanism or prose-only. Closing a request is a proposal to Sri, not a Hades action.
4. [content] hades.md has Alternatives (keep folded into Hestia; Hades gating work), a build plan of one-producer-sized jobs each with a check, a boundary section with Hestia, Artemis and hestia.md section 11, and says who owns cache and worktree deletion.
5. [content] hades.md works through a stuck line with two failed attempts and no diagnosis: the evidence read, the one cut, who is told and the note written.
6. [content] docs/design/hestia.md no longer folds Hades's cleanup into Hestia in its header, section 1, section 6, alternative 3, build plan jobs 6 and 10 and the allow-list rule; it has no split trigger or deletion left; every hades.md section it points to exists; it still says Hestia does not gate. hades.md and hestia.md agree (Grep 'split trigger', 'job 6' in both).
7. [content] D204 is appended at the end of docs/decisions.md with a Provenance bullet saying 'Amends D129' (and D203 where it conflicts); git diff shows only added lines in docs/decisions.md; docs/decision-links.toml gains [[link]] older=D129 newer=D204 status=amended (and D203 if amended); CHANGELOG.md lists the job; docs/spec.toml OLY-2-13 is updated to match.
8. [behavior] Athena's recorded `cargo test --locked`, `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` pass on the final tree (D115); the decisions.rs test accounting for D204's links passes. git diff shows no change to athena.toml, defaults.toml, .github/workflows, or crates/ other than a needed test fix in crates/athena-cli/src/decisions.rs. If the disk test fails on the candidate, the same test is shown to fail on base (pre-existing).

## Expected deliverables

- docs/design/hades.md (modify)
- docs/design/hestia.md (modify)
- docs/decisions.md (modify)
- CHANGELOG.md (modify)
- docs/decision-links.toml (modify)
- docs/spec.toml (modify)
- crates/athena-cli/src/decisions.rs (modify)

## Out of scope

- Rollback and restart recovery, as the request says.
- Rust code other than a needed test fix in crates/athena-cli/src/decisions.rs; prompts, the role registry, athena.toml, defaults.toml and .github/workflows: later jobs from the build plan.
- Making any actual cut of a check, prompt or request: no cut is made in this job.
- Editing any existing entry of docs/decisions.md or anything under records/.
- Fixing or diagnosing disk::tests::dropping_the_build_folder_... in crates/athena-core/src/disk.rs, and building the baseline-check mechanism: separate jobs.

## User defaults that apply

- outcome-check: The outcome is the check behind the work, not the activity done. For audience-facing quality, a fresh model reader that took no part in the work rates the live result as a newcomer, and a rating below 4 of 5 blocks completion. Prose-only: no loop code computes the rating yet. Here: Final criterion requires recorded test, clippy and fmt results on the final tree.
- strangers: Code, commits, docs, and records are written for an outside reader. Here: Docs written for an outside reader, with cited paths that exist.
- evidence: Claims cite their sources, and numbers are measured or labeled as estimates. Here: Claims in hades.md cite source files and records.
- small: Prefer one focused change; size is a design choice, not a wish list. Here: One docs-focused change; no code beyond a test fix.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.

## Replay of accepted readings

Athena ran the newest accepted readings through the base and the candidate reading rules: 0 of 50 are newly refused by the candidate and were accepted by the base. This is within the allowed share, so the job is not held.

## The change

Base 0941eb2ef624 → candidate b7238e2af36a. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md             |   1 +
 docs/decision-links.toml |  12 ++
 docs/decisions.md        |  34 +++++
 docs/design/hades.md     | 386 +++++++++++++++++++++++++++++------------------
 docs/design/hestia.md    |  74 +++++----
 docs/spec.toml           |   2 +-
 6 files changed, 324 insertions(+), 185 deletions(-)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261218-085718-q11n/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261218-085718-q11n/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (not run: every changed path matches skip_when_only (docs/, *.md))
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (not run: every changed path matches skip_when_only (docs/, *.md))
- test: `cargo test --locked` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50267230184 for b7238e2af36a7eab81157141aae32dd006fdaf23)
- ci-result: `not a check` passed (Check results for b7238e2af36a7eab81157141aae32dd006fdaf23 come from the CI run https://github.com/doodla/athena/actions/runs/50267230184 (893s): fmt success, clippy success, test success.)
- criteria-left-to-athena-checks: `not a check` passed (the producer left these criteria to Athena's recorded checks (fmt, clippy, the full test suite); judge them yourself from the recorded check results: Athena's recorded `cargo test --locked`, `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` pass on the final tree (D115); the decisions.rs test accounting for D204's links passes. git diff shows no change to athena.toml, defaults.toml, .github/workflows, or crates/ other than a needed test fix in crates/athena-cli/src/decisions.rs. If the disk test fails on the candidate, the same test is shown to fail on base (pre-existing).)

## Commands Bash may run

- cargo build | check | test | clippy | fmt | run | metadata | tree
- git status | diff | log | show
- ls (paths inside your working directory)

## Verdict

End with the verdict as your structured output: one criteria entry per acceptance criterion, in order.
