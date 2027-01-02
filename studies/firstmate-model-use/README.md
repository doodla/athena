# How firstmate uses its models

[firstmate](https://github.com/kunchenguid/firstmate) is a tool in which one AI agent directs several others that write code. The person it works for is the *captain*. The *first mate* is the agent that talks to the captain. Each *worker* does one task, a *secondmate* is a lasting second firstmate with a field of its own, and a *helper* handles routine events for the first mate. Each of them is a conversation with a model, and a model is sent its whole conversation again at every call. This study asks how firstmate divides work between these conversations, what each is given to read, which model it gets, and where the tokens go.

It describes one version of firstmate, commit [`6407052`](https://github.com/kunchenguid/firstmate/tree/6407052f4c521e39401ce2305dfa45d201249827). It comes from reading the source. 24 of its 50 claims were also, or only, seen by [weighing what was really sent](#what-was-measured) or [watching a model](#what-a-real-model-did). Each statement links to a numbered claim at the end, with the exact lines or the run behind it. A claim marked *instruction* is a rule or a statement in words, and the study found no code that enforces it. Terms are explained under [Words used here](#words-used-here). The companion studies follow [a single task](../firstmate-work-handling/), [the long-running session](../firstmate-long-running-sessions/), [the captain's side](../firstmate-working-with-its-human/), [what firstmate remembers](../firstmate-memory/), [the agreements between agents and tools](../firstmate-protocols/), [how it checks its own work](../firstmate-verification/), [trust and security](../firstmate-trust-and-security/), [what a person can see of it, and how its prompts are tested](../firstmate-observability-and-testing/) and [its prompts](../firstmate-prompts/).

## The short answer

- **How work is split.** By role. The first mate talks to the captain and hands nearly all work on projects to others [[c1]](#c1). Each worker has a conversation of its own [[c2]](#c2). Routine events go to the helper [[c4]](#c4). Watching is done by a shell script, which itself costs no tokens [[c6]](#c6).
- **What each is given.** The first mate and each secondmate get the whole of firstmate's instructions, in every call [[c7]](#c7) [[c12]](#c12). A worker gets its brief and not those instructions [[c10]](#c10). The helper gets a short prompt of its own [[c13]](#c13).
- **Which model.** The captain decides. Without rules from the captain, a worker runs on the default of its AI tool [[c26]](#c26). The helper runs on sonnet [[c28]](#c28). The first mate may not step down to a weaker model by itself [[c34]](#c34).
- **Where the tokens go.** Into sending the same text again. In the runs, 21 events made the first mate's conversation send 6.5 million bytes, and 99% of that was a repeat of the request before. The helper sent 2.0 million for the same events, and the first mate then nothing [[c21]](#c21) [[c22]](#c22).
- **What keeps that low.** The free script, the small conversation for routine events, its fresh start after 20 turns, and a prompt that never changes, so that a provider's cache can serve it [[c6]](#c6) [[c19]](#c19) [[c20]](#c20).

The largest gap is that firstmate does not know most of what it spends. It logs the helper's tokens, though not on Pi, and for the first mate, the secondmates and the workers the study found no count [[c36]](#c36) [[c38]](#c38). See [Weak points](#weak-points).

## Who does what, and with what

| Conversation | Does | Is given at the start | Model | How long it lasts |
| --- | --- | --- | --- | --- |
| First mate | Talks to the captain, hands out work, judges results [[c1]](#c1) | All of AGENTS.md, a list of firstmate's skills, a start-up report [[c7]](#c7) [[c9]](#c9) | The one the captain started it with | As long as the session. Firstmate sets no limit [[c48]](#c48) |
| Helper | Handles events that it may handle alone [[c4]](#c4) [[c46]](#c46) | A fixed prompt, and, while the captain is present, what the captain and the first mate said since the last event [[c13]](#c13) [[c14]](#c14) | sonnet, unless a file names another [[c28]](#c28). On Pi the first mate's, unless the captain chose [[c35]](#c35) | 20 turns unless changed, or the session. On Pi the session [[c19]](#c19) |
| Worker | One task, in its own copy of the project [[c2]](#c2) | Its brief, and a statement that the brief can be trusted [[c10]](#c10) | By the captain's rules, or the AI tool's default [[c26]](#c26) [[c29]](#c29) | One task |
| Secondmate | A field of work, with workers of its own [[c3]](#c3) | The same as the first mate, and a charter [[c12]](#c12) [[c3]](#c3) | By one line in a file, or the AI tool's default [[c27]](#c27) | Lasting |
| No model at all | Watches, sorts events, prints the start-up report [[c6]](#c6) [[c9]](#c9) | | | Always |

Two rules keep this shape. On Claude Code the first mate may not start agents by that tool's own means, because firstmate would not know of them [[c5]](#c5). And secondmates do not start secondmates, because each layer costs meaning and tokens [[c3]](#c3).

## What was measured

On 2 January 2027 firstmate ran in throwaway homes with Claude Code 2.1.358. A program stood in for the model and kept every request. So these are the real requests, and nothing was spent. The [record](runs/2027-01-02.json) holds the numbers. KB means 1000 bytes.

### The first request of each conversation

| In KB | First mate | Secondmate | Worker | Worker on firstmate itself | Helper |
| --- | ---: | ---: | ---: | ---: | ---: |
| Claude Code's tools | 34.9 | 34.6 | 34.6 | 34.6 | 6.3 |
| The system prompt | 8.7 | 7.5 | 8.1 | 8.1 | 27.3 |
| Claude Code's own skills, a list | 6.5 | 7.0 | 7.0 | 7.0 |  |
| AGENTS.md | 49.0 | 49.0 |  | 49.1 |  |
| Firstmate's skills, a list | 11.5 | 11.5 |  | 11.5 |  |
| Beginning of the start-up report | 2.2 | 2.3 |  |  |  |
| Everything else | 5.5 | 5.2 | 6.1 | 6.1 | 2.0 |
| **All** | **118.3** | **117.1** | **55.9** | **116.5** | **35.6** |

- **The first mate.** 53% of its first request is firstmate's: AGENTS.md, the list of skills and the beginning of the start-up report. Most of the rest is Claude Code's own [[c43]](#c43).
- **Skills.** The main texts of the 28 skills are 353 KB together. Only their descriptions, 11.5 KB, are in every request [[c7]](#c7) [[c8]](#c8).
- **The start-up report.** It was 15.6 KB long here. Claude Code passed on the first 2 KB and the name of a file with the rest. In a home with less work and the helper off it was 9.8 KB long and arrived whole [[c9]](#c9).
- **A worker.** Its brief adds 10.8 KB when it reads it [[c10]](#c10). On a copy of firstmate itself, the worker was sent 61 KB of instructions for the first mate too [[c11]](#c11).
- **The helper.** Its first request is less than a third as large as the first mate's. More than three quarters of it is the fixed prompt [[c13]](#c13) [[c20]](#c20).
- **Tools that are refused.** The first mate is sent descriptions of tools that a hook then refuses [[c5]](#c5). A local list with four of the 16 recommended names removed three tools, and the description of the tools was then 15.9 KB smaller [[c42]](#c42).

### What an event costs

A busy worker wrote five lines that it was still working. No model was called [[c6]](#c6). Then 21 events came that had to be handled, once with the helper and once without:

| | Helper on | Helper off |
| --- | ---: | ---: |
| Requests of the first mate | 0 | 42 |
| Requests of the helper | 42 | 0 |
| First request for an event | 35.9 KB | 130.6 KB |
| Each event then adds | 1.2 KB | 2.3 KB |
| All 21 events | 2.0 million bytes | 6.5 million bytes |
| Of that, the same as in the request before | 97% | 99% |

With the helper, the 21st event went to a new conversation, and the request fell from 59.9 KB back to 35.9 KB [[c19]](#c19). It was word for word the request with which the old conversation had begun, because the prompt is fixed, the event only names a file, and the captain had said nothing new [[c20]](#c20).

This saving holds for events that the helper calls routine. News for the captain, such as the finished result of work they asked for, costs both conversations a turn while the captain is present [[c47]](#c47). One such event was tried. It caused two requests of the helper and two of the first mate.

The first mate's requests start higher with the helper off, partly because the start-up report was then short enough to be passed on whole [[c9]](#c9). This table also counts the marks around the texts, so its numbers are a little higher than those in the first table.

The scripted model calls one tool for each event. A real model calls several, and each call sends the conversation again. So real sums are higher, for both.

To run this again, which takes about seven minutes: `cargo build -p lab`, then `target/debug/lab run <firstmate source> <record file> first-requests working-lines events-with-helper events-without-helper`.

## What a real model did

Claude Sonnet read three of firstmate's texts and played the first mate in four short runs. The [record](runs/2027-01-02-model.json) has the numbers, and [model-messages.md](runs/model-messages.md) has what it was told.

- **Tokens for a byte.** AGENTS.md took about 15,400 to 17,100 tokens, the helper's prompt about 8,700 to 9,700, and a brief about 3,700 to 4,100. The lower number leaves out the line numbers that the reading tool adds. Firstmate's own rule, one token for every 3 bytes, gives 16,166, 9,048 and 3,597 [[c17]](#c17). So for these three texts the rule is close. The descriptions of tools were not tried.
- **One finished task, without a helper.** In both runs the model read the event, looked at the work, acknowledged the event and asked the captain before landing anything. It used seven calls of a tool, two of them to read AGENTS.md and the start-up report. It loaded two or three skills on the way. Its conversation was then 31,000 to 38,000 tokens larger than that of an agent with nothing to do, and about half of that was AGENTS.md [[c44]](#c44).
- **One small request.** In both runs the model loaded the text about AI tools and the three parts of it that its instructions name, wrote a brief, and started a worker. It also opened the document about configuration, and how much of it was read is not known. It chose a low effort and named no model [[c45]](#c45) [[c26]](#c26) [[c30]](#c30).

The authors measured the helper itself with a real model, which this study did not. While the captain was away, an event cost between $0.05 and $0.21 [[c23]](#c23). In one turn up to 423,687 tokens came from the cache. That fits the picture above: many calls, each sending the same text again.

## Which model gets the work

- **Workers.** The captain can write rules in plain words, such as "a trivial edit goes to a cheap model". The first mate decides which rule fits. Code checks that the rules are well formed, and refuses to start a worker when rules exist and no tool was named. It cannot tell whether the rules were followed [[c29]](#c29). Without rules no model is named. In the lab the first mate ran on Sonnet and its worker on Opus, which was Claude Code's default there [[c26]](#c26).
- **Several choices in a rule.** The first mate reads the quotas once and takes the model whose paid quota would otherwise go unused. It must not take a weaker kind of model for that reason [[c31]](#c31) [[c34]](#c34).
- **Matching rules elsewhere.** With a key for an outside service, a model there matches task and rule, and the first mate's conversation is spared that thinking [[c32]](#c32).
- **Effort.** Where nobody set it: low for clear work, xhigh for unclear research or design, and max only if the captain asks [[c30]](#c30). An effort that the AI tool does not know is recorded and left out [[c33]](#c33).
- **The helper.** A cheaper model is thought to be enough, because watching is easier than talking with the captain [[c35]](#c35) [[c28]](#c28).

## What firstmate does to save tokens

| Means | Saves | Held by |
| --- | --- | --- |
| A script watches and sorts [[c6]](#c6) | A call for each look and each line that changes nothing | Code |
| A helper for routine events [[c21]](#c21) | Sending the first mate's conversation | Code |
| A fresh conversation after 20 turns [[c19]](#c19) | Sending old events | Code |
| A fixed prompt and, on Pi, one cache key for the home [[c20]](#c20) [[c24]](#c24) | Paying in full for the beginning. For Pi the authors reckon with 60% from the cache on a first call and 95% later [[c25]](#c25) | Code |
| Skills loaded when needed [[c8]](#c8) | Sending rules that do not apply | Words |
| One start-up report, with limits [[c9]](#c9) [[c15]](#c15) [[c16]](#c16) | Several turns of reading, and finished or old entries | Code for the limits, words for not reading again |
| A budget for memory files [[c17]](#c17) and a ceiling for instructions [[c18]](#c18) | Growth of what is always sent | A script measures the first. The ceiling is words. A daily check that reports growth can be turned on [[c50]](#c50) |
| Waiting workers that do not look for answers [[c40]](#c40) | Turns without news | Words in the brief, off by default |

Behind them stand two rules of the authors: the fewest tokens that do a task well, and no intelligence for what a script can do [[c41]](#c41).

How many workers run at once is hardly limited while the captain is present: the first mate starts independent work at once and mentions the cost only as a courtesy [[c39]](#c39). While the captain is away, code allows 4 at a time unless the captain gave another number [[c49]](#c49).

## What is counted

| Spent by | Count |
| --- | --- |
| The helper | Outside Pi, one line for each turn, with tokens and cost. The log is cut to 400 lines when it passes 600 [[c36]](#c36) |
| The review tool no-mistakes | One line for each task, if the captain turns it on [[c37]](#c37) |
| The outside service that matches rules | Shown with each answer [[c38]](#c38) |
| The first mate, the secondmates, the workers' own conversations, the helper on Pi | None found [[c38]](#c38) |

## Why it is built this way

*Stated* means that the authors give the reason. *Inferred* means that the reason is this study's reading. Every cost of changing is this study's estimate.

**Scripts watch, models judge.** A shell script waits for news and sorts it. A model is called when something may need a decision, and hardly otherwise.

- Instead of: Let an agent look at the workers at fixed times.
- Cost: The sorting must be right without understanding. When the script is unsure it calls a model all the same.
- Cost of changing it: High (inferred): the watcher, its queue and the hooks are the centre of firstmate.
- Reason: *stated*. "intelligence must never be spent on what a script can do exactly and repeatably" ([VISION.md:35](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/VISION.md?plain=1#L35-L35)) [[c6]](#c6) [[c41]](#c41)

**Routine events get a conversation of their own.** A helper with a short prompt and two tools handles what it may handle alone.

- Instead of: Let the first mate handle every event in the captain's conversation.
- Cost: The helper knows the captain's words only from a copy, and news for the captain is handled twice.
- Cost of changing it: Medium (inferred): a file turns it off, and the first mate then handles all events.
- Reason: *inferred*. The authors describe the effect, routine events stay out of the captain's conversation, and give a reason for the cheaper model, that this is an easier job. That it also saves sending the long conversation again is this study's reading. ([docs/configuration.md:204](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/configuration.md?plain=1#L204-L204)) [[c4]](#c4) [[c13]](#c13) [[c21]](#c21) [[c28]](#c28) [[c47]](#c47)

**The helper forgets on purpose.** After 20 turns the helper starts a new conversation.

- Instead of: Keep one conversation for as long as the session lasts.
- Cost: What it learned on the way is gone, unless it is in a file. On Pi the limit does not apply.
- Cost of changing it: Low (inferred): it is one number.
- Reason: *stated*. "because each wake adds history and the per-wake cost grows with it" ([docs/supervision-host.md:332](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/supervision-host.md?plain=1#L332-L332)) [[c19]](#c19)

**The helper's prompt never changes.** The prompt is made only from firstmate's own files. What is new stands at the end of the conversation.

- Instead of: Put the state of the work into the prompt, so that the helper need not look it up.
- Cost: The helper must read the current state itself, with calls of a tool.
- Cost of changing it: Low (inferred): one script writes the prompt.
- Reason: *stated*. "only pays off while the request prefix stays" ([bin/fm-branch-prompt.sh:7](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-branch-prompt.sh?plain=1#L7-L7)) [[c20]](#c20) [[c24]](#c24)

**One report in place of many reads.** A script prints at the start what every session needs.

- Instead of: Tell the agent which files to read.
- Cost: The report is long, and Claude Code passes on only its beginning when it is too long.
- Cost of changing it: Medium (inferred): the start-up and the instructions rely on it.
- Reason: *stated*. "belong in a script, not in N agent turns." ([bin/fm-session-start.sh:12](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-session-start.sh?plain=1#L12-L12)) [[c9]](#c9) [[c15]](#c15) [[c16]](#c16)

**No agents that firstmate does not know of.** On Claude Code the first mate may not use that tool's own helpers, also where they would be quick and cheap.

- Instead of: Allow them for reading and thinking.
- Cost: Small side questions are answered in the first mate's own conversation, or need a worker.
- Cost of changing it: Low (inferred): one hook, which an environment variable turns off.
- Reason: *stated*. "untracked project work contributes nothing to the in-flight count" ([docs/subagent-guard.md:20](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/subagent-guard.md?plain=1#L20-L20)) [[c5]](#c5)

**Few layers.** Secondmates do not start secondmates.

- Instead of: Let each secondmate divide its field further.
- Cost: One first mate must oversee every secondmate itself.
- Cost of changing it: Medium (inferred): records and messages assume one level.
- Reason: *stated*. "every layer between the captain's intent and the acting agent costs fidelity and tokens" ([VISION.md:38](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/VISION.md?plain=1#L38-L38)) [[c3]](#c3)

**The captain chooses the models.** Without the captain's rules firstmate names no model for a worker.

- Instead of: Ship rules that give easy work to a cheap model.
- Cost: Until the captain writes rules, easy and hard work run on the same model.
- Cost of changing it: Low (inferred): an example of such rules is in the documentation, to be copied.
- Reason: *inferred*. The vision calls model choices captain-owned and forbids a quiet step down. Rules that came with firstmate would be such a step for some captains. ([VISION.md:67](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/VISION.md?plain=1#L67-L67)) [[c26]](#c26) [[c29]](#c29) [[c34]](#c34)

## Weak points

Each has the strongest defence the study could find.

1. **Most conversations are not counted** (severity major, impact medium, effort to fix medium). Firstmate's records hold tokens for the helper where the supervision host runs it, and for the review tool if asked. For the first mate, the secondmates and the workers the study found no count. So neither the captain nor firstmate can tell from its records what a task cost, or whether its own rule, the fewest tokens that do it well, is kept. [[c36]](#c36) [[c38]](#c38) [[c41]](#c41)
   *Defence:* An AI tool may show its own use. Each counts in its own way, so one count for all would be much work. Where a rule offers several models, firstmate reads the quota first.
2. **The first mate has no fresh start** (severity minor, impact medium, effort to fix medium). The helper starts afresh after 20 turns because a long conversation makes every event dearer. The same is true of the first mate's conversation, which starts larger, and it has no such limit. With the helper off it grows with every event. [[c48]](#c48) [[c22]](#c22) [[c19]](#c19)
   *Defence:* It holds what the captain said, so cutting it is riskier. The AI tool shortens it when it is full, and with the helper on it grows more slowly.
3. **A worker on firstmate reads two roles** (severity minor, impact medium, effort to fix low). A worker on firstmate's own repository is sent about 60 KB of instructions for the first mate, more than half of its first request, and then told in its brief not to follow them. That costs tokens in every call, and two roles in one conversation can be confused. [[c11]](#c11)
   *Defence:* The worker may need the text, since it is what it works on. The brief names the conflict and settles it.
4. **Refused tools are sent all the same** (severity minor, impact low, effort to fix low). The first mate is sent the descriptions of tools that a hook then refuses. In the run a short list that removed three of them made the description of the tools 15.9 KB smaller. That is more than firstmate's own list of skills takes. Such a list is recommended, and a captain who does not read that page does not have it. [[c42]](#c42) [[c5]](#c5)
   *Defence:* The list names tools of one product, and in the shared settings it would also reach workers, who may use these tools. The documentation says so.
5. **Without rules, all work gets the same model** (severity minor, impact medium, effort to fix low). Until the captain writes rules, a typing error and a redesign go to the same model, the default of the AI tool. Only the effort is fitted to the work. Only an example file hints that rules can save money. Nothing was found that tells the first mate to suggest such rules. [[c26]](#c26) [[c29]](#c29) [[c34]](#c34) [[c30]](#c30)
   *Defence:* The captain owns this choice, a silent step down could spoil work, and a ready example lies in the documentation.
6. **Important news is paid for twice** (severity minor, impact low, effort to fix medium). The news that matters most is handled twice. The helper reads a finished task, and then the first mate takes a turn for it in the dear conversation. So the saving is in routine events only. [[c47]](#c47) [[c21]](#c21)
   *Defence:* The first mate gets a short summary when it asks for it, and need not sort the event again. It still looks at the state of the task. Only it may speak to the captain.

## An event as a set of states

This follows events on Claude Code with the captain present. *Quiet* means that no model is called.

```mermaid
stateDiagram-v2
  state "Quiet" as quiet
  state "Turn of the helper" as helper
  state "Turn of the first mate" as mate
  state "Session over" as over
  [*] --> quiet
  quiet --> quiet
  quiet --> helper
  quiet --> helper
  quiet --> mate
  helper --> quiet
  helper --> mate
  helper --> mate
  mate --> quiet
  quiet --> mate
  quiet --> over
  over --> [*]
```

| From | To | What happens | Who decides | Only if | Claims |
| --- | --- | --- | --- | --- | --- |
| Quiet | Quiet | A worker writes that it goes on working, and there is a sign that it does | Code |  | [[c6]](#c6) |
| Quiet | Turn of the helper | An event comes that the helper may take | Code | fewer than 20 turns in the helper's conversation | [[c19]](#c19) [[c21]](#c21) |
| Quiet | Turn of the helper | An event comes that the helper may take | Code | 20 turns in it, so a new conversation is started | [[c19]](#c19) |
| Quiet | Turn of the first mate | An event comes that the helper may not take, or the helper is off | Code |  | [[c22]](#c22) [[c46]](#c46) |
| Turn of the helper | Quiet | The helper reports the event as routine and acknowledges it | The model |  | [[c21]](#c21) |
| Turn of the helper | Turn of the first mate | The helper reports news for the captain | The model |  | [[c47]](#c47) |
| Turn of the helper | Turn of the first mate | The helper's turn fails, or leaves no report or no acknowledgement | Code |  | [[c46]](#c46) |
| Turn of the first mate | Quiet | The first mate acknowledges the event and ends its turn | The model |  | [[c22]](#c22) |
| Quiet | Turn of the first mate | The supervision host has waited 27000 seconds without an end | Code |  | [[c6]](#c6) |
| Quiet | Session over | The session ends, and the helper's conversation with it | Code |  | [[c19]](#c19) |

## Failures that nothing handles

- The first mate's conversation grows until every event is dear. Firstmate does not notice. The AI tool may shorten it. [[c48]](#c48) [[c22]](#c22)
- A worker spends far more tokens than its task needs. Nothing in firstmate's records shows it. [[c38]](#c38)
- The captain has written no rules for models, and all workers run on a dear one. The first mate is not told to raise it. [[c26]](#c26) [[c29]](#c29)

## Limits

- Sizes were measured in bytes of the requests that Claude Code 2.1.358 sent to a scripted model. The scripted model calls one tool for each event, so the number of calls, the growth and the sums are lower than with a real one. Its token numbers and costs mean nothing and are not used.
- Real tokens were counted for three of firstmate's texts only, with one model. Other models and other texts, such as the descriptions of tools, may need more or fewer tokens for a byte.
- A real model was watched in four short runs, two of one event and two of one small request, all with Claude Sonnet as a subagent of Claude Code and not in a session of firstmate. That shows what can happen and not how often. No run with a real model showed a whole task, a long day, a secondmate or the helper. For the helper the authors' own numbers are given.
- Which share of a request the provider's cache serves, and what that costs, was not measured. The study shows only how much of each request is a repeat.
- The homes were new and nearly empty. With more workers, projects and memory the start-up report is longer, and so is what an event shows.
- AI tools other than Claude Code were only read about. So were the outside service that matches rules, the choice by quota, the review tool, and secondmates on other machines.
- Where this study says that it found no count or no limit, it means a search of the source at this commit. An AI tool may have one of its own.

## Words used here

- **brief**: The file with a worker's task and rules. [[c2]](#c2) [[c10]](#c10)
- **cache**: What a provider keeps of an earlier request, so that the same beginning costs less the next time. [[c20]](#c20) [[c24]](#c24)
- **call**: One request to a model with its answer. This study's word.
- **captain**: The person firstmate works for. [[c1]](#c1)
- **conversation**: All that one agent has been sent and has said since it began. It is sent again with every call. [[c19]](#c19)
- **effort**: How long a model is to think, where the AI tool lets one choose. [[c30]](#c30)
- **event**: Something that happened which an agent may have to act on. Firstmate says wake. [[c6]](#c6)
- **helper**: A second agent of the first mate that handles routine events. Firstmate says supervision branch. [[c4]](#c4) [[c13]](#c13)
- **KB**: A thousand bytes. This study's unit.
- **no-mistakes**: A review tool that firstmate can send a change through. [[c37]](#c37)
- **secondmate**: A lasting second firstmate with a home of its own. [[c3]](#c3)
- **skill**: A text with instructions for one kind of work, of which the agent at first sees only a description. [[c7]](#c7) [[c8]](#c8)
- **supervision host**: The script that runs the helper on tools other than Pi. [[c4]](#c4) [[c36]](#c36)
- **token**: The unit in which models count text. About 3 bytes here. [[c17]](#c17)
- **worker**: An agent that does one task, in a copy of a project. [[c2]](#c2)

## Claims

Each claim with the lines behind it, and the runs in which it was seen. *Partly seen* means that a run showed a part of it. *Instruction* means a rule or a statement in words. The study found no code that enforces it.

<a id="c1"></a>**c1** (instruction). The first mate is told to talk to the captain and to hand work on a project, also research and planning, to a worker or a secondmate. Excepted are operations that the captain clearly approved, and a few fixed steps such as setting up a project, updating it and landing an approved local change.

- [AGENTS.md:21](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L21-L21) `You are the captain's only point of contact for all software work across all of their projects.`
- [AGENTS.md:30](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L30-L30) `The only exceptions are the guarded project initialization, fleet sync`
- [AGENTS.md:22](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L22-L22) `Outside hard rule 1's concrete captain-approved project operation exception`
- [AGENTS.md:23](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L23-L23) `For all other project-specific work, delegate coding, investigation, planning, bug reproduction, and audits`

<a id="c2"></a>**c2** (code or document, partly seen). Each worker is an agent process of its own, started in its own copy of the project. On Claude Code its conversation begins with a pointer to a file that holds its brief. Most other tools get the brief itself in the first message.

- [bin/fm-spawn.sh:2179](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-spawn.sh?plain=1#L2179-L2179) `opencode) printf '%s' 'OPENCODE_CONFIG_CONTENT=`
- [bin/fm-spawn.sh:2147](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-spawn.sh?plain=1#L2147-L2147) `naming it is passed. A record that cannot be published stops the spawn.`
- [bin/fm-spawn.sh:2148](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-spawn.sh?plain=1#L2148-L2148) `__MODELFLAG____EFFORTFLAG____BRIEFDOORBELL__`
- [bin/fm-spawn.sh:3255](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-spawn.sh?plain=1#L3255-L3255) `  BRIEF="$DATA/$ID/launch-brief.md"`
- [first-requests-1](runs/2027-01-02.json): A worker was started on a small project. Its first request held none of firstmate's own instructions or skills.

<a id="c3"></a>**c3** (instruction). A secondmate is a second firstmate with a home and a charter of its own. Secondmates do not start secondmates. The authors want this depth to stay limited, because each layer costs meaning and tokens.

- [AGENTS.md:24](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L24-L24) `A secondmate is a crewmate with an isolated firstmate home and a charter`
- [docs/configuration.md:823](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/configuration.md?plain=1#L823-L823) `because secondmates do not launch secondmates.`
- [VISION.md:38](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/VISION.md?plain=1#L38-L38) `costs fidelity and tokens, so depth is capped, not grown.`

<a id="c4"></a>**c4** (code or document, partly seen). Beside the first mate's conversation runs a second one, the helper, which takes events that it may handle alone. On Claude Code it is on unless a file turns it off. On five other tools a file must turn it on, and on four of them it then works only while the captain is away. Pi has one built in.

- [docs/supervision-host.md:23](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/supervision-host.md?plain=1#L23-L23) `The host runs by default on a Claude primary and is opt-in per home on the other five primaries it supports`
- [docs/supervision-host.md:31](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/supervision-host.md?plain=1#L31-L31) `- Attended on OpenCode, omp, Grok, and Codex, the host is a pass-through`
- [docs/supervision-host.md:6](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/supervision-host.md?plain=1#L6-L6) `On Pi the branch is a second conversation inside the captain's own process`
- [bin/fm-supervision-engine-lib.sh:72-79](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-supervision-engine-lib.sh?plain=1#L72-L79) `both files are absent and the caller did not name one.`
- [bin/fm-supervision-engine-lib.sh:76](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-supervision-engine-lib.sh?plain=1#L76-L76) `[ "${2-$(fm_supervision_host_primary)}" = claude ]`
- [events-with-helper-1](runs/2027-01-02.json): 21 events came one after another with the helper on, and the helper called each one routine. The first mate's conversation got none of them. The last one went to a new conversation of the helper.

<a id="c5"></a>**c5** (code or document). On Claude Code a hook stops the first mate from using that tool's own ways to start other agents. It judges by parts of the name, such as agent or workflow, with a few exceptions, and the captain can switch it off for a session. Such work would appear in no record of firstmate. On Grok, OpenCode, omp and Pi no such hook is connected.

- [docs/subagent-guard.md:153](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/subagent-guard.md?plain=1#L153-L153) `` `FM_ALLOW_SUBAGENT=1` in the session environment allows the call at the shipped hook. ``
- [docs/subagent-guard.md:185-189](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/subagent-guard.md?plain=1#L185-L189) `| Grok | present, exact tokens unconfirmed | Not wired pending live verification.`
- [docs/subagent-guard.md:5](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/subagent-guard.md?plain=1#L5-L5) `PreToolUse guard that denies a delegation-SHAPED tool name in a genuine primary home.`
- [docs/subagent-guard.md:46-47](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/subagent-guard.md?plain=1#L46-L47) `agent  subagent  task  workflow  cron  schedul  worktree`
- [docs/subagent-guard.md:14](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/subagent-guard.md?plain=1#L14-L14) `` because no `state/<id>.meta` and no `data/<id>/brief.md` were ever created. ``

<a id="c6"></a>**c6** (code or document, partly seen). The watching itself is done by a shell script and costs no tokens. It calls a model for news that matters, for a worker that seems stuck, and when it has no sign that the worker who wrote is still at work. On Codex the first mate must start the script again every few minutes, also when nothing happened. With the helper on, the first mate gets one short turn when the supervision host has waited 27000 seconds, between seven and eight hours.

- [docs/supervision-host.md:309](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/supervision-host.md?plain=1#L309-L309) `One short main turn per boundary is the cost of never losing the park silently.`
- [bin/fm-supervision-host.sh:214](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-supervision-host.sh?plain=1#L214-L214) `PARK_SECONDS=$(numeric_or`
- [docs/supervision-protocols/codex.md:9](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/supervision-protocols/codex.md?plain=1#L9-L9) `` If the command prints `checkpoint:` or exits 124 with no wake, drain queued wakes anyway ``
- [docs/architecture.md:14](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/architecture.md?plain=1#L14-L14) `no-verb signals without positive evidence that their crew is still executing`
- [docs/architecture.md:13](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/architecture.md?plain=1#L13-L13) `` A zero-token bash watcher (`bin/fm-watch.sh`) sleeps on the fleet, classifies detected wakes in bash ``
- [working-lines-1](runs/2027-01-02.json): A busy worker wrote five lines that it was still working. The watcher passed over them, and no model was called.
- [working-lines-2](runs/2027-01-02.json): Another task had a record and no agent at work. One such line for it reached the first mate.

<a id="c7"></a>**c7** (code or document, partly seen). On Claude Code the first mate is sent the whole of AGENTS.md and the list of firstmate's skills, one description each, with every request.

- [CLAUDE.md:2](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/CLAUDE.md?plain=1#L2-L2) `@AGENTS.md`
- [AGENTS.md:406](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L406-L406) `Skill descriptions are the always-loaded trigger index`
- [first-requests-5](runs/2027-01-02.json): The first mate's session was opened. This is its first request.

<a id="c8"></a>**c8** (instruction, partly seen). The text of a skill is to be loaded only when its stated moment comes. So most of firstmate's instructions are not in the first mate's conversation until they are needed. The helper's fixed prompt holds two of these texts at all times.

- [bin/fm-branch-prompt.sh:147](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-branch-prompt.sh?plain=1#L147-L147) `cat "$FM_TRACKED_ROOT/.agents/skills/stuck-crewmate-recovery/SKILL.md"`
- [bin/fm-branch-prompt.sh:153](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-branch-prompt.sh?plain=1#L153-L153) `cat "$FM_TRACKED_ROOT/.agents/skills/ask-user-authority/SKILL.md"`
- [AGENTS.md:406](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L406-L406) `load each agent-only skill only at its stated trigger.`
- [first-requests-7](runs/2027-01-02.json): The sizes of firstmate's own texts were counted.

<a id="c9"></a>**c9** (code or document, partly seen). The start-up report of a session is printed by one script, so that the agent does not spend several turns on reading. Claude Code passed on only the beginning of a long report, and named a file with the whole. It passed on a short one whole.

- [bin/fm-session-start.sh:5-6](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-session-start.sh?plain=1#L5-L6) `producing ONE ordered digest, so a session starts in one or two turns`
- [first-requests-5](runs/2027-01-02.json): The first mate's session was opened. This is its first request.
- [events-without-helper-1](runs/2027-01-02.json): With the helper off the start-up report was shorter. Claude Code passed it on whole.

<a id="c10"></a>**c10** (code or document, partly seen). On Claude Code a worker on an ordinary project is given its brief and a short statement in the system prompt that the brief can be trusted. Firstmate's own AGENTS.md and skills are not among what it is sent.

- [bin/fm-spawn.sh:2135](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-spawn.sh?plain=1#L2135-L2135) `Claude's system-prompt carrier while preserving the normal distrust of`
- [bin/fm-dod-lib.sh:127](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-dod-lib.sh?plain=1#L127-L127) `Do the assigned work yourself and report only to firstmate`
- [first-requests-1](runs/2027-01-02.json): A worker was started on a small project. Its first request held none of firstmate's own instructions or skills.
- [first-requests-2](runs/2027-01-02.json): The worker then read its brief.

<a id="c11"></a>**c11** (code or document, partly seen). A worker on firstmate's own repository is sent the first mate's AGENTS.md and skill list as well, because its AI tool loads what lies in the project. Its brief tells it to follow the brief instead.

- [bin/fm-dod-lib.sh:132](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-dod-lib.sh?plain=1#L132-L132) `is project content and the supervisor contract for the firstmate managing you: follow this brief instead of that supervisor contract.`
- [first-requests-3](runs/2027-01-02.json): A worker was started on a copy of firstmate's own repository. Its first request held firstmate's instructions for the first mate.

<a id="c12"></a>**c12** (code or document, partly seen). A secondmate starts with the same AGENTS.md, skill list and kind of start-up report as the first mate, because its home is a copy of firstmate. Each one that runs therefore pays the fixed part again.

- [docs/architecture.md:328](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/architecture.md?plain=1#L328-L328) `` `fm-home-seed.sh` provisions a local isolated home ``
- [AGENTS.md:24](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L24-L24) `A secondmate is a crewmate with an isolated firstmate home and a charter, not a second architecture.`
- [first-requests-4](runs/2027-01-02.json): A secondmate was started. Its first request held the same instructions as the first mate's.

<a id="c13"></a>**c13** (code or document, partly seen). The helper on Claude Code is sent a fixed prompt of its own and may use only Bash and Read. It is started in a mode that loads no AGENTS.md, no skills and no hooks.

- [bin/fm-supervision-engine-lib.sh:352-354](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-supervision-engine-lib.sh?plain=1#L352-L354) `args=(-p "$(cat "$message")" --safe-mode --system-prompt-file "$prompt"`
- [docs/supervision-host.md:356](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/supervision-host.md?plain=1#L356-L356) `` `--safe-mode` loads none of the home's hooks, `CLAUDE.md`, skills, plugins, or MCP servers. ``
- [first-requests-6](runs/2027-01-02.json): An event was given to the helper. Its first request held neither AGENTS.md nor a list of skills.

<a id="c14"></a>**c14** (code or document). While the captain is present, the helper is also given what the captain and the first mate said since the last event, up to a limit. A new conversation gets the newest of it. Tool calls and their results are left out, so the helper must read files itself.

- [docs/supervision-host.md:146](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/supervision-host.md?plain=1#L146-L146) `what the captain and main said since the last wake`
- [docs/supervision-host.md:149](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/supervision-host.md?plain=1#L149-L149) `A new engine conversation re-anchors on the current main session's newest entries, and a resumed one gets only what is new.`
- [bin/fm-host-mirror.sh:97](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-host-mirror.sh?plain=1#L97-L97) `FEED_CAP=16000`
- [bin/fm-branch-prompt.sh:41](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-branch-prompt.sh?plain=1#L41-L41) `Tool calls and tool results from MAIN are not mirrored; when you need file or record contents, read them from disk yourself.`

<a id="c15"></a>**c15** (code or document). The start-up report leaves things out on purpose: finished tasks are not listed, at most 20 queued tasks that could start are, and each task shows its last 5 status lines, each cut at 220 characters. It says what was left out, or where the whole is.

- [bin/fm-session-start.sh:143](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-session-start.sh?plain=1#L143-L143) `is pure weight - 10 done rows cost 3.3KB in an observed main-home digest.`
- [bin/fm-session-start.sh:141](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-session-start.sh?plain=1#L141-L141) `` #   - `done` rows are never listed. ``
- [bin/fm-session-start.sh:388](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-session-start.sh?plain=1#L388-L388) `QUEUED_LIMIT=${FM_SESSION_START_QUEUED_LIMIT:-20}`
- [bin/fm-session-start.sh:386](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-session-start.sh?plain=1#L386-L386) `STATUS_TAIL=${FM_SESSION_START_STATUS_TAIL:-5}`
- [bin/fm-line-cap-lib.sh:25](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-line-cap-lib.sh?plain=1#L25-L25) `FM_LINE_CAP_DEFAULT=220`

<a id="c16"></a>**c16** (instruction). The agent is told not to read again what the start-up report printed, and not to read whole logs or the whole backlog, unless something needed was missing, damaged or cut short.

- [bin/fm-session-start.sh:867-877](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-session-start.sh?plain=1#L867-L877) `Go to a source directly only when:`
- [bin/fm-session-start.sh:863-865](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-session-start.sh?plain=1#L863-L865) `Do NOT re-read any of them after reading this digest, and do NOT bulk-read`

<a id="c17"></a>**c17** (code or document, partly seen). Three memory files that are loaded at every start share a budget of 7500 estimated tokens, unless the captain sets another. A script reports the sum and cuts nothing. The estimate is one token for every 3 bytes, rounded up. For three of firstmate's texts it was close to what Claude Sonnet counted.

- [bin/fm-startup-memory-budget.sh:9](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-startup-memory-budget.sh?plain=1#L9-L9) `data/captain.md, data/captain-shared.md, and data/learnings.md together.`
- [bin/fm-startup-memory-budget-lib.sh:12](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-startup-memory-budget-lib.sh?plain=1#L12-L12) `FM_STARTUP_MEMORY_BUDGET_DEFAULT="7500"`
- [bin/fm-startup-memory-budget-lib.sh:148-150](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-startup-memory-budget-lib.sh?plain=1#L148-L150) `# The estimate is ceil(UTF-8 bytes / 3): stable, dependency-free, and`
- [sizes-1](runs/2027-01-02-model.json): Claude Sonnet read three of firstmate's texts, each in a fresh agent. The tokens came close to one for every 3 bytes.

<a id="c18"></a>**c18** (instruction, partly seen). The instructions that are always loaded have a stated ceiling of 9,000 words. AGENTS.md was below it at this commit.

- [VISION.md:39](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/VISION.md?plain=1#L39-L39) `The always-loaded contract carries a stated ceiling of 9,000 words`
- [first-requests-7](runs/2027-01-02.json): The sizes of firstmate's own texts were counted.

<a id="c19"></a>**c19** (code or document, partly seen). Outside Pi the helper keeps one conversation from event to event, by default for at most 20 turns. Then it starts a new one, because each event adds to what every later call must send. A new session of the first mate starts a new one too, and so does a turn that failed. On Pi only a new session does.

- [docs/pi-supervision-branch.md:152](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/pi-supervision-branch.md?plain=1#L152-L152) `The branch conversation lasts for exactly one main session.`
- [docs/supervision-host.md:331](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/supervision-host.md?plain=1#L331-L331) `- At every main session start.`
- [bin/fm-supervision-host.sh:1000-1001](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-supervision-host.sh?plain=1#L1000-L1001) `# A turn that did not handle its wake starts the next one on a new`
- [bin/fm-supervision-host.sh:219](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-supervision-host.sh?plain=1#L219-L219) `ROTATE_TURNS=$(numeric_or "${FM_SUPERVISION_HOST_ROTATE_TURNS:-}" 20)`
- [bin/fm-supervision-host.sh:732](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-supervision-host.sh?plain=1#L732-L732) `[ "$turns" -lt "$ROTATE_TURNS" ]`
- [docs/supervision-host.md:332](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/supervision-host.md?plain=1#L332-L332) `because each wake adds history and the per-wake cost grows with it.`
- [events-with-helper-1](runs/2027-01-02.json): 21 events came one after another with the helper on, and the helper called each one routine. The first mate's conversation got none of them. The last one went to a new conversation of the helper.

<a id="c20"></a>**c20** (code or document, partly seen). The helper's fixed prompt is the same to the byte at every use of one version. Nothing about the home, the time or the event may be put in it. What changes comes at the end, so that the provider's cache can serve the beginning.

- [bin/fm-branch-prompt.sh:8-13](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-branch-prompt.sh?plain=1#L8-L13) `byte-identical, so this generator must be a pure function of this repo's`
- [docs/supervision-host.md:327](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/supervision-host.md?plain=1#L327-L327) `The engine keeps one conversation across wakes so the byte-stable prompt stays cached.`
- [events-with-helper-1](runs/2027-01-02.json): 21 events came one after another with the helper on, and the helper called each one routine. The first mate's conversation got none of them. The last one went to a new conversation of the helper.

<a id="c21"></a>**c21** (code or document, partly seen). An event that the helper takes, calls routine and acknowledges does not become a turn of the first mate. It still does if the helper's turn fails or leaves the event unacknowledged, or if the captain comes back while the helper is at work on it.

- [bin/fm-supervision-host.sh:1017](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-supervision-host.sh?plain=1#L1017-L1017) `HANDLE_WHY="the engine turn left its granted wake rows $unacked unacknowledged"`
- [docs/supervision-host.md:186-188](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/supervision-host.md?plain=1#L186-L188) `The one exception to the away rule is a captain who returns while an away turn is still running.`
- [docs/supervision-host.md:125](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/supervision-host.md?plain=1#L125-L125) `A handled wake with only routine outcomes never reaches main.`
- [events-with-helper-1](runs/2027-01-02.json): 21 events came one after another with the helper on, and the helper called each one routine. The first mate's conversation got none of them. The last one went to a new conversation of the helper.

<a id="c22"></a>**c22** (code or document, partly seen). With the helper off and the captain present, an event that the watcher passes on becomes a turn in the first mate's own conversation. In the run each event sent that whole conversation twice: once to read the event and once to end the turn.

- [docs/architecture.md:13](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/architecture.md?plain=1#L13-L13) `wakes the first mate only when something is actionable`
- [bin/fm-supervision-engine-lib.sh:68-69](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-supervision-engine-lib.sh?plain=1#L68-L69) `runs the supervision host. A present supervision-host-off opts out on every`
- [events-without-helper-2](runs/2027-01-02.json): The same 21 events came with the helper turned off. Each one caused requests to the first mate's conversation.

<a id="c23"></a>**c23** (instruction). The authors measured the helper with a real model. While the captain was away, an event cost between $0.05 and $0.21 with sonnet. In five turns in a row it read between 174613 and 423687 tokens from the cache for each turn.

- [docs/verification/supervision.md:692](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/verification/supervision.md?plain=1#L692-L692) `` Each handled away wake cost between $0.05 and $0.21 on `sonnet`. ``
- [docs/verification/supervision.md:691](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/verification/supervision.md?plain=1#L691-L691) `` with per-turn `cache_read_input_tokens` of 423687, 359255, 245302, 174613, and 185598. ``

<a id="c24"></a>**c24** (code or document). On Pi all helper conversations of one home share one key for the provider's cache, so that a new one can use what an older one stored. The first mate keeps a key for each session. This works only with providers whose requests carry such a key.

- [.pi/extensions/fm-branch-supervision.ts:1338-1340](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.pi/extensions/fm-branch-supervision.ts?plain=1#L1338-L1340) `// Only providers whose request already carries Pi's default`
- [.pi/extensions/fm-branch-supervision.ts:160-162](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.pi/extensions/fm-branch-supervision.ts?plain=1#L160-L162) `// One shared prompt_cache_key per home for ALL branch sessions, derived only`

<a id="c25"></a>**c25** (instruction). For Pi the authors reckon that about 60% of a new helper conversation's first call comes from the cache, and 95% of later calls.

- [docs/pi-supervision-branch.md:517](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/pi-supervision-branch.md?plain=1#L517-L517) `Budget roughly 60% cache hits on a new branch conversation's first call and 95% on later calls within that conversation.`

<a id="c26"></a>**c26** (code or document, partly seen). Firstmate names a model for a worker only if it was given one. Otherwise the worker runs on whatever its AI tool uses by default, whatever the first mate itself runs on.

- [bin/fm-spawn.sh:2718](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-spawn.sh?plain=1#L2718-L2718) `[ -n "$model" ] && [ "$model" != default ] || return 0`
- [docs/configuration.md:1184](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/configuration.md?plain=1#L1184-L1184) `An omitted model or effort means the selected harness uses its own default for that axis.`
- [first-requests-1](runs/2027-01-02.json): A worker was started on a small project. Its first request held none of firstmate's own instructions or skills.
- [intake-1](runs/2027-01-02-model.json): The model was the first mate and the captain asked for a small script. It wrote a brief and started a worker, with a low effort and no model named.
- [intake-2](runs/2027-01-02-model.json): The same again in a second home.

<a id="c27"></a>**c27** (code or document). The captain can set the AI tool, the model and the effort of secondmates in one line of a file. A line with only the tool sets no model and no effort.

- [docs/configuration.md:804](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/configuration.md?plain=1#L804-L804) `` The first non-empty, non-comment line is parsed as `<harness> [<model>] [<effort>]`. ``
- [docs/configuration.md:806](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/configuration.md?plain=1#L806-L806) `` A bare `<harness>` preserves the previous behavior: harness only, with no model or effort launch flag. ``

<a id="c28"></a>**c28** (code or document, partly seen). The helper on Claude Code runs on sonnet unless a file names another model. The reason given is that sonnet handled every event in the authors' measurements correctly, for a fraction of the cost of a larger model.

- [bin/fm-supervision-engine-lib.sh:88](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-supervision-engine-lib.sh?plain=1#L88-L88) `claude) printf 'sonnet\n' ;;`
- [docs/supervision-host.md:398-399](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/supervision-host.md?plain=1#L398-L399) `` The default model is `sonnet`, which handled every measured wake correctly at a fraction of a larger model's cost. ``
- [first-requests-6](runs/2027-01-02.json): An event was given to the helper. Its first request held neither AGENTS.md nor a list of skills.

<a id="c29"></a>**c29** (code or document). The captain can write rules in plain words that say which tool, model and effort fit which kind of task. The first mate decides which rule fits. Code checks that the rules are well formed, and refuses to start a worker when rules exist and no tool was named.

- [docs/configuration.md:1189](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/configuration.md?plain=1#L1189-L1189) `` - Bootstrap reports unsupported harness/model/effort combinations as a `CREW_DISPATCH` diagnostic ``
- [docs/configuration.md:1099](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/configuration.md?plain=1#L1099-L1099) `Firstmate chooses the best matching rule with judgment; shell scripts do not match the natural-language rules.`
- [bin/fm-spawn.sh:2381](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-spawn.sh?plain=1#L2381-L2381) `(the consultation backstop, so the rules are never silently skipped)`

<a id="c30"></a>**c30** (instruction). Where nobody set the effort, the first mate is told to choose it: low for work that is well understood, xhigh for unclear research or design, something between for the rest, and max only if the captain asked for it.

- [AGENTS.md:107](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L107-L107) `otherwise use low for well-understood explicit work, xhigh for ambiguous investigation or design`

<a id="c31"></a>**c31** (instruction). Where a rule offers several tools or models, the first mate is told to read the quotas once, to drop what does not fit the task or would run out, and to take the one whose paid quota is most likely to go unused. It may not pick a weaker kind of model to save quota.

- [.agents/skills/quota-array-dispatch/SKILL.md:41](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/quota-array-dispatch/SKILL.md?plain=1#L41-L41) `` Start each intake by running `quota-axi` once with no `--json`, and reuse that TOON for every candidate. ``
- [.agents/skills/quota-array-dispatch/SKILL.md:114-115](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/quota-array-dispatch/SKILL.md?plain=1#L114-L115) `` Among candidates that pass all three gates, pick the highest known `spendPriority`. ``
- [.agents/skills/quota-array-dispatch/SKILL.md:100](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/quota-array-dispatch/SKILL.md?plain=1#L100-L100) `` Never use `spendPriority` or remaining quota to silently replace that class. ``

<a id="c32"></a>**c32** (code or document). With a key for an outside service, a model there can match the task to the rules, so that the first mate need not do it in its own conversation. If that model is not sure, the first mate decides as before. Without the key this does nothing.

- [docs/configuration.md:1208](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/configuration.md?plain=1#L1208-L1208) `so the rule match that firstmate otherwise reasons out in its own context becomes one short tool turn.`
- [AGENTS.md:106](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L106-L106) `` `ambiguous`, `escalate`, `error`, and off all mean the intake above, unchanged ``
- [bin/fm-dispatch-resolve.sh:128](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-dispatch-resolve.sh?plain=1#L128-L128) `echo "dispatch-resolve: off (TYPESAFE_API_KEY absent from the environment and $FM_HOME/.env)" >&2`

<a id="c33"></a>**c33** (code or document). Of the efforts that firstmate knows, one that the chosen AI tool does not accept is written in the task's record and left out of the start. Only ultra is refused instead.

- [docs/configuration.md:1188](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/configuration.md?plain=1#L1188-L1188) `` an effort value the chosen harness does not accept is recorded as `effort=` in task meta for traceability but omitted from the launch flags. ``

<a id="c34"></a>**c34** (instruction). The first mate may not move work to a weaker model without the captain's standing permission.

- [VISION.md:67](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/VISION.md?plain=1#L67-L67) `the first mate never downgrades the intelligence doing the work without the captain's standing, explicit permission.`
- [AGENTS.md:102](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L102-L102) `preserve the captain's strongest-reasoning class rather than silently downgrading it solely to conserve quota`

<a id="c35"></a>**c35** (code or document). On Pi the helper follows the first mate's model, unless the captain picks another, which may be cheaper, or a lower effort. If the named model is not available, the event goes to the first mate. The helper does not quietly take the first mate's model.

- [docs/configuration.md:233](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/configuration.md?plain=1#L233-L233) `The branch then follows main's current model, applied explicitly and live whenever main changes models mid-session.`
- [docs/configuration.md:204-205](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/configuration.md?plain=1#L204-L205) `The branch can run on a cheaper model than main because supervision is an easier job than the captain's own conversation.`
- [docs/configuration.md:259-260](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/configuration.md?plain=1#L259-L260) `It sends the accepted wake back to the watcher's captain-facing main path, as any other unreachable branch does.`

<a id="c36"></a>**c36** (code or document, partly seen). For each turn of the helper the supervision host writes a line. It holds the tokens that Claude Code reported and the cost worked out from its report. On Pi there is no such host. The log is cut to its last 400 lines when it grows past 600.

- [docs/supervision-host.md:37](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/supervision-host.md?plain=1#L37-L37) `- Pi keeps its in-process branch whatever the file says, and no Pi engine is built.`
- [bin/fm-supervision-engine-lib.sh:443](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-supervision-engine-lib.sh?plain=1#L443-L443) `cost=${usd(turn)} conversation_cost=${usd(total)}`
- [bin/fm-supervision-host.sh:282-284](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-supervision-host.sh?plain=1#L282-L284) `-gt 600 ] 2>/dev/null; then`
- [docs/supervision-host.md:340](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/supervision-host.md?plain=1#L340-L340) `this log is where engine cost is read today`
- [events-with-helper-2](runs/2027-01-02.json): The host wrote one line for each of these turns, with the tokens and the cost as Claude Code gave them. Here both come from the scripted model and mean nothing.

<a id="c37"></a>**c37** (code or document). What the review tool no-mistakes spent on a task can be kept in a file, one line for each task. This is off unless the captain turns it on.

- [bin/fm-pipeline-spend.sh:12](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-pipeline-spend.sh?plain=1#L12-L12) `Recording is disabled unless config/pipeline-spend is present`
- [bin/fm-pipeline-spend.sh:109](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-pipeline-spend.sh?plain=1#L109-L109) `[ -e "$CONFIG/pipeline-spend" ] || exit 0`

<a id="c38"></a>**c38** (code or document). A search of the source for token counts found three places that read them: the helper's log, the review tool's spending, and the answer of the outside service that matches rules. None was found for the first mate, the secondmates, the workers' own conversations, or the helper on Pi.

- [bin/fm-supervision-engine-lib.sh:437](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-supervision-engine-lib.sh?plain=1#L437-L437) `finite(u.cache_read_input_tokens) && finite(u.cache_creation_input_tokens)`
- [bin/fm-pipeline-spend.sh:168](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-pipeline-spend.sh?plain=1#L168-L168) `COUNTERS = ("input", "output", "cache_read")`
- [bin/fm-dispatch-resolve.sh:344-345](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-dispatch-resolve.sh?plain=1#L344-L345) `(.usage.input_tokens | type) == "number" and`

<a id="c39"></a>**c39** (instruction). The first mate is told to start independent work at once. While the captain is present only the capacity set for a project limits how much runs at the same time. Cost is to be mentioned as a courtesy when unusually much is running, and is never to hold work up.

- [AGENTS.md:197](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L197-L197) `` A project's declared machine capacity (`config/project-capacity`) still bounds that dispatch ``
- [AGENTS.md:196-197](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L196-L197) `dispatch isolated work immediately with no concurrency cap`
- [AGENTS.md:358](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L358-L358) `Mention cost as a courtesy when unusually much work is running, but never block on it.`

<a id="c40"></a>**c40** (code or document). A worker that waits for an answer can be told not to spend turns on looking for it. This is off unless the captain turns it on.

- [docs/configuration.md:578](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/configuration.md?plain=1#L578-L578) `presence flag opts this home into keeping a waiting worker from spending turns until it is answered.`

<a id="c41"></a>**c41** (instruction). The authors name two rules behind this: each task should be done with the fewest tokens that do it well, and intelligence must not be spent on what a script can do exactly.

- [VISION.md:37](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/VISION.md?plain=1#L37-L37) `every task is achieved with the fewest tokens that do it well.`
- [VISION.md:35](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/VISION.md?plain=1#L35-L35) `intelligence must never be spent on what a script can do exactly and repeatably.`

<a id="c42"></a>**c42** (code or document, partly seen). On Claude Code the first mate is still sent the descriptions of tools that the hook then refuses. A local list can take them out of what is sent. The documentation recommends it, and firstmate does not ship it.

- [docs/subagent-guard.md:6-7](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/subagent-guard.md?plain=1#L6-L7) `because it removes them from the model's schema entirely.`
- [docs/subagent-guard.md:72](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/subagent-guard.md?plain=1#L72-L72) `Claude primaries should add this deny list in untracked per-home local settings`
- [first-requests-8](runs/2027-01-02.json): The first mate's session was opened again with four of the recommended names on a local deny list. Three of them had been sent before, and were no longer.

<a id="c43"></a>**c43** (run only). About half of the first mate's first request was firstmate's: AGENTS.md, its skill list and the beginning of the report. Most of the rest came from Claude Code: its tools, its system prompt and its own skills.

- [first-requests-5](runs/2027-01-02.json): The first mate's session was opened. This is its first request.

<a id="c44"></a>**c44** (run only). A real model, told to act as the first mate with the helper off, needed five calls of a tool, besides reading AGENTS.md and the start-up report, to take one finished task as far as asking the captain.

- [event-1](runs/2027-01-02-model.json): The model was the first mate and was told that a worker had written a line. It read the event, looked at the work, acknowledged the event and asked the captain for a yes. It merged nothing.
- [event-2](runs/2027-01-02-model.json): The same again in a second home.

<a id="c45"></a>**c45** (run only). A real model, told to act as the first mate, started a worker for a small request. Before that it opened the skill about AI tools with three of its reference texts, as its instructions ask, and also the document about configuration.

- [intake-1](runs/2027-01-02-model.json): The model was the first mate and the captain asked for a small script. It wrote a brief and started a worker, with a low effort and no model named.
- [intake-2](runs/2027-01-02-model.json): The same again in a second home.

<a id="c46"></a>**c46** (code or document). Not every event is for the helper. While the captain is present, results of checks and decisions that are the first mate's go straight to the first mate. While the captain is away the helper gets these too. An event whose turn of the helper failed goes to the first mate in both cases.

- [docs/supervision-host.md:109](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/supervision-host.md?plain=1#L109-L109) `So a close reaches main off Pi exactly when it would on Pi: a check trigger`
- [docs/supervision-host.md:133](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/supervision-host.md?plain=1#L133-L133) `Every close goes to the engine; captain outcomes remain in the store`
- [docs/pi-supervision-branch.md:104](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/pi-supervision-branch.md?plain=1#L104-L104) `Under the away-posture record, the check-kind and decision-owned exclusions lift`
- [docs/supervision-host.md:127](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/supervision-host.md?plain=1#L127-L127) `` A turn that fails hands its close to main with one `supervision-host:` line, as away. ``

<a id="c47"></a>**c47** (code or document, partly seen). While the captain is present, news that the helper calls important costs two conversations a turn: first the helper, and then the first mate, who is told that there is an outcome. The helper is told to treat the finished result of work the captain asked for in this way. While the captain is away such news waits for the return.

- [docs/supervision-host.md:126](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/supervision-host.md?plain=1#L126-L126) `A handled wake that recorded a captain outcome while the captain is still attended exits with one`
- [bin/fm-branch-prompt.sh:78](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-branch-prompt.sh?plain=1#L78-L78) `Report verdict captain for the finished result of work the captain requested, even when that result is healthy.`
- [docs/supervision-host.md:180-181](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/supervision-host.md?plain=1#L180-L181) `Away, a handled wake never reaches main, whether its outcome was routine or captain.`
- [events-with-helper-3](runs/2027-01-02.json): The helper called one more event news for the captain. Both conversations were then called: the helper's, and after it the first mate's.

<a id="c48"></a>**c48** (instruction). The first mate's own conversation has no such limit in firstmate. A search found nothing that measures how full it is or that ends it. There is /stow, a clean-up that the captain can start, and that its description also allows before a reset or from time to time. A guide about stuck workers remarks that modern AI tools shorten their own conversations.

- [.agents/skills/stow/SKILL.md:3](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/stow/SKILL.md?plain=1#L3-L3) `before a session reset or context compaction, or periodically`
- [.agents/skills/stuck-crewmate-recovery/SKILL.md:80](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/stuck-crewmate-recovery/SKILL.md?plain=1#L80-L80) `A low context reading is not wedging; modern harnesses auto-compact and keep going.`

<a id="c49"></a>**c49** (code or document). While the captain is away, a script refuses to start a worker when as many as the captain allowed are on record. That is 4 unless another number was given.

- [bin/fm-spawn.sh:1664](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-spawn.sh?plain=1#L1664-L1664) `error: spawn refused - the away-posture record caps concurrent workers at $cap`
- [bin/fm-afk-contract.sh:140](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-afk-contract.sh?plain=1#L140-L140) `FM_AFK_CONTRACT_SPEND_DEFAULT=4`

<a id="c50"></a>**c50** (code or document). A home can turn on a daily check that reports when its instruction or memory files have grown.

- [docs/configuration.md:672](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/configuration.md?plain=1#L672-L672) `` A home can arm a lightweight daily growth monitor with `bin/fm-startup-growth-check.sh arm`. ``
- [docs/configuration.md:686](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/configuration.md?plain=1#L686-L686) `The fixed growth thresholds are inspectable in the script header`
