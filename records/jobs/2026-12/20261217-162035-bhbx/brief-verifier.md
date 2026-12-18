# Job 20261217-162035-bhbx: verify "Write Hades design with the five cuts and put it first in line"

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

## Scope

The expected deliverables list is the one statement of scope. A changed file that is not on that list is the scope finding, judged against the list and not against the wording of a criterion.

## Soundness

Would a careful senior engineer reject this approach as a crude heuristic, a special case that should be general, a guess where the code or data could be read, or a rule with obvious false positives (for example, one that matches common words)? Name every such problem, each with the simpler or more correct alternative. Judge the approach only, not style.

A blocker or major soundness finding fails the verdict like an unmet criterion, even when every criterion is met. Minor and nit findings do not.

## Replay of accepted readings

Athena ran the newest accepted readings through the base and the candidate reading rules: 0 of 50 are newly refused by the candidate and were accepted by the base. This is within 5 points of the declared share, so the job is not held.

Declared share: 0% of newly refused readings (the job is held above the declared share plus 5 points).

## The change

Base ff00321bf08c → candidate 306fb5092a86. In your working directory, `git diff HEAD~1` shows it. records/, the owner's private files, and history are absent by design; their absence is not a finding.

```text
 CHANGELOG.md         |   1 +
 docs/decisions.md    |  24 +++++++++++
 docs/design/hades.md | 111 +++++++++++++++++++++++++++++++++++++++++++++++++++
 docs/spec.toml       |   2 +-
 4 files changed, 137 insertions(+), 1 deletion(-)
```

(The diff was inlined for the verifier; it is elided in this record.)

## Evidence snapshot

Athena copied the real records when this job was dispatched into a read-only directory outside your working copy:

- path: <state>/jobs/20261217-162035-bhbx/evidence

It holds `records/` (every file under records/ at the base commit), `landings/` (the landing records) and `history.json` (the base commit and the newest 200 first-parent commits of main: hash, commit time, subject, trailers). Every check of real records, such as counting jobs, reading an earlier job's records or comparing a claim with history, uses this snapshot and not the working copy. Read it with the Read, Grep and Glob tools, or run `cargo run -p athena-cli -- status --snapshot <state>/jobs/20261217-162035-bhbx/evidence`, which prints the job counts, the history summary and the throughput section from it. It is read-only: a write to it fails. The working copy still has no records/.

## Checks Athena ran on this tree

- fmt: `cargo fmt --all --check` passed (not run: every changed path matches skip_when_only (docs/, *.md))
- clippy: `cargo clippy --all-targets --locked -- -D warnings` passed (not run: every changed path matches skip_when_only (docs/, *.md))
- test: `cargo test --locked` passed (result reused from the CI run https://github.com/doodla/athena/actions/runs/50181803343 for 306fb5092a860224b881d50b134157cb62e18378)
- ci-result: `not a check` passed (Check results for 306fb5092a860224b881d50b134157cb62e18378 come from the CI run https://github.com/doodla/athena/actions/runs/50181803343 (799s): fmt success, clippy success, test success.)
- criteria-left-to-athena-checks: `not a check` passed (the producer left these criteria to Athena's recorded checks (fmt, clippy, the full test suite); judge them yourself from the recorded check results: cargo test and cargo clippy pass on the final tree (recorded Athena checks), including any docs/spec.toml and decision-links validation tests.)

## Commands Bash may run

- cargo build | check | test | clippy | fmt | run | metadata | tree
- git status | diff | log | show
- ls (paths inside your working directory)

## Verdict

End with the verdict as your structured output: one criteria entry per acceptance criterion, in order.
