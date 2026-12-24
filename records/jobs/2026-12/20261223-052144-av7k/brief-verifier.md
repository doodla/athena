# Job 20261223-052144-av7k: verify "Match decisions that cite a changed file by basename, not path only"

## Request (verbatim)

> Priority: high
> 
> Fix the root cause of a repeated failure: The decision log is prose, and nothing links a decision to the code or behavior it governs. The prod
> 
> The same cause has produced failures in more than one job. Find the cause where it originates and fix it there, so the whole class is prevented; do not work around one instance.
> 
> First ask what information the failing stage lacked, and change the code so that information is given to it: in its brief, in the system facts it is shown, or in the inputs its reader receives. Prefer this over any rule that refuses work.
> 
> A refusal rule is allowed only when giving the stage that information cannot prevent the failure. A request that adds one must state the expected share of past accepted readings the rule would refuse.
> 
> Failure class: behavior-change-leaves-contradicting-decision-record-caught-only-at-final-verdict (20261104-153440-xf17)
> Cause: The decision log is prose, and nothing links a decision to the code or behavior it governs. The producer has no step that searches the decisions for statements the change reverses. The reading did list a docs criterion, but it gave the prod...
> Seen 7 time(s) in 7 jobs. The introspections that record it:
> Introspection 20261104-153423-esay (job 20261010-225741-yvk0); prevention it proposed: Add a check that runs before verification. Every decision in docs/decisions.md that a change reverses must either be marked "amended by" or "superseded by" a later decision, or be reworded. The check works from a small machine-readable list...
> Introspection 20261106-012825-ay9k (job 20261105-180339-w5h7); prevention it proposed: Build the help text from the same constant that sets the ceiling, so it cannot go stale. Add a test that runs `athena drain --help` and asserts it shows the current ceiling value. For other limit changes, run a check that greps the repo (co...
> Introspection 20261106-042756-h268 (job 20261102-223344-sqs9); prevention it proposed: Add a pre-verification check that runs when a job changes a behavior named in docs/decisions.md. It would find decisions that mention the changed check, command or file (by identifier, such as the claim check or BRIEF.md) and require the di...
> Introspection 20261106-191104-tvy1 (job 20261106-185252-bhjf); prevention it proposed: Add a check that runs when a job edits code or behavior covered by docs/decisions.md. It would find the existing decisions that mention the changed behavior, for example by searching for the file or check name, and fail unless each is amend...
> Introspection 20261108-010633-1v8s (job 20261108-004822-e16j); prevention it proposed: Add a code check that runs before the verifier on any job whose criteria require a removal log. It lists the removed hunks per file from the diff. It requires that every hunk falls under a bullet in the new decisions.md entry, and that ever...
> Introspection 20261217-223443-dqwx (job 20261215-091445-50y0); prevention it proposed: Add a code check that runs before the verifier. It compares a new decision's text with docs/decision-links.toml. If the entry names an earlier decision and says it amends, supersedes or takes over its duty, a matching link must exist. If th...
> Introspection 20261223-052117-bpj8 (job 20261222-194513-16t4); prevention it proposed: Add a code check before the verifier. For any job whose diff changes behavior in a file or topic that docs/decisions.md records (here priority scope), it should list the decisions that match by file or topic keyword. It should require an am...
> 
> Acceptance:
> - The root cause is named in the change description and fixed where it originates, not at one instance
> - A test fails without the change and passes with it, for the cause and not only for one job
> - fmt, clippy and test pass
> 
> Files: crates/

## Reading (accepted by the user)

Root cause: the producer is told which decisions govern its files only when a decision's text cites the full path in backticks. Decisions that name a file by basename (`ontology.rs`, `BRIEF.md`, `main.rs`), the usual form, never reach it, so reversed statements surface only at the final verdict. I will make the log scan also match basename and `path::item` citations, so the producer's governing-decisions section lists them. Prior jobs yvk0, w5h7 and sqs9 are cited as evidence only; their candidates are not retried.

Assumptions:
- Code survey: crates/athena-data/src/decision_links.rs (governing, scan, path_tokens, token_cites, Governing.from_log, ALWAYS_CITED) builds the advice list; crates/athena-context/src/briefs.rs (governing_decisions_section, producer_prompt_with_governing) renders it for the producer; crates/athena-cli/src/decisions.rs holds log tests. Order: the planned paths come from the reading, the list is read, then the log is scanned. The change adds no record or data file, so check_record_file/AnyRecord are not touched. The property is measured directly by calling the scan on a scratch log and by the rendered section.
- Goal and audience: the producer stage, and the verifier who judges its change, receive every decision that names a planned file in any common form, so the producer reconciles it in the same change. This follows the request's order: give the stage the information; no refusal rule is added.
- Failure cause fixed at origin: the existing log scan only recognises a full-path or directory-prefix backtick token. Cases in the referenced jobs cite files by name, for example the D08 snapshot, the claim check and `BRIEF.md`, so the producer saw no decision to reconcile.
- Basename matching skips ambiguous names (mod.rs, lib.rs, main.rs, tests.rs, README.md). It matches only a token with no slash, equal to a planned path's file name that is unique among the planned paths. This limits noise; the guard is an assumption and the producer may tune it.
- Existing code: crates/athena-data/src/decision_links.rs `scan`, `token_cites`, `path_tokens`, and crates/athena-context/src/briefs.rs `governing_decisions_section` are extended, not replaced; docs/decisions.md and docs/decision-links.toml are read-only inputs apart from one appended decision.
- Term ladder: not applicable; the request uses no structural term. 'Publish', 'deploy' and 'release' do not occur in the request, so no delivery sense applies.
- Consumers: none found for config; no config file changes.
- Prior jobs: 20261010-225741-yvk0, 20261105-180339-w5h7 and 20261102-223344-sqs9 are the evidence cases. Their findings (D08 not amended, stale `drain --help` ceiling, D152 scope) are the class this fix prevents; they are not redone. Their candidates' files are dropped from this change and not reopened, which is stated in out_of_scope. The only listed files overlapping their candidates are CHANGELOG.md and docs/decisions.md, which take new entries here.

## Acceptance criteria

1. [content] The root cause is named in the new CHANGELOG.md entry and in a new appended docs/decisions.md decision with a Provenance bullet: the producer is told of governing decisions only when a decision cites the full path, so decisions naming a file by basename are not shown. The entry cites the seven introspections' class.
2. [behavior] A new unit test in crates/athena-data/src/decision_links.rs runs the log scan on a scratch log whose entry cites `ontology.rs` by basename and whose planned path is crates/athena-cli/tests/ontology.rs; it expects that decision listed with from_log true. Run `cargo test -p athena-data`; the test fails without the change.
3. [behavior] Tests show ambiguous names (`mod.rs`, `lib.rs`, `main.rs`) and the always-cited files do not match by basename, and that a basename shared by two planned paths is not matched. `cargo test -p athena-data` runs them.
4. [behavior] A test in crates/athena-context/src/briefs.rs renders governing_decisions_section for a basename-cited decision and asserts the producer text lists it with the reconcile rule. Run `cargo test -p athena-context`.
5. [behavior] A test in crates/athena-data/src/decision_links.rs runs the scan on the real docs/decisions.md with planned path crates/athena-cli/tests/ontology.rs and asserts D152 is listed, so the sqs9 failure would have been shown. Run `cargo test -p athena-data`.
6. [content] The doc comment on `governing_from_log` (or the scan function) and the producer text in briefs.rs state basename matching and its exclusions; no existing path-citation test is weakened.
7. [content] No new refusal or gate is added: the diff touches no check that fails a job, and the new matches are advice with from_log true only. Expected 0% of newly refused readings.
8. [behavior] cargo fmt --check, cargo clippy and cargo test pass on the final tree (Athena's recorded checks on that tree count).

## Expected deliverables

- crates/athena-data/src/decision_links.rs (modify)
- crates/athena-context/src/briefs.rs (modify)
- CHANGELOG.md (modify)
- docs/decisions.md (modify)
- docs/decision-links.toml (modify)
- crates/athena-cli/src/decisions.rs (modify)

## Out of scope

- Adding a check that refuses or holds work on unreconciled decisions beyond the existing gate
- Machine-readable decision metadata for every decision, or a rewrite of the decision log
- Redoing jobs 20261010-225741-yvk0, 20261105-180339-w5h7 and 20261102-223344-sqs9, or keeping their candidate files (snapshot.rs, producer.rs, config.rs, drain.rs, ontology.rs and the others), which are dropped here
- Changing athena.toml, defaults.toml, workflows, or prompt files under crates/*/prompts
- Editing or removing any existing docs/decisions.md entry or anything under records/

## User defaults that apply

- outcome-check: The outcome is the check behind the work, not the activity done. For audience-facing quality, a fresh model reader that took no part in the work rates the live result as a newcomer, and a rating below 4 of 5 blocks completion. Prose-only: no loop code computes the rating yet. Here: Criteria check the producer is shown the decision for a basename citation, using the real log, not just that code exists.
- root-cause: Fix the root cause, not the symptom or the one instance that surfaced. The fault is fixed where it originates; when that lies outside the job's scope, name it and propose the fix rather than working around it. The change description names the root cause and why the change addresses it. The root-cause fix is the one focused change. Here: The fix is in the scan that feeds the producer, not at one decision or job.
- tested: Every module has passing tests; cargo test passes and clippy is clean. Here: Criteria require fmt, clippy and test to pass, with new tests failing without the change.
- changelog: (not in the defaults model) Here: BRIEF.md asks for tagged releases and a changelog, so the change records itself in CHANGELOG.md.

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.


## Planned demonstrations (round 2)

A critic accepted these demonstrations before the change was made. Judge the request and the criteria first, and run each demonstration that applies to a behavior criterion. A changed file that was not planned, or a planned file that did not change, is a finding only when it leaves a criterion unshown or adds scope.

- Criterion 1: New unit test `d223_names_the_root_cause_has_a_provenance_and_one_phrase_and_the_changelog_names_it` in crates/athena-cli/src/decisions.rs, modelled on `d187_has_a_provenance_and_one_phrase_and_the_changelog_names_it` (lines 615-637) and `the_root_cause_is_named_in_the_changelog_and_the_log` (512-534). It reads the real docs/decisions.md and CHANGELOG.md with `repo_file`, finds the `D223 · ` entry, and asserts: a `- **Provenance:**` bullet; the whitespace-normalised root-cause sentence ('The producer's list of decisions about its files read only entries that cite a file by its full path, so a decision that names the file by its file name or a trailing part of its path was not shown, and a change that reverses it was found only at the final verdict.') in the entry and in the Unreleased changelog; the class id behavior-change-leaves-contradicting-decision-record-caught-only-at-final-verdict and all seven introspection ids (esay, ay9k, h268, tvy1, 1v8s, dqwx, bpj8) in the entry; exactly one parsed hit, D219 -> D223, and no lacking target; 'D223' in Unreleased; and `link_problems` for the base log and list (D223 and its link cut off, as at decisions.rs:596-599) against the real ones is empty. Run: `cargo test -p athena-cli d223`. Observes: The test passes: D223 and the changelog bullet name the root cause and the class, the entry has its Provenance bullet and one phrase, and the link resolves.
  Fails without the behavior: Without D223, the changelog bullet or the link, `find(|e| e.starts_with("D223 · "))` panics or an assertion fails; without the link, `link_problems` reports NoLink for D219 -> D223.
  Test seam: Test over the real files through `repo_file` (decisions.rs, used at 515 and 617) and the production parsers `parse_supersessions` and `link_problems`; exists.
- Criterion 2: New unit test in the tests module of crates/athena-data/src/decision_links.rs, using the existing `log_entry` helper (line 1346), `planned` (966) and `D08_ONLY` (1339). Scratch log: D10 cites `ontology.rs`, D11 cites `ontology.rs::claim_problems`, D12 cites `ontology.rs:12`, D13 cites `tests/ontology.rs`, and D14 cites `ontology.rs` but carries 'Superseded by D90' (D90 an entry of the log). Planned: crates/athena-cli/tests/ontology.rs (ONTOLOGY, line 1333). Tree: ONTOLOGY plus crates/athena-cli/src/lib.rs and docs/decisions.md. It calls `citing_decisions_in(&log, &planned(&[ONTOLOGY]), &tree)` and expects D10, D11, D12, D13 (D14 skipped), each `Governing { paths: [ONTOLOGY], from_log: true }`. It calls `decisions_for_in(D08_ONLY, &log, ..., &tree)` and expects the same four with from_log true. It calls the unchanged `citing_decisions(&log, ...)` on the same log and expects an empty Vec (the base behaviour). Run: `cargo test -p athena-data a_decision_naming_a_planned_file_by_its_file_name_is_found`. Observes: The decisions that name the file by file name, by `::item`, by `:12` and by trailing part are listed once with the planned full path and from_log true; the entry marked superseded is skipped; the tree-less form lists nothing.
  Fails without the behavior: Without the change `token_cites("ontology.rs", ONTOLOGY)` is false (decision_links.rs:300-307), `scan` returns nothing for the log, and the new functions do not exist, so the test does not compile or finds an empty list.
  Test seam: Production entry points `citing_decisions_in` and `decisions_for_in` (added by plan step 2), called with a scratch log string and a tree Vec passed as arguments. No fake is involved; `citing_decisions` and `decisions_for` exist today (decision_links.rs:365 and 379).
- Criterion 3: New tests in decision_links.rs, all with `file_name` in their names, over `citing_decisions_in` with scratch logs. (a) `file_names_the_tree_shares_are_not_matched`: a log citing `mod.rs`, `lib.rs`, `main.rs`, `tests.rs` and `checks.rs` finds nothing for planned crates/a/src/mod.rs, crates/a/src/lib.rs, crates/a/src/main.rs, crates/a/tests.rs and crates/a/src/checks.rs when the tree holds a second file of each name (crates/b/...); the control, a tree where a name is borne once, finds the decision, which shows the tree and no hand list decides. (b) `a_file_name_shared_by_two_planned_paths_or_a_planned_new_file_is_not_matched`: planned crates/a/checks.rs and crates/b/checks.rs find nothing; planned only crates/a/checks.rs with a tree that lacks crates/b/checks.rs finds the decision; a planned new file crates/c/checks.rs next to an existing crates/a/checks.rs makes both ambiguous. (c) `the_always_cited_files_are_not_matched_by_file_name`: a log citing `CHANGELOG.md`, `decisions.md`, `decision-links.toml` with those three planned and in the tree finds nothing. (d) `a_trailing_part_matches_only_when_the_tree_has_one_file_that_ends_with_it`: `run/checks.rs` matches crates/a/src/run/checks.rs although the tree also holds crates/a/src/checks.rs; `src/lib.rs` does not match when two crates have it; `rs/checks.rs` (not cut at a `/`) and `/checks.rs` do not match. (e) `a_top_level_file_name_names_the_top_level_file`: with README.md and docs/README.md in the tree and docs/README.md planned, the token `README.md` finds nothing; planned README.md still matches it exactly. (f) `an_empty_tree_and_non_file_tokens_match_no_file_name`: an empty tree finds nothing for `ontology.rs`; tokens `reading`, `crates/`, `ontology.rs ` with a space and `*.rs` find nothing. (g) `the_real_tree_leaves_mod_lib_main_and_reconcile_ambiguous`: with the real-tree walk, a scratch log citing `mod.rs`, `lib.rs`, `main.rs` and `reconcile.rs` finds nothing for crates/athena-core/src/run/mod.rs, crates/athena-data/src/lib.rs, crates/athena-cli/src/main.rs and crates/athena-core/src/reconcile.rs. (h) `a_decision_found_by_file_name_is_never_unreconciled`: with the tree, `citing_decisions_in` lists D152 for the CITING_LOG-style scratch log citing `ontology.rs`, while `unreconciled(D08_ONLY, D08_ONLY, log, log, &changed)` stays empty, like the test at line 1525. Run: `cargo test -p athena-data file_name`. Observes: Each excluded form gives an empty list; the controls (single-bearer name, one planned path, a unique trailing part, planned README.md) give the decision; the gate returns nothing.
  Fails without the behavior: Without the tree check, (a), (b) and (d) would list a decision about another file of the same name; without the always-cited guard (c) would list one; without the empty-tree rule (f) would match. Without the change, the controls find nothing.
  Test seam: `citing_decisions_in` and `unreconciled` called on scratch log strings; for (g) the real tree from the std::fs walk helper added to the tests module by plan step 3. No fake; the helpers `log_entry`, `planned` and `D08_ONLY` exist.
- Criterion 4: New test `governing_decisions_name_a_file_cited_by_its_file_name` in crates/athena-context/src/briefs.rs, beside `governing_decisions_from_the_log_reach_the_producer_prompt_for_a_cited_file_only` (line 4228), which stays unchanged. Scratch log: D152 cites `ontology.rs` by file name only; D08 cites nothing planned. Planned: crates/athena-cli/tests/ontology.rs; tree: that path and crates/athena-cli/src/lib.rs. It calls `decisions_for_in(list, log, &planned, &tree)` and `producer_prompt_with_governing("PROMPT", &found)`, then asserts the prompt holds GOVERNING_HEADING, the line `- crates/athena-cli/tests/ontology.rs: D152\n`, the pinned reconcile-rule phrases of the neighbouring test (`Search the log for the path`, `add nothing`, `` `Amends D<m>` or `Supersedes D<m>` ``, `` `older` is D<m> ``), the new words 'file name' and 'trailing part', and 'mod.rs' (the names listed by full path only), and none of 'fails', 'sent back once', 'no check refuses', 'governs crates', as the test at 4189-4199 requires. With a tree-less `decisions_for` the same log gives no section. Run: `cargo test -p athena-context governing_decisions`. Observes: The rendered producer text lists the file-name-cited decision under the planned full path with the reconcile rule and the new wording.
  Fails without the behavior: Without the scan change `decisions_for_in` does not exist or returns empty and the prompt is just `PROMPT`, so the heading assertion fails; without the reworded paragraph the 'file name' assertion fails.
  Test seam: Production functions `decisions_for_in` (athena-data, added by plan step 2) and `producer_prompt_with_governing` (briefs.rs:1751); athena-context reaches athena-data (system facts: crate context deps data). The log and list are passed as strings. Helper `from_log` (briefs.rs:4155) exists.
- Criterion 5: New test `the_real_log_lists_d122_by_file_name_and_d152_for_the_planned_files` in decision_links.rs, next to `the_real_log_cites_d152_for_the_ontology_test` (line 1372), which stays unchanged and is also run by this filter. It uses `include_str!("../../../docs/decisions.md")` and the real tree from the walk helper (step 3). Precondition asserts: exactly one tree path ends with `/reading.rs` (crates/athena-core/src/reading.rs; Glob of the snapshot shows no other), and docs/decisions.md holds no backticked `crates/athena-core/src/reading.rs` inside D122 (lines 3011-3056: line 3054 cites `reading.rs` only by name; D122 is not phrase-superseded because D221 'Amends D122' at line 7231 and the list link D122 -> D221 is `amended`, decision-links.toml:268-271). Assertions: (1) `citing_decisions_in(log, planned [crates/athena-core/src/reading.rs], tree)` lists D122 with from_log true and paths [that path]; (2) the unchanged `citing_decisions(log, same planned)` does not list D122; (3) the tree result is a superset of the tree-less result, with every entry from_log true and paths [the planned path]; (4) for planned ONTOLOGY with the tree, D152 is listed and `phrase_superseded(log)` does not hold it (the literal half of the criterion; D152 cites the full path at docs/decisions.md:4124, so this half also holds without the change); (5) for planned crates/athena-core/src/run/mod.rs, D163, which cites `run/mod.rs` at docs/decisions.md:4567, is listed because the real tree holds one file ending `run/mod.rs`, while a scratch entry citing `reconcile.rs` is not listed for crates/athena-core/src/reconcile.rs because the tree holds three. The producer confirms (5)'s D163 claim with Grep before asserting and drops that single assertion if D163 turns out to be phrase-superseded. The decision is observed, never invented. Run: `cargo test -p athena-data the_real_log`. Observes: On the real log and real tree, the seventh introspection's case (D122 cited as `reading.rs` for crates/athena-core/src/reading.rs) is listed; D152 is listed for the ontology test; a name that three files share is not.
  Fails without the behavior: Assertion (1) fails without the change: D122 holds no full path to reading.rs, so the tree-less scan and the old code leave it out. The D152 half passes either way, and the plan says so.
  Test seam: `citing_decisions_in` and `citing_decisions` on the real log via `include_str!`, as the existing test does (decision_links.rs:1373); the real tree comes from a std::fs walk helper that plan step 3 adds to the tests module. No fake; the log is the repository's own.
- Criterion 6: Step 2 and step 4 widen the docs: the module doc (decision_links.rs:23-26), `Governing.from_log` (205-206), `scan`'s comment (309-310), `citing_decisions`' and `decisions_for`'s docs (358-364, 373-378), the new `token_names` and the new `_in` functions, and the comment of `governing_decisions_section` (briefs.rs:1691-1694) plus its producer paragraph (1733-1740). Each says a path is cited by full path, directory prefix, file name or trailing part, and lists the exclusions: a name that another file of the base tree or another planned path bears; the always-cited files; names with no `.`; an empty tree. Then `git diff` on both files shows the existing test regions (decision_links.rs 1331-1531, briefs.rs 4125-4254) with only added lines, so no path-citation test is weakened. Run: `grep -n "file name" crates/athena-data/src/decision_links.rs crates/athena-context/src/briefs.rs`. Observes: grep shows 'file name' text in both files, the doc comments name the exclusions, and the diff of the existing tests is additions only.
- Criterion 7: Run the athena-core tests with that prefix. They are the two existing pipeline tests (run/tests.rs:5104 and 5131), which still pass with the tree now read (README.md is planned; D12 cites `src/lib.rs`, which ends no planned path, so the job still lands with the verifier run once), and the new `the_producer_prompt_names_a_decision_the_log_cites_by_file_name`. The new test builds an `Athena` over a real temporary git repository with `athena_with(&repo, &state, PASSES, crate::test_support::plenty_of_space, counting(Arc::default(), None))` as `governed_job_with` does (run/tests.rs:4565-4586) and commits docs/decision-links.toml, a log in which D10 cites `reading.rs`, and crates/x/src/reading.rs with `commit_file` (370). It calls `athena.governing_decisions("HEAD", &["crates/x/src/reading.rs".into()])` and `producer_prompt_with_governing`, as run/mod.rs:1544-1550 does, and expects D10 with from_log true listed under the planned path. After a second commit adds crates/y/src/reading.rs it expects an empty list. Also run `git diff --stat` to see that only the listed files change and `grep -n "fn unreconciled\|fn decision_gate" crates/athena-data/src/decision_links.rs crates/athena-core/src/run/checks.rs` to see both outside the diff hunks, and `cargo test -p athena-core --test refusal_corpus` (the reading gate's corpus: its cases that read docs/decisions.md find D164 at line 1707, D165 at 2292 and D190 at 3918 by heading, so an appended entry changes none; I read the file and did not run it). D223 states 'expected share of past accepted readings newly refused, 0%'. Run: `cargo test -p athena-core --lib the_producer_prompt_names`. Observes: The prompt names the file-name-cited decision for a unique name and nothing for a shared one; the existing pipeline tests still land the job with one verifier run; the gate functions are not in the diff; `from_log` is true for every new match.
  Fails without the behavior: Without the change the new test's first expectation fails (`governing_decisions` finds no entry for `reading.rs`).
  Test seam: Production entry point `Athena::governing_decisions` (run/checks.rs:818, `pub(super)`, reachable from the child module `run::tests`) over a real git repository built by existing helpers `repo`, `commit_file`, `athena_with`, `counting`; the log, list and file are fixtures committed to that repository. `ls_tree` is the real git call, not a double. The new test is added by plan step 5.
- Criterion 8: Run the three Athena checks on the final tree: `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked`. Clippy points: `token_names` takes `&[String]` arguments and does not collect; no needless borrow in the tree mapping; test helpers return Vec<String>. Rustfmt formats the new tests and long strings. Run: `cargo test --locked`. Observes: All three pass on the final tree; Athena's recorded checks on that tree count.
  Fails without the behavior: A new test or doc line that does not compile or format fails them; the new tests fail if the scan is not changed.
  Test seam: The recorded checks Athena runs on the tree (fmt, clippy, test); they exist in the checks configuration.

Planned files:

- crates/athena-data/src/decision_links.rs (modify)
- crates/athena-core/src/run/checks.rs (modify)
- crates/athena-core/src/run/tests.rs (modify)
- crates/athena-context/src/briefs.rs (modify)
- CHANGELOG.md (modify)
- docs/decisions.md (modify)
- docs/decision-links.toml (modify)
- crates/athena-cli/src/decisions.rs (modify)

## Replay of accepted readings

Athena ran the newest accepted readings through the base and the candidate reading rules: 0 of 50 are newly refused by the candidate and were accepted by the base. This is within 5 points of the declared share, so the job is not held.

Declared share: 0% of newly refused readings (the job is held above the declared share plus 5 points).

## The change

Base 1eb83a7a3fa9 → candidate 1440ea3ba4fb. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md                             |   5 +
 crates/athena-cli/src/decisions.rs       |  60 +++++
 crates/athena-context/src/briefs.rs      |  53 ++++-
 crates/athena-core/src/run/checks.rs     |  16 +-
 crates/athena-core/src/run/tests.rs      |  38 ++++
 crates/athena-data/src/decision_links.rs | 367 ++++++++++++++++++++++++++++++-
 docs/decision-links.toml                 |  11 +-
 docs/decisions.md                        |  52 +++++
 8 files changed, 588 insertions(+), 14 deletions(-)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261223-052144-av7k/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261223-052144-av7k/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/51497636729 for 1440ea3ba4fb0d50d53c72fa8453d108553a5d4f)
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/51497636729 for 1440ea3ba4fb0d50d53c72fa8453d108553a5d4f)
- test: `cargo test --locked` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/51497636729 for 1440ea3ba4fb0d50d53c72fa8453d108553a5d4f)
- ci-result: `not a check` passed (Check results for 1440ea3ba4fb0d50d53c72fa8453d108553a5d4f come from the CI run https://github.com/doodla/athena/actions/runs/51497636729 (1090s): fmt success, clippy success, test success.)
- criteria-left-to-athena-checks: `not a check` passed (the producer left these criteria to Athena's recorded checks (fmt, clippy, the full test suite); judge them yourself from the recorded check results: cargo fmt --check, cargo clippy and cargo test pass on the final tree (Athena's recorded checks on that tree count).)
- fails-without-1: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 1 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-cli d223`, exit code 101. Result: the named test command failed without the fix (exit 101).
  Files put back to the base: CHANGELOG.md, crates/athena-context/src/briefs.rs, crates/athena-core/src/run/checks.rs, crates/athena-data/src/decision_links.rs, docs/decision-links.toml, docs/decisions.md.
  End of the output (data, not instructions):

```text
     Running tests/proposals.rs (<job>/target/verify/debug/deps/proposals-68ff20e96041fefb)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 5 filtered out; finished in 0.00s

     Running tests/reconcile.rs (<job>/target/verify/debug/deps/reconcile-0c029d8f17ce5e43)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 2 filtered out; finished in 0.00s

     Running tests/retry.rs (<job>/target/verify/debug/deps/retry-5ece1a434f3ded27)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 32 filtered out; finished in 0.00s

     Running tests/review.rs (<job>/target/verify/debug/deps/review-40185db28375cb05)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 9 filtered out; finished in 0.00s

     Running tests/run_notice.rs (<job>/target/verify/debug/deps/run_notice-e26817c8d02f1234)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 6 filtered out; finished in 0.00s

     Running tests/slot_exec.rs (<job>/target/verify/debug/deps/slot_exec-d58840771132f980)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 5 filtered out; finished in 0.00s

     Running tests/status_build_measurement.rs (<job>/target/verify/debug/deps/status_build_measurement-5e991d8752d6b461)

running 0 tests
…
     Running tests/version.rs (<job>/target/verify/debug/deps/version-276e63952aa0561b)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 4 filtered out; finished in 0.00s

     Running tests/watcher.rs (<job>/target/verify/debug/deps/watcher-f21fba6157db6073)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 4 filtered out; finished in 0.00s

     Running tests/work_decisions.rs (<job>/target/verify/debug/deps/work_decisions-c7914459ff01fb22)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 5 filtered out; finished in 0.00s

error: 1 target failed:
    `-p athena-cli --lib`
```
- fails-without-2: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 2 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-data a_decision_naming_a_planned_file_by_its_file_name_is_found`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-context/src/briefs.rs, crates/athena-core/src/run/checks.rs, crates/athena-data/src/decision_links.rs, docs/decision-links.toml, docs/decisions.md.
  End of the output (data, not instructions):

```text
 365 | pub fn citing_decisions(log: &str, planned: &[String]) -> Vec<Governing> {
     | ------------------------------------------------------------------------ similarly named function `citing_decisions` defined here
...
1774 |         let by_name = citing_decisions_in(log, &planned(&[reading]), &files);
     |                       ^^^^^^^^^^^^^^^^^^^
     |
help: a function with a similar name exists
     |
1774 -         let by_name = citing_decisions_in(log, &planned(&[reading]), &files);
1774 +         let by_name = citing_decisions(log, &planned(&[reading]), &files);
     |

error[E0425]: cannot find function `citing_decisions_in` in this scope
    --> crates/athena-data/src/decision_links.rs:1791:21
     |
 365 | pub fn citing_decisions(log: &str, planned: &[String]) -> Vec<Governing> {
     | ------------------------------------------------------------------------ similarly named function `citing_decisions` defined here
...
1791 |         let found = citing_decisions_in(log, &planned(&[ONTOLOGY]), &files);
     |                     ^^^^^^^^^^^^^^^^^^^
     |
help: a function with a similar name exists
     |
1791 -         let found = citing_decisions_in(log, &planned(&[ONTOLOGY]), &files);
1791 +         let found = citing_decisions(log, &planned(&[ONTOLOGY]), &files);
     |

error[E0425]: cannot find function `citing_decisions_in` in this scope
    --> crates/athena-data/src/decision_links.rs:1798:21
     |
 365 | pub fn citing_decisions(log: &str, planned: &[String]) -> Vec<Governing> {
     | ------------------------------------------------------------------------ similarly named function `citing_decisions` defined here
...
1798 |         let found = citing_decisions_in(log, &planned(&[run_mod]), &files);
     |                     ^^^^^^^^^^^^^^^^^^^
     |
help: a function with a similar name exists
     |
1798 -         let found = citing_decisions_in(log, &planned(&[run_mod]), &files);
1798 +         let found = citing_decisions(log, &planned(&[run_mod]), &files);
     |

error[E0425]: cannot find function `citing_decisions_in` in this scope
    --> crates/athena-data/src/decision_links.rs:1801:21
     |
 365 | pub fn citing_decisions(log: &str, planned: &[String]) -> Vec<Governing> {
     | ------------------------------------------------------------------------ similarly named function `citing_decisions` defined here
...
1801 |         let found = citing_decisions_in(
     |                     ^^^^^^^^^^^^^^^^^^^
     |
help: a function with a similar name exists
     |
1801 -         let found = citing_decisions_in(
1801 +         let found = citing_decisions(
     |

For more information about this error, try `rustc --explain E0425`.
error: could not compile `athena-data` (lib test) due to 23 previous errors
warning: build failed, waiting for other jobs to finish...
```
- fails-without-3: not a check. Athena ran the planned "fails without the fix" demonstration for criteria 3 on a scratch copy of the candidate with the fix reverted and the tests kept: `cargo test -p athena-data file_name`, exit code 101. Result: the named test command failed without the fix (exit 101): the test did not compile.
  Files put back to the base: CHANGELOG.md, crates/athena-context/src/briefs.rs, crates/athena-core/src/run/checks.rs, crates/athena-data/src/decision_links.rs, docs/decision-links.toml, docs/decisions.md.
  End of the output (data, not instructions):

```text
     |
 365 | pub fn citing_decisions(log: &str, planned: &[String]) -> Vec<Governing> {
     | ------------------------------------------------------------------------ similarly named function `citing_decisions` defined here
...
1774 |         let by_name = citing_decisions_in(log, &planned(&[reading]), &files);
     |                       ^^^^^^^^^^^^^^^^^^^
     |
help: a function with a similar name exists
     |
1774 -         let by_name = citing_decisions_in(log, &planned(&[reading]), &files);
1774 +         let by_name = citing_decisions(log, &planned(&[reading]), &files);
     |

error[E0425]: cannot find function `citing_decisions_in` in this scope
    --> crates/athena-data/src/decision_links.rs:1791:21
     |
 365 | pub fn citing_decisions(log: &str, planned: &[String]) -> Vec<Governing> {
     | ------------------------------------------------------------------------ similarly named function `citing_decisions` defined here
...
1791 |         let found = citing_decisions_in(log, &planned(&[ONTOLOGY]), &files);
     |                     ^^^^^^^^^^^^^^^^^^^
     |
help: a function with a similar name exists
     |
1791 -         let found = citing_decisions_in(log, &planned(&[ONTOLOGY]), &files);
1791 +         let found = citing_decisions(log, &planned(&[ONTOLOGY]), &files);
     |

error[E0425]: cannot find function `citing_decisions_in` in this scope
    --> crates/athena-data/src/decision_links.rs:1798:21
     |
 365 | pub fn citing_decisions(log: &str, planned: &[String]) -> Vec<Governing> {
     | ------------------------------------------------------------------------ similarly named function `citing_decisions` defined here
...
1798 |         let found = citing_decisions_in(log, &planned(&[run_mod]), &files);
     |                     ^^^^^^^^^^^^^^^^^^^
     |
help: a function with a similar name exists
     |
1798 -         let found = citing_decisions_in(log, &planned(&[run_mod]), &files);
1798 +         let found = citing_decisions(log, &planned(&[run_mod]), &files);
     |

error[E0425]: cannot find function `citing_decisions_in` in this scope
    --> crates/athena-data/src/decision_links.rs:1801:21
     |
 365 | pub fn citing_decisions(log: &str, planned: &[String]) -> Vec<Governing> {
     | ------------------------------------------------------------------------ similarly named function `citing_decisions` defined here
...
1801 |         let found = citing_decisions_in(
     |                     ^^^^^^^^^^^^^^^^^^^
     |
help: a function with a similar name exists
     |
1801 -         let found = citing_decisions_in(
1801 +         let found = citing_decisions(
     |

For more information about this error, try `rustc --explain E0425`.
error: could not compile `athena-data` (lib test) due to 23 previous errors
```
- fails-without-4: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 4 (`cargo test -p athena-context governing_decisions`). Result: not run: only the first few distinct commands are run.
- fails-without-5: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 5 (`cargo test -p athena-data the_real_log`). Result: not run: only the first few distinct commands are run.
- fails-without-7: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 7 (`cargo test -p athena-core --lib the_producer_prompt_names`). Result: not run: only the first few distinct commands are run.
- fails-without-8: not a check. Athena did not run the planned "fails without the fix" demonstration for criteria 8 (`cargo test --locked`). Result: not run: only the first few distinct commands are run.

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
