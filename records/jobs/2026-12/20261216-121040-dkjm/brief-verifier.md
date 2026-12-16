# Job 20261216-121040-dkjm: verify "Show the enclosing function of each caller in the planner's callers list"

## Request (verbatim)

> Priority: normal
> 
> Fix the root cause of a repeated failure: The planner designs from the reading and from the code paths it first finds. It does not enumerate e
> 
> The same cause has produced failures in more than one job. Find the cause where it originates and fix it there, so the whole class is prevented; do not work around one instance.
> 
> First ask what information the failing stage lacked, and change the code so that information is given to it: in its brief, in the system facts it is shown, or in the inputs its reader receives. Prefer this over any rule that refuses work.
> 
> A refusal rule is allowed only when giving the stage that information cannot prevent the failure. A request that adds one must state the expected share of past accepted readings the rule would refuse.
> 
> Failure class: plan-leaves-code-answerable-questions-open-and-skips-adjacent-existing-path-fails-planning-rounds (20261031-030110-hnnx)
> Cause: The planner designs from the reading and from the code paths it first finds. It does not enumerate every existing caller and mode that reaches the function it changes, such as the `[parallel] max_concurrency` path into landing. It also may ...
> Seen 9 time(s) in 9 jobs. The introspections that record it:
> Introspection 20261031-030054-6wkt (job 20261030-013555-f5qm); prevention it proposed: Add a plan-structure check that runs before each critic round. (a) A plan may not list an open question that is marked answerable by reading code. The planner must settle it by reading the code and cite the file and line. (b) Any plan that ...
> Introspection 20261031-031632-fdjf (job 20261031-030119-tw3v); prevention it proposed: Add a required step before the critic in planning for any change to a core flow such as landing. The planner must list every state the change touches, including records and job state read from the landing branch, and every existing caller a...
> Introspection 20261103-092900-v31e (job 20261103-075205-wbtm); prevention it proposed: Add a planning rule, enforced by code, that every open question and every 'rejected alternative' resting on a guess is checked against the snapshot before the critic's first round. Questions about a value or rule that existing code or recor...
> Introspection 20261103-135735-32k5 (job 20261103-135304-bwqp); prevention it proposed: Add a planning step that checks the reading's state claims before the plan is built. Every claim about what a job's state does next (stays queued, is retried, is picked up) must name the function that consumes that state, and the plan must ...
> Introspection 20261103-163901-xve1 (job 20261103-162416-m9th); prevention it proposed: Make the planning stage, for any plan that classifies errors or states into categories, enumerate the real producers of each class from the code (every bail!/Err site feeding the arm) and list them in the plan with their classification. Hav...
> Introspection 20261106-002309-v2xt (job 20261105-180330-tb41); prevention it proposed: When a plan adds a wrapper, rule or parser for commands that an existing rule already accepts in several forms, the planner should have to do four things in the plan. First, list the real accepted forms from the existing code: global flags ...
> Introspection 20261107-045737-r0sh (job 20261107-031917-r96w); prevention it proposed: Give planning a code-answerable check before the critic rounds. For a change to a core flow, the planner must list each claim about existing behavior (what counts as an outcome, which records the gate reconciles, which states the scope guar...
> Introspection 20261107-220018-3qj3 (job 20261107-212343-z26k); prevention it proposed: Add a repair step to planning for code-answerable findings. When the last round still has only findings that name a specific file and function, run one extra bounded round in which the planner must settle each finding by reading that code. ...
> Introspection 20261116-003943-6ch3 (job 20261115-202532-6mng); prevention it proposed: Add a planning rule, checked by the critic and by code where possible, that a plan changing a core flow must give a table of every exit of each new or changed stage (success, fail, error, hold, interrupt). For each exit it must state which ...
> 
> Acceptance:
> - The root cause is named in the change description and fixed where it originates, not at one instance
> - A test fails without the change and passes with it, for the cause and not only for one job
> - fmt, clippy and test pass
> 
> Files: crates/

## Reading (accepted by the user)

The planner's brief already lists call sites by file and line for functions in the deliverables (planner.rs, planning.rs), but a site gives no enclosing function, so a mode path like `[parallel] max_concurrency` -> `drain_concurrent` -> landing is not visible. I read the root cause as that missing information. The fix is to compute each call site's enclosing function and show it, with no refusal rule. Jobs 20261030-013555-f5qm, 20261031-030119-tw3v and 20261103-075205-wbtm are the evidence, not work to redo.

Assumptions:
- Goal and audience: the planner agent (and the critic, who reads its plan) should see every existing path into a changed function without having to find it by Grep; the judge is the planner brief output.
- Code survey: I read crates/athena-context/src/briefs/planner.rs (CallSite, FunctionCallers, CallerList, DeliverableFact, planner_brief, callers_section, OPEN_QUESTION_RULE, CODE_CLAIMS_RULE, EXITS_RULE), crates/athena-core/src/run/planning.rs (SourceScan, scan_source, Athena::deliverable_facts, callers_of) and the briefs.rs tests with_callers and callers tests. Entry point: Athena::deliverable_facts builds the facts and planner_brief renders them. No record or data file is added, so check_record_file and AnyRecord are not involved. The property is measured directly by parsing a fixture snapshot and rendering the brief.
- Existing code: this change extends crates/athena-core/src/run/planning.rs (the call scan and callers_of), crates/athena-context/src/briefs/planner.rs (CallSite and callers_section) and the test in crates/athena-core/src/run/tests.rs near line 1598, which checks that the real planner call carries the callers. It does not add a new mechanism.
- Prior fixes kept as landed: the callers list, CODE_CLAIMS_RULE and EXITS_RULE already answer the first-level cause for later jobs. What is still missing is the enclosing function of each call site, which names the mode path (for example drain_concurrent reached from main.rs for max_concurrency).
- Prior jobs 20261030-013555-f5qm, 20261031-030119-tw3v and 20261103-075205-wbtm: none has a candidate or changed files, so no work is kept or dropped. Their findings are about their own plans (drain.rs and landing.rs queue design, xtask decision briefs). They no longer apply as requests, and this job does not redo them.
- Environment: none. Only the repository checkout is read and changed; there is no CI, push or records-branch access.
- Field meaning: CallSite gains one new field, `in_function: Option<String>`, with no reused field. The source is the enclosing fn name from the syn visitor.
- No refusal rule is added. Nothing refuses more readings; the share of newly refused readings is expected to be 0%.
- Term: 'mode' means a config-driven or CLI-driven path that reaches a function, such as `[parallel] max_concurrency`; it is not a code construct.

## Acceptance criteria

1. [behavior] Root cause named and fixed where it originates: Athena::deliverable_facts in crates/athena-core/src/run/planning.rs records, for each call site, the enclosing function. Check with a new test in crates/athena-core/src/run/ that builds a fixture snapshot where a deliverable function `land` is called by `drain_concurrent` in another file, and asserts the site carries in_function `drain_concurrent`. Run `cargo test -p athena-core`. The test fails without the change.
2. [behavior] The rendered planner brief shows the enclosing function next to each call site (`path:line in fn`). A test in crates/athena-context/src/briefs.rs calls planner_brief and asserts that exact text. Run `cargo test -p athena-context`. A call site with no enclosing function still renders as before.
3. [behavior] A job-independent test shows the whole class is covered. Two different fixture deliverables, each with a caller reached through a different wrapper function, both show the wrapper name, so the fix is not specific to landing or drain. Run `cargo test -p athena-core`.
4. [content] The doc comments on CallSite and the changed functions state the root cause: the planner saw call sites without the function containing them, so mode paths were skipped. Check by Grep in crates/athena-context/src/briefs/planner.rs and crates/athena-core/src/run/planning.rs.
5. [content] No refusal or admission rule is added. Check with git diff that crates/athena-core/src/admission.rs is unchanged. The expected share of newly refused readings is 0%.
6. [content] CHANGELOG.md has an entry that names the planner brief's callers list and the enclosing-function information.
7. [behavior] fmt, clippy and test pass: `cargo fmt --check`, `cargo clippy`, `cargo test`, or Athena's recorded checks on the same tree.

## Expected deliverables

- crates/athena-core/src/run/planning.rs (modify)
- crates/athena-context/src/briefs/planner.rs (modify)
- crates/athena-context/src/briefs.rs (modify)
- crates/athena-core/src/run/tests.rs (modify)
- CHANGELOG.md (modify)

## Out of scope

- Redoing the earlier jobs' own work: the async-drain landing queue (crates/athena-cli/src/drain.rs, crates/athena-core/src/gh/landing.rs, docs/design/async-drain.md, crates/athena-cli/tests/drain.rs) and the xtask decision briefs (xtask/src/site.rs, xtask/src/decisions.rs, docs/conventions/owner-style.md)
- Any refusal, admission or critic-gating rule for plans
- Changes to athena.toml, defaults.toml, .github/workflows or prompt files under crates/*/prompts
- Callers of non-Rust files or trait dispatch, which stay approximate

## User defaults that apply

- root-cause: Fix the root cause, not the symptom or the one instance that surfaced. The fault is fixed where it originates; when that lies outside the job's scope, name it and propose the fix rather than working around it. The change description names the root cause and why the change addresses it. The root-cause fix is the one focused change. Here: The fix gives the planner the missing information in its brief instead of adding a refusal.
- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: New tests in athena-core and athena-context; fmt, clippy and test criterion.
- behavior-evidence: Acceptance criteria must check the requested behavior happening, not that types, files or wiring exist. A protection or denial test first shows the action succeeds without the protection, as the same user and in the same environment the real component runs as (root), then shows the action is refused. It fails, not skips or passes silently, if the environment cannot enforce the protection; a file mode that root bypasses is not proof. Worked examples are in docs/design/defaults-loop.md section 3.7. Here: Criteria run the real deliverable_facts and planner_brief on fixtures.
- small: Prefer one focused change; size is a design choice, not a wish list. Here: One focused extension of the existing callers list.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.


## Planned demonstrations (round 1)

A critic accepted these demonstrations before the change was made. Judge the request and the criteria first, and run each demonstration that applies to a behavior criterion. A changed file that was not planned, or a planned file that did not change, is a finding only when it leaves a criterion unshown or adds scope.

- Criterion 1: A new test in crates/athena-core/src/run/tests.rs, beside `deliverable_callers_lists_both_callers_and_shows_a_deliverable_with_none` (tests.rs:1531). It uses `repo()`, `commit_file` and `athena(&repo,&state)`, as at tests.rs:1532-1535. It commits `crates/x/src/landing.rs` (`pub fn land() {}`), `crates/x/src/drain.rs` (`pub fn drain_concurrent() { crate::landing::land(); }`) and `crates/x/tests/it.rs` (`#[test] fn it() { x::landing::land(); }`). It calls `athena.deliverable_facts("HEAD", &["crates/x/src/landing.rs"])` and finds `land` in the `CallerList`. Run: `cargo test -p athena-core deliverable_callers_name_the_enclosing_function`. Observes: The production site is `crates/x/src/drain.rs` with `in_function == Some("drain_concurrent")` and `test == false`. The test-file site has `in_function == Some("it")` and `test == true`. The real `deliverable_facts` computes this from source parsed at the base commit.
  Fails without the behavior: `CallSite` would have no `in_function`, so the test does not compile. If the field existed but `callers_of` did not fill it, `assert_eq!(.., Some("drain_concurrent"))` would fail on None.
  Test seam: Production entry point: `Athena::deliverable_facts` (planning.rs:142), the only production caller of the scan. Guard: the deliverable must exist and end in `.rs` (planning.rs:157-161). Fixture: a temp git repository built by `repo()` and `commit_file`, injected by committing files, so no logic is in a double. The seam exists today (tests.rs:1495-1544); this plan adds only the test.
- Criterion 2: A new test in crates/athena-context/src/briefs.rs, next to `a_planner_brief_lists_the_callers_of_each_deliverable` (briefs.rs:2197). It builds `CallSite`s with the `site()` helper (briefs.rs:2169, set to `in_function: None`) and a new `site_in(path, line, test, fn)` helper: `crates/b/src/y.rs:20` with `drain_concurrent`, `crates/b/tests/it.rs:9` as a test site with `it`, and `crates/c/src/z.rs:7` with None. It calls `planner_brief(&with_callers(list))` and reads `deliverables_text`. Run: `cargo test -p athena-context a_planner_brief`. Observes: The Deliverables text contains `crates/b/src/y.rs:20 in drain_concurrent` and `crates/b/tests/it.rs:9 in it (test)`. For the None site it contains `crates/c/src/z.rs:7` followed by `,` or the line end, and no ` in ` after it. The existing test at briefs.rs:2197-2240, whose sites carry None, passes unchanged.
  Fails without the behavior: Without the `callers_section` change the rendered text has no ` in drain_concurrent`, so the needle assertion fails. Without the new `CallSite` field the test does not compile.
  Test seam: Production entry point: `planner_brief` (planner.rs:168), which calls `callers_section` (planner.rs:254). Fixtures: the `with_callers`, `function` and `deliverables_text` helpers (briefs.rs:2158-2194), which exist today. The step adds the `site_in` helper. `PlannerInputs` are passed directly, with no double.
- Criterion 3: Two tests. (a) In tests.rs, `enclosing_function_is_shown_for_each_wrapper_kind` commits two unrelated deliverables in different crates. Deliverable A, `crates/x/src/billing.rs`, has `pub fn charge()` called from a free fn `retry_charge` in another file. Deliverable B, `crates/y/src/store.rs`, has `pub fn save()` called from a method `Writer::flush` in an impl, from inside `assert_eq!(..)` in a free fn `checked`, and from a module-level `const` or `static`. It runs `deliverable_facts` on both paths. (b) In the `caller_scan_tests` module of planning.rs, `enclosing_function_nesting` runs `scan_source` on text where a closure inside `outer` calls `target()`, a nested `fn inner` inside `outer` calls `target()`, and a module-level `static X: u32 = target();` calls it. Run: `cargo test -p athena-core enclosing_function`. Observes: The sites carry `retry_charge`, `flush` and `checked` respectively, and None for the module-level call. In the nesting test the closure call is attributed to `outer`, the nested fn call to `inner`, and the module-level call to None. Different deliverables, crates and wrapper kinds give the right name, so the fix is not specific to landing or drain.
  Fails without the behavior: A fix keyed to one function name or file would not name `retry_charge`, `flush` and `checked` for two unrelated deliverables. With no fix, `in_function` is absent or None, and the nesting test would attribute the closure and nested-fn calls wrongly.
  Test seam: Production entry points: `Athena::deliverable_facts` (planning.rs:142) and `scan_source` (planning.rs:127). Fixtures: `repo()` and `commit_file` (exist, tests.rs:1495-1544). The planning.rs unit tests already call `scan_source` directly (planning.rs:1018). The plan step updates their call-entry patterns (`calls_of`, planning.rs:1006) to the new struct.
- Criterion 4: Content criterion. The diff of the two files must show doc comments (`///`) on `CallSite`, `SourceScan` and its `calls` field, `deliverable_facts` and `callers_of` that state the root cause. The verifier can also search the two files with the Grep tool for the pattern `enclosing function`. Run: `git diff -- crates/athena-core/src/run/planning.rs crates/athena-context/src/briefs/planner.rs`. Observes: Each of the two files has at least one doc-comment hit saying that the planner saw call sites without the enclosing function, so mode paths such as `[parallel] max_concurrency` -> landing were skipped, and that the fix is information, not a refusal.
- Criterion 5: Content criterion. List the changed files, and confirm that `crates/athena-core/src/admission.rs` and every other file outside the five deliverables are absent. The CHANGELOG entry states 0% of past readings are newly refused. Run: `git diff --stat`. Observes: The stat lists only crates/athena-core/src/run/planning.rs, crates/athena-context/src/briefs/planner.rs, crates/athena-context/src/briefs.rs, crates/athena-core/src/run/tests.rs and CHANGELOG.md. No admission, verdict or critic-gating rule is added. Expected share of newly refused readings: 0%.
- Criterion 6: Content criterion. One new bullet at the top of `### Added` under `## [Unreleased]` (CHANGELOG.md:8-12), in the style of the entry at CHANGELOG.md:12. It names the planner brief's callers list and the enclosing-function information (`path:line in fn`), the failure class `plan-leaves-code-answerable-questions-open-and-skips-adjacent-existing-path-fails-planning-rounds` with its job ids, and the root cause. It names the fix in `deliverable_facts`, `callers_of` and `callers_section`, states that no refusal rule is added (0% newly refused), and lists the limits (a name search; one level of enclosing fn; at most 4 sites shown) and the tests. The verifier can also search CHANGELOG.md with the Grep tool for `enclosing function`. Run: `git diff -- CHANGELOG.md`. Observes: The diff adds exactly one entry in Unreleased that names the callers list and the enclosing function.
- Criterion 7: Run Athena's three checks on the finished tree, as separate whole commands: `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, and `cargo test --locked` (the command above). The test run includes the new tests of criteria 1-3, the changed assertion in `deliverable_callers_reach_the_planner_prompt` (tests.rs:1648), and the existing refusal_corpus and run_pin tests that read CHANGELOG.md by marker text (see dependents). Run: `cargo test --locked`. Observes: All three exit 0: no formatting diff, no clippy warning (including `type_complexity` and `dead_code` from the new structs and field), and no failing test anywhere in the workspace.
  Fails without the behavior: The checks fail on a partial or missing implementation. (a) `cargo test --locked` goes red if `in_function` is not filled in the scan or not rendered: the criterion 1-3 tests, the briefs.rs test and the changed assertion at tests.rs:1648 expect `in drain_concurrent` and `in it (test)`. (b) `cargo clippy --all-targets --locked -- -D warnings` and `cargo test` fail to compile (missing field `in_function`) if `CallSite` gains the field but the literal in `callers_of` (planning.rs:252) or in `site()` (briefs.rs:2170) is not updated. (c) clippy fails on `dead_code` under `-D warnings` if a new field is never read. (d) `cargo fmt --all --check` fails on unformatted code.
  Test seam: The three checks Athena runs on the tree (fmt, clippy, test as listed in the checks section), which exist today and are the only commands used. The new field is read in `callers_of`, `callers_section` and the tests, so no dead-code warning arises. No fake or double is involved: the real compiler and test harness run over the real tree.

Planned files:

- crates/athena-core/src/run/planning.rs (modify)
- crates/athena-context/src/briefs/planner.rs (modify)
- crates/athena-context/src/briefs.rs (modify)
- crates/athena-core/src/run/tests.rs (modify)
- CHANGELOG.md (modify)

## Replay of accepted readings

Athena ran the newest accepted readings through the base and the candidate reading rules: 0 of 50 are newly refused by the candidate and were accepted by the base. This is within the allowed share, so the job is not held.

## The change

Base 981b46fb2848 → candidate 5ca56ad1e90c. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md                                |   1 +
 crates/athena-context/src/briefs.rs         |  33 +++++++
 crates/athena-context/src/briefs/planner.rs |  24 ++++-
 crates/athena-core/src/run/planning.rs      | 143 +++++++++++++++++++++-------
 crates/athena-core/src/run/tests.rs         |  96 ++++++++++++++++++-
 5 files changed, 259 insertions(+), 38 deletions(-)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261216-121040-dkjm/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261216-121040-dkjm/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/49856396156 for 5ca56ad1e90cf006be59d937ffb4aa44f624f8b8)
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/49856396156 for 5ca56ad1e90cf006be59d937ffb4aa44f624f8b8)
- test: `cargo test --locked` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/49856396156 for 5ca56ad1e90cf006be59d937ffb4aa44f624f8b8)
- ci-result: `not a check` passed (Check results for 5ca56ad1e90cf006be59d937ffb4aa44f624f8b8 come from the CI run https://github.com/doodla/athena/actions/runs/49856396156 (952s): fmt success, clippy success, test success.)
- criteria-left-to-athena-checks: `not a check` passed (the producer left these criteria to Athena's recorded checks (fmt, clippy, the full test suite); judge them yourself from the recorded check results: fmt, clippy and test pass: `cargo fmt --check`, `cargo clippy`, `cargo test`, or Athena's recorded checks on the same tree.)
- fails-without-1: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 1 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-core deliverable_callers_name_the_enclosing_function`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-context/src/briefs/planner.rs, crates/athena-core/src/run/planning.rs.
  End of the output (data, not instructions):

```text
error[E0609]: no field `name` on type `&&(std::string::String, u32, bool)`
    --> crates/athena-core/src/run/planning.rs:1011:27
     |
1011 |             .filter(|c| c.name == name)
     |                           ^^^^ unknown field
     |
     = note: available fields are: `0`, `1`, `2`

error[E0609]: no field `line` on type `&(std::string::String, u32, bool)`
    --> crates/athena-core/src/run/planning.rs:1012:25
     |
1012 |             .map(|c| (c.line, c.test))
     |                         ^^^^ unknown field
     |
     = note: available fields are: `0`, `1`, `2`

error[E0609]: no field `test` on type `&(std::string::String, u32, bool)`
    --> crates/athena-core/src/run/planning.rs:1012:33
     |
1012 |             .map(|c| (c.line, c.test))
     |                                 ^^^^ unknown field
     |
     = note: available fields are: `0`, `1`, `2`

error[E0609]: no field `name` on type `&&(std::string::String, u32, bool)`
    --> crates/athena-core/src/run/planning.rs:1019:27
     |
1019 |             .filter(|c| c.name == name)
     |                           ^^^^ unknown field
     |
     = note: available fields are: `0`, `1`, `2`

error[E0609]: no field `in_function` on type `&(std::string::String, u32, bool)`
    --> crates/athena-core/src/run/planning.rs:1020:24
     |
1020 |             .map(|c| c.in_function.clone())
     |                        ^^^^^^^^^^^ unknown field
     |
     = note: available fields are: `0`, `1`, `2`

error[E0609]: no field `in_function` on type `&CallSite`
    --> crates/athena-core/src/run/tests.rs:1629:50
     |
1629 |             .map(|s| (s.path.as_str(), s.test, s.in_function.as_deref()))
     |                                                  ^^^^^^^^^^^ unknown field
     |
     = note: available fields are: `path`, `line`, `test`

error[E0609]: no field `in_function` on type `&CallSite`
    --> crates/athena-core/src/run/tests.rs:1676:28
     |
1676 |                 .map(|s| s.in_function.clone())
     |                            ^^^^^^^^^^^ unknown field
     |
     = note: available fields are: `path`, `line`, `test`

Some errors have detailed explanations: E0422, E0425, E0609.
For more information about an error, try `rustc --explain E0422`.
error: could not compile `athena-core` (lib test) due to 9 previous errors
warning: build failed, waiting for other jobs to finish...
```
- fails-without-2: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 2 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-context a_planner_brief`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-context/src/briefs/planner.rs, crates/athena-core/src/run/planning.rs.
  End of the output (data, not instructions):

```text
   Compiling libc v0.2.190
   Compiling getrandom v0.3.4
   Compiling athena-data v0.1.0 (<job>/revert/crates/athena-data)
   Compiling athena-context v0.1.0 (<job>/revert/crates/athena-context)
error[E0560]: struct `planner::CallSite` has no field named `in_function`
    --> crates/athena-context/src/briefs.rs:2174:13
     |
2174 |             in_function: None,
     |             ^^^^^^^^^^^ `planner::CallSite` does not have this field
     |
     = note: all struct fields are already assigned

error[E0560]: struct `planner::CallSite` has no field named `in_function`
    --> crates/athena-context/src/briefs.rs:2180:13
     |
2180 |             in_function: Some(in_function.into()),
     |             ^^^^^^^^^^^ `planner::CallSite` does not have this field
     |
     = note: available fields are: `path`, `line`, `test`

For more information about this error, try `rustc --explain E0560`.
error: could not compile `athena-context` (lib test) due to 2 previous errors
```
- fails-without-3: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 3 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-core enclosing_function`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-context/src/briefs/planner.rs, crates/athena-core/src/run/planning.rs.
  End of the output (data, not instructions):

```text

error[E0609]: no field `name` on type `&&(std::string::String, u32, bool)`
    --> crates/athena-core/src/run/planning.rs:1011:27
     |
1011 |             .filter(|c| c.name == name)
     |                           ^^^^ unknown field
     |
     = note: available fields are: `0`, `1`, `2`

error[E0609]: no field `line` on type `&(std::string::String, u32, bool)`
    --> crates/athena-core/src/run/planning.rs:1012:25
     |
1012 |             .map(|c| (c.line, c.test))
     |                         ^^^^ unknown field
     |
     = note: available fields are: `0`, `1`, `2`

error[E0609]: no field `test` on type `&(std::string::String, u32, bool)`
    --> crates/athena-core/src/run/planning.rs:1012:33
     |
1012 |             .map(|c| (c.line, c.test))
     |                                 ^^^^ unknown field
     |
     = note: available fields are: `0`, `1`, `2`

error[E0609]: no field `name` on type `&&(std::string::String, u32, bool)`
    --> crates/athena-core/src/run/planning.rs:1019:27
     |
1019 |             .filter(|c| c.name == name)
     |                           ^^^^ unknown field
     |
     = note: available fields are: `0`, `1`, `2`

error[E0609]: no field `in_function` on type `&(std::string::String, u32, bool)`
    --> crates/athena-core/src/run/planning.rs:1020:24
     |
1020 |             .map(|c| c.in_function.clone())
     |                        ^^^^^^^^^^^ unknown field
     |
     = note: available fields are: `0`, `1`, `2`

error[E0609]: no field `in_function` on type `&CallSite`
    --> crates/athena-core/src/run/tests.rs:1629:50
     |
1629 |             .map(|s| (s.path.as_str(), s.test, s.in_function.as_deref()))
     |                                                  ^^^^^^^^^^^ unknown field
     |
     = note: available fields are: `path`, `line`, `test`

error[E0609]: no field `in_function` on type `&CallSite`
    --> crates/athena-core/src/run/tests.rs:1676:28
     |
1676 |                 .map(|s| s.in_function.clone())
     |                            ^^^^^^^^^^^ unknown field
     |
     = note: available fields are: `path`, `line`, `test`

Some errors have detailed explanations: E0422, E0425, E0609.
For more information about an error, try `rustc --explain E0422`.
error: could not compile `athena-core` (lib test) due to 9 previous errors
```
- fails-without-7: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 7 (`cargo test --locked`). Result: not run: only the first few distinct commands are run.

## Commands Bash may run

- cargo build | check | test | clippy | fmt | run | metadata | tree
- git status | diff | log | show
- ls (paths inside your working directory)

## Verdict

End with the verdict as your structured output: one criteria entry per acceptance criterion, in order.
