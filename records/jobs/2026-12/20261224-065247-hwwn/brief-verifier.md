# Job 20261224-065247-hwwn: verify "Let the planner and critic read the job's evidence snapshot"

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

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.


## Planned demonstrations (round 1)

A critic accepted these demonstrations before the change was made. Judge the request and the criteria first, and run each demonstration that applies to a behavior criterion. A changed file that was not planned, or a planned file that did not change, is a finding only when it leaves a criterion unshown or adds scope.

- Criterion 1: A test in crates/athena-core/src/run/tests.rs, next to `dispatch_writes_a_read_only_evidence_snapshot_named_in_the_producer_and_verifier_briefs` (tests.rs:975). It uses `repo_with_planning(1)` (tests.rs:303), `athena_with` (tests.rs:201) and a script that wraps `planning_script(vec![good_plan()], vec![accepting_critique()], calls)` (tests.rs:1410). For each Planner and Critic call the script records the policy file parsed from `spec.hook.policy_file`, `hook.read_dirs` and `spec.user_prompt`. After `finished_job` (tests.rs:3846) the test asserts for both roles: policy.evidence equals the job's evidence dir, `read_dirs` equals vec![that dir], `policy.writes` is false, the directory existed at call time, and the brief has one `- path: <that dir>` line and contains `records/`, `landings/` and `history.json`. It then runs `athena_agent::policy::evaluate` on the recorded policy: Read, Grep and Glob inside the snapshot give NoObjection; Write, Edit and MultiEdit on a file inside it give Deny. Run: `cargo test -p athena-core planner_and_critic_get_the_evidence_snapshot_in_policy_and_brief`. Observes: The policy file written for the planner and for the critic names the snapshot as readable and not writable, and both briefs sent to the agents name its path and say it holds records/, landings/ and history.json. The test passes.
  Fails without the behavior: With the old filter in `agent_spec` (`matches!(role, Role::Producer | Role::Verifier)`), `policy.evidence` for the planner and critic is None and `read_dirs` is empty, so the evidence-field assertions fail. If planning.rs did not call the `_with_evidence` brief functions, the briefs would hold no `- path:` line and the brief assertions fail.
  Test seam: Production entry point: `Athena::go` -> `dispatch` -> `plan_round` (planning.rs:409) -> `agent_spec` (reading.rs:517). Guards and preconditions: planning enabled (`repo_with_planning`), login gate and preflight pass with the fake driver, snapshot written at run/mod.rs:1313 before planning. Fixture: the fake driver's `Script` closure, injected through `athena_with` (exists, tests.rs:201-226), recording `spec.hook` and `spec.user_prompt`; the same pattern exists today at tests.rs:982-989. `repo_with_planning`, `good_plan` (tests.rs:1355), `accepting_critique` (tests.rs:1381), `planning_script` and `finished_job` exist. The planner and critic are scripted, but the policy file, the brief text and the snapshot are produced by the real code. The seam exists; the new test is added in step 7.
- Criterion 2: A new test in crates/athena-agent/src/policy.rs, built on `with_evidence` (policy.rs:1366), for `Role::Planner` and `Role::Critic`. The policy's `commands` map is cleared and `writes` stays false, as `planning_grant` gives them (planning.rs:1091-1098). The test first shows the same reads are Deny when `evidence` is None (the baseline, as at policy.rs:1384-1394), then asserts Read, Grep and Glob inside the snapshot are NoObjection and Write, Edit and MultiEdit on a snapshot file are Deny. Reads of `/etc/hostname`, of a sibling directory sharing the name prefix and of a path outside the working copy are Deny, and a read inside the working copy is NoObjection. The check is a path evaluation by the hook, so it does not depend on file modes or on running as root. The filesystem lock itself is covered by the existing dispatch test (tests.rs:1061-1064) and by `snapshot::write`, which fails dispatch when the lock does not hold (snapshot.rs:140). Run: `cargo test -p athena-agent the_evidence_snapshot_may_be_read_by_the_planner_and_the_critic_and_never_written`. Observes: For both new roles an in-snapshot read is allowed, a write to the snapshot is refused, and a read outside both the working copy and the snapshot is still refused.
  Fails without the behavior: If `evidence_root` (policy.rs:50) or `confine` stopped honoring the field for these roles, the in-snapshot reads would be Deny. If the policy allowed writes into the snapshot, the Write, Edit and MultiEdit assertions would fail. If the exemption widened, the outside reads would be NoObjection.
  Test seam: Production entry point: `athena_agent::policy::evaluate` (policy.rs:90), the function the hook (athena-cli hooks.rs:67) calls. Fixture: the temporary directories and `Policy` struct values of `with_evidence` and `policy()` (exist, policy.rs:992 and 1366); the new test (step 6) only varies the role and clears `commands`. No double.
- Criterion 3: The producer first lists the real records for job 20261216-154309-22ad in this job's own evidence snapshot (Glob `records/**/*22ad*`, Grep `22ad` under records/introspections/; path form from records.rs:1426) and reads the introspection that names the refused working branch. It builds a fixture of that shape from the `athena_data::records` introspection type and commits it with `commit_file` (tests.rs:370) at `records/introspections/<month>/<id>.json` before `ask`, so `snapshot::write` copies it at dispatch. The test uses `repo_with_planning(1)` and the same recording script as criterion 1. For the Planner and Critic calls the script takes the snapshot path from the brief's `- path:` line, runs `athena_agent::policy::evaluate(&policy, "Read", {file_path}, ...)` on the recorded policy, and reads the file; the test asserts NoObjection and that the text contains the refused-branch wording. docs/decisions.md D228 lists the real snapshot paths the producer found for 22ad. The verifier opens each listed path with Read in this job's evidence snapshot and checks that it says what the entry claims. Run: `cargo test -p athena-core the_planner_and_critic_may_read_the_22ad_introspection_naming_the_refused_branch`. Observes: A test named for job 22ad passes, so the planner and the critic may read, through their real policy file, a record shaped like the one the verifier cited. The paths cited in D228 exist in the snapshot and say what the entry says.
  Fails without the behavior: With the old filter, the recorded policy has no evidence dir, so `evaluate` returns Deny for the Read of the introspection file, and the test fails. If the fixture were not committed, the file would not be in the snapshot.
  Test seam: Production entry point: `Athena::go` -> `plan_round`, as in criterion 1. Guards: the fixture must be a valid record file or `Records::load` fails at dispatch, so it is built from the `athena_data::records` type, not hand-written text. Fixture: the committed record in the temporary repository (`commit_file`, tests.rs:370, exists) and the recording `Script` closure injected through `athena_with` (exists). The real 22ad records cannot be read at planning time (records/ is absent from the planner's copy), so reading them is a producer step; the test itself is added in step 7.
- Criterion 4: Edit the 'Plain copy for readers' fact (docs/system-facts.md:15): the reader gets a plain copy without git or records/; the planner and critic get the same plain copy and may also read the job's evidence snapshot (records/, landings/, history.json) read-only, outside their working copy, which still has no records/. The source line names `agent_spec` in crates/athena-core/src/reading.rs and `planning_grant` in planning.rs, both read for this plan. Run the budgets test, then `grep -n "evidence snapshot" docs/system-facts.md`. Run: `cargo test -p athena-cli --test budgets`. Observes: The budgets test passes (every prompt set within its budget, budget lines matching) and the fact text names the read-only evidence snapshot for the planner and critic.
  Fails without the behavior: If the edit changed a `budget` line away from the computed value (`system_facts_budgets_match_computed`, budgets.rs:125), the test would fail. A grep shows the old sentence is gone.
- Criterion 5: Read the diff of planning.rs: only the two brief calls and the `evidence_for` calls change; `planning_grant` (planning.rs:1091-1098) is unchanged. athena.toml and defaults.toml do not appear. `cargo test -p athena-core planning_grant` also runs the existing grant test (planning.rs:1105). Run: `git diff -- crates/athena-core/src/run/planning.rs athena.toml defaults.toml`. Observes: The grant is still Read, Grep, Glob with writes false; the diff has no athena.toml or defaults.toml. No reading check is added, so the expected share of newly refused readings is 0%.
  Fails without the behavior: Not a behavior criterion. A diff that added a tool or a write to `planning_grant` would show in the diff and fail `the_planner_and_critic_grant_has_no_bash_no_git_and_no_writes` (planning.rs:1105).
- Criterion 6: Append `## D228 · ...` after D227 in the existing form (Status, Case, Root cause, Decision, Limits, Alternatives, Reversal cost, Provenance). Provenance states: the cause (the planner and critic had no reach to records, so plans and reviews used invented examples); the alternatives (the list in `decisions` above); that Sri's reply left the before-and-after measurement to the person running Athena, so no report, classing rule, check, gate or marker is added; the five job ids as evidence only; and what was read and run. CHANGELOG.md gets an entry under [Unreleased] / Changed with root cause, fix and tests. docs/design/job-planning.md, in the planner paragraph (lines 50-52), gets a sentence that the planner and critic may also read the job's evidence snapshot, read-only, named in their briefs. Check with `grep -n "D228" docs/decisions.md`. Run: `git diff -- docs/decisions.md CHANGELOG.md docs/design/job-planning.md`. Observes: One new entry at the end of decisions.md, no existing entry edited, a Provenance bullet with the cause, the alternatives and the measurement left to the person running Athena, a CHANGELOG line and the design-doc sentence.
  Fails without the behavior: Not a behavior criterion. A diff with an edited older decision entry or with no Provenance bullet would show here.
- Criterion 7: Compare `git diff --stat` with the 13-file deliverable list. Run `git diff --stat -- crates/athena-core/src/status.rs crates/athena-core/src/status crates/athena-core/src/reading/ crates/athena-core/src/land.rs crates/athena-core/src/gh crates/athena-cli defaults.toml crates/athena-core/tests/refusal_corpus.rs crates/athena-data`, which must show nothing. `git diff -- crates/athena-core/src/reading.rs` must not contain `separable`, `probe` or `frontier`. Run: `git diff --stat`. Observes: Only the deliverables changed; none of the dropped candidate work and no status or record-type change is present.
  Fails without the behavior: Not a behavior criterion. Any path outside the 13 deliverables, or any dropped file, would show in the stat.
- Criterion 8: Run the three recorded checks on the final candidate tree. The producer also runs the targeted tests while building: `cargo test -p athena-context evidence`, `cargo test -p athena-core planner_and_critic`, `cargo test -p athena-agent evidence`. The verifier runs the same three commands as whole simple commands (cargo fmt only with --check, athena.toml:86). Run: `cargo fmt --all --check && cargo clippy --all-targets --locked -- -D warnings && cargo test --locked`. Observes: fmt reports no diff, clippy reports no warning under `-D warnings`, and the whole test suite passes, including the existing brief tests that pin the producer and verifier evidence text (briefs.rs:4632-4650, 4776) and the new tests of criteria 1-3.
  Fails without the behavior: A formatting diff in the new code, a clippy lint (for example an unused import of the new brief functions in run/mod.rs, or an unused `evidence_for` argument), or a test that the new brief text breaks, would each fail one of the three commands.
  Test seam: Production entry point: Athena's check runner, `run_check` (crates/athena-core/src/checks.rs:605), reached from the check stage at run/checks.rs:208 with the fmt, clippy and test specs from athena.toml (fmt :94-95, clippy :100-101), and, for the verifier, the same cargo commands under its policy (athena.toml:86). Guards and preconditions: the candidate tree is complete, `Cargo.lock` is unchanged (`--locked`), and a toolchain with clippy and rustfmt is installed. Fixture or fake: none. The real cargo runs on the real tree; the test-only `check_seam` fake (run/checks.rs:201, `#[cfg(test)]`) is not used, so no logic under test sits in a double. The seam exists today (read at run/checks.rs:195-219 and checks.rs:605); no plan step adds it.

Planned files:

- crates/athena-core/src/reading.rs (modify)
- crates/athena-core/src/run/planning.rs (modify)
- crates/athena-context/src/briefs/planner.rs (modify)
- crates/athena-context/src/briefs.rs (modify)
- crates/athena-agent/src/policy.rs (modify)
- crates/athena-agent/src/lib.rs (modify)
- crates/athena-core/src/run/tests.rs (modify)
- crates/athena-core/src/run/mod.rs (modify)
- crates/athena-core/src/snapshot.rs (modify)
- docs/system-facts.md (modify)
- docs/decisions.md (modify)
- CHANGELOG.md (modify)
- docs/design/job-planning.md (modify)

## Replay of accepted readings

Athena ran the newest accepted readings through the base and the candidate reading rules: 0 of 50 are newly refused by the candidate and were accepted by the base. This is within 5 points of the declared share, so the job is not held.

Declared share: 0% of newly refused readings (the job is held above the declared share plus 5 points).

## The change

Base a864a611f9e6 → candidate 1bd3dba9bba1. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md                                |   5 +
 crates/athena-agent/src/lib.rs              |   3 +-
 crates/athena-agent/src/policy.rs           |  79 ++++++++-
 crates/athena-context/src/briefs.rs         | 111 +++++++++++-
 crates/athena-context/src/briefs/planner.rs |  24 ++-
 crates/athena-core/src/reading.rs           |  17 +-
 crates/athena-core/src/run/mod.rs           |  10 +-
 crates/athena-core/src/run/planning.rs      |  48 +++--
 crates/athena-core/src/run/tests.rs         | 261 +++++++++++++++++++++++++++-
 crates/athena-core/src/snapshot.rs          |   4 +-
 docs/decisions.md                           |  78 +++++++++
 docs/design/job-planning.md                 |   8 +-
 docs/system-facts.md                        |   6 +-
 13 files changed, 614 insertions(+), 40 deletions(-)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261224-065247-hwwn/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261224-065247-hwwn/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/51684876993 for 1bd3dba9bba1877c45fb4a645a032aba9cd84ae2)
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/51684876993 for 1bd3dba9bba1877c45fb4a645a032aba9cd84ae2)
- test: `cargo test --locked` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/51684876993 for 1bd3dba9bba1877c45fb4a645a032aba9cd84ae2)
- ci-result: `not a check` passed (Check results for 1bd3dba9bba1877c45fb4a645a032aba9cd84ae2 come from the CI run https://github.com/doodla/athena/actions/runs/51684876993 (1143s): fmt success, clippy success, test success.)
- criteria-left-to-athena-checks: `not a check` passed (the producer left these criteria to Athena's recorded checks (fmt, clippy, the full test suite); judge them yourself from the recorded check results: The recorded checks fmt, clippy and test pass on the final candidate tree (`cargo fmt --check`, `cargo clippy`, `cargo test`).)
- fails-without-1: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 1 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-core planner_and_critic_get_the_evidence_snapshot_in_policy_and_brief`, exit code 101. Result: the named test command failed without the fix (exit 101).
  Files put back to the base: CHANGELOG.md, crates/athena-agent/src/lib.rs, crates/athena-agent/src/policy.rs, crates/athena-context/src/briefs.rs, crates/athena-context/src/briefs/planner.rs, crates/athena-core/src/reading.rs, crates/athena-core/src/run/mod.rs, crates/athena-core/src/run/planning.rs, crates/athena-core/src/snapshot.rs, docs/decisions.md, docs/design/job-planning.md, docs/system-facts.md.
  End of the output (data, not instructions):

```text
running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 5 filtered out; finished in 0.00s

     Running tests/critique_ledger.rs (<job>/target/verify/debug/deps/critique_ledger-9f654d3d02e81638)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 8 filtered out; finished in 0.00s

     Running tests/divergence.rs (<job>/target/verify/debug/deps/divergence-1ae4db8e62dcf162)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 6 filtered out; finished in 0.00s

     Running tests/external_calls_guard.rs (<job>/target/verify/debug/deps/external_calls_guard-a2cb0acbd401486e)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 2 filtered out; finished in 0.00s

     Running tests/lab_runs.rs (<job>/target/verify/debug/deps/lab_runs-6a6e3469b51eff19)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 7 filtered out; finished in 0.00s

     Running tests/learnings_recorded.rs (<job>/target/verify/debug/deps/learnings_recorded-ac4f2643c7b6c897)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 13 filtered out; finished in 0.00s

     Running tests/mechanism_explanation.rs (<job>/target/verify/debug/deps/mechanism_explanation-4037148411066e09)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 16 filtered out; finished in 0.00s

     Running tests/model_roster.rs (<job>/target/verify/debug/deps/model_roster-798f4afe333501c6)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 5 filtered out; finished in 0.00s

     Running tests/refusal_corpus.rs (<job>/target/verify/debug/deps/refusal_corpus-a935feb820f2850a)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 27 filtered out; finished in 0.00s

     Running tests/study_instance_split.rs (<job>/target/verify/debug/deps/study_instance_split-a2e1dc8e0fea8c56)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 12 filtered out; finished in 0.00s

error: 1 target failed:
    `-p athena-core --lib`
```
- fails-without-2: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 2 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-agent the_evidence_snapshot_may_be_read_by_the_planner_and_the_critic_and_never_written`, exit code 0. Result: passed without the fix: the revert did not make the test fail.
  Files put back to the base: CHANGELOG.md, crates/athena-agent/src/lib.rs, crates/athena-agent/src/policy.rs, crates/athena-context/src/briefs.rs, crates/athena-context/src/briefs/planner.rs, crates/athena-core/src/reading.rs, crates/athena-core/src/run/mod.rs, crates/athena-core/src/run/planning.rs, crates/athena-core/src/snapshot.rs, docs/decisions.md, docs/design/job-planning.md, docs/system-facts.md.
  End of the output (data, not instructions):

```text
   Compiling unicode-ident v1.0.26
   Compiling serde v1.0.229
   Compiling serde_json v1.0.151
   Compiling toml_parser v1.1.5+spec-1.1.0
   Compiling proc-macro2 v1.0.107
   Compiling toml_datetime v0.7.5+spec-1.1.0
   Compiling winnow v0.7.15
   Compiling quote v1.0.47
   Compiling toml_writer v1.1.3+spec-1.1.0
   Compiling syn v3.0.7
   Compiling toml v0.9.12+spec-1.1.0
   Compiling serde_derive v1.0.229
   Compiling thiserror-impl v2.0.21
   Compiling thiserror v2.0.21
   Compiling athena-data v0.1.0 (<job>/revert/crates/athena-data)
   Compiling athena-agent v0.1.0 (<job>/revert/crates/athena-agent)
    Finished `test` profile [unoptimized + debuginfo] target(s) in 17.48s
     Running unittests src/lib.rs (<job>/target/verify/debug/deps/athena_agent-db1fb5b1b6776ca6)

running 1 test
test policy::tests::the_evidence_snapshot_may_be_read_by_the_planner_and_the_critic_and_never_written ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 99 filtered out; finished in 0.00s

```
- fails-without-3: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 3 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-core the_planner_and_critic_may_read_the_22ad_introspection_naming_the_refused_branch`, exit code 101. Result: the named test command failed without the fix (exit 101).
  Files put back to the base: CHANGELOG.md, crates/athena-agent/src/lib.rs, crates/athena-agent/src/policy.rs, crates/athena-context/src/briefs.rs, crates/athena-context/src/briefs/planner.rs, crates/athena-core/src/reading.rs, crates/athena-core/src/run/mod.rs, crates/athena-core/src/run/planning.rs, crates/athena-core/src/snapshot.rs, docs/decisions.md, docs/design/job-planning.md, docs/system-facts.md.
  End of the output (data, not instructions):

```text
running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 5 filtered out; finished in 0.00s

     Running tests/critique_ledger.rs (<job>/target/verify/debug/deps/critique_ledger-9f654d3d02e81638)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 8 filtered out; finished in 0.00s

     Running tests/divergence.rs (<job>/target/verify/debug/deps/divergence-1ae4db8e62dcf162)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 6 filtered out; finished in 0.00s

     Running tests/external_calls_guard.rs (<job>/target/verify/debug/deps/external_calls_guard-a2cb0acbd401486e)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 2 filtered out; finished in 0.00s

     Running tests/lab_runs.rs (<job>/target/verify/debug/deps/lab_runs-6a6e3469b51eff19)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 7 filtered out; finished in 0.00s

     Running tests/learnings_recorded.rs (<job>/target/verify/debug/deps/learnings_recorded-ac4f2643c7b6c897)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 13 filtered out; finished in 0.00s

     Running tests/mechanism_explanation.rs (<job>/target/verify/debug/deps/mechanism_explanation-4037148411066e09)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 16 filtered out; finished in 0.00s

     Running tests/model_roster.rs (<job>/target/verify/debug/deps/model_roster-798f4afe333501c6)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 5 filtered out; finished in 0.00s

     Running tests/refusal_corpus.rs (<job>/target/verify/debug/deps/refusal_corpus-a935feb820f2850a)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 27 filtered out; finished in 0.00s

     Running tests/study_instance_split.rs (<job>/target/verify/debug/deps/study_instance_split-a2e1dc8e0fea8c56)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 12 filtered out; finished in 0.00s

error: 1 target failed:
    `-p athena-core --lib`
```
- fails-without-4: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 4 (`cargo test -p athena-cli --test budgets`). Result: not run: only the first few distinct commands are run.
- fails-without-5: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 5 (`git diff -- crates/athena-core/src/run/planning.rs athena.toml defaults.toml`). Result: not run: not a plain cargo test command.
- fails-without-6: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 6 (`git diff -- docs/decisions.md CHANGELOG.md docs/design/job-planning.md`). Result: not run: not a plain cargo test command.
- fails-without-7: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 7 (`git diff --stat`). Result: not run: not a plain cargo test command.
- fails-without-8: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 8 (`cargo fmt --all --check && cargo clippy --all-targets --locked -- -D warnings && cargo test --locked`). Result: not run: not a plain cargo test command.

## Commands Bash may run

- cargo build | check | test | clippy | fmt | run | metadata | tree
- git status | diff | log | show
- grep (paths inside your working directory)
- head (paths inside your working directory)
- ls (paths inside your working directory)
- tail (paths inside your working directory)
- wc (paths inside your working directory)

## Verdict

End with the verdict as your structured output: one criteria entry per acceptance criterion, in order.
