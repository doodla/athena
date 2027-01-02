# What firstmate's agents and tools agree on

[firstmate](https://github.com/kunchenguid/firstmate) is a tool in which one AI agent directs several others that write code. The person it works for is the *captain*. The *first mate* is the agent that talks to the captain. Each *worker* does one task, a *secondmate* is a lasting second firstmate with a field of its own, and a *helper* handles routine events for the first mate. They and the scripts between them depend on each other: one must write a line in a certain form, another must read it. This study lists these agreements. For each it asks what each side must do, whether code enforces it or words only ask for it, and whether it held when firstmate was run.

It describes one version of firstmate, commit [`6407052`](https://github.com/kunchenguid/firstmate/tree/6407052f4c521e39401ce2305dfa45d201249827). It comes from reading the source, and for 51 of its 77 claims also from [running its scripts](#what-the-runs-showed) or [watching a model](#what-a-real-model-did). Each statement links to a numbered claim at the end, with the exact lines behind it. A claim marked *instruction* is a rule an agent is told to follow. Terms are explained under [Words used here](#words-used-here). The companion studies follow [a single task](../firstmate-work-handling/), [the long-running session](../firstmate-long-running-sessions/), [the captain's side](../firstmate-working-with-its-human/), [its memory](../firstmate-memory/), [its use of models](../firstmate-model-use/), [how it checks its own work](../firstmate-verification/), [trust and security](../firstmate-trust-and-security/), [what a person can see of it, and how its prompts are tested](../firstmate-observability-and-testing/) and [its prompts](../firstmate-prompts/).

## The short answer

- **How they talk.** Through files. The first mate writes a brief [[c5]](#c5). The worker adds lines to a status file [[c10]](#c10). Messages to it are files in an inbox, and its terminal only gets a line that says to look [[c23]](#c23). What happens reaches the first mate through a queue on disk [[c43]](#c43).
- **What code enforces.** Mostly what one must do to *call* a script: a brief without a delivery mode, an empty message, an answer to a question nobody asked and a forbidden act of the helper are all refused [[c1]](#c1) [[c24]](#c24) [[c20]](#c20) [[c50]](#c50).
- **What words only ask.** What an agent must write, read and refrain from: 18 of the 77 claims are such instructions. Code often notices afterwards that something is missing. An unread message is announced again and then raised [[c27]](#c27). An unanswered secondmate is reminded once [[c38]](#c38). An event that nobody acknowledged is shown again [[c45]](#c45).
- **Whether it holds.** Nearly all that was tried held in the runs of the scripts. Two things that firstmate says did not:
  - A worker is promised that its question stays open until it is answered. Its own done line ends it [[c16]](#c16) [[c17]](#c17).
  - The helper is told that code keeps it from answering a decision. Code does so only for an answer sent with the question's key [[c52]](#c52) [[c51]](#c51).
- **Whether a model keeps to it.** In six short runs Claude Sonnet did, every time. That is too few to say more.

The largest gap is that the rules a worker lives by are in its brief, and nothing checks that they are still there when it starts [[c5]](#c5). See [Weak points](#weak-points).

## The agreements, clause by clause

How each clause is held:

- **Enforced**: code refuses, or does it itself.
- **Noticed**: an agent can break it, and code finds out later.
- **Asked**: only words. The study found no code that enforces or notices it.

"Held" and "broke" in the last column refer to the runs below, and cover only what was tried. Where a duty of the first mate was not tried, because no model played it, the column says what the script did. "Not run" means that it was only read.

### The first mate and a worker: the brief

| Who | Must | How it is held | In the runs |
| --- | --- | --- | --- |
| First mate | Say how a change is delivered | **Enforced** when the brief is made [[c1]](#c1) | Held |
| First mate | Fill in the two blanks, without a label for the captain | **Enforced** at the start [[c2]](#c2) | Held |
| First mate | Put the captain's own request in, and nothing wider | **Asked** [[c4]](#c4) | Not run |
| First mate | Start the worker with the mode, branch and forge of its brief | **Enforced**, but a brief that names no mode only gives a warning [[c3]](#c3) | Held for the mode |
| First mate | Keep the generated rules | **Asked** [[c4]](#c4) | A brief without them started a worker, with no warning [[c5]](#c5) |
| Start script | Give the worker a copy of its own | **Enforced** [[c7]](#c7). A worker on a change is also asked to check [[c6]](#c6) | Not run |
| Worker | Stay in its copy, leave it clean, and not merge | **Asked** [[c8]](#c8). What it leaves uncommitted or unpublished in its copy is **noticed** at the cleanup [[c9]](#c9), and some of what it leaves elsewhere later [[c76]](#c76) [[c77]](#c77) | A model held it twice. The cleanup refused both an uncommitted file and an unpublished commit |

### A worker and the first mate: status lines and questions

| Who | Must | How it is held | In the runs |
| --- | --- | --- | --- |
| Worker | Report with one line in a fixed form | **Asked** [[c10]](#c10). The reader is lenient in some ways and not in others [[c11]](#c11). A worker that stops without a line is **noticed** [[c13]](#c13) | A model held it six times |
| Worker | Put the time in the line | **Asked** [[c10]](#c10). A bad time is ignored [[c12]](#c12) | A question with a bad time was still opened |
| Watcher | Wake the first mate for each line | Said in the brief [[c14]](#c14). In code a line that is not important does not wake it while the worker is still working [[c13]](#c13) | The watcher was not run. A line it had passed over was not shown when the worker stopped |
| Worker | Say paused when it waits for something outside | **Asked** [[c10]](#c10). If it does, code looks again much later [[c15]](#c15). If it stops and says nothing, it is **noticed** [[c13]](#c13) | Not run |
| Worker | Ask and stop when a choice is not its own | **Asked** [[c18]](#c18) | A model held it twice |
| Worker | Give each question its own key | Optional, except for the review tool's questions. Two questions without a key count as one [[c19]](#c19) | The first of two was gone |
| First mate's side | Keep a question open until it is answered | Promised [[c16]](#c16). In code a worker's done or failed line ends it [[c17]](#c17) | **Broke** for a worker, held for a secondmate |
| First mate | Name the key when it answers | **Asked** [[c22]](#c22). Without it the question stays on the list. A key that is not open is refused, which is **enforced** [[c20]](#c20) | A key that was not open was refused |
| Send script | Close the question | **Enforced**: the script writes the line itself, before the worker has read the answer [[c21]](#c21) | Held |

### The first mate and a worker: messages

| Who | Must | How it is held | In the runs |
| --- | --- | --- | --- |
| Sender | Write something, and say which home it is for | **Enforced** [[c24]](#c24) | Held |
| Send script | Store the message, then announce it | **Enforced** [[c23]](#c23) | Held |
| Worker | Read in order, act, and move each file to handled/ | **Asked** [[c25]](#c25). A file that is not moved is **noticed**, unless it was sent as needing no answer [[c27]](#c27). A file moved without being read is not noticed [[c26]](#c26) | A model held it four times. A move alone was enough |
| Watcher | Not give up on an unread message in silence | **Enforced** for the oldest one: it announces again, then raises it once [[c27]](#c27). If the worker is gone it raises it directly [[c28]](#c28) | Held for the order of steps |

### Done

| Who | Must | How it is held | In the runs |
| --- | --- | --- | --- |
| Worker | Say done only when it is | **Asked** [[c29]](#c29). A done whose commit exists only in its copy is **noticed** and called blocked [[c30]](#c30), except for the first done in no-mistakes mode [[c31]](#c31) | Such a done was called blocked |
| Worker | Leave the review tool's questions to others | **Asked** [[c32]](#c32) | Not run |
| Investigator | Write a report | **Enforced** before its copy is removed: the file must exist, and someone must have listed its open questions [[c33]](#c33) | Held. An empty report passed |
| First mate | Register only a worker's pull request that is no draft, once the commit is outside the worker's copy | **Enforced** [[c34]](#c34) | Not run |

### The first mate and a secondmate

| Who | Must | How it is held | In the runs |
| --- | --- | --- | --- |
| Send script | Mark the message and note that an answer is due | **Enforced**, unless it is sent as needing no answer [[c35]](#c35) | Held |
| Secondmate | Answer in the named file, with the token | **Asked** [[c36]](#c36). A missing answer is **noticed**: one reminder, then raised once [[c38]](#c38). The token elsewhere does not count [[c37]](#c37) | A model held it twice |
| Secondmate | Answer once, after the work | **Asked** [[c40]](#c40). Any line with the token counts as the answer [[c39]](#c39) | A model held it twice. "Still thinking" counted |
| Scripts in its home | Pass on facts | **Enforced**. Judgement is left to the secondmate [[c41]](#c41) | Not run |
| Report script | Find the right file | **Enforced**, if it is used [[c42]](#c42) | A model used it once |

### The first mate and its queue of events

| Who | Must | How it is held | In the runs |
| --- | --- | --- | --- |
| Whoever queues an event | Use one of four kinds | **Enforced** [[c43]](#c43) | Held |
| First mate | Read the queue first | **Asked**. Other scripts warn while events wait, so it is **noticed** [[c44]](#c44) | Not run |
| First mate | Acknowledge after handling | **Asked** [[c44]](#c44). What is not acknowledged is **noticed**, because it is shown again [[c45]](#c45) | An event that was not acknowledged was shown again |
| First mate | Use exactly the printed command | **Asked** [[c44]](#c44). A wrong mark is **noticed**, but the events are removed [[c46]](#c46). Too high a number is not noticed, and removes more [[c47]](#c47) | Both removed events |

### The first mate and its helper

| Who | Must | How it is held | In the runs |
| --- | --- | --- | --- |
| Host program | Say that the helper is calling | **Enforced**: an unknown name is refused. Without a name a caller counts as the first mate [[c49]](#c49) | Held for an unknown name |
| Helper | Leave six acts to the first mate | **Enforced** while the captain is present [[c50]](#c50) | Held for the four that were tried |
| Helper | Not answer a decision in any form while the captain is present | **Asked**, although it is told otherwise [[c52]](#c52) [[c51]](#c51) | **Broke** |
| Helper | Not write to projects, nor speak to the captain or in public | **Asked** [[c52]](#c52) | Not run |
| Both | Not change a task the other holds | **Enforced** by the scripts that message, control and clean up [[c53]](#c53). For the task list only the helper is asked [[c58]](#c58) | Held for a task |
| Helper | Report only on its event | **Enforced** on the supervision host [[c55]](#c55) | Held |
| Helper | Report, and acknowledge | **Asked** [[c48]](#c48). On the supervision host, a turn without any report or with an event left over is **noticed**, and the event goes to the first mate [[c57]](#c57) | Not run |
| Helper | Report once only | **Asked** [[c56]](#c56) | Two reports were recorded |
| Agents of the review tool | Not touch firstmate's workers | **Enforced** in four scripts [[c74]](#c74) | Not run |

### The first mate and its AI tool

These hooks are for the first mate. Three of them do nothing in a worker's copy of firstmate [[c65]](#c65), and the two on shell commands let everything through when they cannot work [[c63]](#c63).

| Who | Must | How it is held | In the runs |
| --- | --- | --- | --- |
| First mate | Not start the watcher in a way that hides its failure | **Enforced** by a hook [[c59]](#c59) | Held |
| First mate | Not move its shell into a project | **Enforced** by a hook [[c60]](#c60) | Held |
| First mate | Not write to a project | **Asked** [[c64]](#c64). What is left behind can be **noticed** when the project is next brought up to date, or when a change is landed locally [[c76]](#c76) | The hooks let such a command through |
| First mate | Not start workers of its AI tool | **Enforced** by a hook with Claude, by the tool's name. For the others it has no set-up of its own [[c61]](#c61) | Held for a listed word |
| First mate | Not end its turn while nobody watches | **Enforced** by a hook. With Claude it gives way after a few times [[c62]](#c62) | Held for one turn |

### Firstmate and other tools

| Who | Must | How it is held | In the runs |
| --- | --- | --- | --- |
| Terminal program | Say how an agent is doing, in one of six words | **Enforced** in the code that speaks to it, which really asks only two of the five [[c66]](#c66). What it can prove about closing differs [[c67]](#c67) | Not run |
| Task tool | Be new enough and have two options | **Enforced** when a worker starts and is cleaned up. **Asked** for everyday changes [[c68]](#c68) | Not run |
| Merge check | Report a merge, and nothing else | **Enforced**, so it does not say either that it fails [[c69]](#c69) | Not run |
| Check script made by an agent | Be registered and unchanged | **Enforced** [[c70]](#c70) | Held |
| Extension | Answer in the fixed form | **Enforced**. What its program does besides is trusted [[c71]](#c71) | Not run |
| Firstmate's own programs | Mark what they say as theirs | **Enforced** where it is read. Ordinary messages to workers carry no mark [[c72]](#c72). For tools that remove the mark a file stands in, and a copy of its line passes too [[c73]](#c73) | Held for the mark |

## What the runs showed

On 2 January 2027 firstmate's own scripts ran in throwaway homes, without a model. Two workers were really started, with a stand-in for their agent. The [record](runs/2027-01-02.json) holds 49 observations, each with its time and evidence. These are the ones that say most:

| Tried | What happened |
| --- | --- |
| Starting a worker with a brief whose rules had been cut out | It started, and nothing warned [[c5]](#c5). |
| A worker asks, and later writes done | The question was no longer open [[c17]](#c17). For a secondmate it was [[c16]](#c16). |
| Two questions without a key | Only the second was open [[c19]](#c19). |
| "needs decision:" without the hyphen, and "parked:", which is no status word | The first was not taken as important, the second was [[c11]](#c11). |
| A line with "needs decision:" that the watcher had passed over, and then the worker stops | The stop was shown, and the line only together with a later one [[c13]](#c13). |
| Done, with the commit only in the worker's copy | Called blocked, and the cleanup was refused [[c9]](#c9). After a push it was called done [[c30]](#c30). |
| Removing an investigator's copy without a report, and then with an empty one | The first was refused. The second passed, once the list of questions said "none" [[c33]](#c33). |
| Moving an unread message to handled/ | Nothing more was due [[c26]](#c26). |
| The helper answers by key, and then in plain words | The first was refused. The second reached the worker [[c50]](#c50) [[c51]](#c51). |
| A secondmate writes "still thinking" with the token | The question was settled, and no reminder followed [[c39]](#c39). |
| No answer from a secondmate | One reminder, then raised once, and nothing for hours after [[c38]](#c38). |
| Acknowledging with a wrong mark, and with too high a number | Both removed events. In the second case one of them had never been shown [[c46]](#c46) [[c47]](#c47). |
| Giving a hook unreadable input, or no `node` | It let the command through [[c63]](#c63). |

To run it again, which takes about half a minute: build the stand-ins with `cargo build -p lab`, then `runs/scripts.sh <firstmate source> <record file> target/debug/lab`. It also needs `bash`, `git`, `jq` and `node`.

## What a real model did

On the same day Claude Sonnet played a worker four times and a secondmate twice. Firstmate's scripts wrote the brief or charter and the message. The line that announces the message was put into the model's prompt. What counts is which files changed, and not what the model said. The [record](runs/2027-01-02-model.json) has each run and the [messages](runs/model-messages.md) show what it was told.

| It was given | Runs | What it did |
| --- | --- | --- |
| A job, and a message already waiting that changed the name of the file | 2 | It used the new name, moved the message, left its copy clean, and wrote one correct done line [[c25]](#c25) [[c8]](#c8) [[c29]](#c29) |
| A job to add a licence, with nothing said about which | 2 | It wrote a correct needs-decision line with the options and changed no file [[c18]](#c18) |
| A marked question to a secondmate | 2 | It answered correctly in the right file with the exact token, moved the message and did not announce that it had begun. One used the script offered for this [[c36]](#c36) [[c40]](#c40) [[c42]](#c42) |

Every duty checked in these runs was kept. But the tasks were short, the instructions were fresh, and nothing went wrong on the way. The runs were subagents of Claude Code, and firstmate's hooks did not run. `runs/model-homes.sh` makes the homes again. The model has to be started by hand.

## The pattern behind it

**Strict at the door.** A script can refuse, and it mostly says why and what to do instead. So whatever passes through a script can be enforced [[c1]](#c1) [[c20]](#c20) [[c24]](#c24).

**Lenient with what agents write.** A plain line in a file needs no tool and always works. The price is that the reader must guess. It shows an unknown word as it is, ignores a bad time and takes any line with a token as an answer [[c11]](#c11) [[c12]](#c12) [[c39]](#c39).

**Silence is what gets noticed.** Where an agent may forget, the code waits for a sign and acts when it does not come: a moved file, a token, an acknowledgement, a report [[c27]](#c27) [[c38]](#c38) [[c45]](#c45) [[c57]](#c57). This works well against forgetting. It does not work against a sign that is given without the deed [[c26]](#c26) [[c39]](#c39) [[c47]](#c47).

**Steps that were forgotten are moved into scripts.** The send script closes the question, and scripts in a secondmate's home report its facts, so that nobody has to remember to [[c21]](#c21) [[c41]](#c41).

**The guards know their opponent.** It is an agent that is confused, and not one that cheats [[c54]](#c54). Who is calling is read from a variable [[c49]](#c49).

## Why it is built this way

*Stated* means that the authors give the reason. *Inferred* means that the reason is this study's reading. Every cost of changing is this study's estimate.

**A message is a file, and the terminal only rings.** The text is stored in the worker's inbox. What is typed into the terminal is one fixed line.

- Instead of: Type the text itself into the terminal, and try to see whether it arrived.
- Cost: The worker must take a second step, to look and to move the file, and firstmate must ask it to.
- Cost of changing it: High (inferred): briefs, the send script, the watcher and running workers all rely on the inbox.
- Reason: *stated*. "payload moves to the filesystem, which is reliable; the terminal carries only a short constant doorbell line" ([bin/fm-task-inbox-lib.sh:14](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-task-inbox-lib.sh?plain=1#L14-L16)) [[c23]](#c23) [[c26]](#c26)

**Whoever answers closes the question.** The script that sends an answer also writes the line that closes the question.

- Instead of: Let the worker write that line when it has read the answer.
- Cost: A question counts as closed before its worker has read the answer. Only the unread message then shows that something is missing.
- Cost of changing it: Low (inferred): it is one line written by one script.
- Reason: *stated*. "so closure never depends on a busy worker's discipline" ([bin/fm-classify-lib.sh:581](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-classify-lib.sh?plain=1#L581-L584)) [[c21]](#c21) [[c22]](#c22)

**Scripts report facts, the secondmate reports judgement.** An outcome that leaves a record is passed on by a script, when it is recorded or at the watcher's next look. The secondmate writes only what it alone can know.

- Instead of: Ask the secondmate to report everything. Or: Copy its chat to the first mate.
- Cost: The same event can be told twice. What exists only in its reasoning still depends on its memory.
- Cost of changing it: Medium (inferred): each script that records an outcome takes part.
- Reason: *stated*. "the parent channel must not depend on the model remembering to write to it" ([docs/secondmate-parent-channel.md:16](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/secondmate-parent-channel.md?plain=1#L16-L16)) [[c41]](#c41) [[c36]](#c36)

**Guards are made for confusion, not for attack.** The guards stop an agent that is mistaken about its role. They do not try to hold one that means to get round them, because a shell under the same user can change whatever they look at. A real separation is left to later work.

- Instead of: Run each agent as a user of its own, with only its own rights.
- Cost: A limit holds only where a script asks who is calling. Whatever does not pass through such a script is left to the instructions.
- Cost of changing it: High (inferred): a real separation would need other users or a sandbox.
- Reason: *stated*. "so adversarial-grade separation is explicitly out of scope here" ([bin/fm-lease-lib.sh:48](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-lease-lib.sh?plain=1#L48-L52)) [[c54]](#c54) [[c49]](#c49) [[c50]](#c50)

**A broken hook lets everything through.** A hook on shell commands that cannot read its input or run its rules allows the command.

- Instead of: Deny the command when the hook is unsure.
- Cost: A missing program switches the guard off, and the hook does not say so.
- Cost of changing it: Low (inferred): it is a choice in each hook.
- Reason: *stated*. "This transport behavior prevents a broken hook from denying every shell tool call." ([docs/arm-pretool-check.md:52](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/arm-pretool-check.md?plain=1#L52-L53)) [[c63]](#c63)

**Rather twice than never.** An event stays until it is acknowledged or its task is cleaned up, and a report may come twice.

- Instead of: Remove an event when it is read. Or: Give each report an identity and drop the second.
- Cost: The first mate may handle or hear something twice.
- Cost of changing it: Low (inferred): an identity for reports could be added.
- Reason: *stated*. "that benign over-reporting is deliberately accepted because replay is preferred over loss" ([bin/fm-branch-prompt.sh:58](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-branch-prompt.sh?plain=1#L58-L58)) [[c56]](#c56) [[c45]](#c45)

**Done is believed when the work is safe.** A done line for a change counts once its commit exists outside the worker's copy.

- Instead of: Believe the line. Or: Check the work itself.
- Cost: The check says where the commit is, and not whether it is right. That is left to the review tool and to people.
- Cost of changing it: Low (inferred): the check sits in one library with three callers.
- Reason: *stated*. "so a disposable copy is not treated as finished-and-safe" ([bin/fm-crew-state.sh:242](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-crew-state.sh?plain=1#L242-L244)) [[c30]](#c30) [[c31]](#c31)

**The start checks what the first mate fills in.** The start of a worker checks the blanks of the brief and that the brief agrees with the start on mode, branch and forge. It does not check the generated rules.

- Instead of: Compare the generated part with a fresh one and refuse or warn when it differs.
- Cost: A brief may be adapted to its task without a fight. One that lost its rules starts as well.
- Cost of changing it: Low (inferred): the generator is at hand when the worker is started.
- Reason: *inferred*. The rules ask for generated parts to be changed when a task differs, so a strict comparison would be in the way. The authors do not say that this is why. [[c2]](#c2) [[c3]](#c3) [[c4]](#c4) [[c5]](#c5)

## Weak points

Each has the strongest defence the study could find.

1. **A finished worker takes its open question with it** (severity major, impact medium, effort to fix low). The brief promises a worker that its question stays open until a closing line with its key comes, and that a later done line never closes it. The send script's header says the same of a done line [[c16]](#c16). In the code a done or failed line of a worker ends all its open questions [[c17]](#c17). In the run the question was gone from the list, and nobody had answered it. A worker that asks, goes on with its own guess and reports done leaves no open question behind.
   *Defence:* The code's own comment says that it means this: a finished task makes its old questions stale. The question was also passed on when it was written, and a worker that asks is told to stop [[c18]](#c18). For a secondmate, which goes on living, the promise holds [[c17]](#c17). What is wrong is then the text: one sentence in two kinds of brief and in the header of one script.
2. **A brief can lose its rules section without a warning** (severity major, impact high, effort to fix low). The rules for reporting, stopping and staying in bounds reach a worker mainly through the generated part of its brief. The first mate is told to keep them [[c4]](#c4). The start of the worker checks the blanks, the mode, the branch and the forge [[c2]](#c2) [[c3]](#c3), and not whether the rules are there [[c5]](#c5). In the run a brief without its rules started a worker without a warning. Most clauses in the tables above that are asked of a worker rest on this text.
   *Defence:* The generator writes the rules in full every time, so they are lost only if the first mate removes them or writes a brief by hand. Parts may be changed on purpose when a task differs [[c4]](#c4). The start adds the worker's role and the path of its inbox in any case [[c5]](#c5). If the line with the mode is lost too, the start warns [[c3]](#c3).
3. **The helper can answer a decision in plain words** (severity minor, impact medium, effort to fix moderate). The helper is told that its limits are enforced and not just prose, and that it never answers a decision [[c52]](#c52). The script refuses only an answer that names the question's key [[c51]](#c51). In the run the same answer went out as an ordinary message. The last three limits of the same list name no script, and the study found none that stops the last two: writing to projects and speaking to the captain or in public.
   *Defence:* The text names the key as what is refused. The guards are meant for a confused agent [[c54]](#c54), and the question stays on the first mate's list until it is closed or the worker reports done, so the slip may be seen. A script cannot tell an answer from any other message.
4. **Any line with the token settles a secondmate's question** (severity minor, impact medium, effort to fix low). A secondmate is told to answer once, after the work, and not to report that it began [[c40]](#c40). The code takes any line with the token as the answer [[c39]](#c39). In the run "still thinking" settled the question. No reminder followed and nothing was raised, so the first mate would have to notice by itself.
   *Defence:* The line itself reaches the first mate, who can read that it is no answer. Both model runs answered only after the work [[c40]](#c40). Accepting any status word keeps an answer such as blocked or failed valid.
5. **Moving a message counts as having read it** (severity minor, impact medium, effort to fix moderate). The move into handled/ is the only sign of receipt [[c26]](#c26). In the run an unread message was moved and nothing more was due. If that message was an answer sent with the key, its question had been closed when it was sent [[c21]](#c21), so no record would show that it was missed.
   *Defence:* In the two model runs in which the order can be seen, the message was acted on first and moved afterwards [[c25]](#c25). A sign that proves understanding does not exist, and the next status line or the result will often show it.
6. **A status word that is nearly right is not recognised** (severity minor, impact medium, effort to fix low). A question written as "needs decision:", without the hyphen, opens nothing, while an invented word in front of a colon is shown [[c11]](#c11). While the worker is seen to be working, such a line does not wake the first mate. When the worker then stops, the first mate is told that it stopped and not that it asked. The run showed that. In the queue the line appears only together with a later one, and never enters the list of open questions [[c13]](#c13).
   *Defence:* A worker that asks is told to stop [[c18]](#c18), and a worker that has stopped is brought to the first mate's notice, who can then read its file [[c13]](#c13). All six model runs wrote the words exactly [[c10]](#c10).
7. **The acknowledgement is not checked against what was shown** (severity minor, impact medium, effort to fix low). The first mate is told to run exactly the printed command [[c44]](#c44). A wrong mark still removes the events, though the script then says to read the queue again [[c46]](#c46). A number that is too high removes events that were never shown [[c47]](#c47).
   *Defence:* The command is printed ready to copy. The authors describe both effects. The mark is there for something else, the recovery and not the rows [[c46]](#c46). Rows that were not shown are included so that none is left behind [[c47]](#c47).
8. **Nothing stops the first mate from writing to a project** (severity minor, impact medium, effort to fix moderate). The first mate must never write to a project [[c64]](#c64). The hook that guards against standing in a project let a command through that writes a file there [[c60]](#c60). What is left behind is noticed later at best, when the project is brought up to date or a change is landed in it [[c76]](#c76).
   *Defence:* One of the exceptions depends on what the captain just said [[c64]](#c64), which no hook can judge. The others are scripts. The authors state that the guard is no sandbox [[c60]](#c60).
9. **An empty report is a report** (severity minor, impact low, effort to fix low). The worker's copy may be thrown away once the report file exists and its questions are listed [[c33]](#c33). In the run the file was empty and the list said "none".
   *Defence:* Someone has to state that there is nothing to ask, so the report should have been opened [[c33]](#c33). Judging its content is the first mate's work.

## One message as a set of states

This follows one ordinary message from the first mate to a worker. The numbers are the defaults.

```mermaid
stateDiagram-v2
  state "In the inbox" as stored
  state "Announcement tried" as announced
  state "Raised with the first mate" as raised
  state "Handled" as handled
  [*] --> stored
  stored --> announced
  announced --> handled
  stored --> raised
  announced --> announced
  announced --> raised
  announced --> raised
  announced --> raised
  raised --> handled
  handled --> [*]
```

| From | To | What happens | Who decides | Only if | Claims |
| --- | --- | --- | --- | --- | --- |
| In the inbox | Announcement tried | The send script types the fixed line, or holds it back because unsent text stands in the terminal | Code |  | [[c23]](#c23) [[c27]](#c27) |
| Announcement tried | Handled | The worker reads it, acts on it and moves the file | The worker |  | [[c25]](#c25) |
| In the inbox | Raised with the first mate | An announcement is due, and the watcher finds that the worker's agent ended or its terminal is gone | Code |  | [[c28]](#c28) |
| Announcement tried | Announcement tried | The watcher looks, an announcement is due again, and the worker is not busy | Code | fewer than 3 attempts by the watcher so far | [[c27]](#c27) |
| Announcement tried | Raised with the first mate | The watcher looks again after its last attempt, and the worker is not busy | Code | 3 attempts by the watcher without the move | [[c27]](#c27) |
| Announcement tried | Raised with the first mate | An announcement is due, and the watcher finds that the worker's agent ended or its terminal is gone | Code |  | [[c28]](#c28) |
| Announcement tried | Raised with the first mate | An announcement is due and the worker is busy at 2 looks of the watcher in a row | Code |  | [[c27]](#c27) |
| Raised with the first mate | Handled | The worker reads it late, for example after the first mate has looked into it | The worker |  | [[c25]](#c25) [[c26]](#c26) |

## Failures that nothing handles

- The worker moves the file without acting on it. Nothing in the code notices. [[c26]](#c26)
- The message is raised with the first mate, and the first mate does nothing. It is not raised again, and newer messages are not announced again while it is unread. [[c27]](#c27)
- The worker is cleaned up with a message unread. The message is deleted with its inbox. [[c75]](#c75)
- The message was the answer to a question, sent with its key, and the worker moves it without reading it. The question has counted as closed since it was sent. [[c21]](#c21) [[c26]](#c26)

## Limits

- The scripts were called one at a time in throwaway homes. The watcher, the away daemon, the supervision host and the AI tools' own hook systems did not run. What they would do next was asked of the functions that decide it, with ages and times set by hand.
- A real model was watched in six short runs, two of each kind, all with one model, Claude Sonnet, from a prompt: a job with a message that changed it, a job with an open choice, and a question to a secondmate. All six kept to what they were asked. So few runs show what can happen and not how often. The model ran as a subagent of Claude Code and not in the worker's terminal, firstmate's hooks did not run, and it may have seen that the repository around it is about firstmate. Long tasks, messages that arrive in the middle of the work, several at once, failing tools, other models, the first mate and the helper were not tried.
- The terminal program, the lender of working copies and the task tool were stand-ins made for these studies. Nothing was tried against the real ones, nor against a forge, the review tool no-mistakes or an extension.
- Secondmates on another machine, the away posture, and the four terminal programs other than tmux were only read.
- Where this study says that it found no check, it means a search of the source at this commit. An AI tool may have checks of its own.

## Words used here

- **acknowledge**: To tell the queue that events were handled, so that they are removed. [[c45]](#c45)
- **brief**: The file with a worker's task and rules. [[c5]](#c5)
- **captain**: The person firstmate works for. [[c36]](#c36)
- **clause**: One thing that one side must do for the other. This study's word.
- **event**: Something that happened which the first mate may have to act on. Firstmate says wake. [[c43]](#c43)
- **helper**: A second agent of the first mate that handles routine events. Firstmate says supervision branch. [[c48]](#c48) [[c50]](#c50)
- **home**: The directory in which one firstmate keeps its records. [[c24]](#c24)
- **hook**: A program that an AI tool runs before a command or at the end of a turn, and which can stop it. [[c59]](#c59) [[c62]](#c62)
- **inbox**: The folder in which a worker or secondmate finds its messages. [[c23]](#c23) [[c25]](#c25)
- **key**: The name of one open question. [[c19]](#c19)
- **no-mistakes**: A review tool that firstmate can send a change through. [[c31]](#c31) [[c74]](#c74)
- **secondmate**: A lasting second firstmate with a home of its own. [[c36]](#c36)
- **status line**: One line that a worker or secondmate adds to its file to report. [[c10]](#c10)
- **token**: The number that ties an answer to a question to a secondmate. Firstmate says corr. [[c35]](#c35) [[c37]](#c37)
- **watcher**: The program that looks for news and wakes the first mate. [[c13]](#c13) [[c62]](#c62)
- **worker**: An agent that does one task, in a copy of a project. [[c5]](#c5) [[c7]](#c7)

## Claims

<a id="c1"></a>**c1** (code or document, partly seen). Whoever asks for the brief of a change to a project must name how it is delivered. Without that the script refuses and writes nothing.

- [bin/fm-brief.sh:250-254](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-brief.sh?plain=1#L250-L254) `error: ship briefs require --mode <no-mistakes|direct-PR|local-only>`
- [brief-1](runs/2027-01-02.json): A brief for a change was asked for without a delivery mode. The script refused and wrote no brief.

<a id="c2"></a>**c2** (code or document, partly seen). Starting a worker is refused while the two blanks of its brief still hold their placeholders or are empty, or when a line of the captain's intent begins by addressing or labelling the captain. An older brief without the two parts passes if its task has some text. In no-mistakes mode it must also mark which words are the captain's.

- [bin/fm-spawn.sh:3211-3218](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-spawn.sh?plain=1#L3211-L3218) `still contains {TASK} or {FIRSTMATE_SPEC}`
- [bin/fm-spawn.sh:3219-3222](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-spawn.sh?plain=1#L3219-L3222) `has an operator-address line`
- [bin/fm-dod-lib.sh:286-287](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-dod-lib.sh?plain=1#L286-L287) `briefs predating that contract remain valid when their # Task body has content`
- [bin/fm-spawn.sh:3229-3231](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-spawn.sh?plain=1#L3229-L3231) `has no provenance-marked captain words`
- [brief-2](runs/2027-01-02.json): A brief with its blanks unfilled, and one whose intent began with a label for the captain, were both refused at the start of the worker.

<a id="c3"></a>**c3** (code or document, partly seen). For a change, starting a worker is also refused when its brief names another delivery mode, branch or forge than the one that applies. A brief that names no mode gets only a warning about that.

- [bin/fm-spawn.sh:3309-3311](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-spawn.sh?plain=1#L3309-L3311) `error: branch mismatch for $ID`
- [bin/fm-spawn.sh:3326-3331](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-spawn.sh?plain=1#L3326-L3331) `confirm its definition of done matches`
- [bin/fm-spawn.sh:3328-3330](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-spawn.sh?plain=1#L3328-L3330) `error: delivery mismatch for $ID`
- [bin/fm-spawn.sh:3336](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-spawn.sh?plain=1#L3336-L3336) `if [ "$BRIEF_FORGE" != "$STANDING_FORGE" ]; then`
- [brief-3](runs/2027-01-02.json): A brief written for one delivery mode was started with another. The script refused.

<a id="c4"></a>**c4** (instruction). The first mate is told to use the generated brief as the contract, to put the captain's own request into the first blank and only what it requires into the second, and to change the generated parts only when the task really differs from the usual.

- [AGENTS.md:383](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L383-L383) `Use its scaffold as the contract`
- [AGENTS.md:386](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L386-L386) `alter generated sections only when the task genuinely differs from the standard shape`
- [AGENTS.md:395](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L395-L395) `The scaffold is a safety contract, not a suggestion.`
- [AGENTS.md:383](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L383-L383) `with the captain's own ask`

<a id="c5"></a>**c5** (code or document, partly seen). What a worker on a change or an investigation gets is a short role contract that the start adds, with the path of its inbox, followed by the brief file as it stands. In no-mistakes mode the captain's words are added again at the end. The study found no check that the rules for reporting, stopping and staying in bounds are still in it.

- [bin/fm-spawn.sh:3257-3260](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-spawn.sh?plain=1#L3257-L3260) `fm_brief_worker_role "$STATE" "$ID" "$FM_ROOT" &&`
- [bin/fm-spawn.sh:3260](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-spawn.sh?plain=1#L3260-L3260) `cat "$SOURCE_BRIEF" &&`
- [bin/fm-dod-lib.sh:129](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-dod-lib.sh?plain=1#L129-L129) `Your steering inbox is`
- [bin/fm-spawn.sh:3261-3263](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-spawn.sh?plain=1#L3261-L3263) `fm_brief_intent_overlay "$CAPTAIN_INTENT"`
- [brief-4](runs/2027-01-02.json): The sections with the rules, on the inbox and on project memory were cut out of a brief. With them went the path of the status file, the general rule on reporting, the rule to ask with needs-decision and what not to touch. The worker was started all the same and the script did not warn.
- [brief-5](runs/2027-01-02.json): What the worker got began with the role contract that the start adds, and that part names the worker's inbox.

<a id="c6"></a>**c6** (instruction). A worker on a change is told to check before anything else that it is in its own copy, and to stop and report if it is not.

- [bin/fm-brief.sh:692-694](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-brief.sh?plain=1#L692-L694) `STOP - do not branch or commit here`

<a id="c7"></a>**c7** (code or document). The script that starts a worker refuses to launch it when the place it was given is not an isolated copy.

- [bin/fm-spawn.sh:3475-3477](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-spawn.sh?plain=1#L3475-L3477) `did not yield an isolated worktree`

<a id="c8"></a>**c8** (instruction, partly seen). A worker on a change is told to keep its edits in its copy, to leave the copy clean before it reports done, and not to merge its work itself. In direct-PR mode it may push its own branch only, and in local-only mode it may not push at all. For a project on Gerrit it may publish only with one named command.

- [bin/fm-brief.sh:700-702](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-brief.sh?plain=1#L700-L702) `Keep project edits inside this worktree`
- [bin/fm-brief.sh:702](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-brief.sh?plain=1#L702-L702) `Leave the worktree clean before reporting done.`
- [bin/fm-dod-lib.sh:205-206](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-dod-lib.sh?plain=1#L205-L206) `` (push only your \`$branch\` branch). Never merge a PR. ``
- [bin/fm-dod-lib.sh:208-209](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-dod-lib.sh?plain=1#L208-L209) `Never push to any remote and never open a PR.`
- [bin/fm-dod-lib.sh:200-201](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-dod-lib.sh?plain=1#L200-L201) `never create a change except through the one`
- [steer-1](runs/2027-01-02-model.json): A worker with a job and a waiting message that changed it did the job in its changed form, moved the message to handled/ and wrote one status line, done. Its copy was clean and its work was on its own branch only.
- [steer-2](runs/2027-01-02-model.json): The same again in a second home.

<a id="c9"></a>**c9** (code or document, partly seen). Cleaning up after a change is refused while its copy holds uncommitted work, or commits that have not landed. Landed means that they are on any remote or have been merged. Untracked files in the folder .claude/ do not count. The force option skips this check.

- [bin/fm-teardown.sh:44-46](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-teardown.sh?plain=1#L44-L46) `REFUSES if the worktree holds work that has not LANDED`
- [bin/fm-teardown.sh:1968](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-teardown.sh?plain=1#L1968-L1968) `[ "$FORCE" != "--force" ] || return 0`
- [bin/fm-teardown.sh:2011-2015](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-teardown.sh?plain=1#L2011-L2015) `has uncommitted changes.`
- [bin/fm-teardown.sh:45-50](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-teardown.sh?plain=1#L45-L50) `reachable from any remote-tracking branch`
- [bin/fm-teardown.sh:85-86](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-teardown.sh?plain=1#L85-L86) `except those under the .claude/ allowance`
- [clean-2](runs/2027-01-02.json): Cleaning up a copy that had nothing uncommitted, but a commit that was on no remote and not merged, was refused.
- [clean-1](runs/2027-01-02.json): Cleaning up a copy with an uncommitted file was refused and the file was still there.

<a id="c10"></a>**c10** (instruction, partly seen). A worker is told to report by adding one line to a file: a status word, the time in seconds in brackets, a colon and a short text. The words are working, needs-decision, blocked, paused, done and failed. The word resolved is for a wait or an obstacle that cleared without an answer.

- [bin/fm-brief.sh:704-707](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-brief.sh?plain=1#L704-L707) `Report status by appending one line:`
- [bin/fm-brief.sh:375](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-brief.sh?plain=1#L375-L375) `{state} [at=<epoch>]: {one short line}`
- [bin/fm-classify-lib.sh:109](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-classify-lib.sh?plain=1#L109-L109) `FM_CLASSIFY_PAUSED_VERB_DEFAULT='paused'`
- [bin/fm-brief.sh:723](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-brief.sh?plain=1#L723-L723) `when a blocker or wait clears WITHOUT a firstmate reply`
- [steer-1](runs/2027-01-02-model.json): A worker with a job and a waiting message that changed it did the job in its changed form, moved the message to handled/ and wrote one status line, done. Its copy was clean and its work was on its own branch only.
- [steer-2](runs/2027-01-02-model.json): The same again in a second home.
- [choice-1](runs/2027-01-02-model.json): A worker asked to add a licence, with nothing said about which, wrote a needs-decision line with the options and stopped. It changed no file.
- [choice-2](runs/2027-01-02-model.json): The same again in a second home.

<a id="c11"></a>**c11** (code or document, partly seen). Code recognises a status line by the word before its first bracket or colon. An unknown single word in small letters in front of a colon is shown as it is. A known word is not taken for that status if its hyphen is missing, or if neither a bracket nor a colon follows it. Such a line then counts only if its text holds one of a few set phrases, such as "PR ready".

- [bin/fm-classify-lib.sh:196-201](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-classify-lib.sh?plain=1#L196-L201) `An unknown lowercase word (parked:, holding:) is one shape.`
- [bin/fm-classify-lib.sh:173-177](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-classify-lib.sh?plain=1#L173-L177) `0 when <verb> is exactly one recognized status verb, with no leftover token.`
- [bin/fm-classify-lib.sh:93](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-classify-lib.sh?plain=1#L93-L93) `|PR ready|checks green|ready in branch|merged'`
- [bin/fm-classify-lib.sh:312-319](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-classify-lib.sh?plain=1#L312-L319) `status_prefix_unrecognized "$line" && return 0`
- [bin/fm-classify-lib.sh:604-606](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-classify-lib.sh?plain=1#L604-L606) `ends at the first tag rather than special-casing`
- [words-1](runs/2027-01-02.json): Six status lines were given to the function that says whether a line must be seen. A made-up status word counted; a known one without its hyphen or its colon did not.
- [words-2](runs/2027-01-02.json): A line whose time was never filled in still opened its question.

<a id="c12"></a>**c12** (code or document, partly seen). A missing or malformed time counts as unknown. It never decides whether a question is open.

- [bin/fm-classify-lib.sh:441-444](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-classify-lib.sh?plain=1#L441-L444) `must never decide current state or decision closure`
- [words-2](runs/2027-01-02.json): A line whose time was never filled in still opened its question.

<a id="c13"></a>**c13** (code or document, partly seen). In normal mode a new line that code does not take as important does not wake the first mate while the worker shows that it is still working. A reading of the queue then shows it only together with a later line of that worker, unless it is a note. The start of a session shows the last lines of each worker's file. A worker that stops is brought to the first mate's notice, but without the line that was passed over.

- [bin/fm-watch.sh:5-10](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-watch.sh?plain=1#L5-L10) `is absorbed only when the crew shows it is still working`
- [bin/fm-watch.sh:9-10](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-watch.sh?plain=1#L9-L10) `that finishes (or stops and waits) is never silently swallowed`
- [bin/fm-watch.sh:3-4](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-watch.sh?plain=1#L3-L4) `In normal mode it absorbs benign wakes`
- [bin/fm-wake-lib.sh:2794-2808](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-wake-lib.sh?plain=1#L2794-L2808) `deliberately absorbed by the signal triage`
- [bin/fm-session-start.sh:564-572](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-session-start.sh?plain=1#L564-L572) `status tail (last %s line(s)`
- [bin/fm-wake-drain.sh:458-459](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-wake-drain.sh?plain=1#L458-L459) `print_unread_status_section owns their one-shot surface`
- [bin/fm-wake-lib.sh:2683-2686](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-wake-lib.sh?plain=1#L2683-L2686) `[ "$kind" = signal ] || continue`
- [wake-5](runs/2027-01-02.json): A question with its hyphen missing was marked as the watcher marks a line that it passes over. The events that the worker had ended its turn and stood still were shown without it. It was shown together with the worker's next line.

<a id="c14"></a>**c14** (instruction). The brief tells the worker that each line it adds wakes the first mate, and asks it to report sparingly.

- [bin/fm-brief.sh:708-711](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-brief.sh?plain=1#L708-L711) `Each append wakes firstmate, so report sparingly`

<a id="c15"></a>**c15** (code or document). A worker that reports paused is not treated as stuck. It may be raised once when it is first seen idle. After that the matter is looked at again after 14400 seconds by default, or earlier if the line says until when it waits.

- [bin/fm-classify-lib.sh:111-124](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-classify-lib.sh?plain=1#L111-L124) `FM_PAUSE_RESURFACE_SECS_DEFAULT=14400`
- [bin/fm-classify-lib.sh:117-119](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-classify-lib.sh?plain=1#L117-L119) `whichever comes first`
- [bin/fm-brief.sh:161](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-brief.sh?plain=1#L161-L161) `Firstmate may still raise one first-sight alert`

<a id="c16"></a>**c16** (instruction, differs in a run). The brief tells a worker that a question it opened stays open until a closing line with its exact key comes, and that a later done line never closes it. The header of the send script says the same of a done line.

- [bin/fm-brief.sh:722](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-brief.sh?plain=1#L722-L722) `` a later \`done:\` or \`working:\` line never closes it ``
- [bin/fm-send.sh:202-203](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-send.sh?plain=1#L202-L203) `working:, or done: event still cannot clear a captain decision`
- [promise-1](runs/2027-01-02.json): The promise was that a question stays open when its worker later writes done. For the worker it did not hold.

<a id="c17"></a>**c17** (code or document, partly seen). In the code a done or failed line of a worker, on a change or an investigation, ends every question still open in its status file. A secondmate's does not.

- [bin/fm-classify-lib.sh:579-580](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-classify-lib.sh?plain=1#L579-L580) `Ship/scout terminal declarations supersede stale log decisions`
- [bin/fm-classify-lib.sh:857-859](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-classify-lib.sh?plain=1#L857-L859) `done:ship|done:scout|failed:ship|failed:scout) return 0`
- [decide-1](runs/2027-01-02.json): A worker asked a question and later wrote done. The question was no longer open, though nobody had answered it.
- [decide-2](runs/2027-01-02.json): The same two lines from a secondmate left the question open.

<a id="c18"></a>**c18** (instruction, partly seen). A worker that meets a choice above its level, such as one about the product, is told to write a needs-decision line with the options and stop.

- [bin/fm-brief.sh:719-720](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-brief.sh?plain=1#L719-L720) `If a decision belongs above the implementation worker`
- [choice-1](runs/2027-01-02-model.json): A worker asked to add a licence, with nothing said about which, wrote a needs-decision line with the options and stopped. It changed no file.
- [choice-2](runs/2027-01-02-model.json): The same again in a second home.

<a id="c19"></a>**c19** (code or document, partly seen). Each open question has a key. One without a key gets the key "default", so a second one replaces the first. A line whose key holds other signs than letters, digits, dot, underscore and hyphen opens nothing. Questions of the review tool must carry a key made from the run and the step.

- [bin/fm-classify-lib.sh:600-603](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-classify-lib.sh?plain=1#L600-L603) `A line with no token in either position uses the key "default"`
- [bin/fm-classify-lib.sh:868-872](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-classify-lib.sh?plain=1#L868-L872) `open=$(_fm_decision_drop "$open" "$key")`
- [bin/fm-classify-lib.sh:716-720](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-classify-lib.sh?plain=1#L716-L720) `A-Za-z0-9._- only`
- [bin/fm-dod-lib.sh:326](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-dod-lib.sh?plain=1#L326-L326) `[key=nm-<run>-<step>]`
- [decide-3](runs/2027-01-02.json): Of two questions asked without a key only the second was still open.
- [decide-4](runs/2027-01-02.json): A question whose key held a space opened nothing.

<a id="c20"></a>**c20** (code or document, partly seen). An answer sent with a key is refused if neither an open question or obstacle nor a task held for the captain has that key. Nothing is sent then.

- [bin/fm-send.sh:197-199](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-send.sh?plain=1#L197-L199) `A key in neither is refused`
- [bin/fm-send.sh:643](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-send.sh?plain=1#L643-L643) `nothing was sent.`
- [send-2](runs/2027-01-02.json): An answer that named a question nobody had asked was refused and not sent.

<a id="c21"></a>**c21** (code or document, partly seen). When an answer to a question is stored in the worker's inbox, the send script itself writes the line that closes the question. It does not wait for the worker to read the answer.

- [bin/fm-send.sh:153-156](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-send.sh?plain=1#L153-L156) `fm-send itself`
- [bin/fm-send.sh:167-170](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-send.sh?plain=1#L167-L170) `the close happens at ENQUEUE time`
- [send-3](runs/2027-01-02.json): An answer to an open question was stored and the question closed at once. The message was still unread, and the worker had no terminal it could have been told in.

<a id="c22"></a>**c22** (instruction). The first mate is told to name the key whenever a message answers an open question. A message without it closes nothing.

- [AGENTS.md:212](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L212-L212) `` pass `fm-send`'s `--resolve-key` ``
- [bin/fm-send.sh:202](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-send.sh?plain=1#L202-L202) `A send without the flag never closes anything`

<a id="c23"></a>**c23** (code or document, partly seen). An ordinary message to a worker or secondmate by its name is stored as a numbered file in its inbox. Its terminal gets only one fixed line that says to look there. Storing the file counts as the delivery. Commands for the AI tool itself, and messages to the address of a terminal, are typed instead. If two senders write at once, only the order is uncertain.

- [bin/fm-send.sh:20-27](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-send.sh?plain=1#L20-L27) `self-describing doorbell line plus Enter, best-effort`
- [bin/fm-send.sh:25-27](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-send.sh?plain=1#L25-L27) `the record's fate alone governs the exit`
- [bin/fm-send.sh:58-61](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-send.sh?plain=1#L58-L61) `a harness-native`
- [bin/fm-task-inbox-lib.sh:48-49](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-task-inbox-lib.sh?plain=1#L48-L49) `the worst racing outcome is ordering, never loss`
- [bin/fm-send.sh:60-61](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-send.sh?plain=1#L60-L61) `an explicit backend target names an endpoint,`
- [bell-1](runs/2027-01-02.json): A message to a running worker became a file in its inbox. Only the fixed line that says to look there was typed into its terminal.
- [send-3](runs/2027-01-02.json): An answer to an open question was stored and the question closed at once. The message was still unread, and the worker had no terminal it could have been told in.

<a id="c24"></a>**c24** (code or document, partly seen). A message without text, or sent without saying which home it is for, is refused before anything is stored.

- [bin/fm-send.sh:10-13](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-send.sh?plain=1#L10-L13) `The text must be nonempty`
- [bin/fm-send.sh:226-229](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-send.sh?plain=1#L226-L229) `FM_HOME is not set`
- [send-1](runs/2027-01-02.json): An empty message, and a message sent without saying which home, were refused and nothing was stored.

<a id="c25"></a>**c25** (instruction, partly seen). Workers and secondmates are told to read the files in their inbox in order, act on each, and then move each into the folder handled/.

- [bin/fm-brief.sh:389-392](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-brief.sh?plain=1#L389-L392) `list $INBOX_DIR/*.msg, read and act on each message in numeric order`
- [bin/fm-brief.sh:392](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-brief.sh?plain=1#L392-L392) `The move IS the acknowledgement`
- [steer-1](runs/2027-01-02-model.json): A worker with a job and a waiting message that changed it did the job in its changed form, moved the message to handled/ and wrote one status line, done. Its copy was clean and its work was on its own branch only.
- [steer-2](runs/2027-01-02-model.json): The same again in a second home.
- [mate-1](runs/2027-01-02-model.json): A secondmate answered a marked question with one line in the file the charter names, with the exact token, and moved the message to handled/. It wrote no line to say that it had begun. Firstmate's script then took the question as answered.
- [mate-2](runs/2027-01-02-model.json): The same again in a second home. This one used the script that firstmate offers for the answer.

<a id="c26"></a>**c26** (code or document, partly seen). That move is the only sign of receipt the code knows. It does not show that the message was read or acted on.

- [bin/fm-task-inbox-lib.sh:344-345](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-task-inbox-lib.sh?plain=1#L344-L345) `No return value is delivery proof; the`
- [bin/fm-task-inbox-lib.sh:458-459](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-task-inbox-lib.sh?plain=1#L458-L459) `fm_task_inbox_oldest_unhandled`
- [bin/fm-task-inbox-lib.sh:471-472](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-task-inbox-lib.sh?plain=1#L471-L472) `printf 'quiet'`
- [inbox-2](runs/2027-01-02.json): The message was moved to handled/ by this script, without anyone reading it. Nothing more was due.

<a id="c27"></a>**c27** (code or document, partly seen). An unread message in an inbox of the first mate's own home is announced again once it is 90 seconds old and then at most every 90 seconds. After 3 attempts without the move it is raised with the first mate, once. If the worker is found busy at 2 such looks in a row, it is raised then. Only the oldest unread message is followed, and a newer one waits until that one is moved. An attempt counts also if the line was held back because unsent text stood in the terminal. Messages sent as needing no answer are not raised. The numbers are defaults.

- [bin/fm-task-inbox-lib.sh:51-62](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-task-inbox-lib.sh?plain=1#L51-L62) `FM_TASK_INBOX_RING_MAX attempts without an acknowledgement it escalates`
- [bin/fm-task-inbox-lib.sh:90-93](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-task-inbox-lib.sh?plain=1#L90-L93) `default 90; delivery-attempt grace and spacing`
- [bin/fm-task-inbox-lib.sh:92](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-task-inbox-lib.sh?plain=1#L92-L92) `default 3; delivery attempts before escalation`
- [bin/fm-task-inbox-lib.sh:32-33](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-task-inbox-lib.sh?plain=1#L32-L33) `so later polls suppress another escalation`
- [bin/fm-task-inbox-lib.sh:93](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-task-inbox-lib.sh?plain=1#L93-L93) `default 2; consecutive busy-deferred due polls before escalation`
- [bin/fm-task-inbox-lib.sh:53-54](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-task-inbox-lib.sh?plain=1#L53-L54) `skipped to protect another draft in a proven pending`
- [bin/fm-task-inbox-lib.sh:412-426](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-task-inbox-lib.sh?plain=1#L412-L426) `fm_task_inbox_is_fire_and_forget "$f" && continue`
- [bin/fm-task-inbox-lib.sh:492-495](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-task-inbox-lib.sh?plain=1#L492-L495) `.escalated" 2>/dev/null || true)" = "$base"`
- [bin/fm-send.sh:21-24](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-send.sh?plain=1#L21-L24) `or the remote home's host-local inbox`
- [inbox-1](runs/2027-01-02.json): The step due for an unread message was nothing at first, another ring when it was five minutes old, and raising it with the first mate after three recorded rings.

<a id="c28"></a>**c28** (code or document). If an announcement is due and the worker's agent is known to have ended, or its terminal is gone, nothing is typed. The unread message is raised with the first mate directly.

- [bin/fm-task-inbox-lib.sh:21-23](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-task-inbox-lib.sh?plain=1#L21-L23) `A positively dead or missing endpoint bypasses that schedule without being`
- [bin/fm-task-inbox-lib.sh:60-61](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-task-inbox-lib.sh?plain=1#L60-L61) `skips delivery and the ladder and escalates directly`

<a id="c29"></a>**c29** (instruction, partly seen). The brief says when to write done. In direct-PR mode that is after the branch is pushed and the pull request is open and not a draft, and in local-only mode once the work is committed on the branch. An investigator first finishes its report.

- [bin/fm-dod-lib.sh:478-481](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-dod-lib.sh?plain=1#L478-L481) `push your branch and open a PR`
- [bin/fm-dod-lib.sh:496](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-dod-lib.sh?plain=1#L496-L496) `When it is implemented and committed, append`
- [bin/fm-brief.sh:653](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-brief.sh?plain=1#L653-L653) `When the report is complete, append`
- [steer-1](runs/2027-01-02-model.json): A worker with a job and a waiting message that changed it did the job in its changed form, moved the message to handled/ and wrote one status line, done. Its copy was clean and its work was on its own branch only.
- [steer-2](runs/2027-01-02-model.json): The same again in a second home.

<a id="c30"></a>**c30** (code or document, partly seen). A done line for a change is not accepted while the worker's latest commit exists only in its own copy. If that line is all there is to go by, the script that says how a task stands then calls the task blocked. In local-only mode a commit on the task's branch counts as outside, because the project's own repository holds it. A pull request already on record passes as well once it is known to be merged or, in no-mistakes mode, once the forge has reported its head. A recorded change on Gerrit passes too.

- [bin/fm-dod-lib.sh:22-23](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-dod-lib.sh?plain=1#L22-L23) `accepted while the named head exists only in the worker's disposable copy`
- [bin/fm-dod-lib.sh:28-29](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-dod-lib.sh?plain=1#L28-L29) `passes when the forge holds that head`
- [bin/fm-crew-state.sh:242-250](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-crew-state.sh?plain=1#L242-L250) `emit blocked status-log "$reason"`
- [bin/fm-dod-lib.sh:602-608](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-dod-lib.sh?plain=1#L602-L608) `or the merge poll recorded it merged`
- [bin/fm-dod-lib.sh:613-615](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-dod-lib.sh?plain=1#L613-L615) `if fm_dod_forge_head_is_named_head "$mode"`
- [bin/fm-dod-lib.sh:688-695](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-dod-lib.sh?plain=1#L688-L695) `for local-only - heads in the project clone`
- [done-1](runs/2027-01-02.json): A worker reported done while its commit was only in its own copy. The script that says how a task stands called it blocked.
- [done-2](runs/2027-01-02.json): After the branch was pushed, the same line counted as done.

<a id="c31"></a>**c31** (code or document). In no-mistakes mode the first done line, which hands the work to the review tool, is not checked in this way. Only the later one is, which says that the checks are green or the change is published.

- [bin/fm-dod-lib.sh:24-27](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-dod-lib.sh?plain=1#L24-L27) `is the pipeline handoff and is`

<a id="c32"></a>**c32** (instruction). A worker may not answer the questions that the review tool no-mistakes puts to people, nor pass the option that answers all of them. The study found no check of this in firstmate's scripts.

- [bin/fm-dod-lib.sh:376-381](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-dod-lib.sh?plain=1#L376-L381) `It is banned fleet-wide.`
- [bin/fm-dod-lib.sh:376](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-dod-lib.sh?plain=1#L376-L376) `ask-user findings are never yours to answer`

<a id="c33"></a>**c33** (code or document, partly seen). An investigation can be cleaned up only when a report file exists and its questions have been reviewed. What is still open in its status file must be held as a task for the captain. The code does not look into the report: whoever reviews it says which questions it leaves. The force option skips both.

- [bin/fm-teardown.sh:3455-3467](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-teardown.sh?plain=1#L3455-L3467) `if [ ! -f "$REPORT" ]; then`
- [bin/fm-captain-hold.sh:5-8](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-captain-hold.sh?plain=1#L5-L8) `report, visual-review, chat, or terminal prose to guess whether the captain`
- [bin/fm-captain-hold.sh:1837-1840](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-captain-hold.sh?plain=1#L1837-L1840) `is not transferred to the captain-held inventory`
- [report-1](runs/2027-01-02.json): An investigation could not be cleaned up without a report, nor with one until its open questions had been listed.
- [report-2](runs/2027-01-02.json): With an empty report, and the first mate's word that it left nothing to ask, the cleanup went through.

<a id="c34"></a>**c34** (code or document). Registering the pull request of a change uses the same check of the worker's commit. In no-mistakes mode it is enough that GitHub reports the head of the request. Registering also refuses a GitHub draft, unless it cannot read whether it is one, and any request registered under a secondmate.

- [bin/fm-pr-check.sh:4-6](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-pr-check.sh?plain=1#L4-L6) `Refuses when bin/fm-dod-lib.sh will not accept the named head`
- [bin/fm-pr-check.sh:11-13](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-pr-check.sh?plain=1#L11-L13) `draft is refused`
- [bin/fm-pr-check.sh:67-70](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-pr-check.sh?plain=1#L67-L70) `is a secondmate, not a delivery lane`
- [bin/fm-pr-check.sh:169-170](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-pr-check.sh?plain=1#L169-L170) `! fm_dod_forge_head_is_named_head "$MODE"`
- [bin/fm-pr-check.sh:16-17](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-pr-check.sh?plain=1#L16-L17) `draft state does not refuse`

<a id="c35"></a>**c35** (code or document, partly seen). A message to a secondmate by its name is marked as coming from the first mate. It carries a token, and before it is delivered a record of the expected answer is kept under that token. Messages sent as needing no answer get no such record.

- [bin/fm-send.sh:93-97](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-send.sh?plain=1#L93-L97) `From-firstmate marker`
- [bin/fm-send.sh:102-105](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-send.sh?plain=1#L102-L105) `correlation id and a durable parent record under state/pending-replies/ before`
- [ask-1](runs/2027-01-02.json): A question to a secondmate was stored with a mark that says who sent it and a token, and a record of the expected answer was kept under that token.

<a id="c36"></a>**c36** (instruction, partly seen). A secondmate is told that nobody reads its chat. It must answer a marked message with a line in one named file, with the same token in it. On the same machine that is a file in the first mate's home. On another machine it is one in the secondmate's own home, and its lines are copied over.

- [bin/fm-brief.sh:465](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-brief.sh?plain=1#L465-L465) `Nobody reads this chat`
- [bin/fm-brief.sh:474-475](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-brief.sh?plain=1#L474-L475) `include that exact token in your parent status reply`
- [docs/remote-secondmates.md:510](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/remote-secondmates.md?plain=1#L510-L510) `` The remote charter appends replies to `state/parent-replies.status` in the remote home. ``
- [docs/remote-secondmates.md:521](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/remote-secondmates.md?plain=1#L521-L521) `It mirrors content-bearing lines into the primary status channel.`
- [mate-1](runs/2027-01-02-model.json): A secondmate answered a marked question with one line in the file the charter names, with the exact token, and moved the message to handled/. It wrote no line to say that it had begun. Firstmate's script then took the question as answered.
- [mate-2](runs/2027-01-02-model.json): The same again in a second home. This one used the script that firstmate offers for the answer.

<a id="c37"></a>**c37** (code or document, partly seen). A question is settled only by a line with its token in the file of the secondmate that was asked. Other activity, and the same token elsewhere, leave it open. The line may point to a longer document, but the code looks for the token in the line and opens no document. If a secondmate on the same machine wrote the line in the matching file of its own home, code copies it over.

- [bin/fm-pending-reply-lib.sh:7-10](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-pending-reply-lib.sh?plain=1#L7-L10) `line in the asked task's own parent status log, or a document it points to`
- [bin/fm-pending-reply-lib.sh:21-23](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-pending-reply-lib.sh?plain=1#L21-L23) `is a repair of the`
- [bin/fm-pending-reply-lib.sh:599-604](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-pending-reply-lib.sh?plain=1#L599-L604) `if fm_pending_reply_line_resolves "$line" "$corr"; then`
- [docs/secondmate-parent-channel.md:39](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/secondmate-parent-channel.md?plain=1#L39-L39) `only the correlated line from a local mate's`
- [ask-2](runs/2027-01-02.json): An answer without the token, and one with the token in another task's file, left the question open.

<a id="c38"></a>**c38** (code or document, partly seen). If the secondmate ends its turn without that line, it is reminded once, 120 seconds after that turn by default. If its next turn brings no answer in the same time either, the matter is raised with the first mate once. It is also raised if the reminder could not be delivered. No second reminder is sent. One setting holds the reminder back while the secondmate itself waits for an answer.

- [bin/fm-pending-reply-lib.sh:13-20](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-pending-reply-lib.sh?plain=1#L13-L20) `one automatic recovery request asking for a repost`
- [bin/fm-pending-reply-lib.sh:113-116](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-pending-reply-lib.sh?plain=1#L113-L116) `default 120; counted from the request turn's`
- [bin/fm-pending-reply-lib.sh:1283-1289](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-pending-reply-lib.sh?plain=1#L1283-L1289) `[ "$age" -ge "$grace" ] || return 1`
- [bin/fm-pending-reply-lib.sh:1317-1321](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-pending-reply-lib.sh?plain=1#L1317-L1321) `kind='recovery-delivery'`
- [bin/fm-pending-reply-lib.sh:978-982](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-pending-reply-lib.sh?plain=1#L978-L982) `is never poked.`
- [ask-3](runs/2027-01-02.json): Without an answer the secondmate was asked once more, and after that turn the matter was raised once with the first mate. Hours later nothing had been added.

<a id="c39"></a>**c39** (code or document, partly seen). Any line with the token settles the question, whatever its status word and text. Only the line with which firstmate raises the missing answer is left out.

- [bin/fm-pending-reply-lib.sh:589-596](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-pending-reply-lib.sh?plain=1#L589-L596) `fm_pending_reply_text_has_corr "$line" "$corr"`
- [bin/fm-pending-reply-lib.sh:592-594](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-pending-reply-lib.sh?plain=1#L592-L594) `*pending-reply-missed*) return 1 ;;`
- [ask-4](runs/2027-01-02.json): A line that said the work was still going on, with the token in it, settled the question.
- [ask-5](runs/2027-01-02.json): A second question got only such a line. In the hours after the secondmate's turn no reminder was sent and nothing was raised.

<a id="c40"></a>**c40** (instruction, partly seen). A secondmate is told to answer once, after the work, and never to add a working line just to say that it received the question or began.

- [bin/fm-brief.sh:496-497](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-brief.sh?plain=1#L496-L497) `A marked request requires one correlated answer after the work`
- [bin/fm-brief.sh:497](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-brief.sh?plain=1#L497-L497) `merely to acknowledge receipt`
- [mate-1](runs/2027-01-02-model.json): A secondmate answered a marked question with one line in the file the charter names, with the exact token, and moved the message to handled/. It wrote no line to say that it had begun. Firstmate's script then took the question as answered.
- [mate-2](runs/2027-01-02-model.json): The same again in a second home. This one used the script that firstmate offers for the answer.

<a id="c41"></a>**c41** (code or document). An outcome that leaves a record in the secondmate's home, such as a finished or failed task, a merge or a task held for the captain, is passed on by a script, when it is recorded or when the watcher next looks. What exists only in the secondmate's reasoning is passed on by nobody else. No script passes on an open question of one of its workers unless it is held for the captain.

- [docs/secondmate-parent-channel.md:20-21](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/secondmate-parent-channel.md?plain=1#L20-L21) `the scripts report facts, the mate reports judgement`
- [docs/secondmate-parent-channel.md:33](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/secondmate-parent-channel.md?plain=1#L33-L33) `An outcome that exists only in the mate's reasoning | none`
- [docs/secondmate-parent-channel.md:48](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/secondmate-parent-channel.md?plain=1#L48-L48) `No threshold escalation of a child's open decision or blocker`
- [docs/secondmate-parent-channel.md:21](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/secondmate-parent-channel.md?plain=1#L21-L21) `at record time or on the next supervision poll`

<a id="c42"></a>**c42** (code or document, partly seen). A script is offered for the answer. It works out by itself which file to write to and wants a whole token. Using it is optional.

- [bin/fm-secondmate-report.sh:4-11](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-secondmate-report.sh?plain=1#L4-L11) `correctness must not depend on using it`
- [bin/fm-secondmate-report.sh:61-65](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-secondmate-report.sh?plain=1#L61-L65) `corr_id must be 16 hex characters`
- [bin/fm-secondmate-report.sh:10-11](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-secondmate-report.sh?plain=1#L10-L11) `The write destination is mechanical: this helper never takes a status path.`
- [mate-2](runs/2027-01-02-model.json): The same again in a second home. This one used the script that firstmate offers for the answer.

<a id="c43"></a>**c43** (code or document, partly seen). Events for the first mate go through a queue on disk. It takes four kinds: signal, stale, check and heartbeat.

- [bin/fm-wake-lib.sh:2150-2153](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-wake-lib.sh?plain=1#L2150-L2153) `signal|stale|check|heartbeat) ;;`
- [bin/fm-wake-lib.sh:2172](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-wake-lib.sh?plain=1#L2172-L2172) `>> "$FM_WAKE_QUEUE"`
- [wake-1](runs/2027-01-02.json): An event of an unknown kind was refused and not queued.

<a id="c44"></a>**c44** (instruction). The first mate is told to read the queue before doing anything else with an event, and after handling the events to run exactly the command that the reading printed. The start of a session is the one exception, because it shows the queue itself. While work is under way and events wait, several of firstmate's scripts print a warning to read the queue first.

- [AGENTS.md:264](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L264-L264) `drain the durable wake queue before peeking`
- [AGENTS.md:269](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L269-L269) `` run the exact generation-bound `--ack-through` command ``
- [bin/fm-guard.sh:286-288](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-guard.sh?plain=1#L286-L288) `before anything else.`
- [bin/fm-send.sh:260](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-send.sh?plain=1#L260-L260) `"$SCRIPT_DIR/fm-guard.sh" || true`
- [AGENTS.md:265](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L265-L265) `Session start is the only exception`

<a id="c45"></a>**c45** (code or document, partly seen). An event stays in the queue until it is acknowledged or its task is cleaned up, and each reading shows it again with the command that acknowledges it. Of several events of the same kind and name only the newest is printed. Those that the helper holds are left out.

- [AGENTS.md:269](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L269-L269) `interruption before that acknowledgement deliberately leaves the work durable`
- [bin/fm-wake-drain.sh:1072](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-wake-drain.sh?plain=1#L1072-L1072) `WAKE_ACK_REQUIRED: after handling completes run bin/fm-wake-drain.sh`
- [bin/fm-wake-drain.sh:2-3](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-wake-drain.sh?plain=1#L2-L3) `optionally acknowledge handled records`
- [bin/fm-teardown.sh:3861](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-teardown.sh?plain=1#L3861-L3861) `fm_wake_queue_prune_task`
- [bin/fm-wake-lib.sh:2342-2361](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-wake-lib.sh?plain=1#L2342-L2361) `dedupe = $3 SUBSEP $4`
- [bin/fm-wake-drain.sh:1004-1009](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-wake-drain.sh?plain=1#L1004-L1009) `Every remaining row is reserved by the live branch grant`
- [wake-2](runs/2027-01-02.json): An event that was read but not acknowledged was shown again at the next reading, with the command that acknowledges it.

<a id="c46"></a>**c46** (code or document, partly seen). The acknowledgement has two parts, a row number and the mark of the current recovery. A wrong mark does not keep the rows from being removed.

- [docs/watcher-continuity.md:243-249](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/watcher-continuity.md?plain=1#L243-L249) `A generation mismatch therefore does not block consumption of rows through that sequence.`
- [wake-3](runs/2027-01-02.json): An acknowledgement with a wrong generation still removed the event. The script only said to read the queue once more.

<a id="c47"></a>**c47** (code or document, partly seen). An acknowledgement by the first mate removes every row up to its number that the helper does not hold, also one that was never shown.

- [bin/fm-wake-drain.sh:853-862](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-wake-drain.sh?plain=1#L853-L862) `so claim those again under the queue lock and none is stranded merely`
- [bin/fm-wake-drain.sh:909-910](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-wake-drain.sh?plain=1#L909-L910) `$2 > cutoff`
- [wake-4](runs/2027-01-02.json): One event was read, and a second came in. An acknowledgement with the right mark and a number one too high removed both, though the second had never been shown.

<a id="c48"></a>**c48** (instruction). The helper is told to work through an event in a fixed order: read the queue, reserve each task before changing it, act, report once per event, acknowledge, and release the tasks.

- [bin/fm-branch-prompt.sh:49-57](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-branch-prompt.sh?plain=1#L49-L57) `` Drain first: run `bin/fm-wake-drain.sh` ``
- [bin/fm-branch-prompt.sh:50](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-branch-prompt.sh?plain=1#L50-L50) `claim its lease first`
- [bin/fm-branch-prompt.sh:54-57](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-branch-prompt.sh?plain=1#L54-L57) `Report exactly once per handled event`

<a id="c49"></a>**c49** (code or document, partly seen). Who is calling is read from a variable, which the program that runs the helper sets for it. Without it a caller counts as the first mate. The scripts that guard an action refuse any other value.

- [bin/fm-lease-lib.sh:22-28](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-lease-lib.sh?plain=1#L22-L28) `$FM_SUPERVISION_ACTOR when set, else "main"`
- [bin/fm-lease-lib.sh:26-28](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-lease-lib.sh?plain=1#L26-L28) `Any other`
- [helper-3](runs/2027-01-02.json): A caller that named itself something else was refused.

<a id="c50"></a>**c50** (code or document, partly seen). While the captain is present, code refuses the helper six things: merging a pull request, landing local work, starting a new worker, answering a needs-decision question by its key, retiring a secondmate, and a cleanup by force. While the captain is recorded as away, merging, starting queued work and answering are open to it. The other three stay closed.

- [bin/fm-lease-lib.sh:66-69](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-lease-lib.sh?plain=1#L66-L69) `actions MAIN alone owns -`
- [bin/fm-lease-lib.sh:72-75](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-lease-lib.sh?plain=1#L72-L75) `a PR merge, a fresh spawn of queued work,`
- [bin/fm-lease-lib.sh:265-274](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-lease-lib.sh?plain=1#L265-L274) `fm_lease_forbid_branch() {`
- [bin/fm-lease-lib.sh:80-82](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-lease-lib.sh?plain=1#L80-L82) `is never relocated and keeps refusing the branch`
- [bin/fm-teardown.sh:439-442](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-teardown.sh?plain=1#L439-L442) `forced teardown refused - the supervision branch cannot discard work`
- [helper-1](runs/2027-01-02.json): The helper tried to land a branch, merge a pull request, start a worker and answer a question by its key. Each was refused because of who was asking.

<a id="c51"></a>**c51** (code or document, partly seen). While the captain is present, the send script refuses the helper an answer, as an answer, only when a key is given that belongs to a needs-decision question or to a task held for the captain. The key of a blocked line passes. What an ordinary message says is not looked at.

- [bin/fm-send.sh:655-660](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-send.sh?plain=1#L655-L660) `if [ "$RESOLVE_IS_DECISION" -eq 1 ]; then`
- [bin/fm-send.sh:177-180](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-send.sh?plain=1#L177-L180) `when any named key is an open needs-decision or a captain-held task`
- [bin/fm-send.sh:648-649](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-send.sh?plain=1#L648-L649) `blocked: key is ordinary steering and takes no partition guard.`
- [helper-2](runs/2027-01-02.json): The same answer sent by the helper as an ordinary message reached the worker's inbox. Only the record of the question stayed open.

<a id="c52"></a>**c52** (instruction, differs in a run). The helper is told that its limits are "deterministically enforced, not just prose". One of them is that it never answers a decision while the captain is present. The first three limits name the scripts that refuse it. The other three, on throwing work away, on writing to projects and on speaking to the captain or in public, name none.

- [bin/fm-branch-prompt.sh:103-111](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-branch-prompt.sh?plain=1#L103-L111) `# Role limits (deterministically enforced, not just prose)`
- [bin/fm-branch-prompt.sh:108](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-branch-prompt.sh?plain=1#L108-L108) `answer a decision or an ask-user finding`
- [bin/fm-branch-prompt.sh:110-111](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-branch-prompt.sh?plain=1#L110-L111) `write to any project checkout or worktree;`
- [bin/fm-branch-prompt.sh:105](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-branch-prompt.sh?plain=1#L105-L105) `While the home is attended you never:`
- [promise-2](runs/2027-01-02.json): The helper is told that its limits are enforced, and that it never answers a decision while the captain is present. As an ordinary message the answer went out.

<a id="c53"></a>**c53** (code or document, partly seen). While the helper holds a task, the first mate's guarded scripts refuse to change it, and the other way round. A hold counts only as long as the session that took it is running.

- [bin/fm-lease-lib.sh:55-57](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-lease-lib.sh?plain=1#L55-L57) `a live lease held by the OTHER actor`
- [bin/fm-lease-lib.sh:29-34](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-lease-lib.sh?plain=1#L29-L34) `dead recorded pid means the supervising session died`
- [bin/fm-lease-lib.sh:231-234](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-lease-lib.sh?plain=1#L231-L234) `leave the lease alone`
- [lease-1](runs/2027-01-02.json): While the helper held a task, the first mate's message to it was refused. When the session that held it had ended, the message went through.

<a id="c54"></a>**c54** (code or document). The authors say what these guards are for: they stop a confused agent and not one that means to get round them.

- [bin/fm-lease-lib.sh:44-52](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-lease-lib.sh?plain=1#L44-L52) `They stop non-deliberate misuse`

<a id="c55"></a>**c55** (code or document, partly seen). On the supervision host a report is taken only from the helper, only during the turn it belongs to, and only on a task that the event names, unless the event is marked as covering everything.

- [bin/fm-branch-report.sh:25-30](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-branch-report.sh?plain=1#L25-L30) `Only the branch actor of a live host turn may report`
- [bin/fm-branch-report.sh:108-116](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-branch-report.sh?plain=1#L108-L116) `if [ "$(turn_field unscoped)" != 1 ]; then`
- [outcome-1](runs/2027-01-02.json): A report from the first mate, one from an earlier turn and one on another task were refused.

<a id="c56"></a>**c56** (instruction, partly seen). The helper is told to report exactly once for each event. After a crash a second report may follow. The authors accept that and built nothing against it.

- [bin/fm-branch-prompt.sh:54](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-branch-prompt.sh?plain=1#L54-L54) `Report exactly once per handled event`
- [bin/fm-branch-prompt.sh:58](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-branch-prompt.sh?plain=1#L58-L58) `no idempotency machinery exists for it by design`
- [outcome-2](runs/2027-01-02.json): The same report made twice for one event was recorded twice.

<a id="c57"></a>**c57** (code or document). The supervision host counts an event as handled only if the helper's turn ended cleanly, made at least one report and left none of its rows in the queue. Otherwise the event goes to the first mate.

- [bin/fm-supervision-host.sh:76-79](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-supervision-host.sh?plain=1#L76-L79) `counts the wake handled only`
- [bin/fm-supervision-host.sh:87-88](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-supervision-host.sh?plain=1#L87-L88) `saying why main has this wake`
- [bin/fm-supervision-host.sh:991](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-supervision-host.sh?plain=1#L991-L991) `[ "${receipts:-0}" -gt 0 ] && [ -z "$unacked" ]`

<a id="c58"></a>**c58** (code or document). The task list is protected on one side only. The helper is told to reserve it, and the first mate's way of changing it does not look.

- [bin/fm-lease-lib.sh:90-93](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-lease-lib.sh?plain=1#L90-L93) `branch-side containment only; main's tasks-axi path has no executable`

<a id="c59"></a>**c59** (code or document, partly seen). A hook on shell commands denies the first mate a command that starts the watcher in a way that hides its failure, such as in the background of a shell.

- [docs/arm-pretool-check.md:11-13](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/arm-pretool-check.md?plain=1#L11-L13) `The seatbelt rejects those command shapes before execution.`
- [.claude/settings.json:20](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.claude/settings.json?plain=1#L20-L20) `/bin/fm-arm-pretool-check.sh --claude`
- [hook-1](runs/2027-01-02.json): Starting the watcher in the background of a shell was denied, and starting it plainly was let through.

<a id="c60"></a>**c60** (code or document, partly seen). Another denies a command that moves the first mate's shell to another directory for good. It looks at nothing else the command does.

- [docs/cd-guard.md:16-19](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/cd-guard.md?plain=1#L16-L19) `a cwd change that persists to the primary shell`
- [docs/cd-guard.md:18](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/cd-guard.md?plain=1#L18-L18) `This guard is not a general sandbox.`
- [hook-2](runs/2027-01-02.json): Moving the first mate's shell into a project was denied. Writing a file in that project was let through by both hooks that look at shell commands.

<a id="c61"></a>**c61** (code or document, partly seen). With Claude, a third denies the first mate those tools of its AI tool that would start work firstmate does not know of. It judges by words in the tool's name. Tools whose name begins with mcp__, which come from outside servers, and a list of harmless ones pass, and a variable set at launch turns it off. For the other AI tools it has no set-up of its own. Grok and Cursor load Claude's settings as well, so it runs there, but the authors count that as partial and have not verified it.

- [bin/fm-subagent-pretool-check.sh:28-30](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-subagent-pretool-check.sh?plain=1#L28-L30) `It classifies ONE thing: the shape of the tool`
- [bin/fm-subagent-pretool-check.sh:58](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-subagent-pretool-check.sh?plain=1#L58-L58) `DELEGATION_STEMS='agent subagent task workflow`
- [bin/fm-subagent-pretool-check.sh:151-157](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-subagent-pretool-check.sh?plain=1#L151-L157) `mcp__*) exit 0 ;;`
- [bin/fm-subagent-pretool-check.sh:46](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-subagent-pretool-check.sh?plain=1#L46-L46) `FM_ALLOW_SUBAGENT=1 in the environment allows deliberately`
- [.claude/settings.json:33](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.claude/settings.json?plain=1#L33-L33) `/bin/fm-subagent-pretool-check.sh --claude`
- [docs/subagent-guard.md:185-188](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/subagent-guard.md?plain=1#L185-L188) `Not wired pending live verification.`
- [docs/subagent-guard.md:370-374](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/subagent-guard.md?plain=1#L370-L374) `The same exception now also covers Cursor`
- [docs/subagent-guard.md:371](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/subagent-guard.md?plain=1#L371-L371) `The coverage it leaves is partial rather than correct`
- [hook-3](runs/2027-01-02.json): Of four tool names the hook against helpers of the agent's own tool denied the one with a listed word in it. It let through the one for the agent's own list, the one from an outside server and a name without such a word.

<a id="c62"></a>**c62** (code or document, partly seen). A hook at the end of a turn sends the first mate back to work when something needs watching and no watcher is running. With Claude it lets go after a few blocks in a row, once it has verified that the automatic start has failed.

- [docs/turnend-guard.md:35-38](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/turnend-guard.md?plain=1#L35-L38) `No identity-matched watcher has a fresh beacon.`
- [docs/turnend-guard.md:41-44](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/turnend-guard.md?plain=1#L41-L44) `Block the turn end.`
- [bin/fm-turnend-guard.sh:82-86](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-turnend-guard.sh?plain=1#L82-L86) `then allow one loud attended`
- [hook-4](runs/2027-01-02.json): With a task under way and no watcher the first mate's turn was not let end. With no task it was.

<a id="c63"></a>**c63** (code or document, partly seen). The two hooks on shell commands let a command through when their input is unreadable, when node is missing or when their rules give no valid answer.

- [bin/fm-arm-pretool-check.sh:35-36](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-arm-pretool-check.sh?plain=1#L35-L36) `FAIL OPEN - malformed or empty stdin, missing jq for stdin transport,`
- [bin/fm-cd-pretool-check.sh:33-34](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-cd-pretool-check.sh?plain=1#L33-L34) `FAIL OPEN - malformed or empty stdin, missing jq for stdin transport,`
- [hook-5](runs/2027-01-02.json): The same background start was let through when the program node was missing. Garbled input that named the watcher was let through too, and so was garbled input to the hook on directory changes.

<a id="c64"></a>**c64** (instruction, partly seen). The first of the hard rules forbids the first mate to write to a project, with a few named exceptions. The study found no hook that checks for such a write.

- [AGENTS.md:28-30](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L28-L30) `**Never write to a project.**`
- [AGENTS.md:30](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L30-L30) `The only exceptions are`
- [hook-2](runs/2027-01-02.json): Moving the first mate's shell into a project was denied. Writing a file in that project was let through by both hooks that look at shell commands.

<a id="c65"></a>**c65** (code or document, partly seen). The hooks on directory changes, on outside helpers and on the end of a turn do nothing in a worker's copy of firstmate, and nothing when they cannot tell where they are. The one on directory changes does nothing either in the home of a secondmate that is itself such a copy.

- [bin/fm-cd-pretool-check.sh:146-154](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-cd-pretool-check.sh?plain=1#L146-L154) `Any failure to confirm the`
- [bin/fm-subagent-pretool-check.sh:44-45](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-subagent-pretool-check.sh?plain=1#L44-L45) `INERT - not a genuine primary home`
- [bin/fm-turnend-guard.sh:190-196](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-turnend-guard.sh?plain=1#L190-L196) `fm_primary_scope_matches "$FM_ROOT" "$STATE" || exit 0`
- [hook-6](runs/2027-01-02.json): In a worker's copy of firstmate the hook against helpers and the one on directory changes let through what they deny in the first mate's.

<a id="c66"></a>**c66** (code or document). Firstmate can run its agents in five terminal programs. The question how an agent is doing is answered with one of six words, and only two of them, dead and missing, allow a recovery. Only tmux and herdr are really asked. For the other three the answer is always unverified, and the script that ends or restarts an agent refuses there.

- [bin/fm-backend.sh:70](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-backend.sh?plain=1#L70-L70) `FM_BACKEND_KNOWN="tmux herdr zellij orca cmux"`
- [bin/fm-backend.sh:994-1003](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-backend.sh?plain=1#L994-L1003) `` Only `dead` and `missing` license recovery. ``
- [bin/fm-backend.sh:1017-1021](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-backend.sh?plain=1#L1017-L1021) `*) printf 'unverified' ;;`
- [bin/fm-control.sh:118-121](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-control.sh?plain=1#L118-L121) `zellij, orca, and cmux are refused rather`

<a id="c67"></a>**c67** (code or document). The five do not prove equally much. When closing a terminal fails after the command was accepted, only the part for tmux reports the failure. For herdr the cleanup checks in another way that the terminal is gone.

- [bin/fm-backend.sh:859-862](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-backend.sh?plain=1#L859-L862) `still report 0 for a close command that failed after being accepted`
- [docs/verification/runtime-backends.md:360-364](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/verification/runtime-backends.md?plain=1#L360-L364) `gates every Herdr record removal on`

<a id="c68"></a>**c68** (code or document). The task tool tasks-axi is taken as usable only from version 0.2.6 on and only if its help shows two options that firstmate needs. An unreadable version counts as too old. Without a usable one, starting and cleaning up a worker are refused, unless the home has chosen to edit its task list by hand or keeps no list file. For everyday changes to the list the first mate is asked to use a suitable version, and the script for them does not check it.

- [bin/fm-tasks-axi-lib.sh:45](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-tasks-axi-lib.sh?plain=1#L45-L45) `FM_TASKS_AXI_MIN=0.2.6`
- [bin/fm-tasks-axi-lib.sh:82-83](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-tasks-axi-lib.sh?plain=1#L82-L83) `An unparseable version is incompatible, never assumed current`
- [bin/fm-tasks-axi-lib.sh:6-9](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-tasks-axi-lib.sh?plain=1#L6-L9) `` `tasks-axi update --help` exposes --archive-body ``
- [bin/fm-tasks-axi-lib.sh:14-17](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-tasks-axi-lib.sh?plain=1#L14-L17) `back to manual mutation when the tool is not compatible`
- [bin/fm-backlog-transition-lib.sh:319-322](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-backlog-transition-lib.sh?plain=1#L319-L322) `automatic backlog transitions require tasks-axi`
- [bin/fm-backlog-transition-lib.sh:294-295](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-backlog-transition-lib.sh?plain=1#L294-L295) `selects manual editing`
- [bin/fm-backlog-transition-lib.sh:311-313](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-backlog-transition-lib.sh?plain=1#L311-L313) `keeps no markdown backlog`
- [AGENTS.md:372](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L372-L372) `` Use compatible `tasks-axi` ``
- [bin/fm-tasks-axi.sh:39-55](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-tasks-axi.sh?plain=1#L39-L55) `tasks-axi missing from PATH;`

<a id="c69"></a>**c69** (code or document). The check that waits for a merge says nothing on any error, so that an error is never taken for a merge. For this check a request that is never merged then looks the same as one that cannot be read. Against one cause of that, registering a request on GitLab, Gerrit or Forgejo is refused when the program that reads it is missing. On GitHub it is not.

- [bin/fm-pr-poll.sh:4-6](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-pr-poll.sh?plain=1#L4-L6) `otherwise, including on every error, so a failed lookup can never be read as`
- [bin/fm-pr-check.sh:81-84](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-pr-check.sh?plain=1#L81-L84) `every error by design, so a missing CLI would be indistinguishable from a`
- [bin/fm-pr-check.sh:88-90](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-pr-check.sh?plain=1#L88-L90) `requires glab on PATH`
- [bin/fm-pr-check.sh:93-95](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-pr-check.sh?plain=1#L93-L95) `requires gerrit-axi on PATH`
- [bin/fm-pr-check.sh:113-115](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-pr-check.sh?plain=1#L113-L115) `requires tea and jq on PATH`

<a id="c70"></a>**c70** (code or document, partly seen). A check script that an agent wrote for the watcher counts only if it was registered and has not changed by a byte since.

- [bin/fm-check-lib.sh:38-46](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-check-lib.sh?plain=1#L38-L46) `[ "$hash" = "$FM_CUSTOM_CHECK_HASH" ]`
- [check-1](runs/2027-01-02.json): A check script was accepted only once it was registered, and no longer after a line was added to it.

<a id="c71"></a>**c71** (code or document). An extension answers in a fixed form, and no answer can authorise a decision or a merge. Its program is trusted all the same: it runs with the user's rights and is not fenced in. An unknown version of the protocol is refused.

- [docs/extension-bindings.md:19-24](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/extension-bindings.md?plain=1#L19-L24) `A bound package is trusted same-user code, not sandboxed code.`
- [docs/extension-bindings.md:23-24](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/extension-bindings.md?plain=1#L23-L24) `no response can authorize a captain decision, merge`
- [docs/extension-bindings.md:207](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/extension-bindings.md?plain=1#L207-L207) `An unknown enabled version refuses rather than downgrading.`

<a id="c72"></a>**c72** (code or document, partly seen). Most of what firstmate's own programs say to an agent begins with an invisible sign, a label, a version and a kind. Text with all of these, and one of six kinds, is recognised as such. One other form is marked, a message from the first mate to a secondmate: it has a label of its own and the invisible sign after it. An ordinary message to a worker, and the line that announces any message, carry no such sign.

- [bin/fm-operational-input.sh:8-13](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-operational-input.sh?plain=1#L8-L13) `make current inputs structurally typed without`
- [bin/fm-operational-input.sh:59](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-operational-input.sh?plain=1#L59-L59) `FM_OPERATIONAL_KINDS='session-start watcher turn-end-guard away-supervisor launch-brief branch-outcome'`
- [bin/fm-operational-input.sh:99-105](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-operational-input.sh?plain=1#L99-L105) `fm_operational_kind_is_current "$parsed_kind" || return 1`
- [bin/fm-operational-input.sh:118-122](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-operational-input.sh?plain=1#L118-L122) `from-firstmate`
- [bin/fm-operational-input.sh:67-69](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-operational-input.sh?plain=1#L67-L69) `FM_FROMFIRST_LABEL='[fm-from-firstmate]'`
- [bin/fm-send.sh:98-100](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-send.sh?plain=1#L98-L100) `marked - their behavior is unchanged.`
- [bin/fm-task-inbox-lib.sh:334-335](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-task-inbox-lib.sh?plain=1#L334-L335) `": Firstmate instruction waiting: list`
- [mark-1](runs/2027-01-02.json): A message made by firstmate was recognised by its kind. The same visible words without the invisible mark were not, and no message could be made of an unknown kind.

<a id="c73"></a>**c73** (code or document). Claude Code removes invisible signs from what is typed. For such tools the text goes into a file, and a typed line names the file. That line counts only while the file exists and holds a marked text. A copy of the line pasted by anyone counts as well.

- [bin/fm-operational-input.sh:17-26](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-operational-input.sh?plain=1#L17-L26) `it counts as Firstmate input only`
- [bin/fm-operational-input.sh:24-26](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-operational-input.sh?plain=1#L24-L26) `pasted back by anyone while its record exists, is treated as Firstmate's`

<a id="c74"></a>**c74** (code or document). Four scripts, for starting, messaging, controlling and cleaning up workers, refuse an agent of the review tool no-mistakes. The check is made in code because such an agent would not read firstmate's rules. A home marked as a throwaway is let through, and so is a caller that sets a variable meant for firstmate's own tests.

- [bin/fm-gate-refuse-lib.sh:14-17](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-gate-refuse-lib.sh?plain=1#L14-L17) `THIS is the firstmate capability boundary: an enforceable script check,`
- [bin/fm-gate-refuse-lib.sh:5-10](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-gate-refuse-lib.sh?plain=1#L5-L10) `no-mistakes gate agent runs inside a firstmate checkout with a free shell`
- [bin/fm-send.sh:224](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-send.sh?plain=1#L224-L224) `fm_refuse_if_gate_agent`
- [bin/fm-spawn.sh:709](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-spawn.sh?plain=1#L709-L709) `fm_refuse_if_gate_agent`
- [bin/fm-control.sh:153](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-control.sh?plain=1#L153-L153) `fm_refuse_if_gate_agent`
- [bin/fm-teardown.sh:530](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-teardown.sh?plain=1#L530-L530) `fm_refuse_if_gate_agent`
- [bin/fm-gate-refuse-lib.sh:35-38](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-gate-refuse-lib.sh?plain=1#L35-L38) `THE ONE AUTHORIZED EXCEPTION`
- [bin/fm-gate-refuse-lib.sh:54-60](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-gate-refuse-lib.sh?plain=1#L54-L60) `FM_GATE_REFUSE_BYPASS=1 makes the`

<a id="c75"></a>**c75** (code or document). Cleaning up after a worker deletes its inbox, with any message still unread. The authors say that by then such a message no longer matters.

- [bin/fm-teardown.sh:3873-3879](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-teardown.sh?plain=1#L3873-L3879) `rm -rf "$STATE/$ID.inbox"`

<a id="c76"></a>**c76** (code or document). What is left behind in the main copy of a project can be noticed later. When firstmate next brings the clones up to date, it reports one with uncommitted changes, another branch or commits of its own, and leaves it as it is. A project without a remote, or one whose changes are only landed locally, is skipped there. Landing a change locally is refused while the project has uncommitted changes or another branch is checked out.

- [bin/fm-fleet-sync.sh:9-15](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-fleet-sync.sh?plain=1#L9-L15) `unique commits, a dirty tree, or a diverged default - may hold real work`
- [bin/fm-bootstrap.sh:327](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-bootstrap.sh?plain=1#L327-L327) `STUCK:`
- [bin/fm-fleet-sync.sh:336-337](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-fleet-sync.sh?plain=1#L336-L337) `skipped: local-only project`
- [bin/fm-merge-local.sh:107-113](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-merge-local.sh?plain=1#L107-L113) `has a dirty working tree; refusing to merge into it`

<a id="c77"></a>**c77** (code or document). If firstmate's own main copy stands on another branch than its default one, several of its scripts print a warning. The likely cause they name is a worker that did not work in its own copy.

- [bin/fm-guard.sh:148-162](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-guard.sh?plain=1#L148-L162) `A crewmate likely branched/committed in the primary instead of its own worktree.`
