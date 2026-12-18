# Job 20261217-162035-bhbx: Write Hades design with the five cuts and put it first in line

## Request (verbatim)

> Move Hades to the front with the five cuts.
> 
> https://share.google/5w408tWIDAVjTfzRa
> 
> ---
> Relay note from the person running Athena (not Sri's words): "Hades" is Sri's request of 15 December to add Hades, the role for failure and retirement that keeps the bitter lesson in mind and cuts. The link resolves to Rich Sutton's essay "The Bitter Lesson"; Sri pasted its full text, copied verbatim at the end. "The five cuts" are the five items below, which Sri approved after three independent reviews of Athena's records, decisions and code on 17 December:
> 
> 1. Every failure becomes a new rule that refuses work, and nothing removes one. Of 657 error reviews, 651 proposed something new and none proposed a cut; retries and repeated-failure fixes took about $1,190, nearly half of all spend.
> 2. Reading rules that refuse a reading over labels and keywords (a line starting "Code survey:" naming a code path, refused 89-93 readings; a "Timeline:" line with certain words, 33-37). A setup bug that stopped 9 drain runs sat refused 2.5 days, then landed for $0.69 once reworded. Sri asked for common sense over rigid rules.
> 3. The planner and critic loop: 44% of all spend (60% in December) against about 20% for the producer; 77 jobs stopped in planning before any code ($215); `athena status` prints a keep-rule breach (planned jobs land 57% against a 64% baseline).
> 4. A critic or verifier can end a whole job by judging the request misread: 54 jobs, $114, including Sri's own request about increasing intelligence when the plan thrashes.
> 5. The queue puts Athena's own work ahead of Sri's: 61 of 63 high-priority items are self-filed, 125 November items never ran, and Sri's Hades request sat at about 159 of 203.
> 
> ---
> The essay as Sri pasted it:
> 
> The Bitter Lesson
> Rich Sutton
> March 13, 2019
> The biggest lesson that can be read from 70 years of AI research is that general methods that leverage computation are ultimately the most effective, and by a large margin. The ultimate reason for this is Moore's law, or rather its generalization of continued exponentially falling cost per unit of computation. Most AI research has been conducted as if the computation available to the agent were constant (in which case leveraging human knowledge would be one of the only ways to improve performance) but, over a slightly longer time than a typical research project, massively more computation inevitably becomes available. Seeking an improvement that makes a difference in the shorter term, researchers seek to leverage their human knowledge of the domain, but the only thing that matters in the long run is the leveraging of computation. These two need not run counter to each other, but in practice they tend to. Time spent on one is time not spent on the other. There are psychological commitments to investment in one approach or the other. And the human-knowledge approach tends to complicate methods in ways that make them less suited to taking advantage of general methods leveraging computation.  There were many examples of AI researchers' belated learning of this bitter lesson, and it is instructive to review some of the most prominent.
> 
> In computer chess, the methods that defeated the world champion, Kasparov, in 1997, were based on massive, deep search. At the time, this was looked upon with dismay by the majority of computer-chess researchers who had pursued methods that leveraged human understanding of the special structure of chess. When a simpler, search-based approach with special hardware and software proved vastly more effective, these human-knowledge-based chess researchers were not good losers. They said that ``brute force" search may have won this time, but it was not a general strategy, and anyway it was not how people played chess. These researchers wanted methods based on human input to win and were disappointed when they did not.
> 
> A similar pattern of research progress was seen in computer Go, only delayed by a further 20 years. Enormous initial efforts went into avoiding search by taking advantage of human knowledge, or of the special features of the game, but all those efforts proved irrelevant, or worse, once search was applied effectively at scale. Also important was the use of learning by self play to learn a value function (as it was in many other games and even in chess, although learning did not play a big role in the 1997 program that first beat a world champion). Learning by self play, and learning in general, is like search in that it enables massive computation to be brought to bear. Search and learning are the two most important classes of techniques for utilizing massive amounts of computation in AI research. In computer Go, as in computer chess, researchers' initial effort was directed towards utilizing human understanding (so that less search was needed) and only much later was much greater success had by embracing search and learning.
> 
> In speech recognition, there was an early competition, sponsored by DARPA, in the 1970s. Entrants included a host of special methods that took advantage of human knowledge---knowledge of words, of phonemes, of the human vocal tract, etc. On the other side were newer methods that were more statistical in nature and did much more computation, based on hidden Markov models (HMMs). Again, the statistical methods won out over the human-knowledge-based methods. This led to a major change in all of natural language processing, gradually over decades, where statistics and computation came to dominate the field. The recent rise of deep learning in speech recognition is the most recent step in this consistent direction. Deep learning methods rely even less on human knowledge, and use even more computation, together with learning on huge training sets, to produce dramatically better speech recognition systems. As in the games, researchers always tried to make systems that worked the way the researchers thought their own minds worked---they tried to put that knowledge in their systems---but it proved ultimately counterproductive, and a colossal waste of researcher's time, when, through Moore's law, massive computation became available and a means was found to put it to good use.
> 
> In computer vision, there has been a similar pattern. Early methods conceived of vision as searching for edges, or generalized cylinders, or in terms of SIFT features. But today all this is discarded. Modern deep-learning neural networks use only the notions of convolution and certain kinds of invariances, and perform much better.
> 
> This is a big lesson. As a field, we still have not thoroughly learned it, as we are continuing to make the same kind of mistakes. To see this, and to effectively resist it, we have to understand the appeal of these mistakes. We have to learn the bitter lesson that building in how we think we think does not work in the long run. The bitter lesson is based on the historical observations that 1) AI researchers have often tried to build knowledge into their agents, 2) this always helps in the short term, and is personally satisfying to the researcher, but 3) in the long run it plateaus and even inhibits further progress, and 4) breakthrough progress eventually arrives by an opposing approach based on scaling computation by search and learning. The eventual success is tinged with bitterness, and often incompletely digested, because it is success over a favored, human-centric approach.
> 
> One thing that should be learned from the bitter lesson is the great power of general purpose methods, of methods that continue to scale with increased computation even as the available computation becomes very great. The two methods that seem to scale arbitrarily in this way are search and learning.
> 
> The second general point to be learned from the bitter lesson is that the actual contents of minds are tremendously, irredeemably complex; we should stop trying to find simple ways to think about the contents of minds, such as simple ways to think about space, objects, multiple agents, or symmetries. All these are part of the arbitrary, intrinsically-complex, outside world. They are not what should be built in, as their complexity is endless; instead we should build in only the meta-methods that can find and capture this arbitrary complexity. Essential to these methods is that they can find good approximations, but the search for them should be by our methods, not by us. We want AI agents that can discover like we can, not which contain what we have discovered. Building in our discoveries only makes it harder to see how the discovering process can be done.

## Reading (accepted by the user)

Reads the request as: write down Hades (the failure and retirement role that keeps the bitter lesson in mind and cuts) with the five approved cuts as its first charter, and record that Hades goes ahead of Athena's self-filed work. The goal is a reviewed design and decision Sri can approve; the cuts themselves are built as later jobs.

Assumptions:
- Goal and audience: Sri and the verifier judge a written, approvable Hades design; implementing the five cuts in code (removing refusal rules, ending planner/critic, queue reorder) is too large for one focused change and is split into follow-up jobs.
- 'Move to the front' means priority in the request queue, recorded in design and decision; this job does not edit queue code.
- Term 'cuts': removal or relaxation of existing rules, mechanisms or spending, not new rules.
- Reading is ambiguous between design-only and full implementation; I assumed design-only per the 'small' and 'designed' defaults.
- Consumers: none found (no config deliverable).
- Existing code: docs/design/hestia.md, docs/design/job-planning.md and docs/spec.toml (OLY-2-13) are extended and referenced, not created by this job.
- Previous result: none; no earlier job is named.

## Acceptance criteria

1. [content] docs/design/hades.md exists and states Hades's role (failure and retirement, rollback, cleanup, deprecation, safe termination), the audience, and alternatives considered, citing Sutton's 'The Bitter Lesson' as the principle that general, computation-leveraging methods beat built-in human rules.
2. [content] docs/design/hades.md lists all five cuts, each with its measured evidence as given in the request (657 reviews, 651 new rules, none cuts, about $1,190; refusals of 89-93 and 33-37; 44% of spend and 77 jobs, $215; 54 jobs, $114; 61 of 63 high-priority self-filed, 125 November items unrun) labeled as relayed from Sri's three reviews, not re-measured, plus how each cut is checked once built.
3. [content] docs/design/hades.md states that the Hades request goes ahead of Athena's self-filed items, and names the rule or queue ordering (Grep crates/ for the queue-planning code by rung and age) that would enforce it, or marks it prose-only.
4. [content] A new appended entry in docs/decisions.md records the Hades decision with a Provenance bullet; no existing entry is edited. CHANGELOG.md records the job.
5. [content] The change touches only the deliverables and no file under crates/, athena.toml, defaults.toml or .github/workflows; git diff --stat shows this. Expected 0% of newly refused readings, since no refusal rule changes.
6. [behavior] cargo test and cargo clippy pass on the final tree (recorded Athena checks), including any docs/spec.toml and decision-links validation tests.

## Expected deliverables

- docs/design/hades.md (create)
- docs/decisions.md (modify)
- CHANGELOG.md (modify)
- docs/spec.toml (modify)
- docs/decision-links.toml (modify)

## Out of scope

- Code changes that implement any of the five cuts
- Editing existing entries of docs/decisions.md or anything under records/
- Changing athena.toml, defaults.toml or workflows

## User defaults that apply

- designed: Significant designs are written down with alternatives and reviewed before they are built. Here: Design written down with alternatives before any build.
- evidence: Claims cite their sources, and numbers are measured or labeled as estimates. Here: Numbers cited as relayed from Sri's reviews and labeled unmeasured by this job.
- outcome-check: The outcome is the check behind the work, not the activity done. For audience-facing quality, a fresh model reader that took no part in the work rates the live result as a newcomer, and a rating below 4 of 5 blocks completion. Prose-only: no loop code computes the rating yet. Here: Each cut has a stated check on the outcome (spend, refusal rate, landing rate).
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

- path: <state>/jobs/20261217-162035-bhbx/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261217-162035-bhbx/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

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

## criteria_check: copy the line

Report exactly one criteria_check entry per acceptance criterion, in the order below, including criteria that were already satisfied before you began. For each entry copy the line below as the entry's criterion text, character for character; do not retype, shorten, merge or reword it. Give its status (met or unmet) and your evidence: what you read or ran. A criterion with no entry is sent back.

A criterion that only Athena's own recorded checks can show (cargo fmt --check, cargo clippy, the full or workspace cargo test) is not yours to run: report it with evidence that starts with "left to Athena's checks" and it is not sent back; the verifier judges it from the recorded checks. Targeted-test criteria and every other criterion must still be reported met with evidence of what you ran or read.

docs/design/hades.md exists and states Hades's role (failure and retirement, rollback, cleanup, deprecation, safe termination), the audience, and alternatives considered, citing Sutton's 'The Bitter Lesson' as the principle that general, computation-leveraging methods beat built-in human rules.
docs/design/hades.md lists all five cuts, each with its measured evidence as given in the request (657 reviews, 651 new rules, none cuts, about $1,190; refusals of 89-93 and 33-37; 44% of spend and 77 jobs, $215; 54 jobs, $114; 61 of 63 high-priority self-filed, 125 November items unrun) labeled as relayed from Sri's three reviews, not re-measured, plus how each cut is checked once built.
docs/design/hades.md states that the Hades request goes ahead of Athena's self-filed items, and names the rule or queue ordering (Grep crates/ for the queue-planning code by rung and age) that would enforce it, or marks it prose-only.
A new appended entry in docs/decisions.md records the Hades decision with a Provenance bullet; no existing entry is edited. CHANGELOG.md records the job.
The change touches only the deliverables and no file under crates/, athena.toml, defaults.toml or .github/workflows; git diff --stat shows this. Expected 0% of newly refused readings, since no refusal rule changes.
cargo test and cargo clippy pass on the final tree (recorded Athena checks), including any docs/spec.toml and decision-links validation tests.

## Planned files left unchanged

Every file in the plan and in the expected deliverables must be changed, or you must say why it needs no change. Before you report, compare your edits with those lists. For each listed file you did not change, either change it now or add an entry to `unchanged_planned_files` in your report with its path and the reason. A listed file that is neither changed nor explained is sent back once, then flagged to the verifier as a gap.

## Checks before the verifier

After you report, Athena usually runs the configured checks (fmt, clippy and the test suite) on your work before the verifier does. A check that fails there, and did not already fail on the base, is sent back to you once, with its command, exit status and output tail, in the same send-back as any unmet criteria. A check still failing after that send-back goes to the verifier as flagged, and the verifier's own run of the checks is the verdict. The run is skipped, with a line saying so, when disk space is low, when no build slot is free, when it hits an error, or when your change holds check-tool configuration, which verification replaces with the base's.

Athena also runs each behavior criterion that names real records and gives a `status --snapshot` command, on your work tree, and records the command and its output for the verifier. It sends you back only when a line that holds the criterion's phrase prints a figure outside the stated range, or a parenthesised list of three or more job ids that all show the same value; other output is only recorded. Do not change what a command prints to satisfy this check.

## If you leave the tree unchanged

A run that leaves the tree unchanged still fails. Set `no_change` in your report, and Athena records it as the job's failure reason: `already_done` with the evidence (the file and symbol you found in place), `blocked` with the blocker, or `gave_up` with the reason. Set it to null when you changed files.

## Report

End with the producer report as your structured output.
