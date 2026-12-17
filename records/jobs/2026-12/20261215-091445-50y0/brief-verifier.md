# Job 20261215-091445-50y0: verify "Design Hades, the failure and retirement role that cuts"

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

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.

## Replay of accepted readings

Athena ran the newest accepted readings through the base and the candidate reading rules: 0 of 50 are newly refused by the candidate and were accepted by the base. This is within the allowed share, so the job is not held.

## The change

Base 0e73cbba9ffb → candidate 8b34d68dffb0. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md          |   1 +
 docs/decisions.md     |  31 +++++++
 docs/design/hades.md  | 234 ++++++++++++++++++++++++++++++++++++++++++++++++++
 docs/design/hestia.md |  52 +++++------
 docs/spec.toml        |   2 +-
 5 files changed, 294 insertions(+), 26 deletions(-)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261215-091445-50y0/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261215-091445-50y0/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (not run: every changed path matches skip_when_only (docs/, *.md))
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (not run: every changed path matches skip_when_only (docs/, *.md))
- test: `cargo test --locked` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50171108699 for 8b34d68dffb045f0592e3490ba486b8da41464a1)
- ci-result: `not a check` passed (Check results for 8b34d68dffb045f0592e3490ba486b8da41464a1 come from the CI run https://github.com/doodla/athena/actions/runs/50171108699 (856s): fmt success, clippy success, test success.)
- criteria-left-to-athena-checks: `not a check` passed (the producer left these criteria to Athena's recorded checks (fmt, clippy, the full test suite); judge them yourself from the recorded check results: An outcome Sri can check: reading hades.md alone, they can say for a given stuck line (for example two failed attempts with no diagnosis) which evidence Hades reads, what its one cut is, who is told and what note is written. Check by running `cargo test`, which includes xtask/tests/spec.rs and the docs-link tests, and which passes on the final tree (Athena's recorded check counts).; cargo clippy and cargo fmt --check stay clean; a recorded run on the final tree is cited. No file under crates/, athena.toml, defaults.toml or .github/workflows changes.)

## Commands Bash may run

- cargo build | check | test | clippy | fmt | run | metadata | tree
- git status | diff | log | show
- ls (paths inside your working directory)

## Verdict

End with the verdict as your structured output: one criteria entry per acceptance criterion, in order.
