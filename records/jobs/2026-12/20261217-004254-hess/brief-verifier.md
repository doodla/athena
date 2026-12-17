# Job 20261217-004254-hess: verify "Make a foreign pre-push hook non-fatal in xtask setup"

## Request (verbatim)

> setup.sh fails when .git/hooks/pre-push already belongs to another tool, so every drain stops after a landing that changes Athena's code ('rebuild failed'). Where it happens: the drain's rebuild (Steps::rebuild in crates/athena-cli/src/drain.rs, about line 714, which runs ./setup.sh) treats any non-zero exit as a failed build; setup.sh's hook step in xtask/src/main.rs (about line 643, the pre-push writer near line 658) exits non-zero when pre-push exists and is not Athena's. This repository's pre-push hook links to a push-guard binary that must stay. Make a foreign pre-push hook non-fatal: keep it unchanged and still give the spec gate a way to run (chain to it, install it under another name the foreign hook can call, or warn and skip); never replace it without --force. Acceptance: with a foreign pre-push hook present, setup.sh exits 0 and leaves the hook byte-for-byte unchanged; a test covers this; the drain's rebuild after a landing then succeeds here and the drain continues. Replaces 20261214-110441-f1hp, whose wording the reader could not tie to the code.

## Reading (accepted by the user)

Retries job 20261214-110441-f1hp (dropped, no candidate, nothing kept). In `install_pre_push` (xtask/src/main.rs ~662), a pre-push hook that is not Athena's is no longer an error. It stays byte-for-byte unchanged and setup warns. The spec-gate script is installed beside it as `pre-push-spec-gate`, so the foreign hook can call it. Setup then exits 0, so the drain's rebuild (`./setup.sh`) succeeds. `--force` still replaces the hook.

Assumptions:
- Code survey: read xtask/src/main.rs install_hooks (~626) and install_pre_push (~662), and its tests (~1223-1284). The only bail for pre-push is at ~670. The existing test asserts the old refusal and must change. The drain's rebuild in crates/athena-cli/src/drain.rs (~714) was not re-read; it fails only because setup.sh exits non-zero. No record or data files are added.
- Chosen option: leave the foreign hook alone, warn, and install the spec-gate script under another name in the hooks directory, so it is not lost. If the foreign hook never calls it, the gate does not run on push; the warning says so.
- Goal and audience: the drain operator, whose drains stop after a landing that changes Athena's code. The outcome is that setup.sh exits 0 and the drain continues.
- Job 20261214-110441-f1hp is addressed by this change: its single finding was only the reader's refusal of the wording, and it left no candidate files. Nothing from it is kept.
- Governance files such as athena.toml, defaults.toml and setup.sh are not changed. setup.sh only invokes xtask. Consumers: none found, since no config is added.
- Pre-commit and commit-msg foreign hooks still bail; the request concerns pre-push only.

## Acceptance criteria

1. [behavior] Test `a_foreign_pre_push_hook_is_left_alone_without_force` (xtask/src/main.rs) is rewritten. With a foreign pre-push hook, `install_pre_push` and `install_hooks` return Ok, and the hook bytes and symlink status are unchanged. A fallback script `pre-push-spec-gate` exists and is executable. Run `cargo test -p xtask`. The test fails against the old bail.
2. [behavior] A symlink foreign pre-push hook (as in this repository, a link to a push-guard binary) is still a link with the same target after `install_hooks`. A test in xtask/src/main.rs covers it; run `cargo test -p xtask`.
3. [behavior] With `--force`, a foreign pre-push hook is still replaced by the spec-gate script; a test asserts this and passes under `cargo test -p xtask`.
4. [content] The non-fatal path prints a warning that names the hook, says it was left unchanged, and names the fallback script and `--force`. Check the diff of `install_pre_push` in xtask/src/main.rs.
5. [content] The pre-commit/commit-msg bail at xtask/src/main.rs ~641 and the drain's rebuild in crates/athena-cli/src/drain.rs are unchanged. The drain's rebuild succeeds because setup exits 0. Check `git diff`.
6. [content] CHANGELOG.md has an entry for the change. The decision is recorded in a new appended docs/decisions.md entry with a Provenance bullet; no existing entry is edited.
7. [behavior] `cargo test`, `cargo clippy` and `cargo fmt --check` pass; cite Athena's recorded checks on the final tree.

## Expected deliverables

- xtask/src/main.rs (modify)
- CHANGELOG.md (modify)
- docs/decisions.md (modify)

## Out of scope

- The drain's rebuild logic in crates/athena-cli/src/drain.rs
- setup.sh, athena.toml, defaults.toml
- Replacing or editing the repository's own push-guard pre-push hook
- Foreign pre-commit and commit-msg hook handling
- Any change to the spec gate's own rules

## User defaults that apply

- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: New and changed tests under cargo test, clippy and fmt.
- mechanism: Rules that matter are enforced by mechanism, or explicitly marked prose-only. Here: A test enforces the non-fatal behavior.
- root-cause: Fix the root cause, not the symptom or the one instance that surfaced. The fault is fixed where it originates; when that lies outside the job's scope, name it and propose the fix rather than working around it. The change description names the root cause and why the change addresses it. The root-cause fix is the one focused change. Here: The fix is in setup's hook installer, not the drain.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.

## Replay of accepted readings

Athena ran the newest accepted readings through the base and the candidate reading rules: 0 of 50 are newly refused by the candidate and were accepted by the base. This is within the allowed share, so the job is not held.

## The change

Base 209e6d426b40 → candidate 7a3b0c0e478e. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md      |  1 +
 docs/decisions.md | 21 +++++++++++++++
 xtask/src/main.rs | 80 ++++++++++++++++++++++++++++++++++++++++++++++---------
 3 files changed, 90 insertions(+), 12 deletions(-)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261217-004254-hess/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261217-004254-hess/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/49997983530 for 7a3b0c0e478e3c2d8bb5ccf3b141eaa213f2e63f)
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/49997983530 for 7a3b0c0e478e3c2d8bb5ccf3b141eaa213f2e63f)
- test: `cargo test --locked` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/49997983530 for 7a3b0c0e478e3c2d8bb5ccf3b141eaa213f2e63f)
- ci-result: `not a check` passed (Check results for 7a3b0c0e478e3c2d8bb5ccf3b141eaa213f2e63f come from the CI run https://github.com/doodla/athena/actions/runs/49997983530 (828s): fmt success, clippy success, test success.)
- criteria-left-to-athena-checks: `not a check` passed (the producer left these criteria to Athena's recorded checks (fmt, clippy, the full test suite); judge them yourself from the recorded check results: `cargo test`, `cargo clippy` and `cargo fmt --check` pass; cite Athena's recorded checks on the final tree.)

## Commands Bash may run

- cargo build | check | test | clippy | fmt | run | metadata | tree
- git status | diff | log | show
- ls (paths inside your working directory)

## Verdict

End with the verdict as your structured output: one criteria entry per acceptance criterion, in order.
