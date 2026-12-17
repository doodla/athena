# Job 20261217-121518-y6pb: verify "Show second-level callers in the planner brief (retry of e2w8)"

## Request (verbatim)

> try again on 20261216-175442-e2w8

## Reading (accepted by the user)

Retry of job 20261216-175442-e2w8, which was dispatched but never verified and recorded no candidate or findings, so the same reading is rebuilt from the base. Root cause: the planner brief shows only direct callers, capped at 4 sites, so adjacent mode paths such as `[parallel] max_concurrency` into `drain_concurrent` into landing are hidden. Fix: add second-level callers and one site per distinct enclosing function to the brief, as information only.

Assumptions:
- Job 20261216-175442-e2w8: it ended dispatched with no verdict, no findings and no changed files recorded. Nothing is kept or dropped from a candidate; the producer starts from the base and the earlier accepted reading is reused unchanged.
- Goal and audience: the planner role, and the maintainers who judge planning failures, get a brief that shows every mode path reaching a changed function. This is the root-cause fix for the repeated failure class (9 jobs, e.g. 20261030-013555-f5qm).
- Code survey: read crates/athena-context/src/briefs/planner.rs (CallSite at line 28, FunctionCallers at line 41, callers_section at line 264), and found the only other users of these types in crates/athena-context/src/briefs.rs and crates/athena-core/src/run/planning.rs. Entry point: planning.rs builds callers data from the base snapshot and planner_brief renders it. No record or data file is added, so the records allow-list and AnyRecord are unaffected. The property is measured directly by the planner_brief output and the callers data.
- Existing code: crates/athena-context/src/briefs/planner.rs, crates/athena-context/src/briefs.rs and crates/athena-core/src/run/planning.rs are extended, not replaced.
- The planner prompt file is not edited because it has only 12 tokens of headroom.
- Plain-text name search gives false hits; this is accepted and documented, with no type-aware resolution.

## Acceptance criteria

1. [content] A doc comment in crates/athena-core/src/run/planning.rs names the root cause: the planner brief showed only first-level callers, capped at 4 sites, so adjacent mode paths (e.g. `[parallel] max_concurrency` into `drain_concurrent` into landing) were hidden. It also says a name search can have false hits. `git diff` shows it.
2. [content] CallSite or FunctionCallers in crates/athena-context/src/briefs/planner.rs gains a field for the callers of each shown enclosing function, and `callers_section` prints each as `reached from path:line in function`.
3. [behavior] A new unit test in crates/athena-core/src/run/tests.rs builds a base snapshot fixture with a deliverable function called by a wrapper, the wrapper called from a second file, and more than 4 direct callers. It asserts the callers data holds the wrapper's caller and one site per distinct enclosing function, and it fails on the old code. Run `cargo test -p athena-core`.
4. [behavior] A new test in crates/athena-context (briefs tests) renders `planner_brief` with such data and asserts the output contains the second-level `reached from` line. It fails without the change. Run `cargo test -p athena-context`.
5. [content] No refusal or admission rule is added, and no check refuses a plan for omitting a caller. Expected 0% of newly refused readings.
6. [content] CHANGELOG.md has an entry for the change. crates/athena-context/prompts/planner.md is unchanged.
7. [behavior] Athena's recorded `cargo fmt --check`, `cargo clippy` and `cargo test` checks pass on the final tree (outcome-check evidence under D115).

## Expected deliverables

- crates/athena-core/src/run/planning.rs (modify)
- crates/athena-context/src/briefs/planner.rs (modify)
- crates/athena-context/src/briefs.rs (modify)
- crates/athena-core/src/run/tests.rs (modify)
- CHANGELOG.md (modify)

## Out of scope

- Any refusal or admission rule on plans
- Edits to prompt files under crates/*/prompts/
- Retrying the drain landing queue or the owner decision briefs jobs
- Changes to athena.toml, defaults.toml or workflows
- Full call graph or type-aware resolution

## User defaults that apply

- outcome-check: The outcome is the check behind the work, not the activity done. For audience-facing quality, a fresh model reader that took no part in the work rates the live result as a newcomer, and a rating below 4 of 5 blocks completion. Prose-only: no loop code computes the rating yet. Here: The final criterion cites the recorded fmt, clippy and test checks on the final tree.
- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: New unit tests in athena-core and athena-context fail on the old code.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.


## Planned demonstrations (round 1)

A critic accepted these demonstrations before the change was made. Judge the request and the criteria first, and run each demonstration that applies to a behavior criterion. A changed file that was not planned, or a planned file that did not change, is a finding only when it leaves a criterion unshown or adds scope.

- Criterion 1: Read the diff of planning.rs. Run: `git diff -- crates/athena-core/src/run/planning.rs`. Observes: A doc comment on `deliverable_facts` or `callers_of` states the root cause: the planner brief showed only first-level callers, capped at 4 sites, so adjacent mode paths such as `[parallel] max_concurrency` into `drain_concurrent` into landing were hidden. It also states that a name search can have false hits.
- Criterion 2: Read the diff and the field list of `CallSite`. Run: `git diff -- crates/athena-context/src/briefs/planner.rs`. Observes: `CallSite` has `reached_from` and `reached_from_more`, and `callers_section` prints each second-level caller as `reached from path:line in function`. Criterion 4's test exercises the printing.
- Criterion 3: New test in crates/athena-core/src/run/tests.rs, next to `deliverable_callers_name_the_enclosing_function` (line 1603). It uses the existing helpers `repo()`, `commit_file`, `athena(&repo,&state)` and `athena.deliverable_facts("HEAD", &paths)`. The fixture commits `crates/x/src/landing.rs` with `pub fn land() {}`, and `crates/x/src/drain.rs` with `pub fn drain_concurrent()` calling `land()` twice. It commits `crates/x/src/run.rs` with `pub fn start_drain() { drain_concurrent(); }`, and four more files `crates/x/src/m1.rs` to `m4.rs`, each with one function calling `land()`. That makes 6 direct sites in other files. The test asserts `elsewhere == 6`, `sites.len() == 4`, and no two shown sites share (path, in_function). It asserts the `drain_concurrent` site's `reached_from` holds (`crates/x/src/run.rs`, line 2 or 1, in_function `start_drain`). It asserts `sites` still sorts production before test. Run: `cargo test -p athena-core deliverable_callers_show_second_level_callers_and_one_site_per_function`. Observes: The callers data holds the wrapper's caller and one site per distinct enclosing function, with more than 4 direct callers.
  Fails without the behavior: Without the change the test does not compile (`reached_from` is missing). With only the fields added and no dedupe, the assertion on one site per distinct enclosing function fails, because `drain_concurrent` shows twice. With no second-level lookup, the assertion on the wrapper's caller `start_drain` in `crates/x/src/run.rs` fails.
  Test seam: Production entry `Athena::deliverable_facts` (planning.rs:181), which is `pub(super)` and called by the existing tests in tests.rs. The fixture is a real temporary git repository from `repo()` and `commit_file` (both exist; used at tests.rs:1605-1619). The logic under test is real: the git index and `scan_source` are not faked. Guard: it needs an existing `.rs` deliverable (planning.rs:196-203). The seam exists today.
- Criterion 4: New test in crates/athena-context/src/briefs.rs (tests module), next to `a_planner_brief_shows_the_enclosing_function_of_each_call_site` (line 2252). It builds a `CallerList` through the existing `with_callers`, `function` and `site_in` helpers. `land_job` has a site in `drain_concurrent` whose `reached_from` holds `site_in("crates/c/src/run.rs", 7, false, "start_drain")` and a test-code caller, and `reached_from_more` is 2. It calls `planner_brief` and reads `deliverables_text`. It asserts the section contains `reached from crates/c/src/run.rs:7 in start_drain`, `(+2 more)`, and that the first line is still exactly the old one. It asserts a site with no second-level callers adds no `reached from` line, and that `reached from` is absent from the Report section. Run: `cargo test -p athena-context a_planner_brief_shows_second_level_callers`. Observes: The rendered brief contains the second-level `reached from` line.
  Fails without the behavior: Without the change the test does not compile (`reached_from` is missing). With the field but no rendering, the `contains("reached from crates/c/src/run.rs:7 in start_drain")` assertion fails.
  Test seam: Production entry `planner_brief` (planner.rs:176) with `PlannerInputs` built by the existing `planner_inputs(None)` and `with_callers` (briefs.rs:2158). The data is built directly as plain structs, so rendering is real and nothing is mocked. The `site` and `site_in` helpers get the two new fields (empty and 0) and a `with_reached` helper is added in step 5. The seam exists today.
- Criterion 5: Show that no refusal or admission code is touched: `git diff --stat` lists only the five deliverables, and `git diff -- crates/athena-core/src/admission.rs crates/athena-core/src/reading.rs` is empty. The refusal corpus test is run only to show that nothing about refusals changed. I read the file name `crates/athena-core/tests/refusal_corpus.rs` from the brief and did not read its case ids, so I cite no case ids and no result. Run: `cargo test -p athena-core --test refusal_corpus`. Observes: The diff has no new check. A plan or reading is refused for the same reasons as before, so the expected share of newly refused readings is 0%.
- Criterion 6: Read the diff stat and CHANGELOG.md. Run: `git diff --stat`. Observes: CHANGELOG.md has a new bullet under `## [Unreleased]` / `### Added` (after line 14's bullet). It gives the request, root cause, fix location, limits (name search false hits; one extra level; at most 3 callers per shown site; at most 4 shown sites) and the tests. `crates/athena-context/prompts/planner.md` does not appear in the diff.
- Criterion 7: Run Athena's three recorded checks, each as its own whole command: `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked`. Their recorded outcome on the final tree is the evidence. Run: `cargo fmt --all --check && cargo clippy --all-targets --locked -- -D warnings && cargo test --locked`. Observes: All three pass. The existing tests stay green: tests.rs:1531, 1603, 1644 and 1692; planning.rs:1145; briefs.rs:2205, 2252 and 2277.
  Fails without the behavior: Any formatting, lint or test failure, including a missed struct literal of `CallSite` (briefs.rs:2170 and 2179, planning.rs:296), fails the build.
  Test seam: The recorded checks Athena runs on the result; they exist today.

Planned files:

- crates/athena-context/src/briefs/planner.rs (modify)
- crates/athena-context/src/briefs.rs (modify)
- crates/athena-core/src/run/planning.rs (modify)
- crates/athena-core/src/run/tests.rs (modify)
- CHANGELOG.md (modify)

## Replay of accepted readings

Athena ran the newest accepted readings through the base and the candidate reading rules: 0 of 50 are newly refused by the candidate and were accepted by the base. This is within 5 points of the declared share, so the job is not held.

Declared share: 0% of newly refused readings (the job is held above the declared share plus 5 points).

## The change

Base 5b86dc0d8fc8 → candidate 13b8078e3ba3. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md                                |  1 +
 crates/athena-context/src/briefs.rs         | 50 +++++++++++++++++++++
 crates/athena-context/src/briefs/planner.rs | 38 ++++++++++++++++
 crates/athena-core/src/run/planning.rs      | 68 ++++++++++++++++++++++++++++-
 crates/athena-core/src/run/tests.rs         | 59 +++++++++++++++++++++++++
 5 files changed, 214 insertions(+), 2 deletions(-)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261217-121518-y6pb/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261217-121518-y6pb/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50058947607 for 13b8078e3ba3c04bd19c17513f9f89ab66f6f6a6)
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50058947607 for 13b8078e3ba3c04bd19c17513f9f89ab66f6f6a6)
- test: `cargo test --locked` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50058947607 for 13b8078e3ba3c04bd19c17513f9f89ab66f6f6a6)
- ci-result: `not a check` passed (Check results for 13b8078e3ba3c04bd19c17513f9f89ab66f6f6a6 come from the CI run https://github.com/doodla/athena/actions/runs/50058947607 (849s): fmt success, clippy success, test success.)
- criteria-left-to-athena-checks: `not a check` passed (the producer left these criteria to Athena's recorded checks (fmt, clippy, the full test suite); judge them yourself from the recorded check results: Athena's recorded `cargo fmt --check`, `cargo clippy` and `cargo test` checks pass on the final tree (outcome-check evidence under D115).)
- fails-without-3: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 3 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-core deliverable_callers_show_second_level_callers_and_one_site_per_function`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-context/src/briefs/planner.rs, crates/athena-core/src/run/planning.rs.
  End of the output (data, not instructions):

```text
   Compiling serde_derive_internals v0.30.0
   Compiling aho-corasick v1.1.5
   Compiling once_cell v1.21.4
   Compiling fastrand v2.5.0
   Compiling regex-syntax v0.8.11
   Compiling athena-data v0.1.0 (<job>/revert/crates/athena-data)
   Compiling tempfile v3.27.0
   Compiling schemars_derive v1.2.2
   Compiling regex-automata v0.4.18
   Compiling dyn-clone v1.0.20
   Compiling anyhow v1.0.104
   Compiling equivalent v1.0.2
   Compiling hashbrown v0.17.1
   Compiling regex v1.13.1
   Compiling indexmap v2.14.2
   Compiling schemars v1.2.2
   Compiling athena-git v0.1.0 (<job>/revert/crates/athena-git)
   Compiling toml_edit v0.23.10+spec-1.0.0
   Compiling syn v2.0.119
   Compiling athena-score v0.1.0 (<job>/revert/crates/athena-score)
   Compiling athena-agent v0.1.0 (<job>/revert/crates/athena-agent)
   Compiling athena-gate v0.1.0 (<job>/revert/crates/athena-gate)
   Compiling athena-context v0.1.0 (<job>/revert/crates/athena-context)
   Compiling athena-testkit v0.1.0 (<job>/revert/crates/athena-testkit)
   Compiling athena-core v0.1.0 (<job>/revert/crates/athena-core)
error[E0609]: no field `reached_from` on type `&CallSite`
    --> crates/athena-core/src/run/tests.rs:1690:26
     |
1690 |         assert_eq!(drain.reached_from.len(), 1);
     |                          ^^^^^^^^^^^^ unknown field
     |
     = note: available fields are: `path`, `line`, `test`, `in_function`

error[E0609]: no field `reached_from` on type `&CallSite`
    --> crates/athena-core/src/run/tests.rs:1691:26
     |
1691 |         assert_eq!(drain.reached_from[0].path, "crates/x/src/run.rs");
     |                          ^^^^^^^^^^^^ unknown field
     |
     = note: available fields are: `path`, `line`, `test`, `in_function`

error[E0609]: no field `reached_from` on type `&CallSite`
    --> crates/athena-core/src/run/tests.rs:1693:19
     |
1693 |             drain.reached_from[0].in_function.as_deref(),
     |                   ^^^^^^^^^^^^ unknown field
     |
     = note: available fields are: `path`, `line`, `test`, `in_function`

error[E0609]: no field `reached_from_more` on type `&CallSite`
    --> crates/athena-core/src/run/tests.rs:1696:26
     |
1696 |         assert_eq!(drain.reached_from_more, 0);
     |                          ^^^^^^^^^^^^^^^^^ unknown field
     |
     = note: available fields are: `path`, `line`, `test`, `in_function`

For more information about this error, try `rustc --explain E0609`.
error: could not compile `athena-core` (lib test) due to 4 previous errors
warning: build failed, waiting for other jobs to finish...
```
- fails-without-4: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 4 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-context a_planner_brief_shows_second_level_callers`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-context/src/briefs/planner.rs, crates/athena-core/src/run/planning.rs.
  End of the output (data, not instructions):

```text
   Compiling unicode-ident v1.0.26
   Compiling libc v0.2.190
   Compiling toml_parser v1.1.5+spec-1.1.0
   Compiling toml_datetime v0.7.5+spec-1.1.0
   Compiling proc-macro2 v1.0.107
   Compiling winnow v0.7.15
   Compiling quote v1.0.47
   Compiling toml_writer v1.1.3+spec-1.1.0
   Compiling syn v3.0.7
   Compiling getrandom v0.3.4
   Compiling toml v0.9.12+spec-1.1.0
   Compiling serde_derive_internals v0.30.0
   Compiling serde_derive v1.0.229
   Compiling ref-cast-impl v1.0.27
   Compiling thiserror-impl v2.0.21
   Compiling schemars_derive v1.2.2
   Compiling ref-cast v1.0.27
   Compiling thiserror v2.0.21
   Compiling serde v1.0.229
   Compiling athena-data v0.1.0 (<job>/revert/crates/athena-data)
   Compiling schemars v1.2.2
   Compiling athena-context v0.1.0 (<job>/revert/crates/athena-context)
error[E0560]: struct `planner::CallSite` has no field named `reached_from`
    --> crates/athena-context/src/briefs.rs:2175:13
     |
2175 |             reached_from: Vec::new(),
     |             ^^^^^^^^^^^^ `planner::CallSite` does not have this field
     |
     = note: all struct fields are already assigned

error[E0560]: struct `planner::CallSite` has no field named `reached_from_more`
    --> crates/athena-context/src/briefs.rs:2176:13
     |
2176 |             reached_from_more: 0,
     |             ^^^^^^^^^^^^^^^^^ `planner::CallSite` does not have this field
     |
     = note: all struct fields are already assigned

error[E0609]: no field `reached_from` on type `planner::CallSite`
    --> crates/athena-context/src/briefs.rs:2181:11
     |
2181 |         s.reached_from = from;
     |           ^^^^^^^^^^^^ unknown field
     |
     = note: available fields are: `path`, `line`, `test`, `in_function`

error[E0609]: no field `reached_from_more` on type `planner::CallSite`
    --> crates/athena-context/src/briefs.rs:2182:11
     |
2182 |         s.reached_from_more = more;
     |           ^^^^^^^^^^^^^^^^^ unknown field
     |
     = note: available fields are: `path`, `line`, `test`, `in_function`

Some errors have detailed explanations: E0560, E0609.
For more information about an error, try `rustc --explain E0560`.
error: could not compile `athena-context` (lib test) due to 4 previous errors
```
- fails-without-7: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 7 (`cargo fmt --all --check && cargo clippy --all-targets --locked -- -D warnings && cargo test --locked`). Result: not run: not a plain cargo test command.

## Commands Bash may run

- cargo build | check | test | clippy | fmt | run | metadata | tree
- git status | diff | log | show
- ls (paths inside your working directory)

## Verdict

End with the verdict as your structured output: one criteria entry per acceptance criterion, in order.
