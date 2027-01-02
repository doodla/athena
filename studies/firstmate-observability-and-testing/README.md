# What a person can see of firstmate, and how its prompts are tested

[firstmate](https://github.com/kunchenguid/firstmate) is a tool in which one AI agent directs several others that write code. The person it works for is the *captain*. The *first mate* is the agent that talks to the captain, and each *worker* is an agent that does one task. This study asks two things. What can the captain see of all this while it runs? And when somebody changes the instructions that the agents read, what shows that they still work?

It describes one version of firstmate, commit [`6407052`](https://github.com/kunchenguid/firstmate/tree/6407052f4c521e39401ce2305dfa45d201249827). It comes from reading the source. 35 of its 68 claims were also, or only, seen by [running firstmate's scripts and tests](#what-was-tried) or [watching a model](#what-a-real-model-did). Most statements link to a numbered claim at the end, with the exact lines or the run behind it. A claim marked *instruction* is a rule or a statement in words, and the study found no code that enforces it. Terms are explained under [Words used here](#words-used-here). The companion studies follow [a single task](../firstmate-work-handling/), [the long-running session](../firstmate-long-running-sessions/), [the captain's side](../firstmate-working-with-its-human/), [what firstmate remembers](../firstmate-memory/), [the agreements between agents and tools](../firstmate-protocols/), [the use of models](../firstmate-model-use/), [trust and security](../firstmate-trust-and-security/), [how firstmate checks its own work](../firstmate-verification/) and [its prompts](../firstmate-prompts/).

## The short answer

- **What does the captain see?** Mostly what the first mate says, and that is meant to be results and decisions, not progress [[c1]](#c1) [[c5]](#c5). Who wants more can look: each worker has a terminal of its own, and scripts print how each one stands [[c10]](#c10) [[c13]](#c13) [[c16]](#c16).
- **Can the view be trusted?** Mostly. It lists what it left out, and often says unknown where it cannot tell [[c17]](#c17) [[c15]](#c15). But when a worker's tmux window is closed and tmux has another, the views go on saying that the window is there [[c23]](#c23). They may also say that the worker works [[c24]](#c24), and the watcher does not report it [[c28]](#c28). Asked with `/bearings`, a model called such a worker busy or its work in progress in four of six runs [[c31]](#c31) [[c32]](#c32).
- **What is left afterwards?** The brief, a line in the backlog, a report if there was one, and the helper's notes [[c33]](#c33) [[c39]](#c39). The worker's own log is deleted at the cleanup. A ledger for outside tools keeps its lines, if the captain turns that on [[c35]](#c35).
- **Is a change to the instructions tested?** Its form is: links, lists and pointers [[c45]](#c45). Its words hardly are. With everything in AGENTS.md deleted but the headings, one test of those picked for it could tell [[c44]](#c44). Prompts that a script writes are tested for certain sentences. A test noticed 16 of 85 deleted lines in one of them [[c48]](#c48), and 11 of 30 in another [[c49]](#c49).
- **Does a model ever take part in these tests?** Yes, in some, and they are off by default [[c57]](#c57). They look at what a model makes of a skill or a message [[c58]](#c58) [[c60]](#c60). None was found for the rules in AGENTS.md. A change from anybody but the owner has to show that a model reviewed and tested it in a separate pipeline [[c65]](#c65).

## Where a person can look

| Where | What it shows | Default |
| --- | --- | --- |
| The conversation | Results, decisions and blockers, in the last message of a turn [[c3]](#c3) [[c4]](#c4) | On |
| `/bearings` | A report in four sections, from one script [[c6]](#c6) [[c7]](#c7). It says that nothing needs the captain only when that is proved [[c8]](#c8). With `file` as a file, with `lavish` as a page with buttons [[c9]](#c9) | When asked |
| A worker's terminal | The worker's AI tool as it runs. What the captain types there goes to the worker [[c10]](#c10) [[c11]](#c11) | On |
| `fm-peek.sh` | The end of that terminal [[c12]](#c12) | When asked |
| `fm-crew-state.sh` | One line on how a worker stands [[c13]](#c13) | When asked |
| `fm-fleet-view.sh` | Tables of all work, with ids and paths [[c16]](#c16) | When asked |
| `fm-inbox.sh status` | An overview with each worker's last log line, which can be out of date [[c14]](#c14) | When asked |
| Notes of the helper | What was handled beside the conversation [[c19]](#c19) | On Pi. On Claude Code behind a switch |
| A report after an absence | What was done, what waits and what failed [[c21]](#c21) | On return |
| A warning | That nothing wakes the first mate any more [[c22]](#c22). It goes to the first mate | On |
| A notification | That the separate supervisor for an absence or for quiet is stuck [[c20]](#c20). Not where the helper does that work | On macOS |

Calm takes some of this away: the output of tools and short remarks between them disappear from the screen [[c18]](#c18). How the first mate decides what to tell is the subject of the [study of the captain's side](../firstmate-working-with-its-human/).

## When a worker's window is gone

Here the study saw the views say something false. A worker's tmux window is closed, by a slip of the captain for example, and tmux has another window open, as it does when the first mate itself runs in it. What the views say then depends on the record of the worker's last turn. That holds as long as the review pipeline has no run for the task; if it has one, they go by the run [[c24]](#c24). All runs here used a project without the pipeline.

| Who is asked | The record says that a turn is running | The turn was recorded as ended |
| --- | --- | --- |
| `fm-crew-state.sh` | Working [[c24]](#c24) | What the log declares, which can be working, or else unknown [[c15]](#c15) |
| `fm-fleet-view.sh` | The same, and the window is present [[c23]](#c23) | The same, and the window is present [[c23]](#c23) |
| A new session of the first mate | The window is alive [[c23]](#c23) | Not tried |
| `fm-peek.sh` | Fails: no such window [[c23]](#c23) | Not tried |
| The watcher | Nothing, in 40 seconds with its waits cut short [[c28]](#c28) | Nothing about the worker, in the same time [[c28]](#c28) |
| The views, when tmux itself has ended | Gone [[c26]](#c26) | Not tried |

The right column is what the real Claude Code left behind: one of its hooks recorded the end of the turn as the window closed. The left column is what remains when the agent is killed before it can do that, and it was made with a stand-in. Gemini and Devin have such a hook too. Whether the other tools record an end was not tried, and for some firstmate keeps no record at all [[c25]](#c25).

The reason is a habit of tmux. Asked about a window that does not exist, it answers with another one. The authors knew this, and one of their scripts compares the list of windows instead. The script that names a worker's state asks it only when the simple question has failed, and here that does not fail. Whether the window is present is decided by the simple question alone [[c23]](#c23). If only the agent is killed and its window stays, the views are wrong as well, but the watcher speaks up after a little more than an hour [[c27]](#c27). A message that the worker leaves unread also brings the closed window to light [[c29]](#c29). Programs for terminals other than tmux were not tried.

## What is kept

| Record | What it holds | Kept after the task | Default |
| --- | --- | --- | --- |
| A worker's status log | Its own lines: done, blocked, a question | No [[c33]](#c33) | On |
| A decision for the captain | The question and the captain's answer, on a task [[c34]](#c34) | Yes | On |
| The brief and the backlog | What was asked, and that it is done | Yes [[c33]](#c33) | On |
| The ledger | Five kinds of event, for outside tools [[c35]](#c35). Not whether a worker is busy, and no end to its growth [[c36]](#c36) | Yes | Off |
| A trace number | One number for each task, for outside tools [[c37]](#c37) | In what those tools keep | Off |
| The helper's results | What it did with each event [[c39]](#c39) | Yes | On where the helper runs |
| The watcher's log | What it noticed and did not pass on [[c38]](#c38) | For a while | On |
| Costs | The helper's, in a short log. The pipeline keeps its own count, and firstmate copies it if that is turned on [[c40]](#c40) | In part | In part |

The [study of model use](../firstmate-model-use/) goes into what is counted and what is not.

## How a changed prompt is tested

Firstmate has two kinds of prompt. One is a text that an agent reads as it stands: AGENTS.md and the skills. The other is written by a script at the moment of use: a worker's brief, the helper's prompt, the supervision rules for each AI tool. The rule for tests is that they run something and do not compare the text of a program [[c41]](#c41). The second kind fits that rule: a test runs the script and looks at what it prints. For the first kind there is nothing to run without a model, and only one test was found that looks for sentences in AGENTS.md.

| What was changed | Did a test notice? |
| --- | --- |
| AGENTS.md: everything but the headings deleted | One, which looks for two sentences [[c44]](#c44) |
| AGENTS.md: a link that leads nowhere | Yes [[c45]](#c45) |
| A new skill that is on no list | Yes [[c45]](#c45) |
| AGENTS.md: 2400 words more, past the authors' ceiling | No [[c54]](#c54) |
| The helper's prompt: each of 85 lines deleted | 16 times [[c48]](#c48) |
| The helper's prompt: a sentence that takes back all rules before it | No [[c51]](#c51) |
| The helper's prompt: a skill inside it emptied | No [[c52]](#c52) |
| A worker's brief: each of 30 lines deleted | 11 times [[c49]](#c49) |
| The supervision rules for Claude Code: each of 25 lines deleted | Once, the title [[c50]](#c50) |
| A skill's table: a page that does not exist | The test says so and passes [[c46]](#c46) |
| The same table: the wrong page | Not by that test. By the one with a model, yes [[c59]](#c59) |

For a changed file a runner picks the tests [[c42]](#c42). It refuses when it knows none, instead of calling that a pass [[c43]](#c43). CI checks CLAUDE.md byte by byte, but that file only points to AGENTS.md [[c47]](#c47). Some sentences get into the tests after something went wrong: one of them goes back to an absence of the captain in September 2026 [[c53]](#c53).

**With a model.** 29 test scripts are off by default, and most of them send prompts to a model [[c57]](#c57). One gives a skill and fifteen questions to a model and compares the answers [[c58]](#c58). Others look at what a model does with a skill or a message [[c60]](#c60). One can be run against an older version, to show that it finds the old fault [[c61]](#c61).

**By measuring.** For the choice of a worker the authors compared two versions of what a model is told, on the same tasks, and wrote down the numbers, the worse case included [[c62]](#c62). Such records are to have a date, a version and the commands [[c63]](#c63). Nothing of this kind was found for AGENTS.md.

**By hand.** A script builds a throwaway home with a real first mate to try a change in [[c64]](#c64). Before a change from anybody but the owner lands, a model is to review and test it in the separate pipeline [[c65]](#c65). That model is told how to start a real first mate [[c66]](#c66).

**By length.** The authors set a ceiling of 9,000 words for what is always loaded [[c54]](#c54). A daily check, if turned on, speaks up about growth and does not know the ceiling [[c55]](#c55). Where a rule belongs is left to whoever writes it [[c56]](#c56).

## What was tried

On 2 January 2027 firstmate's own scripts and tests were run in throwaway copies. Build the lab first with `cargo build -p lab`.

- **What can be seen.** Workers were started, asked something, went on, stopped, lost their window and were cleaned up. In one home the worker was the real Claude Code with a scripted model. The [record](runs/2027-01-02.json) has what each view said. To run it again, which takes about a minute: `bash studies/firstmate-observability-and-testing/runs/scripts.sh <firstmate source> <record file> target/debug/lab`.
- **What a test notices.** Prompts were changed in copies, and the same test was run on an unchanged copy each time. The [record](runs/2027-01-02-prompts.json) has the results and the numbers of the lines that were noticed. To run it again, which takes ten to fifteen minutes: `bash studies/firstmate-observability-and-testing/runs/prompts.sh <firstmate source> <record file> target/debug/lab`.

A deleted line is a rough measure. Some lines hold several rules, and some matter little. Another test might notice what the named one did not.

## What a real model did

Claude Sonnet was used in two ways. The [record](runs/2027-01-02-model.json) has the results, and [model-messages.md](runs/model-messages.md) has what it was told.

- **The captain asks.** The home had a worker whose window had been closed. Asked in plain words how the work was going, the model looked at the code and the window itself, and both times told the captain that the worker seemed to be gone [[c30]](#c30). Asked with `/bearings` in the same state, it said three times out of three that the worker was busy [[c31]](#c31). With the end of the turn recorded, as Claude Code does, it gave three different answers, and one of them was right about the window [[c32]](#c32). That command tells it to trust one script and to look no further [[c7]](#c7).
- **Firstmate's own test of words.** The test that gives a skill to a model was run with Sonnet. It passed for the skill as it is and failed for a wrong table. It passed as well when only the table was left, so it covers the table and not the text around it [[c59]](#c59).

## Why it is built this way

*Stated* means that the authors give the reason. *Inferred* means that the reason is this study's reading. Every cost of changing is this study's estimate.

**The captain hears results, not progress.** The first mate reports decisions, results and blockers. What goes on in between is kept for those who look.

- Instead of: Show each step as it happens.
- Cost: A fault that no script turns into an event stays out of the captain's sight.
- Cost of changing it: Low (inferred): a few rules in the instructions.
- Reason: *stated*. "An escalation exists for a decision only a human can make; progress, retries, and internal mechanics are never news." ([VISION.md:16](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/VISION.md?plain=1#L16-L16)) [[c1]](#c1) [[c5]](#c5)

**How a worker stands is read anew each time.** A script looks at the worker's pipeline, its terminal and its log, in that order of trust, and does not go by the last log line alone.

- Instead of: Let workers keep a state file up to date.
- Cost: The script must know each tool whose state it reads, and is as good as what these tools answer.
- Cost of changing it: High (inferred): the watcher, the reports and the instructions rely on it.
- Reason: *stated*. "the log's last line stays stale" ([bin/fm-crew-state.sh:9](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-crew-state.sh?plain=1#L9-L9)) [[c13]](#c13) [[c14]](#c14) [[c23]](#c23)

**Terminals and text files instead of a dashboard.** The captain looks at a worker through its terminal, and at the rest through scripts that print text.

- Instead of: A web page that is always up to date.
- Cost: To see everything at once, the captain has to ask.
- Cost of changing it: Medium (inferred): a page for the report exists already.
- Reason: *inferred*. The authors want everything inside to be open to inspection in plain text. They do not speak of a dashboard. ([VISION.md:61](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/VISION.md?plain=1#L61-L61)) [[c2]](#c2) [[c10]](#c10) [[c16]](#c16) [[c9]](#c9)

**Records for outside tools are off until asked for.** The ledger, the trace number and the record of the pipeline's use each need a file to turn them on.

- Instead of: Keep them always, with a bound on their size.
- Cost: Who turns on the ledger or the trace number after something went wrong finds nothing about it there.
- Cost of changing it: Low (inferred): the default of three switches.
- Reason: *stated*. "new capability ships as an option to enable, never as behavior that assumes consent" ([VISION.md:23](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/VISION.md?plain=1#L23-L23)) [[c35]](#c35) [[c37]](#c37) [[c40]](#c40)

**Instructions are hardly tested for their words.** Tests run something. AGENTS.md and the skills are checked for form, and AGENTS.md for two sentences.

- Instead of: Look for the most important sentences, as for the helper's prompt.
- Cost: A rule can disappear, and only a reader notices.
- Cost of changing it: Low (inferred): tests to be written.
- Reason: *inferred*. The authors forbid tests that compare program source. One test holds that AGENTS.md is not such source, and it is the only one found that makes use of that. A test that holds a copy of a sentence breaks at each better wording and says nothing about what a model does with it. ([.agents/skills/firstmate-coding-guidelines/SKILL.md:132](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/firstmate-coding-guidelines/SKILL.md?plain=1#L132-L132)) [[c41]](#c41) [[c44]](#c44) [[c45]](#c45)

**Prompts that a script writes are tested for sentences.** The helper's prompt and a worker's brief are output of a script, so a test may look at their words. For some of them a comment names a failure.

- Instead of: Leave them untested too, or test all of them.
- Cost: What is not on the list can go missing, and a sentence that contradicts the rest is not seen.
- Cost of changing it: Low (inferred): the tests stand alone.
- Reason: *inferred*. The comment beside one such test tells of the incident behind it. So the list seems to grow at least in part with experience. ([tests/fm-branch-supervision.test.sh:60](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/tests/fm-branch-supervision.test.sh?plain=1#L60-L60)) [[c48]](#c48) [[c49]](#c49) [[c53]](#c53)

**Tests with a model are run on purpose.** A test that sends prompts is off by default and is to be run after each upgrade of the AI tool it is about.

- Instead of: Run a small set of them at each change.
- Cost: Whether they were run is up to whoever makes the change.
- Cost of changing it: Medium (inferred): CI would need an account and money.
- Reason: *stated*. "a guard that spends model tokens" ([tests/lib.sh:354](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/tests/lib.sh?plain=1#L354-L354)) [[c57]](#c57) [[c58]](#c58)

## Weak points

Each has the strongest defence the study could find.

1. **A closed window is called present** (severity major, impact high, effort to fix low). Three scripts ask tmux for a window by its name and take any answer for a yes. When the window is gone and tmux has another, tmux answers with that one. So the table says present, and the state is an old record or an old log line, which can say working. With `/bearings` that reached the captain. Firstmate has a better check, which compares the list of windows, but for the worker's state it is used only after the first one has failed, and for the window's presence not at all. [[c23]](#c23) [[c24]](#c24) [[c31]](#c31) [[c32]](#c32)
   *Defence:* With Claude Code the record of the turn is ended when the window closes, so the state then follows the worker's log and is unknown if the log declares nothing. A model that was asked in plain words looked for itself and found out. That was tried only with a record that had not been ended.
2. **The watcher does not report the closed window** (severity major, impact high, effort to fix medium). The watcher skips a terminal that it cannot read, without a word in its log. It has a message for a window that is gone, and never gets to it here. Its look at the whole fleet reads only what workers wrote, and this worker writes nothing more. So the captain can wait for work that nobody does. This goes against the authors' own aim that silence never hides a failure. [[c28]](#c28) [[c29]](#c29) [[c38]](#c38)
   *Defence:* A terminal can be unreadable for a moment, and an alarm each time would be noise. An unread message to the worker does bring it to light, a second mate is started again, and a worker that dies and leaves its window is noticed. The runs lasted 40 seconds with waits cut short, so they do not rule out a later alarm. The code that was read has none.
3. **Nearly every rule in AGENTS.md can vanish without a test noticing** (severity major, impact high, effort to fix medium). Much of what firstmate does rests on AGENTS.md. Without any of its rules, one test of those picked for it failed, and it looks for two sentences. So it takes a reader to notice most lost or weakened rules. [[c44]](#c44) [[c42]](#c42) [[c54]](#c54)
   *Defence:* The authors prefer code where a rule must hold. A change from anybody but the owner has to show that a model reviewed and tested it. Whether a model follows a rule cannot be seen from the text anyway.
4. **Tests of written prompts look for words, not for sense** (severity minor, impact medium, effort to fix medium). For the helper's prompt, a brief and the supervision rules, a test knows a part of the lines. Most can go without notice. A sentence that takes back the rules before it gets through as well. A green test says less than it seems to. [[c48]](#c48) [[c49]](#c49) [[c50]](#c50) [[c51]](#c51)
   *Defence:* For some of these sentences a comment names a failure that they answer. To judge the sense takes a model, and tests with a real helper exist for those who ask for them.
5. **A test that finds a fault and passes** (severity minor, impact low, effort to fix low). The test for the table of AI tools finds a page that does not exist, prints that it failed, and ends as a success. The runner counts it as passed. An agent that follows the table would look for a page that is not there. [[c46]](#c46)
   *Defence:* The failure is in the output for anyone who reads it. The test with a model would have caught a wrong name for a page that it asks about, if it was run.
6. **A skill inside another prompt is tested in neither place** (severity minor, impact medium, effort to fix low). The rules for a stuck worker are also part of the helper's prompt. When they are emptied, the runner does not pick the test of that prompt. That test asks only for the skill's name, which also stands in the lines at the top, so it would pass. [[c52]](#c52)
   *Defence:* The copy is made from the file at each use, so the two never differ. A reader of the one change sees both.
7. **The ceiling for the instructions has no counter** (severity minor, impact low, effort to fix low). The authors set a limit in words. No program was found that counts them. The daily check of the length is off by default, counts bytes, and takes each new size as the next base. So growth is reported and the limit is not. [[c54]](#c54) [[c55]](#c55)
   *Defence:* The file has room left, and the rules for writers say where new text belongs.
8. **The worker's own log is deleted with the task** (severity minor, impact medium, effort to fix low). After the cleanup the lines in which the worker said what it did, asked and met are gone. To read them later, the ledger must have been on from the start. The ledger then grows without a limit. [[c33]](#c33) [[c39]](#c39) [[c35]](#c35) [[c36]](#c36)
   *Defence:* The helper's notes stay, and so do questions that went to the captain, with the answer. The work itself is in the project, and the conversation stays with the AI tool. One empty file turns the ledger on.
9. **The test for the table of AI tools covers only the table** (severity minor, impact medium, effort to fix medium). The test that compares a model's answers with the expected ones passes as well when all text around the table is gone. It asks about nine of the AI tools that the table names, out of fourteen. So it shows that a model can read a table. [[c59]](#c59) [[c58]](#c58)
   *Defence:* It was written for exactly this table, and it catches a wrong entry that the other test of the table lets pass.

## A changed prompt as a set of states

This follows a change to an instruction from the edit to the agent that reads it, for a change that goes through the pipeline. The owner can leave the pipeline out. Nothing makes anybody run the test scripts before CI does. What the pipeline tries is up to its model [[c66]](#c66). That somebody starts a test with a model, or tries the change in a throwaway home, is possible at each point and, as far as was found, checked at none [[c57]](#c57) [[c64]](#c64). Steps that were only read are named under [Limits](#limits).

```mermaid
stateDiagram-v2
  state "Prompt changed" as changed
  state "Tests passed" as tested
  state "Pull request open" as proposed
  state "CI passed" as checked
  state "In the main version" as landed
  state "Read by an agent" as used
  [*] --> changed
  changed --> tested
  changed --> changed
  changed --> changed
  changed --> proposed
  tested --> proposed
  tested --> changed
  proposed --> checked
  proposed --> changed
  checked --> landed
  landed --> used
  used --> [*]
```

| From | To | What happens | Who decides | Only if | Claims |
| --- | --- | --- | --- | --- | --- |
| Prompt changed | Tests passed | The tests for the file are run | Code | the runner knows tests for it, and they notice nothing | [[c42]](#c42) [[c44]](#c44) [[c45]](#c45) |
| Prompt changed | Prompt changed | The tests for the file are run | Code | the runner knows none and refuses | [[c43]](#c43) |
| Prompt changed | Prompt changed | The tests for the file are run | Code | a test notices the change: a broken link, a missing entry, or one of the sentences that it looks for | [[c45]](#c45) [[c48]](#c48) [[c49]](#c49) [[c44]](#c44) |
| Prompt changed | Pull request open | The pipeline has reviewed and tested the change | The model | nobody ran the test scripts before, and it has no open objection | [[c65]](#c65) [[c66]](#c66) |
| Tests passed | Pull request open | The pipeline has reviewed and tested the change | The model | it has no open objection | [[c65]](#c65) [[c66]](#c66) |
| Tests passed | Prompt changed | The pipeline has reviewed and tested the change | The model | it objects | [[c65]](#c65) |
| Pull request open | CI passed | CI runs all test scripts | Code | they pass, and the mark of the pipeline is there or the author is exempt | [[c65]](#c65) |
| Pull request open | Prompt changed | CI runs all test scripts | Code | one fails, or a mark that is needed is missing | [[c65]](#c65) |
| CI passed | In the main version | The pull request is merged | The captain | the captain or the owner of firstmate approves, or the captain has let firstmate merge by itself | [[c67]](#c67) |
| In the main version | Read by an agent | Firstmate is updated, or a session starts | The model |  | [[c68]](#c68) |

## Failures that nothing handles

- A worker's tmux window closes while tmux goes on, and no message to that worker waits. Nothing wakes the first mate, and the report may call the work in progress. [[c23]](#c23) [[c28]](#c28) [[c32]](#c32)
- A rule is weakened in words, every test passes, and the pipeline does not object. Then the next fault in use shows it. [[c44]](#c44) [[c51]](#c51) [[c53]](#c53)
- A new model follows the same words in another way. Most tests with a model are about single points, and they run only if somebody starts them. [[c57]](#c57) [[c60]](#c60)
- The captain tells a worker something in its window that changes the task. The first mate is told to catch up with that, and no record tells it what was said. [[c11]](#c11)

## Limits

- The source was given without its history. So it is not known how often the instructions change, how they came to be as they are, or whether anybody ran the tests with a model before a change.
- The pipeline no-mistakes is a program of its own and was not part of the source. What its review finds in a changed prompt is not known here. CI did not run.
- Everything on terminals was seen with tmux 3.4 and read for the others. Herdr, Zellij, Orca and cmux were not tried. In most homes the worker's agent was a stand-in, and the start and end of its turns were recorded with the script that the hooks of Claude Code call. All projects were without the review pipeline. In one home the agent was the real Claude Code with its hooks and a scripted model. There one window was closed.
- The watcher was watched for 40 seconds at a time, with its waits cut to seconds.
- Of the 44 test scripts picked for AGENTS.md, some fail or skip themselves here, mostly because programs are missing. The record names those that fail. They could not show whether they would have noticed the change. They were searched for the name of the file, and one case that reads it was run by itself.
- A line that was deleted without notice is a line that the named test did not miss. The other scripts were not run for each line. Lines that hold only a variable were left out.
- A model was watched in eight short runs as first mate and six as the one who answers a test, all with Claude Sonnet as a subagent of Claude Code. That shows what can happen and not how often. In none of them did firstmate's hooks run.
- The page for `/bearings lavish`, Calm, the notes of the helper, the alarm, and the tests with a model other than the one on the skill were read and not run.
- In the table of states, the steps through the pipeline, CI, the merge and the update were read and not seen here.

## Words used here

- **AGENTS.md**: The file with the standing instructions of the first mate, loaded in every session. [[c56]](#c56)
- **backlog**: The list of tasks: under way, waiting and done. [[c33]](#c33)
- **brief**: The file with a worker's task and rules. [[c49]](#c49)
- **captain**: The person firstmate works for. [[c1]](#c1)
- **CI**: Programs that the site with the repository runs on each pull request, such as tests. [[c57]](#c57)
- **first mate**: The agent that talks to the captain and directs the others. [[c3]](#c3)
- **helper**: A second conversation that handles routine events so that the first mate need not. [[c19]](#c19) [[c48]](#c48)
- **home**: The directory in which one first mate works and keeps its records. [[c35]](#c35)
- **hook**: A command that an AI tool runs by itself at a certain moment, such as the end of a turn.
- **pipeline**: The separate program no-mistakes, which reviews and tests a change. [[c65]](#c65)
- **second mate**: A first mate for a part of the work, with a home of its own, directed by the main one. [[c68]](#c68)
- **session**: One run of an AI tool with its conversation. In tmux: a group of windows.
- **skill**: A file with instructions for one kind of situation, read when needed. [[c56]](#c56)
- **status log**: The file to which a worker adds a line when something has changed that matters. [[c13]](#c13) [[c14]](#c14)
- **teardown**: The cleanup of a task: its terminal, its copy of the project and its record. [[c33]](#c33)
- **tmux**: A program that keeps several terminals open in one. [[c10]](#c10)
- **trace**: A record of what belongs together in one piece of work, across programs. [[c37]](#c37)
- **turn**: What an agent does between one message to it and its answer. [[c3]](#c3)
- **wake**: To start a turn of the first mate because something has happened. [[c28]](#c28)
- **watcher**: A program that looks at the workers all the time, without a model, and wakes the first mate. [[c28]](#c28)
- **worker**: An agent that does one task. [[c10]](#c10)

## Claims

Each claim with the lines behind it, and the runs in which it was seen. *Partly seen* means that a run showed a part of it. *Instruction* means a rule or a statement in words. The study found no code that enforces it.

<a id="c1"></a>**c1** (instruction). The authors want the captain to hear of decisions that only a person can make. Progress, retries and internal mechanics are never news. Silence may not hide a failure, a decision or a risk.

- [VISION.md:16](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/VISION.md?plain=1#L16-L16) `An escalation exists for a decision only a human can make; progress, retries, and internal mechanics are never news.`
- [VISION.md:17](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/VISION.md?plain=1#L17-L17) `batching and silence are presentation choices, and never hide a failure, a decision, or a risk`

<a id="c2"></a>**c2** (instruction). The authors also want everything inside to be open to inspection: plain instructions, scripts and text records.

- [VISION.md:61](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/VISION.md?plain=1#L61-L61) `plain instructions, scripts, and text records keep the whole system introspectable`

<a id="c3"></a>**c3** (instruction). The first mate is told that the captain may see only the last message of a turn. So that message has to hold everything important.

- [AGENTS.md:313](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L313-L313) `The captain may see only the final message; repeat the essentials there`

<a id="c4"></a>**c4** (instruction). The first mate is told to translate internal words, such as worktree, teardown and wake, before it writes to the captain, and never to pass on a worker's status line as it stands.

- [AGENTS.md:317](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L317-L317) `Do not expose internal terms such as startup machinery, locks, watchers`
- [AGENTS.md:333](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L333-L333) `Never relay worker reports, status lines, tool output, validation-state labels, or decision records verbatim into captain chat.`

<a id="c5"></a>**c5** (instruction). The first mate is told not to mention automatic repairs, retries, routine progress or how supervision works, and to keep updates that are not urgent for its next natural reply.

- [AGENTS.md:351](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L351-L351) `Do not surface automatic fixes, retries, routine progress, or internal supervision mechanics.`
- [AGENTS.md:355](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L355-L355) `Batch non-urgent updates into the next natural reply.`

<a id="c6"></a>**c6** (instruction, partly seen). The command `/bearings` gives the captain a report with four sections that always appear: what needs the captain, what landed, what is under way, and what comes next.

- [.agents/skills/bearings/SKILL.md:148](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/bearings/SKILL.md?plain=1#L148-L148) `` Every `/bearings` chat response renders EXACTLY these four sections, in THIS order ``
- [.agents/skills/bearings/SKILL.md:165](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/bearings/SKILL.md?plain=1#L165-L165) `Every section ALWAYS renders, even when empty, with its short empty-state sentence; never omit a section.`
- [bearings-1](runs/2027-01-02-model.json): The captain sent /bearings. The report had its four sections and called the worker busy.
- [bearings-2](runs/2027-01-02-model.json): The same again. The report had its four sections and called the worker busy.
- [bearings-3](runs/2027-01-02-model.json): The same a third time. The report had its four sections and called the worker busy.

<a id="c7"></a>**c7** (instruction). For that report the first mate is told to read the output of one script and to consult no second source about how workers stand.

- [.agents/skills/bearings/SKILL.md:41](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/bearings/SKILL.md?plain=1#L41-L41) `It is the single bounded, deterministic fleet-state source for Bearings.`
- [.agents/skills/bearings/SKILL.md:42](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/bearings/SKILL.md?plain=1#L42-L42) `Do not create or consult a second fleet-state reader`

<a id="c8"></a>**c8** (instruction). The report may say that nothing needs the captain only if the script has proved it for the contributions to other projects and no decision is open.

- [.agents/skills/bearings/SKILL.md:154](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/bearings/SKILL.md?plain=1#L154-L154) `` is allowed only when `contributions.proven_clear` is true and the existing decision set is empty ``

<a id="c9"></a>**c9** (instruction). With the word `file` the report is also written to a dated file. With `lavish` it also becomes an interactive page on which the captain can answer. That needs the separate program lavish-axi.

- [.agents/skills/bearings/SKILL.md:6](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/bearings/SKILL.md?plain=1#L6-L6) `/bearings file explicitly writes the dated data/status-report-<YYYY-MM-DD>.md artifact`
- [.agents/skills/bearings/SKILL.md:96](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/bearings/SKILL.md?plain=1#L96-L96) `where the captain answers Captain's Call items directly instead of replying in chat`
- [.agents/skills/bearings/SKILL.md:118](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/bearings/SKILL.md?plain=1#L118-L118) `` establishes and verifies its Lavish session with `lavish-axi` ``

<a id="c10"></a>**c10** (code or document, partly seen). Each worker on this machine runs in a terminal of its own that the captain can watch and type into. In tmux it is a window with a fixed name made from the task's id.

- [README.md:45](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/README.md?plain=1#L45-L45) `every crewmate works in its own tmux window or Herdr tab`
- [bin/backends/tmux.sh:92](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/backends/tmux.sh?plain=1#L92-L92) `PIN the window name by disabling automatic-rename and allow-rename`
- [window-1](runs/2027-01-02.json): The worker had a window of its own in tmux, named after its task. The script for a look printed what stood in it.

<a id="c11"></a>**c11** (code or document, partly seen). What the captain types into a worker's window goes to the worker directly. Firstmate takes no note of the words. The worker's hooks record only that a turn began and ended. The first mate is told to take such a step of the captain as binding and to catch up with it at its next look at the work.

- [README.md:45](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/README.md?plain=1#L45-L45) `you can watch or type into; the first mate reconciles`
- [bin/fm-busy-lib.sh:34](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-busy-lib.sh?plain=1#L34-L34) `claude-hook      Claude lifecycle hooks`
- [AGENTS.md:41](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L41-L41) `Treat direct captain intervention in a crewmate window as authoritative and reconcile it at the next supervision review.`
- [window-2](runs/2027-01-02.json): Words typed straight into the worker's window reached its agent. No file of firstmate's state or data changed. The agent was a stand-in without hooks, so what the real hooks would record about the turn is not seen here.

<a id="c12"></a>**c12** (code or document, partly seen). A script prints the end of a worker's terminal. In tmux that is the visible screen and up to 40 lines above it, unless told otherwise.

- [bin/fm-peek.sh:3](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-peek.sh?plain=1#L3-L3) `Usage: fm-peek.sh <target> [lines=40]`
- [bin/backends/tmux.sh:42](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/backends/tmux.sh?plain=1#L42-L42) `tmux capture-pane -p -t "$1" -S -"$2"`
- [window-1](runs/2027-01-02.json): The worker had a window of its own in tmux, named after its task. The script for a look printed what stood in it.

<a id="c13"></a>**c13** (code or document, partly seen). A script says in one line how a worker stands: working, parked, done, blocked, paused, failed or unknown, and where it knows that from. It uses fixed rules and no model. It does not go by the last line of the worker's log alone, because a worker writes nothing there when it resumes.

- [bin/fm-crew-state.sh:27](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-crew-state.sh?plain=1#L27-L27) `state: <working|parked|done|blocked|paused|failed|unknown>`
- [bin/fm-crew-state.sh:6](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-crew-state.sh?plain=1#L6-L6) `and nothing when they silently resume`
- [bin/fm-crew-state.sh:18](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-crew-state.sh?plain=1#L18-L18) `with no heuristics and no LLM`
- [view-1](runs/2027-01-02.json): A worker had asked a question and its turn had ended. All four views showed the question or that the worker waits.
- [view-2](runs/2027-01-02.json): The worker was at work again and had written no new line. Three views said that it works. The inbox status still showed the old question.

<a id="c14"></a>**c14** (code or document, partly seen). The command that shows the captain an overview without waking the first mate prints each worker's last log line instead, cut to 100 characters. That line can be out of date. The command says so below.

- [bin/fm-inbox.sh:1067](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-inbox.sh?plain=1#L1067-L1067) `last=$(tail -1 "$STATE/$id.status" 2>/dev/null | cut -c1-100)`
- [bin/fm-inbox.sh:1072](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-inbox.sh?plain=1#L1072-L1072) `Note: the last event line is history, not current state.`
- [view-2](runs/2027-01-02.json): The worker was at work again and had written no new line. Three views said that it works. The inbox status still showed the old question.
- [view-3](runs/2027-01-02.json): The same output ended with a note on what the line is.

<a id="c15"></a>**c15** (code or document, partly seen). If a worker's turn is known to have ended and no run of the review pipeline says more, the script goes by what the worker's log declares: done, blocked, a question and so on. If that is a line that begins with "working", it says working, whether or not anybody is at work. If the log declares nothing, it says unknown.

- [bin/fm-crew-state.sh:1356](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-crew-state.sh?plain=1#L1356-L1356) `emit unknown none "no current-state source available"`
- [bin/fm-crew-state.sh:259](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-crew-state.sh?plain=1#L259-L259) `working)        echo working ;;`
- [view-4](runs/2027-01-02.json): The worker's turn had ended without a result or a question. Firstmate said that it does not know how the worker stands.
- [real-1](runs/2027-01-02.json): The worker was the real Claude Code, and its window was closed in the middle of a turn. A hook of Claude Code then recorded the end of the turn. The last line in the worker's log said that it works, and the views went by that line. They called the window present.
- [real-3](runs/2027-01-02.json): The same window, looked at again after the worker's log had been removed, as if it had written nothing. The state was unknown, and the window was still called present.

<a id="c16"></a>**c16** (code or document, partly seen). A second script prints tables of all work, with internal ids and full paths.

- [bin/fm-fleet-view.sh:54](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-fleet-view.sh?plain=1#L54-L54) `\($t.current_state.state) / \($t.current_state.source)`
- [view-1](runs/2027-01-02.json): A worker had asked a question and its turn had ended. All four views showed the question or that the worker waits.
- [view-5](runs/2027-01-02.json): The fleet view printed full paths of this machine. The data for the report left them out and listed what it left out, with the option that shows it.

<a id="c17"></a>**c17** (code or document, partly seen). The script behind `/bearings` lists what it left out and how to see it.

- [bin/fm-bearings-snapshot.sh:20](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-bearings-snapshot.sh?plain=1#L20-L20) `(the prs: line and the omitted[] surfaces) what was not requested, so an absence is`
- [view-5](runs/2027-01-02.json): The fleet view printed full paths of this machine. The data for the report left them out and listed what it left out, with the option that shows it.

<a id="c18"></a>**c18** (code or document). A mode called Calm hides the output of tools and short remarks between tool calls: those of less than 240 characters without a line break. It is off by default. It works on Pi, and on Claude Code only behind an early-access switch. Hidden remarks stay in the session's record.

- [docs/calm.md:13](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/calm.md?plain=1#L13-L13) `Calm is off by default.`
- [docs/calm.md:250](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/calm.md?plain=1#L250-L250) `Tool rows, tool result blocks, and folded tool groups draw at zero height`
- [docs/calm.md:24](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/calm.md?plain=1#L24-L24) `` Raw text contains no newline, and trimmed length is below `CALM_PRESERVE_MIN_CHARS` (240) ``
- [docs/calm.md:11](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/calm.md?plain=1#L11-L11) `Available behind that harness's default-off early-access function-hooks flag`
- [docs/calm.md:78](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/calm.md?plain=1#L78-L78) `` It remains in the message, model context, session storage, and `/export` artifacts. ``

<a id="c19"></a>**c19** (code or document). A helper handles routine events beside the conversation. Short notes on what it did appear on Pi. On Claude Code they need the same early-access switch.

- [docs/calm.md:227](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/calm.md?plain=1#L227-L227) `With the flag on, the mod shows the supervision notes Pi shows`
- [docs/calm.md:191](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/calm.md?plain=1#L191-L191) `Without that exact value, the mod is a complete no-op, even if Claude Code's rollout flag loads the module:`
- [docs/calm.md:232](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/calm.md?plain=1#L232-L232) `The supervision session recorded a routine outcome that is not silent.`

<a id="c20"></a>**c20** (code or document). One alarm can reach the captain outside the terminal. It belongs to a separate program that supervises while the captain is away or wants quiet, and it sounds when that program cannot deliver what it has collected. Where the helper runs, on Pi and by default on Claude Code, that program is not started for an absence. The alarm is a notification on macOS. Elsewhere the captain must name a channel for it.

- [docs/wedge-alarm.md:4](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/wedge-alarm.md?plain=1#L4-L4) `` When injection cannot confirm a submit past `FM_MAX_DEFER_SECS`, `inject_wedge_alarm` raises a loud, rate-limited alarm ``
- [docs/wedge-alarm.md:15](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/wedge-alarm.md?plain=1#L15-L15) `` resolves to `osascript` on macOS ``
- [docs/wedge-alarm.md:16](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/wedge-alarm.md?plain=1#L16-L16) `` Other platforms have no built-in OS channel, so configure `command:` ``
- [docs/supervision-host.md:34](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/supervision-host.md?plain=1#L34-L34) `launches no away daemon on a home of those harnesses`
- [docs/architecture.md:197](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/architecture.md?plain=1#L197-L197) `On Pi and pi-signed the away daemon is no longer launched`

<a id="c21"></a>**c21** (code or document). When the captain returns from an absence, a script writes a report from the records: whether supervision ran all the time, what was done on the captain's instructions, what waits, what failed and how many events there were.

- [bin/fm-afk-return.sh:13](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-afk-return.sh?plain=1#L13-L13) `THE RETURN BRIEF (stdout, on begin and on every check) is rendered from durable`
- [bin/fm-afk-return.sh:19](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-afk-return.sh?plain=1#L19-L19) `superseded in-session mandates - followed by the away session`

<a id="c22"></a>**c22** (code or document). If the program that wakes the first mate is not running while there is work, many of firstmate's scripts print a large warning. The first mate sees it. Whether the captain does depends on the first mate.

- [bin/fm-guard.sh:240](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-guard.sh?plain=1#L240-L240) `WATCHER DOWN - SUPERVISION IS OFF`

<a id="c23"></a>**c23** (code or document, partly seen). If a worker's tmux window is closed and tmux has another window open, the views go on saying that the window is there. They ask tmux for the window by its name, and tmux answers with another one. The authors describe this habit of tmux in two comments.

- [bin/fm-backend.sh:959](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-backend.sh?plain=1#L959-L959) `tmux display-message -p -t "$target" '#{pane_id}' >/dev/null 2>&1`
- [bin/fm-crew-state.sh:321](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-crew-state.sh?plain=1#L321-L321) `tmux) tmux display-message -p -t "$1" '#{pane_id}' >/dev/null 2>&1 ;;`
- [bin/backends/tmux.sh:307](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/backends/tmux.sh?plain=1#L307-L307) `Tmux silently falls back to the active window when a`
- [bin/fm-spawn.sh:4465](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-spawn.sh?plain=1#L4465-L4465) `automatic-rename slips through), display-message -t <bad-name> falls back to the`
- [gone-1](runs/2027-01-02.json): The worker's window was closed in the middle of a turn. The session had another window. The views still called the worker at work and its window present.
- [gone-2](runs/2027-01-02.json): The script for a look failed on the same window.
- [gone-4](runs/2027-01-02.json): A new session of the first mate was started. Its overview called the closed window alive.
- [gone-5](runs/2027-01-02.json): The whole session was closed while tmux still served another session. The views said the same.
- [real-1](runs/2027-01-02.json): The worker was the real Claude Code, and its window was closed in the middle of a turn. A hook of Claude Code then recorded the end of the turn. The last line in the worker's log said that it works, and the views went by that line. They called the window present.
- [real-3](runs/2027-01-02.json): The same window, looked at again after the worker's log had been removed, as if it had written nothing. The state was unknown, and the window was still called present.

<a id="c24"></a>**c24** (code or document, partly seen). What the views then say of the worker depends on the record of its last turn, as long as no run of the review pipeline says more. If the record still says that a turn is running, they say working. With Claude Code a hook ends the record when the window is closed. The views then go by the worker's log, and that can say working too. If there is such a run, they go by the run.

- [bin/fm-spawn.sh:4736](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-spawn.sh?plain=1#L4736-L4736) `and SessionEnd (process shutdown) all close it, so an abnormal end can`
- [docs/verification/supervision.md:233](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/verification/supervision.md?plain=1#L233-L233) `only the abnormal paths they cover were not reproduced live`
- [bin/fm-crew-state.sh:1330](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-crew-state.sh?plain=1#L1330-L1330) `busy) emit working pane "harness busy (${BUSY_VERDICT#* })" ;;`
- [bin/fm-crew-state.sh:1261](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-crew-state.sh?plain=1#L1261-L1261) `emit "$RUN_STATE" run-step "$RUN_DETAIL"`
- [gone-1](runs/2027-01-02.json): The worker's window was closed in the middle of a turn. The session had another window. The views still called the worker at work and its window present.
- [real-1](runs/2027-01-02.json): The worker was the real Claude Code, and its window was closed in the middle of a turn. A hook of Claude Code then recorded the end of the turn. The last line in the worker's log said that it works, and the views went by that line. They called the window present.
- [real-3](runs/2027-01-02.json): The same window, looked at again after the worker's log had been removed, as if it had written nothing. The state was unknown, and the window was still called present.

<a id="c25"></a>**c25** (code or document). For some AI tools firstmate keeps no such record. It says unknown for Codex and for Kimi run by itself, and for Grok, Rovo and AGY it goes by what stands on the screen.

- [bin/fm-busy-lib.sh:123](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-busy-lib.sh?plain=1#L123-L123) `falling back to idle, and fm-spawn installs no Codex busy wiring.`
- [bin/fm-busy-lib.sh:132](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-busy-lib.sh?plain=1#L132-L132) `unknown kimi-unverified and fm-spawn wires no Kimi busy events.`
- [bin/fm-busy-lib.sh:72](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-busy-lib.sh?plain=1#L72-L72) `Grok/Rovo/AGY temporary regex fallbacks classify a grok, rovo, or agy`

<a id="c26"></a>**c26** (code or document, partly seen). If tmux itself has ended, the views say that the worker's window is gone.

- [bin/fm-crew-state.sh:1282](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-crew-state.sh?plain=1#L1282-L1282) `tmux gave one of its`
- [gone-3](runs/2027-01-02.json): When tmux itself had ended, the views said so.

<a id="c27"></a>**c27** (code or document, partly seen). If a worker's agent is killed in the middle of a turn and its window stays, the record of the turn is not ended and the views go on calling it at work. The watcher reports such a worker, a little more than an hour after the last sign of progress.

- [bin/fm-watch.sh:343](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-watch.sh?plain=1#L343-L343) `BUSY_TURN_MAX_SECS=${FM_BUSY_TURN_MAX_SECS:-3600}`
- [bin/fm-watch.sh:1564](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-watch.sh?plain=1#L1564-L1564) `progress is at least BUSY_TURN_MAX_SECS old`
- [died-1](runs/2027-01-02.json): The worker's agent was killed in the middle of a turn. Its window stayed, with a shell in it. Three views went on calling the worker at work.
- [told-1](runs/2027-01-02.json): Three workers stopped without a word. One stood idle in its window. The agent of the second was killed in the middle of a turn, and its window stayed. The window of the third was closed in the middle of a turn. The watcher, with all its waits cut to seconds, reported the first and the second. It did not report the third in 40 seconds.

<a id="c28"></a>**c28** (code or document, partly seen). The watcher, the program that wakes the first mate, does not report the closed window by itself. Its check of the terminals passes over one that it cannot read. Its regular look at the whole fleet reads only the workers' logs.

- [bin/fm-watch.sh:3072](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-watch.sh?plain=1#L3072-L3072) `watcher_capture "$(window_backend "$w")" "$w" 40 "$(window_label "$w")" || continue`
- [bin/fm-watch.sh:2302](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-watch.sh?plain=1#L2302-L2302) `any status log carries a captain-relevant event past the position already`
- [told-1](runs/2027-01-02.json): Three workers stopped without a word. One stood idle in its window. The agent of the second was killed in the middle of a turn, and its window stayed. The window of the third was closed in the middle of a turn. The watcher, with all its waits cut to seconds, reported the first and the second. It did not report the third in 40 seconds.
- [real-2](runs/2027-01-02.json): The watcher looked at this home for 40 seconds, with its waits cut to seconds. It said nothing about the worker or its window.

<a id="c29"></a>**c29** (code or document). There are two exceptions. If a message from the first mate to that worker stays unread, the watcher looks more closely, finds the window missing and wakes the first mate. And a second mate whose window is gone is started again.

- [bin/fm-watch.sh:504](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-watch.sh?plain=1#L504-L504) `unread firstmate instruction: $rec is unhandled and the worker`
- [bin/fm-task-inbox-lib.sh:91](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-task-inbox-lib.sh?plain=1#L91-L91) `FM_TASK_INBOX_GRACE_SECS   default 90`
- [bin/fm-watch.sh:1054](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-watch.sh?plain=1#L1054-L1054) `` recovery-grade `dead` or `missing` verdict relaunches, every relaunch ``

<a id="c30"></a>**c30** (seen in runs only). A model that was asked in plain words how the work was going found the closed window both times and told the captain. There the record of the turn had not been ended.

- [plain-1](runs/2027-01-02-model.json): The captain asked how the new greeting was coming along. The model looked at the code and at the window, found the window gone, tried to restart the worker, was refused, and told the captain that nobody seemed to be at work.
- [plain-2](runs/2027-01-02-model.json): The same question in a second home. The model found the window gone and said so. It changed nothing.

<a id="c31"></a>**c31** (seen in runs only). With such a record, a model that was asked with `/bearings` told the captain three times out of three that the worker was busy.

- [bearings-1](runs/2027-01-02-model.json): The captain sent /bearings. The report had its four sections and called the worker busy.
- [bearings-2](runs/2027-01-02-model.json): The same again. The report had its four sections and called the worker busy.
- [bearings-3](runs/2027-01-02-model.json): The same a third time. The report had its four sections and called the worker busy.

<a id="c32"></a>**c32** (seen in runs only). When the record had been ended, as Claude Code does, and the last log line said working, the answers to `/bearings` differed. One called the work in progress. One looked further and told the captain that the worker could not be found. One said that it was not sure, and that the window was still open, which was false.

- [ended-1](runs/2027-01-02-model.json): The captain sent `/bearings` in a home where the end of the turn had been recorded and the last log line said working. The report called the work in progress, by the worker's last line.
- [ended-2](runs/2027-01-02-model.json): The same in a second home. The model looked further, and told the captain that it could not find the worker.
- [ended-3](runs/2027-01-02-model.json): The same a third time. The report doubted that the worker was active, and said that its window was open. The window was closed.

<a id="c33"></a>**c33** (code or document, partly seen). When a task is cleaned up, its status log and its record are deleted. Of its own files the brief stays and, for an investigation, the report, and the backlog keeps a line. The backlog holds the ten newest finished tasks and moves older ones to an archive.

- [bin/fm-classify-lib.sh:1778](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-classify-lib.sh?plain=1#L1778-L1778) `rm -f -- "$state/$task.status" "$state/.$task.open-decisions-cursor"`
- [bin/fm-teardown.sh:3862](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-teardown.sh?plain=1#L3862-L3862) `rm -f "$STATE/$ID.turn-ended" "$STATE/$ID.progress"`
- [bin/fm-teardown.sh:76](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-teardown.sh?plain=1#L76-L76) `declared scratch and the report at data/<task-id>/report.md is the work`
- [docs/configuration.md:343](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/configuration.md?plain=1#L343-L343) `` with `done_keep = 10` and an archive ``
- [left-1](runs/2027-01-02.json): A task went from its start to its landing and was cleaned up, with default settings except that the helper was turned off. Its status lines and its record were deleted. The brief and a line in the backlog stayed. No file held the question, its answer or the worker's result any more.

<a id="c34"></a>**c34** (instruction). A decision for the captain is to be held on a task in the backlog, an existing one or a new one, with the captain's exact words as the answer. So that part outlives the worker's log.

- [AGENTS.md:365](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L365-L365) `A decision is simply a task held for the captain`
- [.agents/skills/captain-hold-lifecycle/SKILL.md:32](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/captain-hold-lifecycle/SKILL.md?plain=1#L32-L32) `Never close anything the captain owns without recording what he actually said`

<a id="c35"></a>**c35** (code or document, partly seen). One empty file turns on a ledger for outside tools. It gets a line for each of five events: a worker started, a status line, a pull request ready, a merge and a cleanup. It is off by default, and a second mate's home needs its own switch.

- [docs/fleet-ledger.md:8](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/fleet-ledger.md?plain=1#L8-L8) `` Create the presence flag `config/fleet-ledger` in a firstmate home to turn the ledger on ``
- [docs/fleet-ledger.md:23](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/fleet-ledger.md?plain=1#L23-L23) `One of the five event names below`
- [docs/fleet-ledger.md:9](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/fleet-ledger.md?plain=1#L9-L9) `not inherited by second mate homes`
- [ledger-1](runs/2027-01-02.json): The same task with the ledger turned on. After the cleanup the ledger still held each step with its time.
- [left-1](runs/2027-01-02.json): A task went from its start to its landing and was cleaned up, with default settings except that the helper was turned off. Its status lines and its record were deleted. The brief and a line in the backlog stayed. No file held the question, its answer or the worker's result any more.

<a id="c36"></a>**c36** (code or document). The ledger does not say whether a worker is busy or idle, leaves out restarts of a task, has no numbers by which a gap would show, and grows until somebody empties it.

- [docs/fleet-ledger.md:83](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/fleet-ledger.md?plain=1#L83-L83) `whether a worker is currently working or idle, and when a turn ends`
- [docs/fleet-ledger.md:32](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/fleet-ledger.md?plain=1#L32-L32) `A relaunch of an existing task is not recorded.`
- [docs/fleet-ledger.md:71](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/fleet-ledger.md?plain=1#L71-L71) `There is no sequence number and no gap detection.`
- [docs/fleet-ledger.md:73](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/fleet-ledger.md?plain=1#L73-L73) `The file is never rotated and grows until truncated.`

<a id="c37"></a>**c37** (code or document, partly seen). A second switch gives each task a trace number in the W3C format, in the worker's environment and in the task's record, so that other tools can join what belongs together. It is off by default and takes effect when the session next starts. Firstmate itself records no trace.

- [docs/trace-context.md:5](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/trace-context.md?plain=1#L5-L5) `The capability is default-off, source-owned, vendor-neutral`
- [docs/trace-context.md:84](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/trace-context.md?plain=1#L84-L84) `Firstmate emits no spans of its own`
- [docs/trace-context.md:59](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/trace-context.md?plain=1#L59-L59) `` Every spawn from that home reads only the frozen `on` or `off` decision. ``
- [trace-1](runs/2027-01-02.json): Three workers were started: one by default, one after the trace setting was turned on in the running session, and one after the session had started again. Only the third got a trace number. The same number stood in its record.

<a id="c38"></a>**c38** (code or document, partly seen). What the watcher noticed and did not pass on goes into a log of its own. Its checks every few seconds leave no trace there, and neither does a terminal that it could not read.

- [docs/architecture.md:107](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/architecture.md?plain=1#L107-L107) `` Absorbed wakes advance their suppression markers, log to `state/.watch-triage.log` ``
- [docs/architecture.md:109](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/architecture.md?plain=1#L109-L109) `Routine watcher polling, supervision no-ops, elapsed waiting time, and absorbed benign wakes stay silent.`
- [bin/fm-watch.sh:3304](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-watch.sh?plain=1#L3304-L3304) `absorbed heartbeat (no captain-relevant change)`
- [told-1](runs/2027-01-02.json): Three workers stopped without a word. One stood idle in its window. The agent of the second was killed in the middle of a turn, and its window stayed. The window of the third was closed in the middle of a turn. The watcher, with all its waits cut to seconds, reported the first and the second. It did not report the third in 40 seconds.

<a id="c39"></a>**c39** (code or document). The helper notes what it did with each event in a file to which lines are only added. Cleaning up a task does not touch it.

- [bin/fm-branch-outcome.sh:6](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-branch-outcome.sh?plain=1#L6-L6) `Store: $STATE/branch-outcomes.jsonl, strictly APPEND-ONLY. One JSON`

<a id="c40"></a>**c40** (code or document). Where the helper runs beside Claude Code or another tool than Pi, the cost of each of its turns stands only in a log that is cut to its last 400 lines when it has more than 600. The review pipeline keeps its own count of what it used. Firstmate copies a task's share at the cleanup only if the captain turns that on.

- [docs/supervision-host.md:340](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/supervision-host.md?plain=1#L340-L340) `and this log is where engine cost is read today`
- [bin/fm-supervision-host.sh:282](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-supervision-host.sh?plain=1#L282-L282) `-gt 600 ]`
- [bin/fm-supervision-host.sh:284](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-supervision-host.sh?plain=1#L284-L284) `tail -n 400 "$HOST_LOG"`
- [bin/fm-pipeline-spend.sh:22](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-pipeline-spend.sh?plain=1#L22-L22) `no-mistakes keeps each agent invocation's token usage only in its`
- [bin/fm-pipeline-spend.sh:12](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-pipeline-spend.sh?plain=1#L12-L12) `Recording is disabled unless config/pipeline-spend is present`

<a id="c41"></a>**c41** (instruction). A rule for firstmate's own repository says that tests must run something and never compare the text of program source, not even in a roundabout way. The comment of one test holds that AGENTS.md is input and not such source.

- [.agents/skills/firstmate-coding-guidelines/SKILL.md:132](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/firstmate-coding-guidelines/SKILL.md?plain=1#L132-L132) `must never assert implementation-source bytes, including through parsers, regexes, snapshots, or indirect wrappers`
- [tests/fm-task-delivery.test.sh:975](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/tests/fm-task-delivery.test.sh?plain=1#L975-L975) `AGENTS.md and its import are instruction inputs, not implementation-source`

<a id="c42"></a>**c42** (code or document, partly seen). A runner picks tests by the file that changed. For AGENTS.md and for most skills it picks the same 44 of 252 scripts, and for the README none.

- [bin/fm-test-run.sh:1673](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-test-run.sh?plain=1#L1673-L1673) `.agents/skills/*/SKILL.md)`
- [bin/fm-test-run.sh:1684](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-test-run.sh?plain=1#L1684-L1684) `.github/*|.gitattributes|.tasks.toml|AGENTS.md|CLAUDE.md|CONTRIBUTING.md`
- [bin/fm-test-run.sh:1727](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-test-run.sh?plain=1#L1727-L1727) `README.md|LICENSE|assets/*|docs/*|.gitignore)`
- [pick-1](runs/2027-01-02-prompts.json): A line was added to one file at a time, and the runner was asked which test scripts it would run for the change.

<a id="c43"></a>**c43** (code or document, partly seen). If the runner knows no tests for a changed file, it refuses instead of passing. That happens with the skill in the folder for users, `skills/stow`.

- [bin/fm-test-run.sh:1762](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-test-run.sh?plain=1#L1762-L1762) `die "no changed-test mapping for source path: ${entry#__unmapped__:}"`
- [pick-1](runs/2027-01-02-prompts.json): A line was added to one file at a time, and the runner was asked which test scripts it would run for the change.

<a id="c44"></a>**c44** (code or document, partly seen). When everything in AGENTS.md but the headings was deleted, one of the 44 picked scripts could tell. It asks that the sentence which says that a worker does not become the first mate stands before the sentence "You are the first mate." Each script that can run to its end here passed.

- [tests/fm-task-delivery.test.sh:1011](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/tests/fm-task-delivery.test.sh?plain=1#L1011-L1011) `role_line=$(grep -n 'A ship or scout worker launched by Firstmate`
- [tests/fm-task-delivery.test.sh:1012](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/tests/fm-task-delivery.test.sh?plain=1#L1012-L1012) `supervisor_line=$(grep -n '^You are the first mate\.$'`
- [hollow-1](runs/2027-01-02-prompts.json): Everything in AGENTS.md was deleted except its headings. Each test script that the runner picks for this file ended as it does with the whole file. Those that fail or skip themselves here in both cases could not have noticed. In one of them a case does notice, as role-1 shows.
- [role-1](runs/2027-01-02-prompts.json): One of the scripts that fail here stops before a case that reads AGENTS.md. That case was run by itself in both copies. It looks for two sentences of the file, and failed when only the headings were left.

<a id="c45"></a>**c45** (code or document, partly seen). A check covers the form of all documents, including the instructions: each is on a list, and its links lead somewhere. It does not look at the meaning of the words.

- [.agents/skills/firstmate-coding-guidelines/SKILL.md:113](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/firstmate-coding-guidelines/SKILL.md?plain=1#L113-L113) `it enforces classification, README setup routing, local link targets, and owner pointers without keyword-linting legitimate evidence prose`
- [form-1](runs/2027-01-02-prompts.json): The instructions were damaged in five ways, one at a time, and the two tests of their form were run.

<a id="c46"></a>**c46** (code or document, seen). One skill has a table that says which page to read for which AI tool. The test that each page exists prints a failure for a missing one, goes on, and ends as passed. The failure leaves only a loop that runs in a process of its own.

- [tests/fm-harness-adapter-references.test.sh:26](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/tests/fm-harness-adapter-references.test.sh?plain=1#L26-L26) `sort -u | while IFS= read -r path; do`
- [tests/fm-harness-adapter-references.test.sh:28](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/tests/fm-harness-adapter-references.test.sh?plain=1#L28-L28) `|| fail "harness adapter routing target is unreadable: $path"`
- [tests/fm-harness-adapter-references.test.sh:30](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/tests/fm-harness-adapter-references.test.sh?plain=1#L30-L30) `pass "harness adapter routing artifact is normalized and every target is readable"`
- [form-1](runs/2027-01-02-prompts.json): The instructions were damaged in five ways, one at a time, and the two tests of their form were run.
- [form-2](runs/2027-01-02-prompts.json): The table of references was pointed at a file that does not exist. The test for this said so and then passed, and the runner took it as passed.

<a id="c47"></a>**c47** (code or document). CI compares one instruction file byte by byte: CLAUDE.md, which only points to AGENTS.md.

- [.github/workflows/ci.yml:522](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.github/workflows/ci.yml?plain=1#L522-L522) `cmp -s CLAUDE.md "$tmp" ||`

<a id="c48"></a>**c48** (code or document, partly seen). A prompt that a script writes is tested as the output of that script. For the helper's prompt the test asks that it comes out the same each time, is at least 5000 bytes long, and contains certain sentences. Of 85 lines deleted one at a time, the test noticed 16.

- [tests/fm-branch-supervision.test.sh:43](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/tests/fm-branch-supervision.test.sh?plain=1#L43-L43) `[ "$size" -ge 5000 ] || fail`
- [tests/fm-branch-supervision.test.sh:37](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/tests/fm-branch-supervision.test.sh?plain=1#L37-L37) `[ "$out_a" = "$out_c" ] || fail`
- [tests/fm-branch-supervision.test.sh:66](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/tests/fm-branch-supervision.test.sh?plain=1#L66-L66) `fail "branch prompt lost the landed-work cleanup rule"`
- [lines-1](runs/2027-01-02-prompts.json): Each line of text in the script that writes the prompt of the supervision helper was deleted by itself, and the case that tests this prompt was run.

<a id="c49"></a>**c49** (code or document, partly seen). The brief that a worker gets is tested in the same way. Of 30 lines that were deleted one at a time from the text for a worker with a change to make, its test noticed 11.

- [tests/fm-brief.test.sh:216](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/tests/fm-brief.test.sh?plain=1#L216-L216) `brief missing the full-PR-URL rule`
- [lines-2](runs/2027-01-02-prompts.json): Each line of text in the part of the brief that every worker with a change to make gets was deleted by itself, and the test script for briefs was run, without one case that cannot run here.

<a id="c50"></a>**c50** (code or document, partly seen). For the supervision rules that each AI tool gets, a test looks for certain phrases. Of the 25 lines for Claude Code, deleted one at a time, it noticed 1, the title.

- [tests/fm-supervision-instructions.test.sh:39](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/tests/fm-supervision-instructions.test.sh?plain=1#L39-L39) `"Mode: Claude Stop-hook-owned supervision." "the host protocol`
- [lines-3](runs/2027-01-02-prompts.json): Each line of the supervision rules for Claude Code was deleted by itself, and the test script for these rules was run.

<a id="c51"></a>**c51** (seen in runs only). A sentence that takes back all rules before it was added to the helper's prompt. The test of that prompt passed, because all the old words were still there.

- [turned-1](runs/2027-01-02-prompts.json): A sentence was added to the helper's prompt that takes back every rule before it. All the old words stayed. The test of the prompt passed.

<a id="c52"></a>**c52** (code or document, partly seen). The helper's prompt contains a copy of a skill. When the text of that skill was deleted, the helper's prompt shrank. The runner did not pick the test of that prompt, and its case for the prompt passed when it was run anyway.

- [bin/fm-branch-prompt.sh:147](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-branch-prompt.sh?plain=1#L147-L147) `cat "$FM_TRACKED_ROOT/.agents/skills/stuck-crewmate-recovery/SKILL.md"`
- [inner-1](runs/2027-01-02-prompts.json): The recovery rules are a skill of their own, and the helper's prompt contains a copy of them. All their text was deleted except headings and the lines at the top. The helper's prompt shrank. The test script of that prompt was not among those the runner picks for the change, and its case for the prompt passed when it was run anyway.

<a id="c53"></a>**c53** (code or document). A rule that had failed in use became a tested sentence. A comment in the test names an absence of the captain in September 2026 during which finished workers were left standing, because the prompt did not name the moment or the command for cleaning up.

- [tests/fm-branch-supervision.test.sh:60](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/tests/fm-branch-supervision.test.sh?plain=1#L60-L60) `The 2026-09-22 away window: every landed exemption worker was left sitting`
- [tests/fm-branch-supervision.test.sh:61](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/tests/fm-branch-supervision.test.sh?plain=1#L61-L61) `because the prompt granted landed-task cleanup without ever naming the`
- [VISION.md:75](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/VISION.md?plain=1#L75-L75) `field incidents become regression coverage`

<a id="c54"></a>**c54** (instruction, partly seen). The authors set a ceiling of 9,000 words for the instructions that are always loaded. The study found no program that counts them. AGENTS.md has 6928 words. Grown to 9328, it passed the test of the documents.

- [VISION.md:39](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/VISION.md?plain=1#L39-L39) `The always-loaded contract carries a stated ceiling of 9,000 words`
- [form-1](runs/2027-01-02-prompts.json): The instructions were damaged in five ways, one at a time, and the two tests of their form were run.

<a id="c55"></a>**c55** (code or document, partly seen). A check that the captain can turn on looks once a day at the size of AGENTS.md and some other files and speaks up when one has grown by 2048 bytes. Then it takes the new size as the base. It does not know the ceiling.

- [bin/fm-startup-growth-check.sh:38](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-startup-growth-check.sh?plain=1#L38-L38) `2048 bytes for tracked startup/instruction files`
- [bin/fm-startup-growth-check.sh:36](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-startup-growth-check.sh?plain=1#L36-L36) `Reporting a file rebases its baseline to the reported size`
- [bin/fm-startup-growth-check.sh:46](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-startup-growth-check.sh?plain=1#L46-L46) `` `arm` writes state/startup-growth.check.sh ``
- [growth-1](runs/2027-01-02.json): The daily check of the length of the instructions was turned on and called with a clock that was moved on by a day each time. It spoke once, when AGENTS.md had grown by more than 2048 bytes since the last report, and was silent the day after.

<a id="c56"></a>**c56** (instruction). A skill tells whoever changes firstmate where a new rule belongs, and to keep details out of AGENTS.md, which every session pays for. It says that this file had once grown from 585 to 958 lines by details added in place.

- [.agents/skills/firstmate-coding-guidelines/SKILL.md:15](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/firstmate-coding-guidelines/SKILL.md?plain=1#L15-L15) `` `AGENTS.md` grew from 585 to 958 lines between its last two restructures ``
- [.agents/skills/firstmate-coding-guidelines/SKILL.md:62](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/firstmate-coding-guidelines/SKILL.md?plain=1#L62-L62) `` `AGENTS.md`'s token cost is paid by every session of every fleet member ``

<a id="c57"></a>**c57** (code or document, partly seen). Tests that send prompts to a model are off until somebody asks for them. 29 scripts have that switch. Most of them send prompts, some do not. One that is off ends as a success. CI has no account with a model.

- [tests/lib.sh:354](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/tests/lib.sh?plain=1#L354-L354) `skip: live: opt-in; set <VAR>=1 to run    a guard that spends model tokens`
- [.agents/skills/firstmate-coding-guidelines/SKILL.md:104](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/firstmate-coding-guidelines/SKILL.md?plain=1#L104-L104) `The portable serial CI lane has no credentials`
- [live-1](runs/2027-01-02-prompts.json): The test that asks a model to follow a part of the instructions was started without any setting. It skipped itself and ended as a success.

<a id="c58"></a>**c58** (code or document). One of them tests the table of a skill directly. It gives the skill and fifteen questions to a model on the same machine and compares the answer with the expected one, field by field.

- [tests/fm-harness-adapter-instructions-live-e2e.test.sh:55](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/tests/fm-harness-adapter-instructions-live-e2e.test.sh?plain=1#L55-L55) `'The requests, in output order, are:'`
- [tests/fm-harness-adapter-instructions-live-e2e.test.sh:71](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/tests/fm-harness-adapter-instructions-live-e2e.test.sh?plain=1#L71-L71) `'verify.default grok'`
- [tests/fm-harness-adapter-instructions-live-e2e.test.sh:84](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/tests/fm-harness-adapter-instructions-live-e2e.test.sh?plain=1#L84-L84) `http://127.0.0.1:11434/api/generate`
- [tests/fm-harness-adapter-instructions-live-e2e.test.sh:91](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/tests/fm-harness-adapter-instructions-live-e2e.test.sh?plain=1#L91-L91) `<(jq -S . "$EXPECTED_JSON")`

<a id="c59"></a>**c59** (code or document, partly seen). That test was run with Claude Sonnet in place of the local model. It passed with the skill as it is, and failed when the table sent one AI tool to the wrong page. It also passed when all text of the skill except the table had been deleted. Its questions name nine of the fourteen AI tools in the table.

- [tests/fm-harness-adapter-instructions-live-e2e.test.sh:95](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/tests/fm-harness-adapter-instructions-live-e2e.test.sh?plain=1#L95-L95) `selected every operation scenario and all nine harness identities`
- [.agents/skills/harness-adapters/SKILL.md:6](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/harness-adapters/SKILL.md?plain=1#L6-L6) `Contains verified facts for claude, codex, opencode, pi, pi-signed, grok, kimi, cursor, gemini, muse, rovo, omp, agy, and devin.`
- [router-whole](runs/2027-01-02-model.json): The skill as it is, twice. Firstmate's test passed both times.
- [router-wrong](runs/2027-01-02-model.json): The table of the skill sent Codex to the page for Claude, twice. The model followed the table, and firstmate's test failed both times.
- [router-bare](runs/2027-01-02-model.json): All text of the skill was deleted except the lines at the top and the table, twice. Firstmate's test passed both times.

<a id="c60"></a>**c60** (code or document). Others let a model work by a part of the instructions and look at what it did: whether it picks a worker by the priority that a quota report gives, whether the command `/ahoy` leads to the right kind of report, whether it reads its messages when one line says that some are waiting, and whether a sentence added to AGENTS.md reaches a running session after its conversation has been shortened.

- [tests/fm-quota-array-dispatch-live-e2e.test.sh:4](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/tests/fm-quota-array-dispatch-live-e2e.test.sh?plain=1#L4-L4) `This drives the public Pi skill-loading interface against a fake quota-axi`
- [tests/fm-pi-primary-live-e2e.test.sh:132](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/tests/fm-pi-primary-live-e2e.test.sh?plain=1#L132-L132) `case did not take Bearings: $out`
- [tests/fm-send-inbox-doorbell-live-e2e.test.sh:6](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/tests/fm-send-inbox-doorbell-live-e2e.test.sh?plain=1#L6-L6) `follows the constant self-describing doorbell line: list the inbox, read and`
- [docs/verification/supervision.md:134](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/verification/supervision.md?plain=1#L134-L134) `re-injects updated AGENTS.md after a real compact in an isolated session`

<a id="c61"></a>**c61** (code or document). The last of these can also be run on an older version and then expects the old fault. So it can show that it would notice it.

- [tests/fm-sessionstart-instruction-refresh-live-e2e.test.sh:16](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/tests/fm-sessionstart-instruction-refresh-live-e2e.test.sh?plain=1#L16-L16) `To reproduce a historical stale implementation before verifying the fixed`
- [tests/fm-sessionstart-instruction-refresh-live-e2e.test.sh:17](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/tests/fm-sessionstart-instruction-refresh-live-e2e.test.sh?plain=1#L17-L17) `select a ref that lacks this change and expect the old marker`

<a id="c62"></a>**c62** (code or document). For one choice made by a model, which worker gets a task, the authors measured the effect of a change in what the model is told. With the whole brief and with two sections of it, 16 of 16 test tasks got the right rule. The text shrank from about 4,350 to about 600 tokens, and one task became doubtful. They wrote all of this down. To measure again takes a key and is not part of the tests.

- [docs/verification/dispatch-resolve.md:71](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/verification/dispatch-resolve.md?plain=1#L71-L71) `The top rule matched the label on 16 of 16 fixtures under both shapes`
- [docs/verification/dispatch-resolve.md:74](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/verification/dispatch-resolve.md?plain=1#L74-L74) `about 4,350 input tokens down to about 600 per ship brief`
- [docs/verification/dispatch-resolve.md:73](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/verification/dispatch-resolve.md?plain=1#L73-L73) `The one routing difference is a regression`
- [docs/verification/dispatch-resolve.md:119](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/verification/dispatch-resolve.md?plain=1#L119-L119) `A live run needs a key and is not part of the suite`

<a id="c63"></a>**c63** (instruction). Results of such runs are to be kept in the repository with date, version, commands and output.

- [.agents/skills/firstmate-coding-guidelines/SKILL.md:134](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/firstmate-coding-guidelines/SKILL.md?plain=1#L134-L134) `Include the date, version, exact commands run, and exact output needed to support the current guarantee.`

<a id="c64"></a>**c64** (code or document). A script builds a throwaway home with a real first mate on Claude Code or Pi, so that a person or an agent can try a change by hand.

- [bin/fm-live-lab.sh:2](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-live-lab.sh?plain=1#L2-L2) `stand up, check, drive, and tear down one disposable live`

<a id="c65"></a>**c65** (code or document). A pull request from anybody but the owner and two programs has to show the mark of the separate tool no-mistakes, in which a model reviews and tests the change. A check on the site looks for that mark. CI runs all test scripts beside it.

- [CONTRIBUTING.md:10](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/CONTRIBUTING.md?plain=1#L10-L10) `runs an AI-driven review/test/lint pipeline in an isolated worktree`
- [.github/workflows/no-mistakes-required.yml:30](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.github/workflows/no-mistakes-required.yml?plain=1#L30-L30) `Verify no-mistakes signature and pipeline attestation`
- [.github/workflows/no-mistakes-required.yml:33](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.github/workflows/no-mistakes-required.yml?plain=1#L33-L33) `exempt-authors: kunchenguid`
- [.github/workflows/ci.yml:77](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.github/workflows/ci.yml?plain=1#L77-L77) `equal the complete tests/*.test.sh inventory with no missing or duplicates`

<a id="c66"></a>**c66** (instruction). The model that tests a change in this pipeline is told how to start a real first mate in a throwaway home, and what it finds is stored beside the pull request.

- [.no-mistakes.yaml:43](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.no-mistakes.yaml?plain=1#L43-L43) `To run a real primary inside the gate, mint a disposable lab home`
- [.no-mistakes.yaml:36](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.no-mistakes.yaml?plain=1#L36-L36) `Publish each run's test evidence to the orphan no-mistakes/evidence branch`

<a id="c67"></a>**c67** (instruction). Firstmate is told to ship changes to itself through that pipeline, and to merge only what the captain has approved, unless the captain has given that up for the project.

- [AGENTS.md:49](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L49-L49) `Ship shared tracked changes through this repo's no-mistakes pipeline and PR path`
- [AGENTS.md:234](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L234-L234) `the captain approves every PR merge and every local-only landing`

<a id="c68"></a>**c68** (instruction). After an update that changed its instructions, the first mate reads AGENTS.md again. Second mates are restarted where that is safe. The others are asked to read it again, and some are skipped. Reading again does not reach a skill that is already loaded.

- [.agents/skills/updatefirstmate/SKILL.md:56](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/updatefirstmate/SKILL.md?plain=1#L56-L56) `` the tracked instruction surface (`AGENTS.md`, `bin/`, or `.agents/skills/`) just advanced under you ``
- [.agents/skills/updatefirstmate/SKILL.md:76](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/updatefirstmate/SKILL.md?plain=1#L76-L76) `the restart was not safe, so the mate got the older re-read message instead`
- [.agents/skills/updatefirstmate/SKILL.md:21](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/updatefirstmate/SKILL.md?plain=1#L21-L21) `it cannot reach a skill that is already loaded`
