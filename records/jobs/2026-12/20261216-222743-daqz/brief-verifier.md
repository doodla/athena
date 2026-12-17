# Job 20261216-222743-daqz: verify "Show the reader the ontology terms and outcome rule in its brief"

## Request (verbatim)

> Priority: normal
> 
> Fix the root cause of a repeated failure: Athena turns request wording into a reading without checking it against the outcome the user will ob
> 
> The same cause has produced failures in more than one job. Find the cause where it originates and fix it there, so the whole class is prevented; do not work around one instance.
> 
> First ask what information the failing stage lacked, and change the code so that information is given to it: in its brief, in the system facts it is shown, or in the inputs its reader receives. Prefer this over any rule that refuses work.
> 
> A refusal rule is allowed only when giving the stage that information cannot prevent the failure. A request that adds one must state the expected share of past accepted readings the rule would refuse.
> 
> Failure class: ambiguous-term-misread-as-narrow-deliverable (20261014-082433-5rw0)
> Cause: Athena turns request wording into a reading without checking it against the outcome the user will observe. For verbs like publish, deploy or share, the real goal is a user-visible state, such as being reachable at a URL. Nothing requires a ...
> Seen 3 time(s) in 3 jobs. The introspections that record it:
> Introspection 20261014-082423-9m1q (job 20261014-082328-g6vy); prevention it proposed: Change reading generation so that every reading of a request is written as an observable outcome: what the user can do or see when the work is done. For delivery verbs such as publish, deploy, share or release, the reading must name the acc...
> Introspection 20261014-174922-2n9v (job 20261014-174815-7bf8); prevention it proposed: Add a step to reading acceptance. For any request that uses a figurative or structural term (ladder, layer, tier, publish, and similar), the reading must define the term in terms of what it ranks or does, and give an observable acceptance c...
> Introspection 20261017-174855-d7s1 (job 20261017-173508-0wtc); prevention it proposed: Keep a glossary of project terms and owner conventions in the repo. It would hold the terms above, each with its meaning and source, plus the rule to refer to Sri by name or as "they". Load it into every reading step. Add a check that flags...
> 
> Acceptance:
> - The root cause is named in the change description and fixed where it originates, not at one instance
> - A test fails without the change and passes with it, for the cause and not only for one job
> - fmt, clippy and test pass
> 
> Files: crates/

## Reading (accepted by the user)

Root cause: the reader turns request wording into a reading without being shown the project's defined terms (docs/ontology.toml) next to the request, so it cannot check a term like publish, ladder or Hermes against the outcome the user will see. The change feeds the ontology terms, each with its definition and source, into the reader brief as information, adds no refusal rule, and tests that a request using a defined term gets that term's definition in the brief. It addresses jobs 20261014-082328-g6vy, 20261014-174815-7bf8 and 20261017-173508-0wtc.

Assumptions:
- Code survey: I read crates/athena-context/src/briefs/reader.rs (reader_brief builds the sections in order: request, refusal, earlier attempt, referenced jobs, prior result, earlier readings, reference and rules, verifier can run, headroom). It already has the Delivery rule line, so the delivery-verb part of the class is covered by `check_outcome_state` in crates/athena-core/src/reading/outcome.rs. `check_defined_terms` in crates/athena-core/src/reading/terms.rs already refuses undefined structural terms and ambiguous ontology names. I also grepped crates/athena-core/tests/refusal_corpus.rs, which holds the replay cases for the 3 cited jobs. The ontology file is docs/ontology.toml, validated by crates/athena-cli/tests/ontology.rs. I did not read the code that builds ReaderInputs in athena-core, so the producer must find it. The change adds no record or data file under crates/, so there is no record-file or AnyRecord work.
- Existing code: crates/athena-context/src/briefs/reader.rs (reader_brief, the rule list with the Delivery line), crates/athena-core/src/reading/terms.rs (loads and uses ontology terms), docs/ontology.toml, crates/athena-core/tests/refusal_corpus.rs. The change extends the reader brief and reuses the ontology loading in terms.rs without duplicating it.
- Goal and audience: the reader role, which must write a reading that matches the outcome the user will see. The people who judge it are the verifier and Sri. The gap is that the reader is told the rules but not the glossary terms its request uses. Introspection 20261017-174855-d7s1 proposed loading the glossary into every reading step.
- Term ladder: no ladder is built here. The word appears only in the quoted failing requests and is not used as a term of this change.
- Environment: none. There is no CI workflow, push or PR, and no history read. The change is local code and tests only, run by cargo.
- Job 20261014-082328-g6vy: its candidate was refused because .github/workflows/pages.yml is a governance file the reading did not list. The admission and outcome checks that now cover that are kept unchanged. Its candidate files (pages.yml, .gitignore, CHANGELOG.md, README.md, explainer-site.md, requirements-map.md, xtask/src/main.rs, xtask/src/site.rs, xtask/tests/policy.rs) are dropped, because the request is the root-cause fix and not the explainer page.
- Job 20261014-174815-7bf8: it landed and passed. Its findings were minor and are unrelated to this cause. Its files are kept as landed and none are touched here, and they are excluded in out_of_scope.
- Job 20261017-173508-0wtc: its major finding (the Hermes term defined only Hermes Agent, against BRIEF.md:597) was a wrong definition in docs/ontology.toml. It no longer applies to this change if the ontology on the current branch already defines both senses. The producer must check that and, if it does not, fix it. Its changed files (CHANGELOG.md, crates/athena-cli/tests/ontology.rs, docs/decisions.md, docs/ontology.toml) are kept as they are, and CHANGELOG.md is touched only to add this job's entry.
- Refusal share: this change adds no refusal rule, so the share of past accepted readings newly refused is 0%.
- Prompt headroom: the reader prompt file has 2 tokens left. The ontology section is therefore generated into the brief by code and does not edit crates/athena-context/prompts/reader.md.

## Acceptance criteria

1. [content] crates/athena-context/src/briefs/reader.rs (or a module under briefs/) adds a section to reader_brief that prints each docs/ontology.toml term whose name appears in the request, with its definition and source. The diff shows no new refusal check, and crates/athena-core/src/reading/ has no new check_* function.
2. [behavior] A new unit test in crates/athena-context runs reader_brief with a request that uses a defined term (for example 'Publish a first explainer page') and asserts that the brief holds that term's definition. A second assertion shows a request with no defined term gets no glossary section. Check by running `cargo test -p athena-context`. The test fails when the section is removed.
3. [behavior] A test on the Hermes request shape of job 20261017-173508-0wtc asserts the brief shows both senses of Hermes (Hermes Agent and the Olympus orchestration god), so the brief gives the reader the information whose absence caused the misread. Check by running `cargo test`.
4. [content] The code that builds ReaderInputs in crates/athena-core loads docs/ontology.toml through the existing loader in crates/athena-core/src/reading/terms.rs, with no second parser. A missing file leaves the glossary section empty and does not fail the run.
5. [content] The CHANGELOG.md diff adds one entry that names the root cause: the reader was never shown the defined terms next to the request, so it could not check wording against the observable outcome. It cites jobs 20261014-082328-g6vy, 20261014-174815-7bf8 and 20261017-173508-0wtc, and states that expected 0% of newly refused readings follow, because no refusal rule is added.
6. [behavior] Check the replay corpus is unchanged in outcome by running `cargo test -p athena-core --test refusal_corpus`. It passes, which shows no past accepted reading is newly refused.
7. [behavior] fmt, clippy and test pass: `cargo fmt --check`, `cargo clippy` and `cargo test`, or Athena's recorded passing checks on the same final tree (D115).

## Expected deliverables

- crates/athena-context/src/briefs/reader.rs (modify)
- crates/athena-context/src/briefs.rs (modify)
- crates/athena-context/src/lib.rs (modify)
- crates/athena-core/src/reading/terms.rs (modify)
- crates/athena-core/src/reading.rs (modify)
- crates/athena-core/src/run/producer.rs (modify)
- crates/athena-core/tests/refusal_corpus.rs (modify)
- docs/ontology.toml (modify)
- CHANGELOG.md (modify)

## Out of scope

- Any new refusal rule or tightening of check_outcome_state, check_defined_terms or check_governance_coverage
- The explainer page and Pages workflow of job 20261014-082328-g6vy: .github/workflows/pages.yml, xtask/src/main.rs, xtask/src/site.rs, xtask/tests/policy.rs, .gitignore, README.md, docs/design/explainer-site.md. Its candidate is dropped.
- The steward, roles and ladder work of job 20261014-174815-7bf8, already landed. Its crates/athena-cli, crates/athena-data, steward.rs, store.rs and commits.rs files are untouched.
- Edits to docs/decisions.md or anything under records/. A decision, if one is needed, goes in a new appended entry with a Provenance bullet.
- Changes to athena.toml, defaults.toml, workflows, toolchain or lint configuration
- Edits to crates/athena-context/prompts/*.md, because the reader prompt has 2 tokens of headroom

## User defaults that apply

- outcome-check: The outcome is the check behind the work, not the activity done. For audience-facing quality, a fresh model reader that took no part in the work rates the live result as a newcomer, and a rating below 4 of 5 blocks completion. Prose-only: no loop code computes the rating yet. Here: The criteria check that the brief shows the reader the defined term's definition when the request uses it. They do not check that a section exists.
- root-cause: Fix the root cause, not the symptom or the one instance that surfaced. The fault is fixed where it originates; when that lies outside the job's scope, name it and propose the fix rather than working around it. The change description names the root cause and why the change addresses it. The root-cause fix is the one focused change. Here: The fix gives the reader stage the missing information in its brief, and no refusal rule is added.
- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: A failing-without-change unit test plus fmt, clippy and test criteria.
- small: Prefer one focused change; size is a design choice, not a wish list. Here: One focused change to the reader brief and its input loading.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.


## Planned demonstrations (round 2)

A critic accepted these demonstrations before the change was made. Judge the request and the criteria first, and run each demonstration that applies to a behavior criterion. A changed file that was not planned, or a planned file that did not change, is a finding only when it leaves a criterion unshown or adds scope.

- Criterion 1: Read the diff of the three paths and check what was added. Then run `cargo test -p athena-core --test refusal_corpus`, which includes `no_check_bypasses_refusing_check` and the acceptance_check_names assertions that fail if the set of checks moved. Run: `git diff -- crates/athena-context/src/briefs/reader.rs crates/athena-core/src/reading/ crates/athena-core/src/reading.rs`. Observes: reader.rs gains `GlossaryTerm`, `GLOSSARY_HEADING`, `ReaderInputs.glossary`, the matcher and `glossary_section`, and `reader_brief` calls it right after the `# Request` line. The section prints each matching term's name, definition and sources. The diff under crates/athena-core/src/reading/ adds only `repository_glossary` (terms.rs) and no line matching `fn check_`. reading.rs gains the `glossary:` line plus tests. crates/athena-context/prompts/ is not in the diff.
- Criterion 2: Three unit tests in the briefs.rs tests module, each calling `reader_brief(&inputs)` on `reader_inputs(&reading())` with `inputs.request` and `inputs.glossary` set. (1) `the_glossary_shows_the_definition_of_a_term_the_request_uses`: request `Publish a first explainer page` and a fixture glossary holding a `publish` term (alias `published`) whose definition runs past 300 characters and says a page is published when it loads at its URL. Asserts GLOSSARY_HEADING, the full definition (including text past character 300, so nothing is truncated) and the sources line. (2) `the_glossary_section_is_absent_when_the_request_uses_no_defined_term`: same glossary, request `add a changelog`. Asserts no GLOSSARY_HEADING and that the brief equals the brief made with `glossary: vec![]`. (3) `the_glossary_matches_whole_words_aliases_and_phrases_only`: matches `Landed`, `jobs`, `Hermes's`, a quoted `'publish'`, `- publish the site`, `1. Publish the site`, `published` through the alias, the phrase `product versus system` split across a line break, and the alias `Loop B`; no match for `hermeshub`, `jobless`, `publishing`, or a request that only cites job id 20261017-173508-0wtc. Run from the repository root. Run: `cargo test -p athena-context glossary`. Observes: All three pass: the definition is in the brief when the request uses the term, there is no section otherwise, and substrings do not match.
  Fails without the behavior: Without the `glossary_section` call in reader_brief, test 1 finds no definition and fails. A section that always printed fails test 2. A substring matcher fails test 3 on `hermeshub` and `jobless`. Test 3 fails if alias or phrase matching is missing.
  Test seam: Production entry point: `reader_brief(&ReaderInputs)` (reader.rs:383, exists). Fixture: the `reader_inputs(&Reading)` helper (briefs.rs:4565, exists; step 2 adds `glossary: vec![]` to it). Each test sets `inputs.request` and `inputs.glossary`, whose type and field step 1 adds. The fixture is data only; matching and printing are production code in reader.rs, and no double replaces any logic.
- Criterion 3: Tests in the reading.rs tests module, through a helper `reader_briefs_for(request, extra_files) -> Vec<String>`. The helper builds a temporary git repository like reading.rs:1620-1650, but its athena.toml is `include_str!("../../../athena.toml")` with the same filter as `config(false)` in run_pin_tests.rs:80-107: drop the `[job_plan]` table, and the lines starting `repo_url`, `repo_ref` and `cutover_job`. It also commits defaults.toml, README.md and `extra_files`. It builds the Athena with `crate::test_support::make_athena(&git, state.path(), vec![], script)`, calls `let _ = athena.ask(request, &crate::Quiet)`, and returns the reader prompts the script recorded. The script is `Box<dyn Fn(&AgentInvocation) -> FakeTurn + Send + Sync>`. It pushes `spec.user_prompt` when `spec.role == Role::Reader` and returns `FakeTurn { structured: None, ..FakeTurn::output(Value::Null) }`, so the read ends as a reader failure (reading.rs:705-713, not read again per read_for 542-544) and one brief is recorded. Tests: (A) `the_reader_brief_for_a_hermes_request_shows_both_senses_of_hermes`: extra file docs/ontology.toml = `include_str!("../../../docs/ontology.toml")`; request `Should Athena keep an ontology? The study keeps its own concept model, so firstmate, Hermes Agent and Athena are compared in the same terms.` (the wording of job 20261017-173508-0wtc). Asserts one brief with GLOSSARY_HEADING, `Hermes Agent, a single self-improving agent`, `the Orchestration god in the Olympus Pantheon`, and the sources `BRIEF.md, docs/design/roadmap.md`. (B) `the_reader_brief_for_a_term_of_the_repositorys_own_ontology_shows_its_definition`: a small committed ontology defining `publish`; request `Publish a first explainer page`; the brief holds its definition, so the loader is not specific to Hermes. (C) `the_reader_brief_for_a_request_with_no_defined_term_has_no_glossary`: the real ontology, request `Fix the typo in README.md`; no GLOSSARY_HEADING. (D) `the_reader_brief_for_a_missing_or_invalid_ontology_has_no_glossary_and_the_read_goes_on`: no ontology file, then the file `not toml [`; one brief each, no GLOSSARY_HEADING. (E) `the_repository_glossary_is_empty_for_a_missing_or_invalid_file`: calls `repository_glossary` on a temp dir directly. mirrors.rs unit tests: fields read, a term with no definition left out, an invalid text gives Err, and parity of names and order with `parse_ontology` on the real file with Hermes holding both senses. Run: `cargo test -p athena-core the_reader_brief_for`. Observes: The brief the reader receives names both senses of Hermes (Hermes Agent, and the Orchestration god of the Olympus Pantheon): the information whose absence caused the misread of job 20261017-173508-0wtc. A repository's own term works the same way, and a missing or invalid ontology still reaches the reader.
  Fails without the behavior: Without the `glossary: repository_glossary(&snapshot_dir)` line in read_once, or without `ontology_definitions`, the captured brief has no `# Defined terms in this request` section, so A and B fail. D and E fail if the loader returns an error instead of an empty list. C fails if the section prints for a request that uses no term.
  Test seam: Production entry point: `Athena::ask` (reading.rs:951) into `first_reading` (1203), `read_for` (525) and `read_once` (584), which builds the real ReaderInputs and calls `reader_brief`. Guards: kill switch off (952), non-empty request (954), no boundary word (`refuse_banned_input`, 958), a valid athena.toml at HEAD (`JobConfig::at`, 959), `preflight` budget (1219). Fixture: the temporary repository and the Script above, injected through `make_athena(&git, state_root, capabilities, script)` (test_support.rs:893, exists; Script is at athena-agent/src/fake.rs:43, exists; `Quiet` is at lib.rs:187, exists). The ontology is real repository content committed by the test, not a double. `reader_briefs_for`, `repository_glossary`, `ontology_definitions` and the wiring line are added by plan steps 3 to 5. Each test asserts on the captured brief and ignores the ask result, and asserts the brief count, so a failure before the reader shows loudly.
- Criterion 4: Read the diff. In reading.rs the `glossary` field calls `repository_glossary(&snapshot_dir)` in terms.rs, which calls `crate::mirrors::ontology_definitions`. That function uses `DocumentMut`, `tables`, `table_text` and `table_strings`, the helpers `parse_ontology` uses (mirrors.rs:848-909). Then run `cargo test -p athena-core the_reader_brief_for_a_missing_or_invalid_ontology` and `cargo test -p athena-core the_repository_glossary_is_empty`. Run: `git diff -- crates/athena-core/src/reading.rs crates/athena-core/src/reading/terms.rs crates/athena-core/src/mirrors.rs`. Observes: One TOML reader is reused: the diff has no `toml::from_str`, no `toml_edit` call in terms.rs and no hand-written parser. `read_to_string(..).ok()` and the Err arm both give an empty Vec, with no `?` and no `bail!`. The two run-time tests show a missing or invalid file leaves the section empty and the read goes on. The diff also shows why mirrors.rs changes: terms.rs holds no loader.
- Criterion 5: Read the diff: one new bullet under `## [Unreleased]` / `### Added`. Then run the tests that read CHANGELOG.md: `cargo test -p athena-core --test refusal_corpus`, `cargo test -p athena-core --lib reading::`, and `cargo test --locked`. Run: `git diff -- CHANGELOG.md`. Observes: The entry names the root cause: the reader was never shown the defined terms next to the request, so it could not check wording against the observable outcome. It cites jobs 20261014-082328-g6vy, 20261014-174815-7bf8 and 20261017-173508-0wtc, says `expected 0% of newly refused readings` because no refusal rule is added, states the limit (`publish` and `ladder` are not ontology terms; the Delivery and Terms rule lines and the two checks still cover them), and names the tests. It holds none of the phrases listed in the CHANGELOG decision, so every changelog-reading test still passes.
- Criterion 6: Run the existing corpus test file, unmodified. This plan edits no check, parser or stop list under crates/athena-core/src/reading/ except adding `repository_glossary` in terms.rs, and adds no case. I did not run it and cite no result. Run: `cargo test -p athena-core --test refusal_corpus`. Observes: The corpus passes, which shows no past accepted reading is newly refused. That covers `delivery-verb-first`, `ambiguous-name-hermes-undefined-in-0wtc-request`, `ambiguous-name-hermes-defined-is-accepted`, `ambiguous-name-inside-other-words-is-accepted` and `ladder`, whose ids I read in the file. The same run also checks the changelog tests in that file against the new entry.
  Fails without the behavior: The corpus fails if a check under crates/athena-core/src/reading/ was tightened so that a held case is newly refused. The plan changes no check, so it holds. It also fails if the CHANGELOG entry holds `3 of the 3 cited jobs` or `20261017-173508-0wtc by no check`.
  Test seam: Production entry point: `refusing_check` (reading.rs:736, called by read_once), driven by the existing integration test crates/athena-core/tests/refusal_corpus.rs (exists, not modified), which builds its cases with its own generators. Nothing is injected by this plan. Guard: no `check_*` function changes.
- Criterion 7: Run `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings` and `cargo test --locked` on the final tree, or cite Athena's recorded passing checks on the same final tree (D115). Also run `cargo test -p athena-cli --test ontology`, `cargo test -p athena-cli --test budgets`, `cargo test -p athena-core mirrors`, `cargo test -p athena-core ambiguous_and_ungated` and `cargo test -p athena-core reading_rs_functions_stay_under_the_function_limit`. The producer runs `cargo fmt --all` first. Run: `cargo fmt --all --check`. Observes: All pass. The ontology tests pass because only a comment changed (seven terms, as pinned at ontology.rs:499-511). The partition test, the budget tests (no prompt file edited) and the function-length test (read_once goes from 195 to 196 lines) pass. Every ReaderInputs literal compiles with `glossary`.
  Fails without the behavior: Compilation fails if either ReaderInputs literal (reading.rs:622, briefs.rs:4566) lacks `glossary`. Clippy fails if a new item is not clean. `system_facts_budgets_match_computed` fails if a prompt file was edited. `reading_rs_functions_stay_under_the_function_limit` fails if read_once passes 200 lines. The changelog tests fail if the entry repeats a key phrase.
  Test seam: Production entry point: the three checks Athena itself runs on the result (fmt, clippy, test), which compile every crate that builds a ReaderInputs and run every test that reads docs/ontology.toml or CHANGELOG.md. Fixture: none; the real final tree. Precondition: steps 1 to 7 are complete. The seam exists: cargo, and Athena's recorded checks (D115).

Planned files:

- crates/athena-context/src/briefs/reader.rs (modify)
- crates/athena-context/src/briefs.rs (modify)
- crates/athena-core/src/mirrors.rs (modify)
- crates/athena-core/src/reading/terms.rs (modify)
- crates/athena-core/src/reading.rs (modify)
- docs/ontology.toml (modify)
- CHANGELOG.md (modify)

## Replay of accepted readings

Athena ran the newest accepted readings through the base and the candidate reading rules: 0 of 50 are newly refused by the candidate and were accepted by the base. This is within 5 points of the declared share, so the job is not held.

Declared share: 0% of newly refused readings (the job is held above the declared share plus 5 points).
Reason given for the declared share (judge whether it explains why past readings should be refused): The CHANGELOG.md diff adds one entry that names the root cause: the reader was never shown the defined terms next to the request, so it could not check wording against the observable outcome. It cites jobs 20261014-082328-g6vy, 20261014-174815-7bf8 and 20261017-173508-0wtc, and states that expected 

## The change

Base 71c6d1fb087d → candidate 30827cfb508f. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md                               |   1 +
 crates/athena-context/src/briefs.rs        | 113 ++++++++++++++++++++-
 crates/athena-context/src/briefs/reader.rs | 104 +++++++++++++++++++
 crates/athena-core/src/mirrors.rs          |  79 +++++++++++++++
 crates/athena-core/src/reading.rs          | 154 +++++++++++++++++++++++++++++
 crates/athena-core/src/reading/terms.rs    |  23 +++++
 docs/ontology.toml                         |   3 +
 7 files changed, 474 insertions(+), 3 deletions(-)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261216-222743-daqz/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261216-222743-daqz/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/49991684496 for 30827cfb508f9675e035d582daa66d9f20e868a8)
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/49991684496 for 30827cfb508f9675e035d582daa66d9f20e868a8)
- test: `cargo test --locked` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/49991684496 for 30827cfb508f9675e035d582daa66d9f20e868a8)
- ci-result: `not a check` passed (Check results for 30827cfb508f9675e035d582daa66d9f20e868a8 come from the CI run https://github.com/doodla/athena/actions/runs/49991684496 (926s): fmt success, clippy success, test success.)
- criteria-left-to-athena-checks: `not a check` passed (the producer left these criteria to Athena's recorded checks (fmt, clippy, the full test suite); judge them yourself from the recorded check results: fmt, clippy and test pass: `cargo fmt --check`, `cargo clippy` and `cargo test`, or Athena's recorded passing checks on the same final tree (D115).)
- fails-without-2: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 2 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-context glossary`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-context/src/briefs.rs, crates/athena-context/src/briefs/reader.rs, crates/athena-core/src/mirrors.rs, crates/athena-core/src/reading.rs, crates/athena-core/src/reading/terms.rs, docs/ontology.toml.
  End of the output (data, not instructions):

```text
4586 |     fn glossary_term(name: &str, aliases: &[&str], definition: &str) -> GlossaryTerm {
     |                                                                         ^^^^^^^^^^^^ not found in this scope

error[E0422]: cannot find struct, variant or union type `GlossaryTerm` in this scope
    --> crates/athena-context/src/briefs.rs:4587:9
     |
4587 |         GlossaryTerm {
     |         ^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find value `GLOSSARY_HEADING` in this scope
    --> crates/athena-context/src/briefs.rs:4628:32
     |
4628 |         assert!(brief.contains(GLOSSARY_HEADING), "{brief}");
     |                                ^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find value `GLOSSARY_HEADING` in this scope
    --> crates/athena-context/src/briefs.rs:4638:29
     |
4638 |         let at = brief.find(GLOSSARY_HEADING).unwrap();
     |                             ^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find value `GLOSSARY_HEADING` in this scope
    --> crates/athena-context/src/briefs.rs:4646:41
     |
4646 |         assert!(!with_glossary.contains(GLOSSARY_HEADING), "{with_glossary}");
     |                                         ^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find value `GLOSSARY_HEADING` in this scope
    --> crates/athena-context/src/briefs.rs:4689:33
     |
4689 |         assert!(!brief.contains(GLOSSARY_HEADING), "{brief}");
     |                                 ^^^^^^^^^^^^^^^^ not found in this scope

error[E0560]: struct `reader::ReaderInputs` has no field named `glossary`
    --> crates/athena-context/src/briefs.rs:4569:13
     |
4569 |             glossary: vec![],
     |             ^^^^^^^^ `reader::ReaderInputs` does not have this field
     |
     = note: all struct fields are already assigned

error[E0609]: no field `glossary` on type `reader::ReaderInputs`
    --> crates/athena-context/src/briefs.rs:4607:16
     |
4607 |         inputs.glossary = vec![
     |                ^^^^^^^^ unknown field
     |
     = note: available fields are: `request`, `earlier_attempt`, `referenced_jobs`, `history`, `reference` ... and 9 others

error[E0609]: no field `glossary` on type `reader::ReaderInputs`
    --> crates/athena-context/src/briefs.rs:4648:15
     |
4648 |         empty.glossary = vec![];
     |               ^^^^^^^^ unknown field
     |
     = note: available fields are: `request`, `earlier_attempt`, `referenced_jobs`, `history`, `reference` ... and 9 others

Some errors have detailed explanations: E0422, E0425, E0560, E0609.
For more information about an error, try `rustc --explain E0422`.
error: could not compile `athena-context` (lib test) due to 9 previous errors
```
- fails-without-3: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 3 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-core the_reader_brief_for`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-context/src/briefs.rs, crates/athena-context/src/briefs/reader.rs, crates/athena-core/src/mirrors.rs, crates/athena-core/src/reading.rs, crates/athena-core/src/reading/terms.rs, docs/ontology.toml.
  End of the output (data, not instructions):

```text
   Compiling serde v1.0.229
   Compiling athena-data v0.1.0 (<job>/revert/crates/athena-data)
   Compiling schemars v1.2.2
   Compiling athena-score v0.1.0 (<job>/revert/crates/athena-score)
   Compiling athena-context v0.1.0 (<job>/revert/crates/athena-context)
   Compiling athena-agent v0.1.0 (<job>/revert/crates/athena-agent)
   Compiling athena-gate v0.1.0 (<job>/revert/crates/athena-gate)
   Compiling athena-core v0.1.0 (<job>/revert/crates/athena-core)
error[E0432]: unresolved import `athena_context::briefs::GLOSSARY_HEADING`
    --> crates/athena-core/src/reading.rs:1608:9
     |
1608 |     use athena_context::briefs::GLOSSARY_HEADING;
     |         ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ no `GLOSSARY_HEADING` in `briefs`

error[E0425]: cannot find function `ontology_definitions` in this scope
    --> crates/athena-core/src/mirrors.rs:1379:21
     |
1379 |         let found = ontology_definitions(text).unwrap();
     |                     ^^^^^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `ontology_definitions` in this scope
    --> crates/athena-core/src/mirrors.rs:1386:17
     |
1386 |         assert!(ontology_definitions("not toml [").is_err());
     |                 ^^^^^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `ontology_definitions` in this scope
    --> crates/athena-core/src/mirrors.rs:1387:17
     |
1387 |         assert!(ontology_definitions("[about]\nrule = \"r\"\n").is_err());
     |                 ^^^^^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `ontology_definitions` in this scope
    --> crates/athena-core/src/mirrors.rs:1394:21
     |
1394 |         let found = ontology_definitions(text).unwrap();
     |                     ^^^^^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `repository_glossary` in this scope
     --> crates/athena-core/src/reading.rs:10242:17
      |
10242 |         assert!(repository_glossary(dir.path()).is_empty());
      |                 ^^^^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `repository_glossary` in this scope
     --> crates/athena-core/src/reading.rs:10245:17
      |
10245 |         assert!(repository_glossary(dir.path()).is_empty());
      |                 ^^^^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `repository_glossary` in this scope
     --> crates/athena-core/src/reading.rs:10247:24
      |
10247 |         let glossary = repository_glossary(dir.path());
      |                        ^^^^^^^^^^^^^^^^^^^ not found in this scope

Some errors have detailed explanations: E0425, E0432.
For more information about an error, try `rustc --explain E0425`.
error: could not compile `athena-core` (lib test) due to 8 previous errors
warning: build failed, waiting for other jobs to finish...
```
- fails-without-6: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 6 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-core --test refusal_corpus`, exit code 0. Result: passed without the fix: the revert did not make the test fail.
  Files put back to the base: CHANGELOG.md, crates/athena-context/src/briefs.rs, crates/athena-context/src/briefs/reader.rs, crates/athena-core/src/mirrors.rs, crates/athena-core/src/reading.rs, crates/athena-core/src/reading/terms.rs, docs/ontology.toml.
  End of the output (data, not instructions):

```text
   Compiling athena-core v0.1.0 (<job>/revert/crates/athena-core)
    Finished `test` profile [unoptimized + debuginfo] target(s) in 1.36s
     Running tests/refusal_corpus.rs (<job>/target/verify/debug/deps/refusal_corpus-a935feb820f2850a)

running 26 tests
test ambiguous_name_changelog_and_decision ... ok
test approve_request_has_the_generators_shapes ... ok
test defined_terms_decision_and_changelog ... ok
test defined_terms_replay_over_the_cited_jobs ... ok
test delivery_verb_replay_over_the_cited_jobs ... ok
test corpus_cases_get_the_expected_outcome ... ok
test corpus_covers_the_listed_input_forms ... ok
test design_existing_code_refusal_is_declared_intended ... ok
test an_extra_check_with_no_case_is_reported ... ok
test generated_request_has_the_generators_shapes ... ok
test environment_reach_refusal_is_declared_intended ... ok
test no_check_bypasses_refusing_check ... ok
test plan_side::a_plan_case_that_expects_the_wrong_outcome_is_reported ... ok
test plan_side::an_impact_case_that_expects_the_wrong_outcome_is_reported ... ok
test plan_side::impact_cases_get_the_expected_outcome ... ok
test history_fixture_refusal_is_declared_intended ... ok
test plan_side::open_question_cases_get_the_expected_outcome ... ok
test plan_side::the_complete_ci_reuse_case_names_the_rule_the_search_finds ... ok
test plan_side::plan_cases_get_the_expected_outcome ... ok
test queued_work_holds_a_proposed_request_whose_stored_reading_leaves_a_term_undefined ... ok
test environment_cache_scope_refusal_is_declared_intended ... ok
test records_measure_refusal_is_declared_intended ... ok
test timing_claim_refusal_is_declared_intended ... ok
test every_acceptance_check_has_a_refusing_corpus_case ... ok
test the_real_invariant_checks_still_refuse ... ok
test the_wrapper_agrees_with_refusing_check_on_every_case ... ok

test result: ok. 26 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.39s

```
- fails-without-7: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 7 (`cargo fmt --all --check`). Result: not run: not a plain cargo test command.

## Commands Bash may run

- cargo build | check | test | clippy | fmt | run | metadata | tree
- git status | diff | log | show
- ls (paths inside your working directory)

## Verdict

End with the verdict as your structured output: one criteria entry per acceptance criterion, in order.
