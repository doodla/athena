# Job 20261217-073538-smq1: verify "Show delivery-verb outcome meaning to the reader via the ontology"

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

Root cause: the reader brief's glossary (repository_glossary, from docs/ontology.toml) has no entry for delivery verbs (publish, deploy, share, release), so the reader turned "publish" into a narrow file deliverable and missed the user-visible state and the .github/workflows governance file (jobs g6vy, 7bf8, 0wtc). Fix by adding an ontology term, grown from the g6vy misread, that the brief already loads; no new refusal rule.

Assumptions:
- Code survey: read crates/athena-core/src/reading/terms.rs (repository_glossary reads docs/ontology.toml through mirrors::ontology_definitions into athena_context::briefs::GlossaryTerm; AMBIGUOUS_NAMES and the test-only UNGATED_TERMS must together cover every ontology term), crates/athena-core/src/reading/outcome.rs (DELIVERY_VERBS, check_outcome_state, an existing refusal that stays unchanged) and crates/athena-context/src/briefs/reader.rs (GLOSSARY_HEADING renders the terms in the reader brief). The ontology test is crates/athena-cli/tests/ontology.rs; the cover test is ambiguous_and_ungated_terms_cover_the_ontology.
- Existing code: crates/athena-core/src/reading/terms.rs, crates/athena-core/src/reading/outcome.rs, crates/athena-context/src/briefs/reader.rs, docs/ontology.toml are extended, not replaced; the glossary path already puts defined terms in the reader brief.
- Earlier job 20261014-082328-g6vy (Pages explainer, refused because .github/workflows/pages.yml was unlisted): its code was never landed and its candidate files (pages.yml, xtask/src/site.rs, docs/design/explainer-site.md, README, .gitignore, xtask tests) are dropped from this change; a re-request of the explainer is a separate job. Its failure is addressed by the glossary term telling the reader a publish to a URL needs the workflow file listed and named.
- Earlier job 20261014-174815-7bf8 (steward and ladder) landed and passed; its minor findings (extra files, A10-1 marked Covered, one blind-spot source) are not this root cause. Its landed files are kept untouched and excluded here. The reader term for 'ladder' stays covered by STRUCTURAL_TERMS.
- Earlier job 20261017-173508-0wtc (ontology) was rejected for the Hermes definition and the product-versus-system relations. Its candidate files (docs/ontology.toml, crates/athena-cli/tests/ontology.rs, docs/decisions.md, CHANGELOG.md) exist in the repository now; this change keeps them and only appends a term. The Hermes and relation findings are out of scope here.
- Audience: Athena's reader stage, which gets the glossary, and the verifier and Sri, who judge readings of delivery requests. The new term uses the ontology rule that a term is added when it caused a misread; the sources are the three introspections above.
- Term ladder: a structural word in the request. It is quoted data in the request, and it needs no definition in this reading.
- No new refusal rule is added, so no refused-share figure applies; the existing check_outcome_state and check_governance_coverage are untouched.
- Environment: none. No CI workflow, push or PR is changed; the change reads and writes only files in the repository.

## Acceptance criteria

1. [content] docs/ontology.toml has a new [[term]] for delivery verbs (name 'publish', aliases deploy, share, release) with a definition that says the goal is a state the user can observe, such as a reachable URL, names the misread that added it, and cites the jobs and introspections as sources; it also says a workflow file under .github/workflows that does the delivery is a governance file the reading must list and name in a criterion.
2. [content] crates/athena-core/src/reading/terms.rs lists the new term in exactly one of AMBIGUOUS_NAMES or UNGATED_TERMS with a reason, and the test ambiguous_and_ungated_terms_cover_the_ontology passes, so the term list cannot drift.
3. [behavior] A new unit test in crates/athena-core/src/reading/terms.rs builds the reader brief for the request 'Publish a first explainer page on how firstmate handles work.' against the real repository root. It asserts the brief contains the Defined terms heading and the delivery-verb definition, and the test fails when the new ontology term is removed. Run: cargo test -p athena-core terms.
4. [behavior] The ontology validity test still passes with the new term (each term has definition, misread and sources; relation targets exist). Run: cargo test -p athena-cli --test ontology.
5. [content] The change adds no refusal: git diff shows no new check_ function and no change to check_outcome_state or check_governance_coverage logic.
6. [content] The root cause is named in a new appended entry in docs/decisions.md with a Provenance bullet, and in a CHANGELOG.md entry. No existing decision entry is edited.
7. [behavior] fmt, clippy and test pass: cargo fmt --check, cargo clippy, and cargo test, as recorded by Athena on the final tree.

## Expected deliverables

- docs/ontology.toml (modify)
- crates/athena-core/src/reading/terms.rs (modify)
- CHANGELOG.md (modify)
- docs/decisions.md (modify)
- crates/athena-cli/tests/ontology.rs (modify)
- crates/athena-context/src/briefs/reader.rs (modify)
- docs/decision-links.toml (modify)

## Out of scope

- Re-requesting or building the Pages explainer site, and files from job 20261014-082328-g6vy (.github/workflows/pages.yml, xtask/src/site.rs, docs/design/explainer-site.md, README.md, .gitignore, xtask/tests/policy.rs, xtask/Cargo.toml)
- Changes to the landed steward and ladder work of job 20261014-174815-7bf8, and to its files
- Fixing the Hermes definition and relations from job 20261017-173508-0wtc
- New refusal rules or changes to check_outcome_state and check_governance_coverage
- Edits to athena.toml, defaults.toml, workflows or prompt files

## User defaults that apply

- root-cause: Fix the root cause, not the symptom or the one instance that surfaced. The fault is fixed where it originates; when that lies outside the job's scope, name it and propose the fix rather than working around it. The change description names the root cause and why the change addresses it. The root-cause fix is the one focused change. Here: fixes the missing information in the reader's glossary, not one job's instance
- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: a test fails without the term and passes with it; fmt, clippy and test pass
- behavior-evidence: Acceptance criteria must check the requested behavior happening, not that types, files or wiring exist. A protection or denial test first shows the action succeeds without the protection, as the same user and in the same environment the real component runs as (root), then shows the action is refused. It fails, not skips or passes silently, if the environment cannot enforce the protection; a file mode that root bypasses is not proof. Worked examples are in docs/design/defaults-loop.md section 3.7. Here: the criterion checks the term reaches the reader brief
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.


## Planned demonstrations (round 2)

A critic accepted these demonstrations before the change was made. Judge the request and the criteria first, and run each demonstration that applies to a behavior criterion. A changed file that was not planned, or a planned file that did not change, is a finding only when it leaves a criterion unshown or adds scope.

- Criterion 1: Read the diff of docs/ontology.toml, then run the ontology test that reads the same file. The new `[[term]]` is appended after Sri. The producer's step 9 runs `cargo test -p athena-cli --test ontology` and the verifier may run it too. Run: `git diff docs/ontology.toml`. Observes: One new `[[term]]` with name = "publish" and aliases deploy, share, release. The definition says that, when a request asks to make something available to its users, the goal is a state they can observe (a page that loads at its URL, a release they can fetch) and not a file in the repository. It says a workflow file under .github/workflows that does the delivery is a governance file, listed as a deliverable and named in a criterion. It holds the BRIEF.md phrases 'the live deployed site' and 'without passing verification'. `misread` names g6vy as the publish misread, cites introspection 20261014-082423-9m1q, and names 7bf8 (2n9v) and 0wtc (d7s1) as the same class with no delivery verb. sources are BRIEF.md, D161 and D201.
- Criterion 2: Run the existing cover test. It reads the real docs/ontology.toml with include_str! (reading.rs:8345) and compares it with AMBIGUOUS_NAMES and UNGATED_TERMS. Read the terms.rs diff for the single new tuple. Run: `cargo test -p athena-core ambiguous_and_ungated_terms_cover_the_ontology`. Observes: The test passes. `publish` is in UNGATED_TERMS (array length 7) with a reason of three or more words, and is not in AMBIGUOUS_NAMES (still ["Hermes"]). The diff to terms.rs outside the test module is the one tuple, the length and a doc sentence.
- Criterion 3: Three new tests in crates/athena-core/src/reading/terms.rs call `repository_glossary(<repo root>)` and `reader_brief(&ReaderInputs{..})`. Test 1: the brief for 'Publish a first explainer page on how firstmate handles work.' contains GLOSSARY_HEADING and the line '- publish (also: deploy, share, release): ' followed by the loaded definition (whitespace-collapsed), and that definition holds 'a state they can observe' and '.github/workflows'. Test 2: for each verb in DELIVERY_VERBS the brief for '<Verb> the site', '- <verb> the site' and '1. <Verb> the report' holds the definition; each verb is a name or alias of the term. 'Fix the typo in README.md' gets no GLOSSARY_HEADING. Test 3: a temporary root whose docs/ontology.toml is the real text minus the publish block gives a glossary without publish and a brief for the g6vy request with no GLOSSARY_HEADING. Run: `cargo test -p athena-core terms`. Observes: All three new tests pass, as do the existing tests whose names contain 'terms'. The real-root brief holds the heading and the delivery definition for the g6vy request and for each alias request. The brief built from the file without the term has no heading. A request with no defined word has no section.
  Fails without the behavior: Delete the `publish` [[term]] from docs/ontology.toml: `repository_glossary` returns no publish term, the brief has no '# Defined terms in this request' section, and tests 1 and 2 fail on the heading assertion. Test 3 shows the same without editing the file.
  Test seam: Production entry points `repository_glossary` (terms.rs:24, which reads root/docs/ontology.toml through `mirrors::ontology_definitions`) and `athena_context::briefs::reader_brief` (reader.rs:486), the same two calls `read_once` makes (reading.rs:622-624). Fixture: the real docs/ontology.toml at CARGO_MANIFEST_DIR/../.. for tests 1 and 2, and a tempfile directory holding the real text minus the publish block for test 3 (tempfile is already used by reading.rs:10106). The ReaderInputs fields that do not matter get fixed values in a helper `brief_for(request, glossary)`, modelled on briefs.rs:4565-4583, with `Forecast` and `Quantiles::new` as at reading.rs:2587-2593. Both entry points exist (read); step 3 adds only the test module and helper. No double holds logic under test.
- Criterion 4: Run the ontology tests against the real docs/ontology.toml. They cover `the_ontology_file_is_sound` (structure and claim walk), `both_parsers_read_the_same_terms`, the renamed `the_ontology_defines_its_terms_with_their_meaning` with `publish` in `want`, and the new `the_publish_term_defines_a_delivery_verb_as_a_state_users_observe`. Run: `cargo test -p athena-cli --test ontology`. Observes: All pass. The new term has a definition, a misread and sources (BRIEF.md exists; D161 and D201 are headings in docs/decisions.md). `relations` is a list. Both senses pass `checked_senses` (marker on a BRIEF.md line naming deploy, `says` in the definition). No BRIEF.md line is an uncovered identifying line. The new test also shows the walk flags a definition with a `says` phrase removed and a sense with a stale marker.
  Fails without the behavior: With the term present and `publish` left out of `want`, `assert_eq!(names, BTreeSet::from(want))` fails. With the definition not holding 'the live deployed site' or 'without passing verification', or a marker not on a BRIEF.md line, `claim_problems` reports it, and the new test's controls assert that.
  Test seam: Existing test file crates/athena-cli/tests/ontology.rs (`problems` 108, `claim_problems` 231, `repo_root` 93, `term` 335) reading the real file through `repo_root()`. Exists (read); step 4 renames the pin test, adds `publish` to `want` and adds the new test using the existing helpers.
- Criterion 5: Read the crates diff for added `fn check_`, `step!(check_`, `bail!` or `Err`, and for any hunk in crates/athena-core/src/reading/outcome.rs or reading/checks.rs. The verifier also runs `cargo test -p athena-core --test refusal_corpus`, which holds the cases of every refusing check; the plan adds no case and changes no case outcome. Run: `git diff crates/`. Observes: The crates diff holds only: one UNGATED_TERMS tuple, its length and a doc sentence in terms.rs; the new `#[cfg(test)] mod tests` in terms.rs; a doc-comment change in reader.rs; the test rename, `want` and the new test in ontology.rs. No `fn check_` or `step!(check_` is added, outcome.rs and checks.rs have no hunk, and `check_outcome_state` and `check_governance_coverage` are unchanged. The refusal corpus passes. The share of past accepted readings newly refused is 0%: no input form of any rule changes.
- Criterion 6: Read the three diffs. The decisions.md hunk must be pure appended lines after D200's last line (no '-' lines), CHANGELOG.md gets one added bullet, and decision-links.toml gets one `[[link]]` before the `[[governs]]` block. Run: `git diff docs/decisions.md CHANGELOG.md docs/decision-links.toml`. Observes: A new `## D201 · ...` entry with Case, Decision, Alternatives, Tradeoff, Reversal cost and a `- **Provenance:**` bullet. The Case names the root cause (the reader's brief held no definition of the project's terms or delivery verbs when the three jobs ran, so wording became the narrowest deliverable). It names g6vy as the only delivery-verb misread, cites D161's replay for the other two, and says the Delivery line and the glossary came later and the term fills the gap their own comment names. The Decision says 'Amends D165 in prose only' and states 0% newly refused. A CHANGELOG.md bullet under [Unreleased] / Added names the same cause, the fix and the two test commands. `older = "D165" newer = "D201" status = "amended"` is in decision-links.toml. No existing entry is edited. `cargo test -p athena-core run::tests` and the mirror tests keep passing.
- Criterion 7: Run the three checks Athena runs on the final tree: `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings` and `cargo test --locked`. The verifier reads Athena's recorded checks for the same tree. Run: `cargo test --locked`. Observes: All three exit 0. The run includes the cover test, `ambiguous_name_changelog_and_decision` (refusal_corpus.rs:2102, which finds its older needles because nothing is edited), the mirror rules AppendOnly and DecisionEntries on decisions.md, `the_ontology_definitions_of_the_real_file_match_its_terms_and_hold_both_senses_of_hermes` (mirrors.rs:1420) and the reader-brief tests that use the real ontology (reading.rs:10173-10249).
  Fails without the behavior: Without the UNGATED_TERMS entry the cover test fails; without `publish` in `want` the pin fails; a D201 'Amends' phrase without its link is held before the verifier (D187); a D201 missing its Provenance bullet fails the DecisionEntries rule.
  Test seam: Workspace checks from the Checks section (fmt, clippy, test), run on the candidate tree. They exist; the new tests in terms.rs and ontology.rs are part of `cargo test --locked`.

Planned files:

- docs/ontology.toml (modify)
- crates/athena-core/src/reading/terms.rs (modify)
- crates/athena-context/src/briefs/reader.rs (modify)
- crates/athena-cli/tests/ontology.rs (modify)
- docs/decisions.md (modify)
- docs/decision-links.toml (modify)
- CHANGELOG.md (modify)

## Replay of accepted readings

Athena ran the newest accepted readings through the base and the candidate reading rules: 0 of 50 are newly refused by the candidate and were accepted by the base. This is within the allowed share, so the job is not held.

## The change

Base b2ece34ba4ec → candidate 96d757da642e. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md                               |   1 +
 crates/athena-cli/tests/ontology.rs        |  50 ++++++++++-
 crates/athena-context/src/briefs/reader.rs |   5 +-
 crates/athena-core/src/reading/terms.rs    | 138 ++++++++++++++++++++++++++++-
 docs/decision-links.toml                   |   7 ++
 docs/decisions.md                          |  48 ++++++++++
 docs/ontology.toml                         |  23 +++++
 7 files changed, 268 insertions(+), 4 deletions(-)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261217-073538-smq1/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261217-073538-smq1/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50041990327 for 96d757da642e0479b114f8f839d0ccaeb18b412a)
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50041990327 for 96d757da642e0479b114f8f839d0ccaeb18b412a)
- test: `cargo test --locked` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50041990327 for 96d757da642e0479b114f8f839d0ccaeb18b412a)
- ci-result: `not a check` passed (Check results for 96d757da642e0479b114f8f839d0ccaeb18b412a come from the CI run https://github.com/doodla/athena/actions/runs/50041990327 (847s): fmt success, clippy success, test success.)
- criteria-left-to-athena-checks: `not a check` passed (the producer left these criteria to Athena's recorded checks (fmt, clippy, the full test suite); judge them yourself from the recorded check results: fmt, clippy and test pass: cargo fmt --check, cargo clippy, and cargo test, as recorded by Athena on the final tree.)
- fails-without-3: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 3 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-core terms`, exit code 101. Result: the named test command failed without the fix (exit 101).
  Files put back to the base: CHANGELOG.md, crates/athena-context/src/briefs/reader.rs, crates/athena-core/src/reading/terms.rs, docs/decision-links.toml, docs/decisions.md, docs/ontology.toml.
  End of the output (data, not instructions):

```text
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 18 filtered out; finished in 0.00s

     Running tests/context_compression.rs (<job>/target/verify/debug/deps/context_compression-6112e9d39a3b55ee)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 5 filtered out; finished in 0.00s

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

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 4 filtered out; finished in 0.00s

     Running tests/refusal_corpus.rs (<job>/target/verify/debug/deps/refusal_corpus-a935feb820f2850a)

running 2 tests
test defined_terms_replay_over_the_cited_jobs ... ok
test defined_terms_decision_and_changelog ... ok

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 24 filtered out; finished in 0.04s

     Running tests/study_instance_split.rs (<job>/target/verify/debug/deps/study_instance_split-a2e1dc8e0fea8c56)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 12 filtered out; finished in 0.00s

error: 1 target failed:
    `-p athena-core --lib`
```
- fails-without-4: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 4 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-cli --test ontology`, exit code 101. Result: the named test command failed without the fix (exit 101).
  Files put back to the base: CHANGELOG.md, crates/athena-context/src/briefs/reader.rs, crates/athena-core/src/reading/terms.rs, docs/decision-links.toml, docs/decisions.md, docs/ontology.toml.
  End of the output (data, not instructions):

```text
     Running tests/ontology.rs (<job>/target/verify/debug/deps/ontology-853256d1979d518e)

running 31 tests
test a_dangling_relation_target_is_flagged ... ok
test a_not_part_of_claim_needs_an_existing_source ... ok
test a_duplicate_term_is_flagged ... ok
test a_marker_that_is_only_part_of_a_word_is_stale ... ok
test a_sense_in_a_file_the_term_does_not_scan_is_flagged ... ok
test a_sense_marker_equal_to_the_term_name_or_empty_is_flagged ... ok
test a_sound_file_has_no_problems ... ok
test a_sense_that_does_not_pass_both_ways_is_not_a_checked_claim ... ok
test a_sound_fixture_has_no_claim_problems ... ok
test a_source_that_does_not_exist_is_flagged ... ok
test a_term_with_empty_sources_is_flagged ... ok
test a_stale_excuse_is_flagged ... ok
test a_term_without_a_checked_claim_is_flagged ... ok
test a_well_formed_excuse_covers_an_identifying_line_that_is_not_a_sense ... ok
test an_excuse_covering_more_than_one_file_is_flagged ... ok
test a_term_without_a_sources_field_is_flagged ... ok
test an_excuse_marker_that_is_only_the_term_name_is_flagged ... ok
test an_excuse_without_a_marker_is_flagged ... ok
test an_excuse_without_a_reason_is_flagged ... ok
test an_overbroad_excuse_is_flagged ... ok
test both_parsers_read_the_same_terms ... ok
test athena_needs_its_role_and_its_program_sense ... ok
test hermes_with_only_the_tool_sense_is_flagged_until_both_senses_are_listed ... ok
test identifying_lines_are_bullets_headings_and_table_rows ... ok
test markers_match_whole_words_only ... ok
test the_ontology_defines_its_terms_with_their_meaning ... FAILED
test the_publish_term_defines_a_delivery_verb_as_a_state_users_observe ... FAILED
test the_ontology_file_is_sound ... ok
test the_real_file_claims_are_checked_against_the_sources ... ok
test a_sense_whose_marker_is_gone_from_the_source_is_flagged_for_each_seed_term ... ok
test altered_definition_is_flagged_for_each_seed_term ... ok

failures:

---- the_ontology_defines_its_terms_with_their_meaning stdout ----

thread 'the_ontology_defines_its_terms_with_their_meaning' (5927) panicked at crates/athena-cli/tests/ontology.rs:512:5:
assertion `left == right` failed
  left: {"Athena", "Hermes", "Sri", "job", "landed", "planning", "product versus system"}
 right: {"Athena", "Hermes", "Sri", "job", "landed", "planning", "product versus system", "publish"}
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace

---- the_publish_term_defines_a_delivery_verb_as_a_state_users_observe stdout ----

thread 'the_publish_term_defines_a_delivery_verb_as_a_state_users_observe' (5929) panicked at crates/athena-cli/tests/ontology.rs:339:28:
term publish is defined


failures:
    the_ontology_defines_its_terms_with_their_meaning
    the_publish_term_defines_a_delivery_verb_as_a_state_users_observe

test result: FAILED. 29 passed; 2 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.19s

error: test failed, to rerun pass `-p athena-cli --test ontology`
error: 1 target failed:
    `-p athena-cli --test ontology`
```
- fails-without-7: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 7 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test --locked`, exit code 101. Result: the named test command failed without the fix (exit 101).
  Files put back to the base: CHANGELOG.md, crates/athena-context/src/briefs/reader.rs, crates/athena-core/src/reading/terms.rs, docs/decision-links.toml, docs/decisions.md, docs/ontology.toml.
  End of the output (data, not instructions):

```text

     Running tests/run_notice.rs (<job>/target/verify/debug/deps/run_notice-e26817c8d02f1234)

running 6 tests
test go_prints_the_notice_before_the_run ... ok
test ask_yes_prints_the_notice_before_the_run ... ok
test an_unknown_or_closed_job_gets_no_notice_and_the_same_error ... ok
test approve_work_yes_prints_the_notice_before_the_run ... ok
test retry_yes_prints_the_notice_before_the_run ... ok
test json_stdout_stays_one_value_and_the_notice_goes_to_stderr ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 16.61s

     Running tests/slot_exec.rs (<job>/target/verify/debug/deps/slot_exec-d58840771132f980)

running 5 tests
test a_wrapper_without_settings_says_so_and_runs_nothing ... ok
test fmt_and_metadata_take_no_slot_even_when_every_slot_is_held ... ok
test global_flags_before_the_subcommand_still_hold_a_slot ... ok
test a_second_producer_cargo_waits_for_the_slot_then_runs ... ok
test a_wait_past_the_limit_exits_75_and_never_starts_cargo ... ok

test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.02s

     Running tests/status_build_measurement.rs (<job>/target/verify/debug/deps/status_build_measurement-5e991d8752d6b461)

running 2 tests
test status_prints_the_improvement_cycle_line_for_both_outcomes ... ok
test status_prints_the_latest_build_measurement_line ... ok

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.10s

     Running tests/status_durations.rs (<job>/target/verify/debug/deps/status_durations-49877b6766c577d0)

running 1 test
test status_prints_the_check_durations_line ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.14s

…
running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests athena_score

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests athena_testkit

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

error: 3 targets failed:
    `-p athena-cli --test mirrors`
    `-p athena-cli --test ontology`
    `-p athena-core --lib`
```

## Commands Bash may run

- cargo build | check | test | clippy | fmt | run | metadata | tree
- git status | diff | log | show
- ls (paths inside your working directory)

## Verdict

End with the verdict as your structured output: one criteria entry per acceptance criterion, in order.
