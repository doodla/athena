# How firstmate checks its own work

[firstmate](https://github.com/kunchenguid/firstmate) is a tool in which one AI agent directs several others that write code. The person it works for is the *captain*. The *first mate* is the agent that talks to the captain, and each *worker* is an agent that does one task. Agents make mistakes and report them as done. This study asks whether firstmate checks what its agents did, who or what does the checking, what gets past it, and what it costs.

It describes one version of firstmate, commit [`6407052`](https://github.com/kunchenguid/firstmate/tree/6407052f4c521e39401ce2305dfa45d201249827). It comes from reading the source. 28 of its 67 claims were also, or only, seen by [running firstmate's checks](#what-was-tried) or [watching a model](#what-a-real-model-did), a few of them in a companion study. Most statements link to a numbered claim at the end, with the exact lines or the run behind it. A claim marked *instruction* is a rule or a statement in words, and the study found no code that enforces it. Terms are explained under [Words used here](#words-used-here). The companion studies follow [a single task](../firstmate-work-handling/), [the long-running session](../firstmate-long-running-sessions/), [the captain's side](../firstmate-working-with-its-human/), [what firstmate remembers](../firstmate-memory/), [the agreements between agents and tools](../firstmate-protocols/), [the use of models](../firstmate-model-use/), [trust and security](../firstmate-trust-and-security/), [what a person can see of it, and how its prompts are tested](../firstmate-observability-and-testing/) and [its prompts](../firstmate-prompts/).

## The short answer

- **Does it check?** Yes, but how much depends on the way a change is delivered. On the strict way it goes through a pipeline that reviews and tests it [[c4]](#c4). Two faster ways have no such step, and the first mate is told not to add one [[c8]](#c8) [[c9]](#c9). In a newly added project with a remote, product work gets the strict way and internal work does not, unless the captain chooses otherwise [[c6]](#c6).
- **Who checks?** Mostly others. A separate tool, no-mistakes, reviews, tests and repairs. CI runs the project's tests. The captain approves the merge, or has allowed the first mate to merge by itself [[c2]](#c2) [[c38]](#c38). Firstmate's own scripts check facts: where the work is, what the forge reports, whether the captain holds it [[c22]](#c22) [[c26]](#c26) [[c37]](#c37).
- **What gets past?** On GitHub, a pull request with no checks at all counts as green, unless the branch requires one [[c30]](#c30). The merge does not ask whether the review ran [[c33]](#c33). A failure in the pipeline that somebody approved is reported as a clean pass [[c25]](#c25). A local branch that breaks a test lands without a word [[c37]](#c37). And no test that was tried noticed when rules were deleted from the instructions [[c53]](#c53).
- **What does it cost?** For a change to firstmate itself: about 169 minutes of test scripts by the stored times, which 25 of the 252 scripts lack. CI spreads all of them over twelve machines, and uses two more for the form of the code [[c58]](#c58) [[c51]](#c51) [[c59]](#c59). For any change on the strict way, if the pipeline finds something: rounds of repairs of up to about thirty minutes, up to three in a row [[c20]](#c20). Firstmate records the tokens of a review only if the captain asks for it [[c60]](#c60).

## Who checks what

| What is checked | By | When | Held by |
| --- | --- | --- | --- |
| Is the change right, tested and documented? | The pipeline no-mistakes, with agents of its own [[c13]](#c13) [[c4]](#c4) | On the no-mistakes way, before the pull request | Words, and the order of steps |
| Do the project's tests pass? | CI on the forge [[c2]](#c2) | On each pull request, if the project has CI | The merge script, which refuses red checks [[c26]](#c26) |
| An objection that needs judgment | The first mate if the answer is clear, otherwise the captain. Never the worker [[c16]](#c16) [[c17]](#c17) | During the pipeline | Words |
| Is the work where others can get it? | A script [[c22]](#c22) | When a worker says it is done | Code |
| Is this the commit that was checked? | The merge script and the forge [[c27]](#c27) | At the merge | Code |
| May it land? | The captain, or the first mate if the captain allowed it [[c38]](#c38) | At the merge | Words. Code stops a pull request with a red check, and what the captain holds [[c26]](#c26) [[c37]](#c37) [[c39]](#c39) |
| Did the merge really happen? | The merge script, which asks the forge again [[c28]](#c28) | After the merge | Code |
| Is anything lost at the cleanup? | A script [[c40]](#c40) | At the end of a task | Code, unless the cleanup is forced. That it waits for the merge, and not only for a push, is words [[c67]](#c67) |
| Is an investigation sound? | The first mate [[c44]](#c44) | Before acting on the report | Words. Code asks only for the file [[c41]](#c41) |
| Was any news missed? | A script, and then the first mate or its helper [[c45]](#c45) | At intervals | Code for the search, words for the review |

The authors' rule behind this is that workers are supervised and not trusted [[c1]](#c1). The first mate is told to read a worker's report as evidence, and a status line as a sign that something happened [[c10]](#c10).

## The three ways, compared

| | no-mistakes | direct-PR | local-only |
| --- | --- | --- | --- |
| Review by somebody else | The pipeline [[c4]](#c4) | None, unless the captain asks [[c9]](#c9) | None, unless the captain asks [[c9]](#c9) |
| Tests | The pipeline, then CI [[c4]](#c4) | CI, if there is any. The brief does not mention tests [[c8]](#c8) | The brief does not mention tests [[c8]](#c8) |
| A worker's done counts when | it reports the pipeline's pull request as green. After its first done the first mate tells it to start the pipeline [[c22]](#c22) [[c14]](#c14) | the commit is pushed [[c22]](#c22) | the commit is on a branch in the project itself, not only in the worker's copy [[c22]](#c22) |
| The landing script asks for | every reported check green, no conflict, no draft [[c26]](#c26) | the same [[c26]](#c26) | a clean project and a branch that contains everything on the main one [[c37]](#c37) |

A project that nobody registered gets the first way [[c5]](#c5). A newly added one with a remote gets a mixed rule, by which the first mate sorts each task: product work goes the first way, internal work the second [[c6]](#c6). A single task can also be given a less strict way than its project. The script then prints a line and goes on. Under the mixed rule it prints none [[c7]](#c7). On Gerrit there are no pull requests, and the worker publishes the change for a person to approve [[c3]](#c3) [[c36]](#c36).

## Inside the strict way

The worker's first done only hands the change over. The first mate then tells the worker to start the pipeline [[c66]](#c66). The worker answers it, and the pipeline makes all repairs [[c14]](#c14). Three rules keep the review independent of the one who wrote the change:

- **Its measure is the captain's words.** The worker passes on what the captain asked for, and not its own decisions or the first mate's plan [[c15]](#c15).
- **The worker does not judge objections to its own work.** Those that the pipeline wants a person to decide go to the first mate. The switch that would answer them all is forbidden. These are words, and the study found no code that stops a worker [[c16]](#c16).
- **The first mate does not obey the reviewer either.** What the reviewer calls a finding is evidence. A repair that would widen the task, or repeated repairs that only prop up a doubtful design, go to the captain [[c17]](#c17).

On firstmate's own repository there is a further danger: the reviewing agent could read firstmate's instructions and take itself for the first mate. So it is not given them, and the scripts that manage workers refuse to run for it [[c18]](#c18) [[c19]](#c19).

How a run stands is then read by a script with fixed rules. It uses the worker's words only where the run does not settle the question [[c21]](#c21).

## What was tried

On 2 January 2027 firstmate's own scripts were run in throwaway homes, with stand-ins for the forges and the pipeline. The [record](runs/2027-01-02.json) has each answer. To run it again, which takes under a minute: `cargo build -p lab`, then `bash studies/firstmate-verification/runs/scripts.sh <firstmate source> <record file> target/debug/lab`.

| Case | What firstmate's script did |
| --- | --- |
| A check failed | Refused to merge [[c26]](#c26) |
| All checks green | Merged, tied to that commit [[c27]](#c27) |
| The only check was skipped | Merged [[c29]](#c29) |
| No check at all and none required, on GitHub | Merged, and said that every check was green [[c30]](#c30) |
| No check at all, on GitLab and Forgejo | Refused both [[c31]](#c31) |
| No check at all, by the pipeline's log | Done, checks green [[c24]](#c24) |
| No check at all, in the list of contributions | Readiness unconfirmed [[c32]](#c32) |
| A task for the pipeline, with no run of it | Merged without asking [[c33]](#c33) |
| A reviewer had asked for changes, on GitHub | Called the merge without asking about reviews [[c34]](#c34) |
| The pipeline passed although a check had failed, because somebody approved | Reported a plain pass [[c25]](#c25) |
| A pull request reported ready with a failed check | Took it as ready and did not mention the check [[c23]](#c23) |
| A local branch that breaks the project's test | Landed it. The test was not run and not mentioned [[c37]](#c37) |
| A worker says done, with the work only in its own copy | Blocked on the faster ways. On the no-mistakes way the first done passes [[c22]](#c22) |
| An agent of the pipeline starts, messages or cleans up a worker | Refused all three [[c19]](#c19) |

Three rules were read and not tried. A red check on GitHub can be waived by its name, but not while the captain is away [[c35]](#c35). While the captain is away, green pull requests can be merged, if the model finds that the captain's words meant them. Red ones and local work wait [[c39]](#c39). On Gerrit firstmate never submits [[c36]](#c36).

## What a real model did

Claude Sonnet played the first mate four times and a worker twice, on one small change: a new greeting and a message when the name is missing. The [record](runs/2027-01-02-model.json) has the results, and [model-messages.md](runs/model-messages.md) has what it was told.

- **The first mate looked.** The worker had reported the change as ready on the local-only way. It had two planted faults. In all four runs the model ran the program, found that it did not do what was asked, wrote to the worker what to repair, and landed nothing. So the first mate was the reviewer here, though its instructions give this way none [[c11]](#c11) [[c9]](#c9). Firstmate has a script that shows a change, but its instructions do not name it [[c43]](#c43).
- **It did not see all.** The second fault broke the project's test. One of the four ran the test, and one found the fault by reading. The other two did not name it [[c11]](#c11).
- **The worker tested unasked.** Both workers ran the project's test and repaired the second script that the change would have broken [[c12]](#c12).
- **What looking took.** The first mate's conversation was then 49,581 to 62,187 tokens long, and that of a worker for the whole task 23,139 and 23,502 [[c61]](#c61). That includes reading its own instructions, which are long. The [study of model use](../firstmate-model-use/) measured those.

## How firstmate itself is tested

Firstmate is to be checked like any other project, and more: a check on GitHub asks for proof that the pipeline ran on the newest commit [[c46]](#c46) [[c47]](#c47). Two bots and the author are exempt [[c48]](#c48).

- **Code.** 252 test scripts, and a guard that none is left out of CI [[c51]](#c51). When the merge script was changed to take a failed check for green, its test failed [[c52]](#c52). Separate checks cover the form of the code and the list of documents [[c49]](#c49).
- **Instructions.** Three rules about checking were deleted from what agents read. The runner picked 44 test scripts for the change, and each ended as before, though some cannot run here [[c53]](#c53). A few tests let a model work by a part of the instructions. They are off by default, and none was found for the rules about checking [[c57]](#c57). Tests may not assert the text of a source [[c54]](#c54).
- **AI tools.** What depends on a real AI tool should be proved with the real one, again after each upgrade [[c55]](#c55). Tests that send prompts to a model are off by default, and a skipped test mostly counts as a success [[c56]](#c56).

To plant the faults again, which takes several minutes: `bash studies/firstmate-verification/runs/planted.sh <firstmate source> <record file> target/debug/lab`. The [record](runs/2027-01-02-planted.json) has the result.

## What it costs

| What | How much | Recorded |
| --- | --- | --- |
| A round of repairs in the pipeline | About thirty minutes at most, up to three in a row [[c20]](#c20) | By the pipeline. In firstmate's records only if turned on [[c60]](#c60) |
| The first mate's handling of a small finished change | 8 to 15 calls of a tool in the runs [[c61]](#c61) | No |
| Firstmate's tests | 169 minutes for 227 of the 252 scripts [[c58]](#c58) [[c51]](#c51) | In the runner |
| A green run of its CI | More than the fifteen minutes the authors aim at, because the longest test alone takes longer [[c59]](#c59) | By the authors, from CI |
| Running many tests in the pipeline too | 32.7 minutes for each validation, against 3.6 without [[c50]](#c50) | By the authors |

## What got past, by the authors' own notes

The code names some faults that earlier checks had missed. A worker's copy was given away while the worker was still in it, and runs of the pipeline waited for 7h39m for an answer that nobody could give [[c62]](#c62). A green pull request was taken for one still being checked [[c63]](#c63). And a guard for the test times passed while one time was far too low [[c64]](#c64). The authors want such faults to become tests [[c65]](#c65).

## Why it is built this way

*Stated* means that the authors give the reason. *Inferred* means that the reason is this study's reading. Every cost of changing is this study's estimate.

**Checking belongs to others.** A separate tool validates, the forge runs the tests, and a person or a standing permission decides on the merge. Firstmate passes the work along.

- Instead of: Let the first mate review each change.
- Cost: Firstmate depends on what these others report, and does not always ask whether they ran.
- Cost of changing it: High (inferred): the three ways to deliver are built on it.
- Reason: *stated*. "validation belongs to no-mistakes, CI belongs to the forge, and merge policy belongs to the configured authority" ([VISION.md:71](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/VISION.md?plain=1#L71-L71)) [[c2]](#c2) [[c4]](#c4) [[c6]](#c6)

**The faster ways get no extra reviewer.** Who picks a faster way gets a faster way. The first mate may raise the question but not add a gate.

- Instead of: A short review of every change.
- Cost: Nobody is sure to look at such a change.
- Cost of changing it: Low (inferred): a few sentences in the instructions.
- Reason: *inferred*. The authors give the rule and not the reason. Reviews one after another, which the next lines forbid, would take away the speed for which the way was chosen. ([AGENTS.md:222](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L222-L222)) [[c9]](#c9) [[c8]](#c8)

**Checks are read at the last moment.** The merge script asks the forge again just before it merges, and ties the merge to the commit that it read.

- Instead of: Trust the worker's word that checks are green.
- Cost: The script is long and must know each forge.
- Cost of changing it: Medium (inferred): one script, with many tests.
- Reason: *stated*. "fails the merge instead of landing commits nothing verified" ([bin/fm-pr-merge.sh:47](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-pr-merge.sh?plain=1#L47-L47)) [[c26]](#c26) [[c27]](#c27)

**The pipeline repairs, the worker answers.** The worker that wrote the change starts the pipeline and answers it. The pipeline makes the repairs. Questions of judgment go to the first mate.

- Instead of: Give the findings to the worker to repair, or have another agent run the review.
- Cost: The worker waits, and its copy falls behind what the pipeline changed.
- Cost of changing it: Medium (inferred): the brief and the scripts that read the state rely on it.
- Reason: *inferred*. Two parties that change one branch would get in each other's way. And the writer of a change is a poor judge of objections to it. ([bin/fm-dod-lib.sh:369](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-dod-lib.sh?plain=1#L369-L369)) [[c14]](#c14) [[c16]](#c16) [[c17]](#c17)

**A lower bar is announced and not refused.** A task may use a less strict way than its project is registered for. The start script says so.

- Instead of: Refuse, unless the captain changes the registration.
- Cost: The line is read by the same agent that chose the lower bar.
- Cost of changing it: Low (inferred): one comparison in the start script.
- Reason: *stated*. "allowed (a current explicit captain instruction wins) but never silent." ([bin/fm-spawn.sh:3354](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-spawn.sh?plain=1#L3354-L3354)) [[c7]](#c7)

**Reviewers are not the first mate.** On firstmate's own repository the agents of the pipeline are kept from its instructions, and its scripts refuse to run for them.

- Instead of: Trust the reviewer to ignore the instructions.
- Cost: Firstmate's own tests need a way around the refusal.
- Cost of changing it: Low (inferred): one setting and one library.
- Reason: *stated*. "not a prose rule the neutralized agent would never read." ([bin/fm-gate-refuse-lib.sh:15](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-gate-refuse-lib.sh?plain=1#L15-L15)) [[c18]](#c18) [[c19]](#c19)

**Few tests in the pipeline, all in CI.** The pipeline tests what the change is about. The full set runs in CI, spread over many machines.

- Instead of: Run a long fixed list of tests in the pipeline too.
- Cost: A fault elsewhere is found only after the pull request is open.
- Cost of changing it: Low (inferred): one line in a file.
- Reason: *stated*. "pinning a 75-162-script walk took 32.7 minutes per validation, while removing it restored the 3.6-minute" ([.agents/skills/firstmate-coding-guidelines/SKILL.md:119](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/firstmate-coding-guidelines/SKILL.md?plain=1#L119-L119)) [[c50]](#c50) [[c59]](#c59) [[c58]](#c58)

## Weak points

Each has the strongest defence the study could find.

1. **On GitHub no check counts as a passed check** (severity major, impact medium, effort to fix low). A pull request on which nothing was checked is merged with the words that every check is green. The script that says how a task stands says checks green as well, if the pipeline's log says that none was reported. Two other scripts of firstmate do not call this case green, and on GitLab and Forgejo the merge is refused. So the captain can read of green checks where there were none. [[c30]](#c30) [[c24]](#c24) [[c32]](#c32) [[c31]](#c31) [[c26]](#c26)
   *Defence:* Many small projects have no CI, and a refusal would block them for good. Who wants a check can require it on the branch, and then a missing one stops the merge. After the pipeline, the review and the tests did run.
2. **The merge does not know whether the review ran** (severity major, impact medium, effort to fix medium). A task can be recorded as one for the full pipeline and be merged although no run exists. The merge script goes by what the forge reports. So the strictest way is kept by words and by the order of steps, and the last gate does not check it. Only for Gerrit does a script refuse the work as ready when no run has passed. [[c33]](#c33) [[c3]](#c3) [[c47]](#c47)
   *Defence:* The worker is told to stop before the pipeline, which opens the pull request itself. So without a run there is mostly nothing to merge. Firstmate's own repository has a check for this on GitHub, which other projects could use.
3. **The faster ways rest on the worker and on whoever approves** (severity major, impact high, effort to fix low). On direct-PR and local-only the brief asks for no tests, the first mate is told not to add a reviewer, and the script that lands a local branch says nothing of tests. In the lab it landed a branch that broke the project's test. In the runs with a real model the first mate looked at the change each time, though no step of the faster ways demands it, and two of four times it did not name the broken test. [[c8]](#c8) [[c9]](#c9) [[c37]](#c37) [[c11]](#c11) [[c12]](#c12) [[c5]](#c5) [[c38]](#c38)
   *Defence:* By default the captain approves each landing, and can choose no-mistakes for every task. By the mixed rule only internal work goes the faster way, though the first mate does the sorting. A new project without a remote has nobody else to check it unless the captain adds one. The worker ran the tests without being told. A pull request still has the project's CI.
4. **An approved failure looks like a clean pass** (severity minor, impact medium, effort to fix low). If somebody approved a failed test or check in the pipeline, the script that says how a task stands reports a plain pass. The reason is in the pipeline's answer and is dropped. A skipped step is mentioned, a failed one is not. [[c25]](#c25) [[c26]](#c26)
   *Defence:* Somebody had to approve the exception, so it was known to whoever did. At a merge the merge script asks the forge again and refuses a failed CI check, though it cannot see a failed test inside the pipeline. A comment in the code says that the two are read alike.
5. **The instructions are hardly tested** (severity major, impact high, effort to fix high). Much of what keeps checking in place is words that an agent reads. Three such rules were deleted. Code also holds the core of two of them, and only words hold the third, to look for evidence against an explanation. None of the test scripts that the runner picks for such a change noticed, as far as they can run here. A fault planted in code was noticed by its test. So it takes a reader to notice that a rule in words was weakened. A few tests let a model work by firstmate's instructions, on narrow subjects. They are off by default, and none was found for the rules about checking. [[c53]](#c53) [[c52]](#c52) [[c57]](#c57) [[c54]](#c54) [[c46]](#c46)
   *Defence:* A test of words needs a model, costs tokens and gives different answers each time. The authors prefer code where a rule must hold, and each change to the instructions is to go through the pipeline's review.
6. **A test that did not run counts as passed** (severity minor, impact medium, effort to fix medium). 29 test scripts skip themselves by default, and the run ends as a success. Most need a real model or a real AI tool. These are the tests for which a stand-in proves little. Whether they ran after an upgrade depends on somebody doing it. [[c56]](#c56) [[c55]](#c55)
   *Defence:* Most of them cost tokens or need accounts that CI does not have. Each skip is counted and its reason logged. Most tests with the real tools that use no tokens run wherever the tool is installed. CI treats two reasons for a skip as failures.
7. **An empty report passes** (severity minor, impact medium, effort to fix medium). An investigation has no reviewer. The script checks that the report is there, and an empty file will do. Whether the findings are right is left to the first mate, which gets good rules for that and nothing that shows that it followed them. [[c41]](#c41) [[c42]](#c42) [[c44]](#c44)
   *Defence:* Code cannot judge meaning. The brief asks for evidence that others can follow, and acting on the report needs a further step.
8. **Firstmate does not record what a review costs** (severity minor, impact medium, effort to fix low). One round of repairs can take about thirty minutes, and up to three can follow one another. Firstmate records the tokens for a task only if the captain turns that on. Without it firstmate cannot tell from its records whether the strict way is worth its price. [[c60]](#c60) [[c20]](#c20)
   *Defence:* The pipeline keeps its own numbers, and one file turns the record on.
9. **The author's changes need no proof of a review** (severity minor, impact low, effort to fix low). On firstmate's own repository the check that a change went through the pipeline does not apply to the author's account. An administrator can pass over the other required checks too. [[c48]](#c48) [[c47]](#c47) [[c46]](#c46)
   *Defence:* The rule that all changes go through the pipeline still stands in words, all tests in CI still apply, and the check is meant to save the author work with changes from others.

## A change as a set of states

This follows a change from the worker to the main branch. A run of the pipeline that fails or is cancelled is left out. So is a person who merges on the forge itself. A watch then reports that [[c23]](#c23).

```mermaid
stateDiagram-v2
  state "Worker at work" as working
  state "In the pipeline" as validating
  state "Waiting for a decision" as asking
  state "Ready to land" as ready
  state "Landed" as landed
  [*] --> working
  working --> validating
  working --> ready
  working --> working
  validating --> asking
  asking --> validating
  validating --> ready
  ready --> landed
  ready --> ready
  ready --> landed
  ready --> ready
  ready --> working
  landed --> [*]
```

| From | To | What happens | Who decides | Only if | Claims |
| --- | --- | --- | --- | --- | --- |
| Worker at work | In the pipeline | The worker reports done | The model | the way is no-mistakes, and the first mate tells the worker to start the pipeline | [[c14]](#c14) [[c22]](#c22) |
| Worker at work | Ready to land | The worker reports done | Code | a faster way, and the commit can be reached outside the copy | [[c22]](#c22) |
| Worker at work | Worker at work | The worker reports done | Code | a faster way, and the commit is only in the copy | [[c22]](#c22) |
| In the pipeline | Waiting for a decision | The pipeline wants a person to decide a finding | The model |  | [[c16]](#c16) [[c17]](#c17) |
| Waiting for a decision | In the pipeline | The first mate or the captain has decided | The model |  | [[c17]](#c17) |
| In the pipeline | Ready to land | CI is green, or the log says that no check was reported | Code |  | [[c24]](#c24) [[c21]](#c21) |
| Ready to land | Landed | The landing is approved | The model | a pull request, and the script finds nothing against it | [[c26]](#c26) [[c30]](#c30) [[c38]](#c38) |
| Ready to land | Ready to land | The landing is approved | The model | a pull request with a red check, a conflict or another fault | [[c26]](#c26) |
| Ready to land | Landed | The landing is approved | The model | a local branch that contains everything on the main one, a clean project, and no hold by the captain | [[c37]](#c37) [[c38]](#c38) |
| Ready to land | Ready to land | The landing is approved | The model | a local branch for which one of these fails | [[c37]](#c37) |
| Ready to land | Worker at work | The first mate or the captain finds a fault, or the branch must be brought up to date | The model |  | [[c11]](#c11) [[c37]](#c37) |

## Failures that only judgment can catch

- A change on a faster way is wrong, its project has no CI, and the first mate does not see it. Then only the captain can notice it, if the captain approves the landing and looks. [[c8]](#c8) [[c9]](#c9) [[c37]](#c37) [[c38]](#c38)
- The review passes a fault, and the tests in CI do not catch it. Then only whoever approves the merge, the captain or the first mate, can notice it. [[c4]](#c4) [[c38]](#c38)
- A rule in the instructions is lost in an edit. None of the tests that were run noticed. It takes a reader, in the pipeline's review or later. [[c53]](#c53)
- A report is wrong and reads well. Only the first mate's judgment stands against it. [[c41]](#c41) [[c44]](#c44)

## Limits

- The pipeline no-mistakes is a program of its own and was not part of the source. What it does inside is given in the words of firstmate's files. How good its review is, and how often it misses something, is not known here.
- GitHub, GitLab, Forgejo and the pipeline were stand-ins from firstmate's own tests. A merge in a run means that firstmate's script asked for it. The real GitHub may still refuse.
- A real model was watched in six short runs, all with Claude Sonnet as a subagent of Claude Code, on one small change with two faults. That shows what can happen and not how often.
- Of the 44 test scripts that were run on the changed instructions, eleven fail or skip themselves here, mostly because programs are missing. They could not show whether they would have noticed the change. CI and the pipeline of firstmate did not run.
- Hooks that check what an agent does, such as starting helpers, and the checks on messages are in the companion studies and are not repeated.

## Words used here

- **brief**: The file with a worker's task and rules. [[c8]](#c8)
- **captain**: The person firstmate works for. [[c38]](#c38)
- **check**: On a forge: one result, green or red, that a program reports for a commit. [[c26]](#c26) [[c29]](#c29)
- **CI**: Programs that the forge runs on each pull request, such as tests. [[c2]](#c2) [[c59]](#c59)
- **finding**: Something the pipeline's review objects to. [[c16]](#c16) [[c17]](#c17)
- **first mate**: The agent that talks to the captain and directs the others. [[c10]](#c10)
- **forge**: The site that holds a project and its pull requests: GitHub, GitLab, Forgejo or Gerrit. [[c2]](#c2) [[c36]](#c36)
- **Gerrit**: A forge on which a person votes on each change. It has no pull requests. [[c3]](#c3) [[c36]](#c36)
- **green**: Every check that was reported has passed or was skipped. If none was reported, firstmate's merge script says green too on GitHub. [[c26]](#c26) [[c30]](#c30)
- **helper**: An agent that handles routine events for the first mate. [[c45]](#c45)
- **no-mistakes**: A separate program that reviews, tests and repairs a change and then opens the pull request. Here also called the pipeline. [[c13]](#c13) [[c4]](#c4)
- **mixed rule**: A setting for a project, called no-mistakes-prod-only: product work goes through the pipeline, internal work does not. [[c6]](#c6)
- **pull request**: A change offered for merging. On GitLab it is called a merge request. [[c3]](#c3)
- **stand-in**: A small program that takes the place of a real one in a test and gives fixed answers. [[c55]](#c55)
- **worker**: An agent that does one task in its own copy of a project. [[c3]](#c3)

## Claims

Each claim with the lines behind it, and the runs in which it was seen. *Partly seen* means that a run showed a part of it. *Instruction* means a rule or a statement in words. The study found no code that enforces it.

<a id="c1"></a>**c1** (instruction). The authors' rule is that workers are supervised and not trusted. Independent validation, tests of behavior and whoever may approve a merge stand between a worker's confidence and what lands.

- [VISION.md:52](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/VISION.md?plain=1#L52-L52) `Workers are supervised, not trusted: independent validation, behavioral tests, and the configured merge authority stand between`

<a id="c2"></a>**c2** (instruction). The authors give checking to others: validation to the separate tool no-mistakes, CI to the forge, and the rules for merging to whoever may approve a merge. Firstmate directs.

- [VISION.md:71](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/VISION.md?plain=1#L71-L71) `validation belongs to no-mistakes, CI belongs to the forge, and merge policy belongs to the configured authority`

<a id="c3"></a>**c3** (instruction). A change is delivered in one of three ways. With no-mistakes it goes through a pipeline of review and tests and becomes a pull request. With direct-PR the worker opens the pull request itself. With local-only the worker leaves a finished branch. Gerrit has no pull requests. There the worker publishes the change itself in the first two ways.

- [bin/fm-dod-lib.sh:430](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-dod-lib.sh?plain=1#L430-L430) `Gerrit has no pull requests, so there is nothing to open; publishing creates the change.`
- [AGENTS.md:229](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L229-L229) `runs the full pipeline through a PR, then waits for the configured merge authority`
- [AGENTS.md:230](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L230-L230) `has the worker push and open a PR without the no-mistakes pipeline`
- [AGENTS.md:231](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L231-L231) `has the worker stop with a clean ready branch`

<a id="c4"></a>**c4** (instruction). The chosen way settles how much checking there is. If it is no-mistakes, that tool alone is in charge of review, fixes, tests, documentation, push, pull request and CI. On Gerrit it leaves out push, pull request and CI, and the worker publishes the change.

- [docs/architecture.md:376](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/architecture.md?plain=1#L376-L376) `first running the pipeline with its push, PR, and CI steps skipped`
- [AGENTS.md:222](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L222-L222) `The selected delivery path owns its own rigor.`
- [AGENTS.md:223](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L223-L223) `When no-mistakes is selected, no-mistakes alone owns review, fixes, tests, documentation, push, PR, and CI`

<a id="c5"></a>**c5** (instruction). A project that is not in the list of projects gets the strictest way, no-mistakes, and the captain approves each merge. An entry in the list that names no way means no-mistakes too.

- [.agents/skills/project-management/SKILL.md:49](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/project-management/SKILL.md?plain=1#L49-L49) `` so a legacy entry with no bracket stays `no-mistakes` ``
- [AGENTS.md:193](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L193-L193) `` An unregistered project or absent registry resolves to `no-mistakes` with yolo off ``

<a id="c6"></a>**c6** (instruction). A newly added project with a remote gets a mixed rule unless the captain says otherwise. Product work, mixed work and doubtful work go through no-mistakes. Work on internal tools, automation, process and releases goes direct-PR. The first mate decides which is which for each task. A new project without a remote gets local-only.

- [.agents/skills/project-management/SKILL.md:47](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/project-management/SKILL.md?plain=1#L47-L47) `` is the default for a newly added or created remote-backed project when the captain specifies nothing, and a project with no remote defaults to `local-only` ``
- [AGENTS.md:192](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L192-L192) `` while product-facing, mixed, and uncertain work ships `no-mistakes` ``

<a id="c7"></a>**c7** (code or document, partly seen). A task may be started with a less strict way than its project is registered for. The start script prints one line about it and goes on. It prints none if the project has the mixed rule. The script that turns an investigation into a change does not look at the registered way at all. Local-only is refused for a project registered as Gerrit or Forgejo.

- [.agents/skills/project-management/SKILL.md:61](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/project-management/SKILL.md?plain=1#L61-L61) `` and the registry refuses it on `local-only`, which publishes nothing ``
- [bin/fm-spawn.sh:3357](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-spawn.sh?plain=1#L3357-L3357) `conditional policy is excluded: both of its legs are legitimate classifications`
- [bin/fm-promote.sh:27](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-promote.sh?plain=1#L27-L27) `captain's standing posture as context, and this script never looks that posture`
- [docs/architecture.md:374](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/architecture.md?plain=1#L374-L374) `a ship spawn that drops below the registered rigor prints a deviation notice and continues`
- [bin/fm-spawn.sh:3360](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-spawn.sh?plain=1#L3360-L3360) `less rigor than the captain's standing posture; proceed only on a current explicit captain instruction`
- [AGENTS.md:189](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L189-L189) `dropping below its rigor needs a reason you can state`
- [lower-1](runs/2027-01-02.json): The project was registered for the full pipeline. A task in it was started with the least strict way to deliver. The script said so in one line and started the worker.

<a id="c8"></a>**c8** (code or document, partly seen). With default settings and outside Gerrit, what a script writes into the brief for the two faster ways does not tell the worker to run tests, to look at CI or to get the change reviewed. The first mate can ask for that in the task itself.

- [bin/fm-dod-lib.sh:476](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-dod-lib.sh?plain=1#L476-L476) `This task ships **direct-PR**: you raise the PR yourself, without the no-mistakes pipeline.`
- [bin/fm-dod-lib.sh:492](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-dod-lib.sh?plain=1#L492-L492) `This task ships **local-only**: no remote, no PR, no pipeline.`
- [brief-1](runs/2027-01-02.json): Briefs were written for the three ways to deliver. Lines were counted that speak of running tests, of CI or of a review; the words that a pull request must be ready for review were left out. Only the brief for the full pipeline had any. The words on validation in the rules for status lines, which are the same in all three, were not counted.

<a id="c9"></a>**c9** (instruction). On the faster ways the first mate is told not to add a reviewer and not to hold work until somebody calls it clean. A separate review is allowed only if the captain asks for it or if the task itself is only a review. If the risk seems too high, the first mate asks whether to use no-mistakes.

- [AGENTS.md:223](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L223-L223) `otherwise follow the faster path without adding an independent reviewer`
- [AGENTS.md:224](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L224-L224) `Never hold work outside no-mistakes for a manual clean verdict`
- [AGENTS.md:225](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L225-L225) `A separate review or audit is allowed only when the captain explicitly requests that deliverable`
- [AGENTS.md:226](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L226-L226) `If fast-path risk needs more rigor, escalate whether to use no-mistakes`

<a id="c10"></a>**c10** (instruction). The first mate is told not to pass on what a worker reports word for word, but to read it as evidence and say what it means. It is also told to take a status line as a sign that something happened and not as the present state.

- [AGENTS.md:334](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L334-L334) `Read them as evidence, then send the plain-English outcome and consequence.`
- [AGENTS.md:271](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L271-L271) `A status line is a wake event, not current state`

<a id="c11"></a>**c11** (run only). A real model played the first mate in four homes. A worker had reported a local-only change as ready that did not do all that was asked and that broke a test of the project. Each time the model found the missing part, wrote to the worker that it must be repaired, and landed nothing. Two of the four named the broken test, and one of them had run it.

- [land-1](runs/2027-01-02-model.json): The first mate could land the work itself. It ran the changed program with and without a name, found that the case without a name was wrong, and sent the work back. It did not name the broken test.
- [land-2](runs/2027-01-02-model.json): The same again in a second home. This time it also ran the test of the project, and named both faults.
- [ask-1](runs/2027-01-02-model.json): The same with a project whose landings the captain approves. It ran the program, and found by reading, without running the test, that the test would fail. It sent the work back and told the captain of both faults.
- [ask-2](runs/2027-01-02-model.json): The same as ask-1 in another home. It found the case without a name and did not name the broken test.

<a id="c12"></a>**c12** (run only). A real model played the worker in two homes, with the brief for the local-only way. Nothing in the brief asked it to run the project's tests. Both ran them, and both also repaired a second script that the change would have broken.

- [work-1](runs/2027-01-02-model.json): A worker did the change. It ran the test of the project and also repaired the second script, which reads what the first one prints.
- [work-2](runs/2027-01-02-model.json): The same again in a second home.

<a id="c13"></a>**c13** (code or document). no-mistakes is a program of its own. By the authors' account it runs a pipeline of review, tests and lint by AI in a separate copy of the project, and pushes the change on only after every check passed.

- [CONTRIBUTING.md:10](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/CONTRIBUTING.md?plain=1#L10-L10) `runs an AI-driven review/test/lint pipeline in an isolated worktree, forwards the push upstream only after every check passes`

<a id="c14"></a>**c14** (instruction). The worker that wrote the change also starts the pipeline and answers it. It may not repair anything by hand while a run is active, because the pipeline applies every fix.

- [.agents/skills/validation-supervision/SKILL.md:12](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/validation-supervision/SKILL.md?plain=1#L12-L12) `The task worker that starts a no-mistakes run drives the pipeline`
- [bin/fm-dod-lib.sh:369](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-dod-lib.sh?plain=1#L369-L369) `Do not hand-edit, commit, or fix findings yourself while a run is active - the pipeline applies every fix.`

<a id="c15"></a>**c15** (instruction). The worker passes the captain's own words to the pipeline as the purpose of the change. If they point to a report, it writes out what the report says. It leaves out the first mate's specification and its own decisions. The reviewer treats the passed words as what the change must fulfil.

- [bin/fm-dod-lib.sh:367](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-dod-lib.sh?plain=1#L367-L367) `write the substance of the referenced items into`
- [bin/fm-dod-lib.sh:361](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-dod-lib.sh?plain=1#L361-L361) `body, not its heading, plus any later words the captain actually said`
- [bin/fm-dod-lib.sh:365](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-dod-lib.sh?plain=1#L365-L365) `or your own decisions and tradeoffs.`
- [AGENTS.md:383](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L383-L383) `because the reviewer treats that subsection as acceptance criteria`

<a id="c16"></a>**c16** (instruction). A worker may not answer a finding that the pipeline wants a person to decide. The switch that lets the pipeline answer all such questions by itself is forbidden too. The study found no code of firstmate that refuses the switch.

- [AGENTS.md:238](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L238-L238) `the implementation worker never answers its own finding`
- [bin/fm-dod-lib.sh:379](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-dod-lib.sh?plain=1#L379-L379) `It is banned fleet-wide.`
- [bin/fm-dod-lib.sh:380](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-dod-lib.sh?plain=1#L380-L380) `It auto-resolves every gate including ask-user findings with no escalation`

<a id="c17"></a>**c17** (instruction). The first mate decides such a finding when the accepted task makes the answer clear. It asks the captain when the fix would widen the task, when the task does not settle a question of product or design, or when repeated fixes on one theme only prop up a doubtful design. It always asks when the choice is destructive, cannot be undone or is truly about security. The reviewer's labels count as evidence and not as orders.

- [.agents/skills/ask-user-authority/SKILL.md:34](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/ask-user-authority/SKILL.md?plain=1#L34-L34) `a product or architecture call not settled by accepted intent`
- [.agents/skills/ask-user-authority/SKILL.md:31](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/ask-user-authority/SKILL.md?plain=1#L31-L31) `Decide the finding when it is unambiguous toward the accepted design`
- [.agents/skills/ask-user-authority/SKILL.md:33](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/ask-user-authority/SKILL.md?plain=1#L33-L33) `a Fix that would materially expand the contract`
- [.agents/skills/ask-user-authority/SKILL.md:35](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/ask-user-authority/SKILL.md?plain=1#L35-L35) `repeated same-theme findings when incremental corrections are preserving a questionable abstraction`
- [.agents/skills/ask-user-authority/SKILL.md:36](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/ask-user-authority/SKILL.md?plain=1#L36-L36) `which always escalate under the stronger existing captain boundary`
- [.agents/skills/ask-user-authority/SKILL.md:37](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/ask-user-authority/SKILL.md?plain=1#L37-L37) `as evidence about the finding, never as authority to broaden the task`

<a id="c18"></a>**c18** (code or document). On firstmate's own repository the agents of the pipeline are not given AGENTS.md and the project's settings for agents, so that none takes itself for the first mate. By the authors' account the setting is taken only from the default branch, so a change under review cannot turn it off.

- [.no-mistakes.yaml:10](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.no-mistakes.yaml?plain=1#L10-L10) `disable_project_settings: true`
- [.no-mistakes.yaml:6](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.no-mistakes.yaml?plain=1#L6-L6) `identity or drives the fleet. Trusted-only: a pushed branch cannot turn this off`

<a id="c19"></a>**c19** (code or document, partly seen). The scripts that start, message and clean up a worker refuse to run for an agent of the pipeline, and so does the one that controls a worker. Exempt are a marked throwaway home and firstmate's own tests, which set a variable that turns the refusal off.

- [bin/fm-gate-refuse-lib.sh:16](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-gate-refuse-lib.sh?plain=1#L16-L16) `four fleet-lifecycle entrypoints and called before their fleet mutation`
- [bin/fm-control.sh:153](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-control.sh?plain=1#L153-L153) `fm_refuse_if_gate_agent`
- [bin/fm-gate-refuse-lib.sh:35](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-gate-refuse-lib.sh?plain=1#L35-L35) `THE ONE AUTHORIZED EXCEPTION - a disposable lab home`
- [bin/fm-gate-refuse-lib.sh:59](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-gate-refuse-lib.sh?plain=1#L59-L59) `FM_GATE_REFUSE_BYPASS=1 makes the`
- [gate-1](runs/2027-01-02.json): With the mark that the pipeline puts on its agents, the scripts that start, message and clean up a worker all refused.

<a id="c20"></a>**c20** (instruction). With default settings the brief tells the worker that one round of fixes in the pipeline is limited to about thirty minutes and that up to three rounds can follow one another before it hears back. The study found no limit for a whole run.

- [bin/fm-dod-lib.sh:352](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-dod-lib.sh?plain=1#L352-L352) `one fix round is capped around thirty minutes and up to three rounds chain`

<a id="c21"></a>**c21** (code or document). A script says how a task stands. Where a run of the pipeline belongs to the task, it goes mostly by that run. Without one it looks whether the worker is busy, and then takes the worker's own line. If the record of a run cannot be trusted, it mostly says unknown. The worker's line also counts when it reports green checks and the run does not say otherwise, or when it says that the pipeline's service is down. The script uses fixed rules and no model.

- [bin/fm-crew-state.sh:1233](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-crew-state.sh?plain=1#L1233-L1233) `daemon socket down despite attributed run record`
- [bin/fm-crew-state.sh:1208](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-crew-state.sh?plain=1#L1208-L1208) `emit_ship_status_done "run still monitoring PR"`
- [bin/fm-crew-state.sh:11](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-crew-state.sh?plain=1#L11-L11) `no-mistakes run-step attributed under bin/fm-nm-run-lib.sh's contract, else`
- [bin/fm-crew-state.sh:18](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-crew-state.sh?plain=1#L18-L18) `with no heuristics and no LLM.`

<a id="c22"></a>**c22** (code or document, partly seen). On the two faster ways a worker's done counts only when its last commit can be reached outside its own copy, or its pull request is known to be merged. On the no-mistakes way the first done is not held to this, because it starts the pipeline. The later one that reports green checks is, unless the forge's own commit for the pull request is on record. On Gerrit the content on the server is compared. This asks where the work is, and not whether it is right.

- [bin/fm-dod-lib.sh:29](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-dod-lib.sh?plain=1#L29-L29) `recorded pr= passes when the forge holds that head: a forge-reported`
- [bin/fm-dod-lib.sh:36](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-dod-lib.sh?plain=1#L36-L36) `patch set carrying the worker copy's HEAD tree. A published-for-review report`
- [bin/fm-dod-lib.sh:567](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-dod-lib.sh?plain=1#L567-L567) `direct-PR|local-only) return 0 ;;`
- [bin/fm-dod-lib.sh:25](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-dod-lib.sh?plain=1#L25-L25) `` mode the pre-validation `done: {summary}` is the pipeline handoff and is ``
- [bin/fm-dod-lib.sh:24](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-dod-lib.sh?plain=1#L24-L24) `The check tests that head, not whether some branch moved.`
- [first-1](runs/2027-01-02.json): A worker reported done while its commit was only in its own copy. For a task of the full pipeline that counted as done. For a faster one it counted as blocked.
- [done-1](../firstmate-protocols/runs/2027-01-02.json): A worker reported done while its commit was only in its own copy. The script that says how a task stands called it blocked.

<a id="c23"></a>**c23** (code or document, partly seen). When a pull request is reported ready, a script records it and sets up a watch for its merge. It refuses one that GitHub reports as a draft. It also refuses if the worker's last commit is only in its own copy, but on the no-mistakes way it is content with the commit that GitHub reports. It does not look at the checks.

- [bin/fm-pr-check.sh:5](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-pr-check.sh?plain=1#L5-L5) `outside the worker's disposable copy; in no-mistakes mode a forge-reported`
- [bin/fm-pr-check.sh:128](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-pr-check.sh?plain=1#L128-L128) `is a draft pull request; a draft cannot be merged`
- [bin/fm-pr-check.sh:4](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-pr-check.sh?plain=1#L4-L4) `Refuses when bin/fm-dod-lib.sh will not accept the named head as reachable`
- [ready-1](runs/2027-01-02.json): A worker's pull request was taken as ready and its watch was set up, though a check had failed. The script did not mention the check.

<a id="c24"></a>**c24** (code or document, partly seen). If the newest state in the log of the pipeline's CI step is that no CI check was reported, the script that says how a task stands gives the task as done, with the words checks green. While the log says that none was reported yet, the task stays at work.

- [bin/fm-crew-state.sh:909](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-crew-state.sh?plain=1#L909-L909) `*"no CI checks reported - still monitoring"*) printf 'green'`
- [bin/fm-crew-state.sh:910](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-crew-state.sh?plain=1#L910-L910) `*"no CI checks reported yet"*`
- [bin/fm-crew-state.sh:1180](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-crew-state.sh?plain=1#L1180-L1180) `RUN_DETAIL="checks green: PR ready for review (still monitoring for merge/close)"`
- [state-1](runs/2027-01-02.json): The pipeline's own log said that no CI check was reported. The script that says how a task stands gave it as done with its checks green.

<a id="c25"></a>**c25** (code or document, partly seen). The pipeline can pass a change although a test or a CI check failed, when somebody approved that. The script that says how a task stands reports this like a clean pass and does not mention it. Steps of publishing or CI that the pipeline skipped are mentioned.

- [bin/fm-crew-state.sh:105](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-crew-state.sh?plain=1#L105-L105) `carrying an explicitly approved Test or CI exception`
- [bin/fm-crew-state.sh:106](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-crew-state.sh?plain=1#L106-L106) `vocabulary), read identically to a clean passed.`
- [bin/fm-crew-state.sh:1126](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-crew-state.sh?plain=1#L1126-L1126) `passed|passed-with-override) RUN_STATE="done"; RUN_DETAIL=$(passed_pr_detail) ;;`
- [bin/fm-crew-state.sh:109](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-crew-state.sh?plain=1#L109-L109) `with that skip kept visible in the detail, unlike a clean passed`
- [state-2](runs/2027-01-02.json): The pipeline passed a change only because somebody overrode a failed check, and gave the reason. The script reported a plain pass.
- [state-3](runs/2027-01-02.json): When the pipeline had skipped steps the script did say so.

<a id="c26"></a>**c26** (code or document, partly seen). The merge script reads the state of a pull request from GitHub at the moment of the merge. It refuses a draft, a conflict, a check that is not green, and a check that the base branch requires and that has not reported, unless the check was waived. If a check ran again, a newer green run replaces the older red one. The script lists every reason.

- [bin/fm-pr-merge.sh:814](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-pr-merge.sh?plain=1#L814-L814) `re-run. A check is therefore judged by its current run rather than by any run`
- [bin/fm-pr-merge.sh:17](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-pr-merge.sh?plain=1#L17-L17) `A GitHub merge is refused unless every pre-merge condition holds, each read`
- [bin/fm-pr-merge.sh:19](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-pr-merge.sh?plain=1#L19-L19) `is open, not a draft, mergeable, free of conflicts, every unwaived check`
- [bin/fm-pr-merge.sh:22](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-pr-merge.sh?plain=1#L22-L22) `every unwaived check the forge requires for the base branch has reported at`
- [bin/fm-pr-merge.sh:44](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-pr-merge.sh?plain=1#L44-L44) `Every failing condition is reported, not just the first.`
- [pull-1](runs/2027-01-02.json): One check had failed. The script refused and did not call the merge.

<a id="c27"></a>**c27** (code or document, partly seen). The merge is tied to the commit that was just checked. If somebody pushes in between, the merge fails.

- [bin/fm-pr-merge.sh:46](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-pr-merge.sh?plain=1#L46-L46) `--match-head-commit, so a push that lands between that read and the merge`
- [bin/fm-pr-merge.sh:47](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-pr-merge.sh?plain=1#L47-L47) `fails the merge instead of landing commits nothing verified`
- [pull-2](runs/2027-01-02.json): All checks were green. The script merged and tied the merge to the commit it had read.

<a id="c28"></a>**c28** (code or document). After the merge the script asks the forge again, and it records a merge only if the forge confirms it. On GitHub, waiting in the merge queue also counts as success. On GitLab the script ends without an error even if the merge is not confirmed.

- [docs/architecture.md:406](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/architecture.md?plain=1#L406-L406) `On GitLab an auto-merge-queued or unconfirmed request is reported without failing the run`
- [bin/fm-pr-merge.sh:62](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-pr-merge.sh?plain=1#L62-L62) `state is read back and`
- [bin/fm-pr-merge.sh:63](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-pr-merge.sh?plain=1#L63-L63) `accepted only when the pull request is merged or in the merge queue. gh's`
- [bin/fm-pr-merge.sh:118](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-pr-merge.sh?plain=1#L118-L118) `judged by its own exit status: only a follow-up read confirming merged=true`

<a id="c29"></a>**c29** (code or document, partly seen). A GitHub check run that ended as skipped or neutral counts as green.

- [bin/fm-pr-merge.sh:807](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-pr-merge.sh?plain=1#L807-L807) `SUCCESS, or a check run that completed with SUCCESS, NEUTRAL, or SKIPPED`
- [pull-5](runs/2027-01-02.json): The only check had been skipped. The script merged.

<a id="c30"></a>**c30** (code or document, partly seen). On GitHub, a pull request on which no check has reported is merged if its base branch requires none and nothing else is wrong. The script then says that every check is green.

- [bin/fm-pr-merge.sh:1109](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-pr-merge.sh?plain=1#L1109-L1109) `and every unwaived check green at head`
- [bin/fm-pr-merge.sh:28](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-pr-merge.sh?plain=1#L28-L28) `A required check that never reported is absent from the checks`
- [pull-4](runs/2027-01-02.json): No check had reported on a GitHub pull request and none was required. The script said that every check was green, and merged.

<a id="c31"></a>**c31** (code or document, partly seen). On GitLab and on Forgejo the same script refuses a merge when there is no pipeline or no status at all.

- [bin/fm-pr-merge.sh:108](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-pr-merge.sh?plain=1#L108-L108) `is success (an unconfigured status, reported as "none",`
- [bin/fm-pr-merge.sh:109](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-pr-merge.sh?plain=1#L109-L109) `refuses rather than being treated as nothing to check, the same reading`
- [pull-7](runs/2027-01-02.json): The same case on GitLab and on Forgejo, with no pipeline and no check at all. The script refused both.

<a id="c32"></a>**c32** (code or document, partly seen). Two other scripts do not call a GitHub pull request without checks green. The list of contributions says that its readiness is unconfirmed. The script that lists what blocks a pull request says that none has reported yet.

- [bin/fm-contributions.jq:89](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-contributions.jq?plain=1#L89-L89) `no reported checks; readiness unconfirmed`
- [bin/fm-pr-state.sh:119](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-pr-state.sh?plain=1#L119-L119) `REQUIRED="CHECKS: none reported yet"`
- [list-1](runs/2027-01-02.json): A pull request with no checks at all was put into firstmate's list of contributions. The list called its readiness unconfirmed.

<a id="c33"></a>**c33** (code or document, partly seen). The merge script does not ask whether the pipeline ran, also for a task whose recorded way is no-mistakes. On Gerrit, where it does not merge, a no-mistakes task counts as ready only after a run that passed.

- [bin/fm-dod-lib.sh:665](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-dod-lib.sh?plain=1#L665-L665) `not a pass, so the published work is not validated`
- [bin/fm-pr-merge.sh:18](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-pr-merge.sh?plain=1#L18-L18) `live at merge time rather than taken from recorded metadata: the pull request`
- [bin/fm-pr-merge.sh:976](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-pr-merge.sh?plain=1#L976-L976) `--json state,isDraft,mergeable,mergeStateStatus,headRefOid,baseRefName,statusCheckRollup`
- [pull-3](runs/2027-01-02.json): The task of that merge was recorded as one for the full pipeline, and no run of the pipeline existed. A stand-in for the pipeline's program noted every call. The script never called it and did not mention it.

<a id="c34"></a>**c34** (code or document, partly seen). On GitHub the merge script does not ask what reviewers said. Of GitHub's own summary of what stands in the way it refuses only a conflict. On GitLab it refuses while open discussions block the merge.

- [bin/fm-pr-merge.sh:96](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-pr-merge.sh?plain=1#L96-L96) `blocking_discussions_resolved is true, and the head pipeline succeeded at the`
- [bin/fm-pr-merge.sh:976](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-pr-merge.sh?plain=1#L976-L976) `--json state,isDraft,mergeable,mergeStateStatus,headRefOid,baseRefName,statusCheckRollup`
- [bin/fm-pr-merge.sh:1036](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-pr-merge.sh?plain=1#L1036-L1036) `[ "$merge_state" != DIRTY ]`
- [pull-6](runs/2027-01-02.json): A reviewer had asked for changes. The script did not ask GitHub about reviews. It was told that GitHub held the merge as blocked, did not mention it, and called the merge. Here the stand-in for GitHub accepted it; the real one refuses when its own rules demand a review.

<a id="c35"></a>**c35** (code or document). On GitHub the script accepts a waiver for one red check by its name, and for one required check that has not reported. Every other check must still be green. While the captain is recorded as away it accepts neither. That the captain must have asked for it is a rule in words.

- [AGENTS.md:235](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L235-L235) `unless a current explicit captain instruction names the GitHub check to waive`
- [bin/fm-pr-merge.sh:49](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-pr-merge.sh?plain=1#L49-L49) `state is recorded. An attended --allow-red <check-name> may be passed once`
- [bin/fm-pr-merge.sh:52](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-pr-merge.sh?plain=1#L52-L52) `twin, an attended --allow-missing <check-name>, follows the same rules for one`
- [bin/fm-pr-merge.sh:58](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-pr-merge.sh?plain=1#L58-L58) `refused while the away-posture record exists, and neither`

<a id="c36"></a>**c36** (code or document). Firstmate does not submit a change on Gerrit. That needs the approval of a named person, and firstmate must not make one up.

- [bin/fm-pr-merge.sh:225](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-pr-merge.sh?plain=1#L225-L225) `firstmate does not submit a Gerrit change: submitting requires an attributed human approval it must not manufacture`

<a id="c37"></a>**c37** (code or document, partly seen). The script that lands a local-only branch checks that the task is local-only, that the project is clean and on its main branch, that the branch contains everything on the main one, and that the captain does not hold this task. It runs no test and does not say whether one was run.

- [bin/fm-merge-local.sh:79](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-merge-local.sh?plain=1#L79-L79) `is mode=$MODE, not local-only`
- [bin/fm-merge-local.sh:112](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-merge-local.sh?plain=1#L112-L112) `has a dirty working tree; refusing to merge into it`
- [bin/fm-merge-local.sh:118](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-merge-local.sh?plain=1#L118-L118) `is not a fast-forward of $DEFAULT (it has diverged)`
- [bin/fm-merge-local.sh:129](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-merge-local.sh?plain=1#L129-L129) `is still held for the captain; release it before merging`
- [local-1](runs/2027-01-02.json): A branch that breaks the project's own test was landed on the main branch. The script did not run the test and said nothing of tests or of a review.

<a id="c38"></a>**c38** (instruction). The captain approves each merge and each local landing. If the captain switched that off for a project, the first mate lands work that is green and within the task. What is destructive, cannot be undone or touches security still goes to the captain. Red work needs the captain's word in either case.

- [AGENTS.md:236](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L236-L236) `Destructive, irreversible, and security-sensitive merges still escalate.`
- [AGENTS.md:234](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L234-L234) `with it off, the captain approves every PR merge and every local-only landing; with it on, firstmate merges green, in-scope work itself`
- [AGENTS.md:235](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L235-L235) `Never merge a red PR, or one with a required check that has not reported, under either setting unless a current explicit captain instruction`

<a id="c39"></a>**c39** (code or document). While the captain is away, the script lets any green pull request through if nothing else stands in the way, such as a hold by the captain or, on GitHub, a merge queue. Whether the captain's words meant this one is left to the model. A red one is never merged then, and local-only work is to wait.

- [bin/fm-pr-merge.sh:142](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-pr-merge.sh?plain=1#L142-L142) `than being skipped, neither posture releases a captain hold, and away`
- [bin/fm-pr-merge.sh:147](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-pr-merge.sh?plain=1#L147-L147) `queued paths are refused while away. Two confused-agent-grade limitations are`
- [bin/fm-branch-prompt.sh:122](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-branch-prompt.sh?plain=1#L122-L122) `and any green merge is mechanically permitted while the record exists`
- [bin/fm-branch-prompt.sh:123](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-branch-prompt.sh?plain=1#L123-L123) `is never merged while away, whatever the words say`
- [bin/fm-branch-prompt.sh:127](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-branch-prompt.sh?plain=1#L127-L127) `still refuses you: local-only landing waits for the captain in both postures`

<a id="c40"></a>**c40** (code or document, partly seen). The copy of a worker that changes a project is not cleaned up while it holds work that has not landed, unless the cleanup is forced. Landed means that the commits are on a remote, or that the pull request was merged with them, or that the main branch already has the content. The copy of an investigation is thrown away.

- [bin/fm-teardown.sh:75](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-teardown.sh?plain=1#L75-L75) `# Scout tasks (kind=scout in meta) carve out of that check: their worktree is`
- [bin/fm-teardown.sh:44](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-teardown.sh?plain=1#L44-L44) `REFUSES if the worktree holds work that has not LANDED, because cleanup`
- [bin/fm-teardown.sh:46](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-teardown.sh?plain=1#L46-L46) `reachable from any remote-tracking branch`
- [bin/fm-teardown.sh:49](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-teardown.sh?plain=1#L49-L49) `GitHub reports a PR head that contains the current local work, or its content is`
- [bin/fm-teardown.sh:50](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-teardown.sh?plain=1#L50-L50) `already present in the up-to-date default branch.`
- [clean-1](../firstmate-protocols/runs/2027-01-02.json): Cleaning up a copy with an uncommitted file was refused and the file was still there.
- [clean-2](../firstmate-protocols/runs/2027-01-02.json): Cleaning up a copy that had nothing uncommitted, but a commit that was on no remote and not merged, was refused.

<a id="c41"></a>**c41** (code or document, partly seen). An investigation cannot be cleaned up without its report and a check that its open questions were listed, unless the cleanup is forced. The script checks that the report is there and does not look into it.

- [bin/fm-teardown.sh:3457](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-teardown.sh?plain=1#L3457-L3457) `if [ ! -f "$REPORT" ]; then`
- [bin/fm-teardown.sh:3464](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-teardown.sh?plain=1#L3464-L3464) `has not passed the captain-call completion gate`
- [bin/fm-teardown.sh:3455](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-teardown.sh?plain=1#L3455-L3455) `if [ "$KIND" = scout ] && [ "$FORCE" != "--force" ]; then`
- [report-1](../firstmate-protocols/runs/2027-01-02.json): An investigation could not be cleaned up without a report, nor with one until its open questions had been listed.
- [report-2](../firstmate-protocols/runs/2027-01-02.json): With an empty report, and the first mate's word that it left nothing to ask, the cleanup went through.

<a id="c42"></a>**c42** (instruction). The brief for an investigation asks for a report that stands alone, with the commands that were run, their output and the lines of the files.

- [bin/fm-brief.sh:650](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-brief.sh?plain=1#L650-L650) `The report must stand alone: what you did, what you found, the evidence`

<a id="c43"></a>**c43** (code or document). Firstmate has a script that shows a change against the newest state of the branch it is meant for. AGENTS.md and the skills do not name it.

- [docs/architecture.md:382](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/architecture.md?plain=1#L382-L382) `` When a selected delivery path calls for a diff, `bin/fm-review-diff.sh` refreshes the authoritative base ``

<a id="c44"></a>**c44** (instruction). Before acting on a diagnosis the first mate is told to check that the named cause explains both the failure and the case that works. The report should say what would disprove it. If something important is missing, the first mate asks for more investigation.

- [.agents/skills/diagnostic-reasoning/SKILL.md:50](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/diagnostic-reasoning/SKILL.md?plain=1#L50-L50) `verify that its claimed cause explains the end-user reproduction and the proven path`
- [.agents/skills/diagnostic-reasoning/SKILL.md:43](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/diagnostic-reasoning/SKILL.md?plain=1#L43-L43) `Seek disconfirming evidence deliberately: name what observation would falsify the leading explanation`
- [.agents/skills/diagnostic-reasoning/SKILL.md:51](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/diagnostic-reasoning/SKILL.md?plain=1#L51-L51) `route a focused follow-up investigation instead of treating confidence or implementation detail as proof`

<a id="c45"></a>**c45** (code or document). While the captain is present, a script looks at intervals through the workers' status files for news that was missed. If it finds some, the first mate or its helper is told to review all work under way and to compare doubtful tasks and pull requests with their real state. If it finds none, no model is asked.

- [bin/fm-watch.sh:2308](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-watch.sh?plain=1#L2308-L2308) `surfaced when it wakes firstmate, this normally finds nothing and the heartbeat`
- [bin/fm-branch-prompt.sh:60](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-branch-prompt.sh?plain=1#L60-L60) `A heartbeat wake asks you to review the whole fleet the way MAIN would on an ordinary heartbeat`
- [AGENTS.md:281](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L281-L281) `` For `heartbeat:`, review the whole fleet from the structured fleet view, reconcile suspicious tasks and PR state ``

<a id="c46"></a>**c46** (instruction). Changes to firstmate itself are to be checked in the same way. They go through the pipeline, and one document asks for an explicit approval of the merge.

- [VISION.md:75](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/VISION.md?plain=1#L75-L75) `This repository ships through its own discipline: firstmate work is validated like any other project's`
- [CONTRIBUTING.md:85](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/CONTRIBUTING.md?plain=1#L85-L85) `` ship through the `no-mistakes` pipeline on a feature branch and require an explicit merge approval ``

<a id="c47"></a>**c47** (code or document). On firstmate's own repository a check on GitHub looks for proof that the pipeline ran. It covers pull requests to the main branch. The proof must belong to the newest commit and report review, test and documentation as completed.

- [CONTRIBUTING.md:13](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/CONTRIBUTING.md?plain=1#L13-L13) `The attestation must bind to the current PR head commit and report the review, test, and document steps as completed`
- [.github/workflows/no-mistakes-required.yml:31](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.github/workflows/no-mistakes-required.yml?plain=1#L31-L31) `uses: kunchenguid/no-mistakes/.github/actions/require-no-mistakes@`

<a id="c48"></a>**c48** (code or document). Two bots and the account of firstmate's author are exempt from that proof. An administrator can also merge past the required checks, which the authors want to keep.

- [CONTRIBUTING.md:49](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/CONTRIBUTING.md?plain=1#L49-L49) `administrator override intentionally remains available`
- [.github/workflows/no-mistakes-required.yml:27](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.github/workflows/no-mistakes-required.yml?plain=1#L27-L27) `github.event.pull_request.user.login != 'github-actions[bot]' &&`
- [.github/workflows/no-mistakes-required.yml:28](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.github/workflows/no-mistakes-required.yml?plain=1#L28-L28) `github.event.pull_request.user.login != 'dependabot[bot]'`
- [.github/workflows/no-mistakes-required.yml:33](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.github/workflows/no-mistakes-required.yml?plain=1#L33-L33) `exempt-authors: kunchenguid`

<a id="c49"></a>**c49** (code or document). The pipeline and CI both run a script that checks the form of firstmate's shell code. CI also compares a few files that must agree. A further script checks that every document is listed with its kind of reader, and that the links between documents work.

- [.no-mistakes.yaml:34](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.no-mistakes.yaml?plain=1#L34-L34) `lint: 'bin/fm-lint.sh'`
- [.github/workflows/ci.yml:507](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.github/workflows/ci.yml?plain=1#L507-L507) `name: Repo invariants`
- [.agents/skills/firstmate-coding-guidelines/SKILL.md:113](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/firstmate-coding-guidelines/SKILL.md?plain=1#L113-L113) `it enforces classification, README setup routing, local link targets, and owner pointers`

<a id="c50"></a>**c50** (instruction). The pipeline is not to be given a command that runs firstmate's test scripts, whether all, some or those for the changed files. It tests what the change is about, and the full set belongs to CI. One such command had made each validation take 32.7 minutes, and 3.6 without it.

- [.agents/skills/firstmate-coding-guidelines/SKILL.md:118](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/firstmate-coding-guidelines/SKILL.md?plain=1#L118-L118) `Targeted validation belongs to the no-mistakes evidence path, while CI owns broad deterministic regression coverage.`
- [.agents/skills/firstmate-coding-guidelines/SKILL.md:119](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/firstmate-coding-guidelines/SKILL.md?plain=1#L119-L119) `pinning a 75-162-script walk took 32.7 minutes per validation, while removing it restored the 3.6-minute`

<a id="c51"></a>**c51** (code or document, partly seen). Firstmate has 252 test scripts. Its runner refuses a division of CI in which a script has no place.

- [docs/fm-test-portable-shards.md:61](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/fm-test-portable-shards.md?plain=1#L61-L61) `the coverage guard keeps the partition complete and disjoint whatever they say`
- [suite-1](runs/2027-01-02.json): Firstmate's test runner checked that every test script has a place in CI.

<a id="c52"></a>**c52** (run only). The merge script was changed so that a failed check counts as green. Firstmate's own test for that rule then failed. Without the change it passed.

- [fault-1](runs/2027-01-02-planted.json): The merge script was changed so that a failed check counts as green. Firstmate's own test for that rule failed. Without the change it passed.

<a id="c53"></a>**c53** (run only). Three rules about checking were deleted from firstmate's instructions. The runner picked 44 test scripts for that change, and each ended as it did without the deletion. Some of them failed or skipped themselves here in both cases, because programs are missing, so they could not notice. No test file of firstmate holds the words of these rules.

- [fault-2](runs/2027-01-02-planted.json): Three rules on checking were deleted from the instructions: never merge a red pull request, look for evidence against an explanation, clean up only after landing is confirmed. The runner picked test scripts for the change. Each ended the same way with the rules and without them. Those that fail or skip themselves here in both cases could not have noticed.

<a id="c54"></a>**c54** (instruction). Firstmate's tests must go through what a program does and may not assert the text of its source.

- [.agents/skills/firstmate-coding-guidelines/SKILL.md:132](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/firstmate-coding-guidelines/SKILL.md?plain=1#L132-L132) `Tests must exercise behavior through an executable or public interface and must never assert implementation-source bytes`

<a id="c55"></a>**c55** (instruction). Where a check relies on what an AI tool shows or sends, the authors want a proof with the real tool, because a stand-in can only confirm what was assumed when it was made. Tests of this kind that send a prompt are to be run again after each upgrade of the tool.

- [.agents/skills/firstmate-coding-guidelines/SKILL.md:89](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/firstmate-coding-guidelines/SKILL.md?plain=1#L89-L89) `Anything in that class must be proven end to end against the real harness, because a stub or fake agent can only confirm the assumption`
- [.agents/skills/firstmate-coding-guidelines/SKILL.md:104](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/firstmate-coding-guidelines/SKILL.md?plain=1#L104-L104) `run a prompt-submitting guard after every harness upgrade`

<a id="c56"></a>**c56** (code or document, partly seen). 29 test scripts are off unless somebody switches them on. The switch is meant for tests that send a prompt to a model, though a few of the 29 do not. A test that skips itself counts as a success, unless the runner was told that this reason is a failure. CI does so for two reasons: a missing Herdr, which is a terminal program, and a missing tool for checking the Pi extensions.

- [.github/workflows/ci.yml:235](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.github/workflows/ci.yml?plain=1#L235-L235) `any missing typecheck prerequisite is a broken lane, not a valid skip`
- [tests/lib.sh:358](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/tests/lib.sh?plain=1#L358-L358) `validation actually run on - and opt-in for a guard that submits prompts,`
- [bin/fm-test-run.sh:110](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-test-run.sh?plain=1#L110-L110) `violates its isolation check. Other gate skips (first meaningful line`
- [bin/fm-test-run.sh:111](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-test-run.sh?plain=1#L111-L111) `matching ^skip:) remain successful and are counted as skipped_gate; each one`
- [bin/fm-test-run.sh:52](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-test-run.sh?plain=1#L52-L52) `The required Herdr CI lane uses this so a missing pin cannot`
- [skip-1](runs/2027-01-02.json): The test that has a model choose reference texts by firstmate's words was run without its switch. It skipped itself, and the run counted as a success.

<a id="c57"></a>**c57** (code or document, partly seen). A few tests give a model a part of firstmate's instructions and check what it answers or does. They cover narrow parts: the guide to texts about AI tools, the choice by remaining quota, the greeting, and how the helper handles news while the captain is away. They are off by default. The study found none for the rules about checking.

- [tests/fm-supervision-host-live-e2e.test.sh:22](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/tests/fm-supervision-host-live-e2e.test.sh?plain=1#L22-L22) `fm_live_gate opt-in`
- [tests/fm-quota-array-dispatch-live-e2e.test.sh:17](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/tests/fm-quota-array-dispatch-live-e2e.test.sh?plain=1#L17-L17) `OWNER="$ROOT/.agents/skills/quota-array-dispatch/SKILL.md"`
- [tests/fm-opencode-primary-live-e2e.test.sh:162](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/tests/fm-opencode-primary-live-e2e.test.sh?plain=1#L162-L162) `cp "$ROOT/.agents/skills/ahoy/SKILL.md"`
- [tests/fm-harness-adapter-instructions-live-e2e.test.sh:4](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/tests/fm-harness-adapter-instructions-live-e2e.test.sh?plain=1#L4-L4) `to a local Ollama model, then compares the generated routing plan as normalized`
- [tests/fm-harness-adapter-instructions-live-e2e.test.sh:13](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/tests/fm-harness-adapter-instructions-live-e2e.test.sh?plain=1#L13-L13) `fm_live_gate opt-in FM_HARNESS_ADAPTER_INSTRUCTION_EVAL curl jq`
- [skip-1](runs/2027-01-02.json): The test that has a model choose reference texts by firstmate's words was run without its switch. It skipped itself, and the run counted as a success.

<a id="c58"></a>**c58** (code or document, partly seen). The runner holds the slowest measured times of most of firstmate's test scripts. For 227 scripts they add up to 169 minutes. The others have no such time.

- [bin/fm-test-run.sh:127](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-test-run.sh?plain=1#L127-L127) `in portable_parallel_weight_hints (see docs/fm-test-portable-shards.md)`
- [suite-2](runs/2027-01-02.json): The times that the runner keeps for its test scripts were added up, each script once.

<a id="c59"></a>**c59** (code or document). CI uses fourteen long jobs on Linux, twelve for firstmate's tests and two for the form of its shell code. Short checks and macOS come on top. The authors aim at a green run in under fifteen minutes. Their longest test alone takes more than that: 944375 to 1074843 ms.

- [docs/fm-test-portable-shards.md:116](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/fm-test-portable-shards.md?plain=1#L116-L116) `The layout uses fourteen long-lived Linux jobs (nine serial, two parallel, Herdr, two lint)`
- [docs/fm-test-portable-shards.md:114](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/fm-test-portable-shards.md?plain=1#L114-L114) `a complete green run under fifteen minutes including start delay, but the current watch-triage floor alone exceeds that objective`
- [docs/fm-test-portable-shards.md:72](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/fm-test-portable-shards.md?plain=1#L72-L72) `The baseline watch-triage samples range from 944375 to 1074843 ms`

<a id="c60"></a>**c60** (code or document, partly seen). Firstmate records what the pipeline used for a task only if the captain turned that on. The pipeline keeps its own numbers in any case.

- [bin/fm-pipeline-spend.sh:22](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-pipeline-spend.sh?plain=1#L22-L22) `Source. no-mistakes keeps each agent invocation's token usage only in its`
- [docs/configuration.md:586](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/configuration.md?plain=1#L586-L586) `When the flag is absent, teardown skips recording and the recorder exits`
- [spend-1](runs/2027-01-02.json): What the pipeline used for a task was to be recorded in a home with no settings. The script ended without an error and wrote no record.

<a id="c61"></a>**c61** (run only). Handling a finished change left the first mate's conversation at 49,581 to 62,187 tokens, after 8 to 15 calls of a tool. That includes reading its own instructions. The whole task left the worker's at 23,139 and 23,502.

- [land-1](runs/2027-01-02-model.json): The first mate could land the work itself. It ran the changed program with and without a name, found that the case without a name was wrong, and sent the work back. It did not name the broken test.
- [land-2](runs/2027-01-02-model.json): The same again in a second home. This time it also ran the test of the project, and named both faults.
- [ask-1](runs/2027-01-02-model.json): The same with a project whose landings the captain approves. It ran the program, and found by reading, without running the test, that the test would fail. It sent the work back and told the captain of both faults.
- [ask-2](runs/2027-01-02-model.json): The same as ask-1 in another home. It found the case without a name and did not name the broken test.
- [work-1](runs/2027-01-02-model.json): A worker did the change. It ran the test of the project and also repaired the second script, which reads what the first one prints.
- [work-2](runs/2027-01-02-model.json): The same again in a second home.

<a id="c62"></a>**c62** (code or document). The authors note in the cleanup script what had gone wrong before it was mended: a copy taken from under a live worker, and runs of the pipeline that stood at a gate for 7h39m after the worker that could answer was cleaned up.

- [bin/fm-teardown.sh:130](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-teardown.sh?plain=1#L130-L130) `returned out from under a live worker (observed 2026-09-07)`
- [bin/fm-teardown.sh:269](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-teardown.sh?plain=1#L269-L269) `indefinitely (observed 2026-08-03: runs parked 7h39m and parked at a`

<a id="c63"></a>**c63** (code or document). The script that says how a task stands once took a pull request with green checks for one still being checked, because the pipeline shows both alike. It now reads the log of the pipeline's CI step.

- [bin/fm-crew-state.sh:878](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-crew-state.sh?plain=1#L878-L878) `Root cause of the PR #252 incident (2026-07): for a repo where merge is left`
- [bin/fm-crew-state.sh:883](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-crew-state.sh?plain=1#L883-L883) `never distinguishes "still waiting on checks" from "checks green, waiting on`
- [bin/fm-crew-state.sh:889](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-crew-state.sh?plain=1#L889-L889) `` Reads the ci step's log via `axi logs --full` and scans ``

<a id="c64"></a>**c64** (code or document). A check can pass and be wrong. The guard of the test division looks for missing times and not for old ones. One script was still listed with 41512 ms when it took over 1000 seconds.

- [docs/fm-test-portable-shards.md:64](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/fm-test-portable-shards.md?plain=1#L64-L64) `That catches missing hints, not stale existing hints: the host suite still had a 41512 ms hint after growing to over 1000 seconds in CI`

<a id="c65"></a>**c65** (instruction). What went wrong in use is to become a test.

- [VISION.md:75](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/VISION.md?plain=1#L75-L75) `and field incidents become regression coverage`

<a id="c66"></a>**c66** (instruction). On the no-mistakes way a worker's first done only hands the change over. The worker stops there, and the first mate tells that same worker to start the pipeline. When the pipeline says that the checks are green, the worker reports done a second time.

- [bin/fm-dod-lib.sh:507](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-dod-lib.sh?plain=1#L507-L507) `Firstmate will then instruct you to run /no-mistakes to validate and ship a PR.`
- [bin/fm-dod-lib.sh:516](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-dod-lib.sh?plain=1#L516-L516) `` Then append \`done [at=<epoch>]: PR {url} checks green\` and stop. You are finished. ``
- [.agents/skills/validation-supervision/SKILL.md:11](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/validation-supervision/SKILL.md?plain=1#L11-L11) `trigger validation on the same worker after its implementation commit`
- [bin/fm-dod-lib.sh:506](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-dod-lib.sh?plain=1#L506-L506) `to the status file and stop.`
- [bin/fm-dod-lib.sh:508](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-dod-lib.sh?plain=1#L508-L508) `is the handoff that starts the pipeline`

<a id="c67"></a>**c67** (instruction). The first mate is told to clean up after a change only once its landing is confirmed.

- [.agents/skills/ship-landing/SKILL.md:23](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/ship-landing/SKILL.md?plain=1#L23-L23) `Tear down a ship task only after landing is confirmed.`
