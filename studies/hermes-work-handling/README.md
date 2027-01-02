# How Hermes Agent handles a piece of work

[Hermes Agent](https://github.com/NousResearch/hermes-agent) is an open-source AI agent for one person or a small group. People talk to it in a terminal, in a desktop app or in chat apps such as Telegram. It runs tools on a computer, such as reading files and running commands, and it can start helpers. This study follows one message from the moment it arrives to the moment it is done. It asks what happens when a step fails, what is tried again and how often, and what happens when several things are going on at once.

It describes one version of Hermes, release v1.1.3, commit [`2973aca`](https://github.com/NousResearch/hermes-agent/tree/2973acab88a1580343b65a9811748f0c3e14840f). It comes from reading the source. 41 of its 80 claims were also seen, whole or in part, by [running Hermes's own code](#what-was-tried) with a script in place of the model. Most statements link to a numbered claim at the end, with the exact lines or the run behind it. Terms are explained under [Words used here](#words-used-here). Hermes is very large. What was left out is listed under [Limits](#limits). What happens over days, such as restarts, updates and long conversations, is the subject of [another study](../hermes-long-running-sessions/README.md). How Hermes works with the person it works for is the subject of [a third](../hermes-working-with-its-human/README.md). What Hermes remembers is the subject of [a fourth](../hermes-memory/README.md). What its agents and tools agree on is the subject of [a fifth](../hermes-protocols/README.md). How it uses its models is the subject of [a further study](../hermes-model-use/README.md). What its agents may do, and how they could be misled, is the subject of [Trust and security in Hermes Agent](../hermes-trust-and-security/README.md).

## The short answer

- **From request to done.** A process called the *gateway* saves each message that is to have a *turn* as a row in a database, and then runs it [[c1]](#c1) [[c3]](#c3). A turn is a loop: ask the model, run the tools it wants, ask again [[c24]](#c24). The turn is done when the model answers with words and no check objects [[c24]](#c24) [[c56]](#c56). Whether the work is right is not checked by default [[c57]](#c57).
- **When something fails.** A tool's error goes to the model, which decides what to do [[c32]](#c32). If the provider of the model fails, Hermes tries up to 3 times [[c39]](#c39). If a backup model is set up, it goes there, in some cases at once [[c42]](#c42) [[c43]](#c43). Otherwise it may wait up to 5 times, for about a quarter of a minute to a minute each [[c45]](#c45). An error that will not pass ends the turn at once, if there is no backup [[c44]](#c44).
- **When Hermes itself dies.** A turn that had started is never run again, because nobody can tell how much of it was done [[c61]](#c61). Messages that only waited are kept and run later [[c62]](#c62). In a chat the next message simply runs. In the desktop app, in the terminal and over the API the conversation stands still until a person [lets go of the lost turn](#words-used-here) [[c66]](#c66) [[c63]](#c63) [[c64]](#c64).
- **Several things at once.** A conversation runs one turn at a time, and different conversations run side by side [[c6]](#c6) [[c7]](#c7). Inside a turn up to 8 tools run together if they do not get in each other's way [[c30]](#c30). Helpers mostly work on in the background after the turn that started them is over [[c71]](#c71).

## The path of a request

1. **It is saved.** Unless it only corrects a turn that is at work [[c13]](#c13), the message becomes a row with the state *queued*, and the sender hears that it was saved [[c2]](#c2) [[c3]](#c3). If the same message is sent twice under one id, it runs once [[c4]](#c4). At most 32 may wait in a conversation [[c5]](#c5).
2. **It waits its turn.** Rows run in the order in which they came [[c9]](#c9). In the desktop app and the terminal, messages that wait next to each other can be joined into one turn [[c10]](#c10).
3. **The turn asks the model.** By default no limit is set on how often or how long [[c25]](#c25).
4. **Tools run.** The model's request for them is saved first. If that fails, none of them runs [[c28]](#c28). A tool gets 420 seconds by default, or longer if it declares that [[c33]](#c33). A command gets 180 seconds unless the model asks for more [[c34]](#c34).
5. **The turn ends.** It is complete, interrupted, stopped at a limit with a summary, or unfinished [[c55]](#c55). Before it ends with words, some checks can send it back, for example when the answer ends with *let me now* and a next step [[c56]](#c56).
6. **The result is saved, and then sent.** Sending to a chat app has a record of its own, so a reply can be sent again without running the turn again [[c58]](#c58) [[c60]](#c60).

## When a person speaks up during a turn

What a new message does is a setting. By default it interrupts [[c12]](#c12). In practice Hermes first tries something milder:

| The person | What happens |
| --- | --- |
| writes in a chat app or the desktop app while the model answers | The text corrects the turn. The answer stops, what was already shown of it is kept as context, and the same turn asks the model again [[c13]](#c13) [[c15]](#c15) [[c17]](#c17) |
| sends a message that cannot correct the turn, in a chat app | The turn is interrupted, and the message runs next [[c13]](#c13) |
| writes while tools are at work | The tools go on. The model reads the text with the results [[c18]](#c18). A running command moves to the background so that this happens sooner [[c19]](#c19) |
| writes in a chat app while the turn waits for helpers, or while its history is being shortened | The message waits in the queue [[c16]](#c16) |
| writes in Telegram in the first 3 seconds | The message waits in the queue [[c14]](#c14) |
| writes in the full-screen terminal interface | The message waits in the queue [[c12]](#c12) |
| presses Stop in the desktop app | The turn ends. What waits behind it is held until the person resumes it or sends something new [[c22]](#c22) [[c20]](#c20) |
| sends /stop in a chat app | The turn ends. Messages that wait behind it are thrown away, and helpers and commands in the background are stopped [[c22]](#c22) [[c21]](#c21) |
| loses the connection | The turn goes on. If nobody comes back within 300 seconds, the conversation is closed after the turn [[c23]](#c23) |

So the same word, Stop, keeps the waiting messages in one place and throws them away in another [[c20]](#c20) [[c21]](#c21).

## What is tried again, and how often

| What fails | What Hermes does | When it gives up |
| --- | --- | --- |
| The provider answers with an error that may pass | Sends the same request again after about 2 seconds or a little more, then after about twice as long [[c40]](#c40) | After 3 tries [[c39]](#c39) |
| A server error came before any of the answer, with a provider that uses OpenAI's chat format | Repeats the request once at once without streaming, which does not count as a try [[c41]](#c41) | Once in 60 seconds [[c41]](#c41) |
| The provider limits the rate | Goes to the backup model at once, if there is one [[c42]](#c42). Otherwise tries like above | After the tries. There are no long waits [[c45]](#c45) |
| The tries are used up after a server error, an overload or no answer, and no backup is left | Waits about 15, 30, 60, 60 and 60 seconds, each time with new tries [[c45]](#c45) | After 5 waits, or one hour for one outage [[c46]](#c46) |
| The provider's address cannot be reached at all, after the usual tries | Takes a backup that can be reached, or waits until the address can be [[c47]](#c47) | After 360 minutes, and then after the long waits of the row above [[c47]](#c47) |
| The key is refused | Renews the login or takes the next key, if it has one [[c44]](#c44). Then takes the backup, if there is one [[c43]](#c43) | Otherwise at once [[c44]](#c44) |
| The model answers with nothing | Asks again up to 3 times, but only once if nothing seems to have been written or the request is very long. After a tool call or bare reasoning it asks with a hint first [[c48]](#c48) | Then it takes the backup, if there is one. Then the person is told, and the turn counts as complete [[c48]](#c48) [[c49]](#c49) |
| The answer is cut off | Asks the model to go on [[c50]](#c50) | At the 4th cut [[c50]](#c50) |
| The conversation is too long for the model | Shortens it [[c51]](#c51) | After 3 times [[c51]](#c51) |
| A tool fails | Tells the model [[c32]](#c32) | The same failing call is refused after 5 failures, and the turn goes on [[c35]](#c35). In chats and scheduled jobs, 8 different failing calls of one tool with no success in between end the turn, except for commands, code and web pages [[c36]](#c36). It then counts as complete [[c38]](#c38) |
| Hermes fails in its own code | Tries again [[c52]](#c52) | At the 8th error in a turn. At once if its code for messages is at fault, and then the turn counts as complete [[c52]](#c52) |
| The result cannot be saved | Tries again after 0.5 and 2 seconds [[c58]](#c58) | Then the row is unknown. On a full disk it keeps trying [[c59]](#c59) |
| A reply cannot be sent to a chat app | Sends it again [[c60]](#c60) | After 3 repeats or 24 hours [[c60]](#c60) |
| The turn shows no progress | | A watchdog interrupts it after 600 seconds [[c54]](#c54) |
| The gateway dies | Never runs the turn again [[c61]](#c61) | |

The tries add up. With a provider that was overloaded every time, one turn sent 23 requests and waited 17 times before it failed. Five of the requests were the repeats without streaming [[c39]](#c39) [[c41]](#c41) [[c45]](#c45).

## Several things at once

- **Conversations.** Each runs by itself, and by default nothing limits how many, apart from 10 runs over the API [[c7]](#c7). In a group chat each person has a conversation of their own, and a thread is shared [[c8]](#c8).
- **Turns of one conversation.** One at a time [[c6]](#c6). If two processes want the same conversation, one waits for the other [[c70]](#c70).
- **Tools of one answer.** They run together if they only read or work on different files [[c30]](#c30). Everything else, such as a command, runs alone and in its place [[c31]](#c31).
- **Helpers.** One call starts up to 10, and 10 such calls can be at work in the background [[c74]](#c74). If one answer makes more calls than that, the rest are dropped without telling the model [[c75]](#c75). The turn that started them ends, and their results come back as a new message [[c71]](#c71). In some chats, and in a run that answers one question and ends, the turn waits for them instead [[c72]](#c72) [[c73]](#c73). A helper that fails does not stop the others [[c76]](#c76). One that stands still is given up [[c77]](#c77). By default helpers cannot start helpers [[c80]](#c80).

## When the gateway stops or dies

| What was going on | After a crash |
| --- | --- |
| A message waited | It is kept, and the next gateway runs it [[c62]](#c62) |
| A turn in a chat app | It ends as interrupted. The chat is told that it may have partly run, and the next message runs [[c66]](#c66) |
| A turn in the desktop app, in the terminal or over the API | It is unknown, and the conversation stands still until a person lets go of it or closes the conversation [[c63]](#c63) [[c64]](#c64) |
| A reply was about to be sent | It is sent again, with a mark if it may be a duplicate [[c60]](#c60) |
| Helpers worked in the background | They are reported as having an unknown outcome, with what they had saved [[c78]](#c78). They are not started again by default [[c79]](#c79) |

A restart that somebody asks for is gentler: it waits until nothing is at work. A forced one interrupts everything, and after a stop signal from the system chats get no time of their own [[c68]](#c68). A turn that is interrupted in this way is not run again by itself either [[c69]](#c69).

An older way of recovery is still in the code. It can continue a broken chat turn after a restart, but it leaves alone every conversation that has a row [[c67]](#c67).

## What was tried

On 2 January 2027 Hermes's own code was run with a new, empty home. A script took the place of the model and gave fixed answers, good and bad. In the cases about several messages a small function took the place of a whole turn. No provider was called and nothing was paid. The [record](runs/2027-01-02.json) has each answer. To run it again, which takes under a minute and needs Python 3.13: `python3 studies/hermes-work-handling/runs/scenes.py <hermes source> <empty directory> > <record file>`. [`standins.py`](runs/standins.py) takes the place of packages that were missing on the machine.

| Case | What Hermes did |
| --- | --- |
| A tool was asked for, and the database was read just before it ran | The request was already saved [[c28]](#c28) |
| Saving that request was made to fail | The tool did not run, and the turn failed [[c28]](#c28) |
| Ten reads were asked for at once | Eight ran together, and the results came back in the order asked [[c30]](#c30) |
| The provider failed twice and then worked | Three requests and one wait. The second request came at once and without streaming [[c39]](#c39) [[c41]](#c41) |
| The provider failed every time | 23 requests, 17 waits, then failed [[c45]](#c45) |
| The key was refused | One request, then failed [[c44]](#c44) |
| The first model failed and there was a backup | After a rate limit or a refused key the backup was asked at once, and after an overload when three requests had failed [[c42]](#c42) [[c43]](#c43) |
| The model answered with nothing | Two requests, or four when the provider's count said that something was written. All these turns counted as complete [[c48]](#c48) [[c49]](#c49) |
| The model made the same failing call eleven times | Warned after the second, and no longer run from the sixth on. The turn went on [[c35]](#c35) |
| In a turn marked as coming from Telegram, eight different calls failed | The turn was ended, and counted as complete [[c36]](#c36) [[c38]](#c38) |
| A person corrected the turn, added a note, or stopped it | The correction and the note reached the model in the same turn. The stopped turn ended as interrupted [[c17]](#c17) [[c18]](#c18) [[c22]](#c22) |
| Three messages to one conversation, one to another | The two conversations ran side by side, and the three one after another [[c6]](#c6) [[c7]](#c7) [[c9]](#c9) |
| A message was sent again under its old id | It did not run again. Other words under that id were refused [[c4]](#c4) |
| A turn broke with an error while another message waited | It failed, and the next one ran [[c53]](#c53) |
| Forty messages were sent while a turn ran | 32 were taken and the next was refused [[c5]](#c5) |
| The process was killed after a tool had run | The tool's file was there. The turn was unknown, and the next message waited until the lost turn was let go [[c61]](#c61) [[c63]](#c63) |
| One of three helpers failed | The turn was already over. The failure came back at once, and all three results at the end [[c71]](#c71) [[c76]](#c76) |
| Eleven jobs for helpers in one call, and eleven calls in one answer | The first was refused. Of the second, ten ran and one vanished [[c74]](#c74) [[c75]](#c75) |
| An eleventh call while ten were at work | It ran inside the turn [[c74]](#c74) |

## Why it is built this way

*Stated* means that the authors give the reason. *Inferred* means that the reason is this study's reading. Every cost of changing is this study's estimate.

**Work that had started is never run again.** After a crash, a turn that had started is marked as unknown and is not repeated.

- Instead of: Run it again from the start, or go on from the last saved step.
- Cost: The person has to look at what was done and ask again.
- Cost of changing it: High (inferred): the database, the clients and the queue all know this state.
- Reason: *stated*. "Hermes cannot prove which side effects happened" ([apps/docs/content/en/developer-guide/gateway-internals.md:84](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/apps/docs/content/en/developer-guide/gateway-internals.md?plain=1#L84-L84)) [[c61]](#c61) [[c63]](#c63) [[c69]](#c69)

**In a chat app the lost turn settles itself.** The same lost turn does not stop a chat. It ends as interrupted, and the chat is told.

- Instead of: Wait until the person lets go of it, as the desktop app does.
- Cost: The next message runs even if the person has not yet read that the earlier one was lost.
- Cost of changing it: Low (inferred): one module decides who settles what.
- Reason: *stated*. "paused FIFO there only looked dead" ([gateway/session_unattended_unknown.py:11-15](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/session_unattended_unknown.py?plain=1#L11-L15)) [[c66]](#c66) [[c63]](#c63)

**The request for tools is saved before the tools run.** Hermes writes the model's request to the database first, and runs nothing if that fails.

- Instead of: Save the whole turn at its end.
- Cost: One write to the database in each round, and a full disk stops the turn.
- Cost of changing it: Medium (inferred): the loop and the way a conversation is restored rely on it.
- Reason: *stated*. "so resume sees the executed block if a destructive tool restarts Hermes." ([agent/turn_tool_round.py:148-149](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/turn_tool_round.py?plain=1#L148-L149)) [[c28]](#c28) [[c61]](#c61)

**No limit on the steps of a turn.** By default a turn may ask the model as often as it wants.

- Instead of: A fixed number of steps.
- Cost: Nothing but other guards and the person ends a turn that goes in circles.
- Cost of changing it: Low (inferred): one setting, which is there.
- Reason: *stated*. "caps caused silent mid-task truncation" ([hermes_cli/config_defaults.py:58-60](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L58-L60)) [[c25]](#c25) [[c26]](#c26) [[c35]](#c35)

**A repeated call is refused and the turn goes on.** When the model keeps making the same failing call, Hermes stops running the call and tells the model so.

- Instead of: End the turn.
- Cost: A model that does not listen keeps costing requests.
- Cost of changing it: Low (inferred): one decision in one file.
- Reason: *inferred*. Other guards do end the turn, so this is a choice. A refused call does no harm, and a model that is told how often it failed can still find another way. ([agent/tool_guardrails.py:7-10](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/tool_guardrails.py?plain=1#L7-L10)) [[c35]](#c35) [[c36]](#c36) [[c37]](#c37)

**The check for tests is off.** Hermes can send a turn back if it changed code and did not test it. By default it does not.

- Instead of: On everywhere, or on where somebody writes code.
- Cost: Whether the work was tested is left to the model.
- Cost of changing it: Low (inferred): one setting.
- Reason: *stated*. "the nudges proved more noise than signal" ([hermes_cli/config_defaults.py:190-195](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L190-L195)) [[c57]](#c57) [[c56]](#c56)

**A paused queue is limited too.** The limit on waiting inputs also holds while the queue stands still behind a lost turn.

- Instead of: Take everything while the queue stands.
- Cost: A person who does not notice the pause is refused after a while.
- Cost of changing it: Low (inferred): one comparison.
- Reason: *stated*. "so it must not grow without bound while nobody resolves it" ([persistence/sqlite/authority/_admission_store.py:122-124](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/persistence/sqlite/authority/_admission_store.py?plain=1#L122-L124)) [[c5]](#c5) [[c63]](#c63)

**Too many helpers are not put in a queue.** When all places in the background are taken, the background refuses a further call and does not line it up. The turn then does the work itself.

- Instead of: A queue for helpers.
- Cost: The turn is held up until these helpers are done.
- Cost of changing it: Medium (inferred): a queue would need states of its own.
- Reason: *stated*. "At capacity the call is REJECTED (never queued) so a runaway model can't pile up unbounded background work." ([agent/subagents/background.py:1165-1167](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/subagents/background.py?plain=1#L1165-L1167)) [[c74]](#c74) [[c71]](#c71)

**Sending has a record of its own.** The turn is over when its result is saved. Whether the reply reached the chat app is tracked apart from that.

- Instead of: Count a turn as done only when the reply has arrived.
- Cost: A turn can be completed although its reply never arrived.
- Cost of changing it: High (inferred): each chat app goes through it.
- Reason: *stated*. "so a crash between finalize and platform ACK cannot lose a response silently" ([gateway/delivery_ledger.py:1-4](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/delivery_ledger.py?plain=1#L1-L4)) [[c58]](#c58) [[c60]](#c60)

## Weak points

Each has the strongest defence the study could find.

1. **Nothing by default ends a turn that repeats one failing call** (severity major, impact medium, effort to fix low). When the model keeps making the same failing call, Hermes refuses the call and lets the turn go on. The comment in the code names the limit on the turn as the last resort. By default that limit does not exist, and the one on time is off as well. The watchdog looks for a turn without progress, and refused calls are not such a turn. In the run the script made the call eleven times, and the turn ended only because the script then gave up. [[c35]](#c35) [[c25]](#c25) [[c54]](#c54) [[c36]](#c36) [[c37]](#c37)
   *Defence:* Refused calls do no harm, and good models mostly change course when told. A person can press Stop. Both limits can be set. In chats and scheduled jobs, where nobody may be watching, different failing calls do end the turn, unless they are commands, code or web pages.
2. **Done is the model's word** (severity major, impact high, effort to fix high). A turn is complete when the model answers with words and no check objects. No check that is on by default asks whether the work was done. The one that asks for tests after a change of code is off. So completed in the database means that the turn ended in order, and not that the person got what they asked for. [[c24]](#c24) [[c55]](#c55) [[c57]](#c57) [[c56]](#c56)
   *Defence:* Code cannot judge most answers, and the authors tried the check and found it more noise than help. It is one setting away. The person reads the answer and can go on in the same conversation.
3. **Turns that got nowhere count as complete** (severity major, impact medium, effort to fix low). When the model answers with nothing until the repeats are used up, the person is told that there was no reply, and the turn is saved as completed. The same happens when a guard ends a turn, because eight calls failed in a chat or a scheduled job or because a limit on helpers or searches was passed. And it happens when Hermes ends a turn for a plain fault in its own code for messages. Whoever counts failures by the outcome misses these turns. [[c49]](#c49) [[c38]](#c38) [[c52]](#c52) [[c48]](#c48) [[c37]](#c37) [[c36]](#c36) [[c55]](#c55)
   *Defence:* The person is told plainly in each case, and a reason is kept beside the outcome. The authors say in the code that a scheduled job should stay silent in this case, and that the text may after all be the answer.
4. **A lost turn stops the conversation until somebody acts** (severity minor, impact medium, effort to fix medium). After a crash in the middle of a turn, a conversation in the desktop app, in the terminal or over the API stands still. Messages that were saved and not started do not run. Over the API there may be no person to let go of the turn. [[c63]](#c63) [[c62]](#c62) [[c5]](#c5) [[c64]](#c64)
   *Defence:* The messages behind it may build on the lost one, so to run them blindly could do harm. The desktop app shows the lost turn and a button for it. Closing the conversation by hand lets go of it too. Chats and automations do not stop.
5. **A tool that took too long may still be at work** (severity minor, impact medium, effort to fix high). After its time is up a tool is told to stop and left behind, and Hermes does not wait to see whether it did. The model goes on and may start the same work a second time beside it. After a Stop the turn ends, and the next message may start while a tool still works. A command that runs is an exception there, because a Stop kills it. [[c33]](#c33) [[c22]](#c22)
   *Defence:* A thread cannot be killed safely from outside. The model is told that the call timed out. To wait for it would let one stuck tool block the whole conversation.
6. **The limit on helpers counts calls** (severity minor, impact low, effort to fix low). The background takes ten calls, and each may start ten helpers. So many more agents than the setting's number can be at work and cost money. Its name, max_concurrent_children, suggests the opposite. [[c74]](#c74) [[c37]](#c37)
   *Defence:* The comment beside the setting says what it counts. One turn has a limit of its own on helpers. To count calls keeps a group of helpers from being torn apart.
7. **Calls for helpers can vanish without a word** (severity minor, impact low, effort to fix low). If one answer asks for more than ten groups of helpers, the surplus is cut out before the answer is saved. The model finds only the others in its history and is not told that some are missing. So it may believe that it asked for work that nobody does. A single call with too many jobs, in contrast, is refused with a clear reason. [[c75]](#c75) [[c74]](#c74)
   *Defence:* The model sees the calls that were kept and can count them. A model that asks for so much at once is rare, and the log records it.
8. **Some words in the source are behind the code** (severity info, impact low, effort to fix low). A comment calls the last request at a limit toolless, and for most providers the code sends the tools. A guide for developers shows the older way of continuing a broken chat turn, while the code leaves every conversation with a row to the newer one. Who reads only the words gets a wrong picture. [[c27]](#c27) [[c67]](#c67)
   *Defence:* The comments beside the code that does the work are mostly right and give reasons. For some providers the first comment is true.

## A turn as a set of states

This follows one row from its arrival to its end. *Waiting*, *Unknown* and the four ends are in the database: the row is *queued*, *unknown* or *terminal* there [[c2]](#c2). *Held* is *queued* there too, with a note beside it [[c20]](#c20). The states in between are parts of *started* and are this study's division. Sending the reply comes after the end and is not shown [[c60]](#c60).

```mermaid
stateDiagram-v2
  state "Waiting" as queued
  state "Held by a Stop" as held
  state "Waiting for another process" as kept_out
  state "Asking the model" as asking_model
  state "Using tools" as using_tools
  state "Waiting for the provider" as provider_away
  state "Saving the result" as saving
  state "Unknown" as unknown
  state "Completed" as completed
  state "Failed" as failed
  state "Interrupted" as interrupted
  state "Cancelled" as cancelled
  [*] --> queued
  queued --> asking_model
  queued --> kept_out
  kept_out --> asking_model
  kept_out --> saving
  kept_out --> unknown
  queued --> queued
  queued --> cancelled
  queued --> held
  held --> queued
  held --> cancelled
  asking_model --> using_tools
  asking_model --> saving
  using_tools --> asking_model
  using_tools --> saving
  asking_model --> asking_model
  asking_model --> provider_away
  provider_away --> asking_model
  provider_away --> saving
  saving --> completed
  saving --> failed
  saving --> interrupted
  saving --> saving
  saving --> unknown
  asking_model --> unknown
  using_tools --> unknown
  provider_away --> unknown
  unknown --> interrupted
  unknown --> completed
  unknown --> failed
  completed --> [*]
  failed --> [*]
  interrupted --> [*]
  cancelled --> [*]
```

| From | To | What happens | Who decides | Only if | Tries again | Claims |
| --- | --- | --- | --- | --- | --- | --- |
| Waiting | Asking the model | The input is the next in its conversation | Code | no turn of this conversation is at work or unknown, no Stop holds the input, and no other process has the conversation |  | [[c6]](#c6) [[c9]](#c9) [[c62]](#c62) [[c20]](#c20) [[c63]](#c63) |
| Waiting | Waiting for another process | The input is the next in its conversation | Code | no turn of this conversation is at work or unknown and no Stop holds the input, but another process has the conversation |  | [[c70]](#c70) |
| Waiting for another process | Asking the model | The other process lets go of the conversation or dies | Code |  |  | [[c70]](#c70) |
| Waiting for another process | Saving the result | A person stops the turn, or the gateway is told to stop | A person or code |  |  | [[c70]](#c70) [[c22]](#c22) |
| Waiting for another process | Unknown | The gateway dies | Code |  |  | [[c61]](#c61) [[c70]](#c70) |
| Waiting | Waiting | The gateway stops or dies | Code |  |  | [[c62]](#c62) |
| Waiting for another process | Saving the result | The other process keeps the conversation for as long as a turn waits | Code |  |  | [[c70]](#c70) |
| Waiting | Cancelled | The sender withdraws the input, or sends /stop in a chat app | A person |  |  | [[c11]](#c11) [[c21]](#c21) |
| Waiting | Held by a Stop | A person presses Stop in the desktop app while a turn is at work | A person |  |  | [[c20]](#c20) |
| Held by a Stop | Waiting | The person resumes the queue or sends something new | A person |  |  | [[c20]](#c20) |
| Held by a Stop | Cancelled | The person deletes the input | A person |  |  | [[c20]](#c20) [[c11]](#c11) |
| Asking the model | Using tools | The answer asks for tools | Code | the request could be saved |  | [[c24]](#c24) [[c28]](#c28) |
| Asking the model | Saving the result | The answer asks for tools | Code | the request could not be saved |  | [[c28]](#c28) |
| Using tools | Asking the model | The results are there, errors and timeouts among them | Code | the results could be saved |  | [[c24]](#c24) [[c32]](#c32) [[c33]](#c33) [[c35]](#c35) |
| Using tools | Saving the result | The results are there, errors and timeouts among them | Code | the results could not be saved |  | [[c29]](#c29) |
| Using tools | Saving the result | The model passes a limit on helpers, web searches or failing calls | Code |  |  | [[c37]](#c37) [[c36]](#c36) [[c38]](#c38) |
| Asking the model | Asking the model | The provider answers with an error that may pass | Code | tries are left | 3 tries, and more if the connection itself drops | [[c39]](#c39) [[c40]](#c40) [[c41]](#c41) |
| Asking the model | Asking the model | The provider limits the rate, stays away, refuses for good or uses up the tries | Code | a backup model is set up and not used yet | once for each backup that is set up | [[c42]](#c42) [[c43]](#c43) |
| Asking the model | Waiting for the provider | The tries are used up and no backup is left | Code | it was a server error, an overload or no answer, no part of an answer was shown, and waits are left |  | [[c45]](#c45) [[c46]](#c46) |
| Asking the model | Waiting for the provider | No connection to the provider's address can be made | Code | the usual tries are used up, and no backup can be reached |  | [[c47]](#c47) |
| Waiting for the provider | Asking the model | The wait is over, or the address can be reached again | Code |  | 5 long waits by default; 360 minutes for a lost connection | [[c45]](#c45) [[c47]](#c47) |
| Waiting for the provider | Saving the result | A person stops the turn, or the gateway is told to stop | A person or code |  |  | [[c22]](#c22) [[c46]](#c46) [[c68]](#c68) |
| Asking the model | Saving the result | The provider refuses for good, or everything above is used up | Code | no backup is left |  | [[c44]](#c44) [[c45]](#c45) [[c46]](#c46) |
| Asking the model | Asking the model | The answer is empty | Code | repeats or a backup are left | once if nothing was written or the request is very long, otherwise 3 times; before that up to three times with a hint, after a tool call or bare reasoning | [[c48]](#c48) |
| Asking the model | Saving the result | The answer is empty | Code | no repeats and no backup are left |  | [[c49]](#c49) [[c48]](#c48) |
| Asking the model | Asking the model | The answer is cut off, or the conversation is too long | Code | repeats are left | the 4th cut ends the turn; 3 times for a conversation that is too long | [[c50]](#c50) [[c51]](#c51) |
| Asking the model | Saving the result | The answer is cut off, or the conversation is too long | Code | no repeats are left |  | [[c50]](#c50) [[c51]](#c51) |
| Asking the model | Asking the model | Hermes fails in its own handling of an answer | Code | it is not plainly a fault in its code for messages, and errors are left | the 8th error ends the turn | [[c52]](#c52) |
| Asking the model | Saving the result | Hermes fails in its own handling of an answer | Code | the fault is plainly in its code for messages, or too many errors came |  | [[c52]](#c52) |
| Asking the model | Saving the result | The turn itself breaks with an error | Code |  |  | [[c53]](#c53) |
| Asking the model | Asking the model | A person corrects the turn while the model answers | A person |  |  | [[c17]](#c17) [[c13]](#c13) |
| Asking the model | Asking the model | The answer is only words | Code | a check sends the turn back to work |  | [[c56]](#c56) [[c57]](#c57) |
| Asking the model | Saving the result | The answer is only words | Code | no check sends the turn back |  | [[c24]](#c24) [[c55]](#c55) |
| Asking the model | Saving the result | The turn reaches a limit that a person has set | Code | a last request brings a summary |  | [[c26]](#c26) |
| Asking the model | Saving the result | A person or a watchdog stops the turn, or the gateway is told to stop | A person or code |  |  | [[c22]](#c22) [[c54]](#c54) [[c68]](#c68) |
| Using tools | Saving the result | A person or a watchdog stops the turn, or the gateway is told to stop | A person or code |  |  | [[c22]](#c22) [[c54]](#c54) [[c68]](#c68) |
| Saving the result | Completed | The result is saved | Code | the turn is complete or ended with a summary; turns without an answer, or ended by a guard or by a plain fault in Hermes, are among these |  | [[c58]](#c58) [[c55]](#c55) [[c49]](#c49) [[c38]](#c38) [[c52]](#c52) |
| Saving the result | Failed | The result is saved | Code | the turn is unfinished, or broke with an error of another kind |  | [[c58]](#c58) [[c55]](#c55) [[c53]](#c53) |
| Saving the result | Interrupted | The result is saved | Code | the turn was stopped |  | [[c58]](#c58) [[c55]](#c55) [[c22]](#c22) |
| Saving the result | Saving the result | The result cannot be saved | Code | repeats are left, or the disk is full | 2 repeats, and no end while the disk is full | [[c58]](#c58) [[c59]](#c59) |
| Saving the result | Unknown | The result cannot be saved | Code | no repeats are left and the disk is not full |  | [[c59]](#c59) |
| Asking the model | Unknown | The gateway dies | Code |  |  | [[c61]](#c61) |
| Using tools | Unknown | The gateway dies | Code |  |  | [[c61]](#c61) |
| Waiting for the provider | Unknown | The gateway dies | Code |  |  | [[c61]](#c61) [[c46]](#c46) |
| Saving the result | Unknown | The gateway dies | Code |  |  | [[c61]](#c61) |
| Unknown | Interrupted | Somebody lets go of the lost turn | A person or code | no result is at hand, or it says that the turn was stopped; in the desktop app, in the terminal and over the API a person; for chats and automations Hermes itself |  | [[c63]](#c63) [[c66]](#c66) [[c65]](#c65) |
| Unknown | Completed | The result is at hand after all when somebody lets go of the turn | A person or code | the same gateway still runs, and the turn was complete |  | [[c65]](#c65) |
| Unknown | Failed | The result is at hand after all when somebody lets go of the turn | A person or code | the same gateway still runs, and the turn had failed |  | [[c65]](#c65) |

## Failures that nothing handles

- The answer is wrong and reads well. Hermes saves it as completed. [[c24]](#c24) [[c55]](#c55) [[c57]](#c57)
- The model goes in circles with calls that are refused or that succeed. By default no limit on the turn ends this. [[c25]](#c25) [[c35]](#c35)
- A tool is still at work after its time was up, while the model already goes on. What it does then is not reported. [[c33]](#c33)
- A turn is lost in the desktop app, in the terminal or over the API, and nobody lets go of it or closes the conversation. What waits behind it waits for ever. [[c63]](#c63)
- A tool had half done its work when the gateway died. Hermes does not undo it and cannot say how far that tool got. Results of tools that had finished are kept. [[c61]](#c61) [[c66]](#c66) [[c28]](#c28)

## Limits

- The model was a script with fixed answers. So the runs show what Hermes does with an answer, and nothing about how good a model's work is or how often a failure happens.
- In the runs of the queue a small function took the place of each whole turn, except for the turn that was killed.
- The gateway was not run as a server, and no chat app, desktop app or terminal was attached. The runs call the part that owns the queue, and the loop of a turn, each by itself. Their inputs lacked the mark of a chat app, so after a crash Hermes treated them like those of the desktop app. What a person sees was read and not seen.
- This machine lacks several packages that Hermes needs, and could not fetch them. Small stand-ins took their place, among them the one for the library that talks to the provider. Hermes's own files were not changed.
- Waits between tries were skipped by moving the clocks that Hermes uses for them. Their length is the one Hermes asked for.
- Hermes is very large, and this follows one path: a message from a person to its answer. Left out are scheduled jobs (cron), the task board (Kanban), goals and loops, answers by several models together, the Codex app server, managed workers that outlive the gateway, hosted rooms, plugins, and commands that start with a slash, except for /stop. They use the same queue or loop in places, with rules of their own.
- Also left out, or only touched: how a conversation is made shorter, how a person is asked to approve a tool, what each chat app does with a reply, how two conversations that change the same files get along, and what each client shows.

## Words used here

- **automation**: Something other than a person that starts a turn, such as a scheduled job. [[c66]](#c66)
- **backup model**: A second model that a person has set up for when the first one fails. [[c42]](#c42)
- **conversation**: A thread of messages with one history. A chat, a window of the desktop app or a run of the terminal each has one. [[c6]](#c6) [[c8]](#c8)
- **gateway**: The process that owns the queue and runs the turns. [[c1]](#c1)
- **helper**: An agent that the model starts to do a part of the work. Hermes calls it a subagent. [[c71]](#c71)
- **lost turn**: A turn that was at work when the gateway died, or whose result could not be saved. Its row is unknown. [[c61]](#c61) [[c59]](#c59)
- **let go of a lost turn**: To tell Hermes to stop waiting for it, with the button Discard, with /discard, or with a request to the API. The message is not run again. [[c64]](#c64) [[c63]](#c63)
- **outcome**: How a turn ended: completed, failed or interrupted. An input that never ran ends as cancelled. [[c55]](#c55) [[c11]](#c11)
- **provider**: The company or program that runs the model and answers Hermes's requests. [[c39]](#c39)
- **redirect**: A message that is to run before the others that wait. [[c9]](#c9)
- **row**: One input to a conversation, as the database holds it. [[c2]](#c2)
- **stand-in**: A small program that takes the place of a real one in a run. [[c39]](#c39)
- **steer**: To give a running turn a note without stopping it. [[c12]](#c12) [[c18]](#c18)
- **tool**: Something the model can ask Hermes to do, such as reading a file or running a command. [[c24]](#c24)
- **turn**: All the work on one input: the requests to the model and the tools, up to the answer. [[c24]](#c24) [[c2]](#c2)

## Claims

Each claim with the lines behind it, and the runs in which it was seen. *Partly seen* means that a run showed a part of it.

<a id="c1"></a>**c1** (code or document). One process, the gateway, is in charge of all turns and normally runs them itself. For a card on the task board, or a session in safe mode, it starts a process of its own. The terminal only sends what the person typed and shows what happens.

- [gateway/session_managed_worker.py:61-69](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/session_managed_worker.py?plain=1#L61-L69) `if policy.ignore_user_config or policy.kanban_json is not None:`
- [hermes_cli/gateway_agent.py:5-6](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/gateway_agent.py?plain=1#L5-L6) ``` The CLI process never builds an agent, never runs a tool and never writes ``state.db``: the turn runs in the gateway. ```

<a id="c2"></a>**c2** (code or document, partly seen). Each input that is to have a turn of its own is one row in a database, and that row is in one of four states: queued, started, unknown or terminal. A terminal row also has an outcome.

- [persistence/sqlite/_schema_ddl.py:355-356](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/persistence/sqlite/_schema_ddl.py?plain=1#L355-L356) `status TEXT NOT NULL CHECK (status IN ('queued','started','unknown','terminal')),`
- [one-at-a-time](runs/2027-01-02.json): Three inputs were sent to one conversation and one to another, and the first turn was held open.
- [killed](runs/2027-01-02.json): The process was killed in the middle of a turn whose tool had already run, and a new one took over; the inputs had no mark of a chat app, so Hermes treated them like those of a client or the API.

<a id="c3"></a>**c3** (code or document, seen). The row is written before its turn runs. What the sender gets back says that the input is saved, and not that it was answered.

- [persistence/sqlite/authority/_admission_store.py:144-147](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/persistence/sqlite/authority/_admission_store.py?plain=1#L144-L147) `VALUES(?,?,?,?,?,?,?,?,'queued',?)''',`
- [apps/docs/content/en/developer-guide/gateway-local-sessions.md:103-104](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/apps/docs/content/en/developer-guide/gateway-local-sessions.md?plain=1#L103-L104) `The accepted receipt is durable admission, not inference completion.`
- [one-at-a-time](runs/2027-01-02.json): Three inputs were sent to one conversation and one to another, and the first turn was held open.

<a id="c4"></a>**c4** (code or document, seen). An input that is sent again under its old id by the same sender gets the old row back and runs no second time. Other words under that id are refused.

- [persistence/sqlite/authority/_admission_store.py:110-120](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/persistence/sqlite/authority/_admission_store.py?plain=1#L110-L120) `if old['payload_digest'] != digest:`
- [sent-twice](runs/2027-01-02.json): The same input was sent again with its old id, and then other words under that id.

<a id="c5"></a>**c5** (code or document, seen). A conversation holds at most 32 waiting inputs. The next one is refused and not saved.

- [persistence/authority/vocabulary.py:27-28](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/persistence/authority/vocabulary.py?plain=1#L27-L28) `ADMISSION_QUEUE_MAX = 32`
- [persistence/sqlite/authority/_admission_store.py:124-129](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/persistence/sqlite/authority/_admission_store.py?plain=1#L124-L129) `if queued >= ADMISSION_QUEUE_MAX:`
- [cancel-and-full](runs/2027-01-02.json): While a turn ran, one waiting input was withdrawn and then forty more were sent.

<a id="c6"></a>**c6** (code or document, seen). A conversation runs one turn at a time. While one is started, the store gives out no other.

- [persistence/sqlite/authority/_admission_store.py:225-226](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/persistence/sqlite/authority/_admission_store.py?plain=1#L225-L226) `if blocked or workers: return None`
- [one-at-a-time](runs/2027-01-02.json): Three inputs were sent to one conversation and one to another, and the first turn was held open.

<a id="c7"></a>**c7** (code or document, partly seen). Turns of different conversations run side by side, and by default no setting limits how many. The API server is an exception: it takes at most 10 runs at once.

- [hermes_cli/config_defaults.py:39-40](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L39-L40) `"max_concurrent_sessions": None,`
- [gateway/platforms/api_server.py:1169-1171](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/platforms/api_server.py?plain=1#L1169-L1171) `"""gateway.api_server.max_concurrent_runs (0 disables; default 10; negatives -> 0)."""`
- [one-at-a-time](runs/2027-01-02.json): Three inputs were sent to one conversation and one to another, and the first turn was held open.

<a id="c8"></a>**c8** (code or document). In a group chat each person has a conversation of their own by default. A thread is one conversation that all in it share.

- [gateway/config.py:712-713](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/config.py?plain=1#L712-L713) `group_sessions_per_user: bool = True  # Isolate group sessions per participant when user IDs exist`

<a id="c9"></a>**c9** (code or document, partly seen). Waiting inputs run in the order in which they came. Only one that is marked as a redirect goes first.

- [persistence/sqlite/authority/_admission_store.py:227-228](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/persistence/sqlite/authority/_admission_store.py?plain=1#L227-L228) `ORDER BY (intent='redirect') DESC, seq LIMIT 1`
- [one-at-a-time](runs/2027-01-02.json): Three inputs were sent to one conversation and one to another, and the first turn was held open.

<a id="c10"></a>**c10** (code or document). In the desktop app and the terminal, waiting messages and results of background work that stand next to each other can be joined into one turn. Commands, inputs over the API and messages from another sender are not joined.

- [gateway/session_queue_batch.py:2-5](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/session_queue_batch.py?plain=1#L2-L5) `Independent executions (commands, hosted tasks, API requests, etc.) and changes of sender or reply destination are FIFO boundaries.`
- [apps/docs/content/en/user-guide/desktop.md:344](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/apps/docs/content/en/user-guide/desktop.md?plain=1#L344-L344) `At the next turn, Hermes combines waiting messages and background results in order into one prompt.`

<a id="c11"></a>**c11** (code or document, seen). An input can be withdrawn while it waits. It then ends as cancelled and never runs.

- [persistence/sqlite/authority/_admission_store.py:430-439](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/persistence/sqlite/authority/_admission_store.py?plain=1#L430-L439) `conn.execute(_CANCEL_QUEUED, (admission_id,))`
- [cancel-and-full](runs/2027-01-02.json): While a turn ran, one waiting input was withdrawn and then forty more were sent.

<a id="c12"></a>**c12** (code or document). What a new message does to a running turn is a setting: interrupt, queue or steer. The default is to interrupt. The full-screen terminal interface, which one has to ask for, waits in the queue instead, unless the setting is given.

- [hermes_cli/config_defaults.py:783](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L783-L783) `"busy_input_mode": "interrupt",  # interrupt | queue | steer`
- [gateway/session_busy_controls.py:144-148](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/session_busy_controls.py?plain=1#L144-L148) `fallback = 'queue' if policy is not None and getattr(policy, 'source', None) == 'tui' else 'interrupt'`
- [hermes_cli/config_defaults.py:793](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L793-L793) `"interface": "cli",`

<a id="c13"></a>**c13** (code or document). In a messaging app, under the default, a plain text message first tries to correct the running turn. Then it gets no row and no turn of its own. If that is not possible, the turn is interrupted and the message becomes the next one.

- [gateway/run_busy.py:1026-1032](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/run_busy.py?plain=1#L1026-L1032) `redirected = self._redirect_active_turn(`
- [gateway/run_busy.py:1293-1297](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/run_busy.py?plain=1#L1293-L1297) `await self._interrupt_running_agent_for_busy_event(event, adapter, running_agent)`
- [gateway/run_inbound.py:820-822](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/run_inbound.py?plain=1#L820-L822) `Returns True when the text already landed inside the running turn (steer / redirect), so it must NOT also be admitted as its own turn; False when the caller should admit it`

<a id="c14"></a>**c14** (code or document). In Telegram, a message sent in the first 3 seconds of a turn waits in the queue.

- [gateway/run_inbound.py:741-745](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/run_inbound.py?plain=1#L741-L745) ``` Invalid or empty ``HERMES_TELEGRAM_FOLLOWUP_GRACE_SECONDS`` falls back to 3.0 ```

<a id="c15"></a>**c15** (code or document). In the desktop app a text sent during a turn follows the same setting. By default it corrects the running turn.

- [apps/desktop/src/app/chat/composer/hooks/use-composer-submit.ts:596-601](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/apps/desktop/src/app/chat/composer/hooks/use-composer-submit.ts?plain=1#L596-L601) `// Busy Send follows the backend busy-input policy: interrupt redirects`

<a id="c16"></a>**c16** (code or document). In a messaging app, under the default, a new message does not interrupt a turn that is itself waiting for helpers, or whose history is just being shortened. It waits in the queue. Helpers that run in the background do not have this effect.

- [gateway/run_busy.py:992-1003](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/run_busy.py?plain=1#L992-L1003) `effective_mode == "interrupt" and self._agent_has_active_subagents(running_agent)`
- [agent/subagents/batch.py:586-590](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/subagents/batch.py?plain=1#L586-L590) `# Registration publishes the whole round as running, so a turn stop from then on must miss its children;`

<a id="c17"></a>**c17** (code or document, partly seen). A correction that comes while the model answers stops only that answer. The correction is added to the conversation and the same turn asks the model again. What was already shown of the answer is kept as context.

- [agent/conversation_loop.py:343-346](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/conversation_loop.py?plain=1#L343-L346) `checkpoint_parts += ["Visible response before the interruption:", visible]`
- [agent/interrupt_control.py:736-741](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/interrupt_control.py?plain=1#L736-L741) `during a model request only that request is cancelled`
- [correct-mid-answer](runs/2027-01-02.json): A person corrected the turn while the model was answering.

<a id="c18"></a>**c18** (code or document, seen). A note that comes while tools are at work does not stop them. The model reads it with the next request, after the results.

- [agent/agent_runtime_helpers.py:3000-3004](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/agent_runtime_helpers.py?plain=1#L3000-L3004) ``` The steer is emitted as a NEW ``role:"user"`` message appended after the last tool result ```
- [steer](runs/2027-01-02.json): A person added a note while a tool was at work.

<a id="c19"></a>**c19** (code or document). If a correction comes while a command runs, the command goes on in the background, so that the model can read the correction sooner.

- [agent/interrupt_control.py:774-780](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/interrupt_control.py?plain=1#L774-L780) `so ask the tool workers to YIELD: terminal hands the live # process to the background registry and returns`

<a id="c20"></a>**c20** (code or document). A person's Stop in the desktop app also holds the inputs that wait behind the stopped turn. They stay until the person resumes the queue or sends something new, and the hold outlasts a restart. While it lasts they can be edited or deleted.

- [gateway/session_queue_hold.py:1-4](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/session_queue_hold.py?plain=1#L1-L4) `none runs until the person resumes the queue, sends new input, or edits/deletes the rows.`
- [gateway/session_queue_hold.py:22-23](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/session_queue_hold.py?plain=1#L22-L23) `it outlives the owner, so a restart keeps the queue paused until that Resume or new input`

<a id="c21"></a>**c21** (code or document). In a messaging app, /stop does the opposite: it also cancels the chat messages that wait in the conversation, in a shared thread those of others too. And it stops the helpers and commands in the background. If the queue stands still behind a lost turn, the messages are kept.

- [gateway/run_inbound.py:711-713](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/run_inbound.py?plain=1#L711-L713) `paused = any(row.status == 'unknown' for row in rows)`
- [gateway/slash_commands.py:663-665](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/slash_commands.py?plain=1#L663-L665) `The background processes this chat's session started are killed too`
- [gateway/run_inbound.py:726-734](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/run_inbound.py?plain=1#L726-L734) `if row.status == 'queued' and (row.principal_id.startswith('messaging:') or (`
- [gateway/run_agent_cache.py:652-657](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/run_agent_cache.py?plain=1#L652-L657) `# The turn's hard interrupt reaches only its in-turn children; background delegations were`

<a id="c22"></a>**c22** (code or document, partly seen). A Stop cuts off the model's answer, and the turn ends as interrupted. A command that is running is killed. Any other tool is told to stop and gets 3 seconds. After that Hermes goes on without it, and it may still be at work.

- [terminal_backends/environment.py:580-584](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/terminal_backends/environment.py?plain=1#L580-L584) `return {**self._finalize_wait_result(output, output.render(suffix="\n[Command interrupted]"), 130),`
- [agent/tool_executor.py:988-996](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/tool_executor.py?plain=1#L988-L996) `concurrent.futures.wait([future], timeout=3.0)`
- [stop](runs/2027-01-02.json): A person stopped the turn while the model was answering.

<a id="c23"></a>**c23** (code or document). A turn goes on if the connection to the person's terminal or desktop app is lost. If nobody comes back within 300 seconds, the conversation is closed once the turn is over.

- [gateway/session_viewer_close.py:264-267](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/session_viewer_close.py?plain=1#L264-L267) `close it as a viewer would, without stopping its turn or its async delegations`
- [hermes_cli/config_defaults.py:2222](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L2222-L2222) `"orphan_end_grace_s": 300`

<a id="c24"></a>**c24** (code or document, seen). A turn is a loop. Hermes sends the conversation to the model. If the answer asks for tools, it runs them, adds the results and asks again. If the answer is only words, the turn can end.

- [agent/conversation_loop.py:1737-1743](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/conversation_loop.py?plain=1#L1737-L1743) `run_tool_round if s.assistant_message.tool_calls else finish_text_response, agent, s`
- [one-answer](runs/2027-01-02.json): The model answered with words and no tool call.
- [tool-round](runs/2027-01-02.json): The model asked for a file to be written; the database was read just before the tool ran.

<a id="c25"></a>**c25** (code or document). By default no limit is set on how many times one turn may ask the model, and none on how long it may take.

- [hermes_cli/config_defaults.py:58-60](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L58-L60) `"max_turns": None,`
- [hermes_cli/config_defaults.py:63-67](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L63-L67) `"run_budget_seconds": None,`

<a id="c26"></a>**c26** (code or document, partly seen). If a person has limited the number of requests and the turn reaches that number, it makes one more request and asks for a summary. The row of a turn that ends with this summary is saved as completed.

- [agent/turn_finalizer.py:169-173](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/turn_finalizer.py?plain=1#L169-L173) `# _handle_max_iterations makes one extra toolless request for a summary.`
- [gateway/session_results.py:70-74](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/session_results.py?plain=1#L70-L74) `"budget_handoff": "completed"`
- [turn-limit](runs/2027-01-02.json): The limit was set to three model calls and the model kept asking for tools.

<a id="c27"></a>**c27** (code or document, partly seen). With most providers that last request still offers the tools, although a comment calls it toolless. The authors keep them because the request then matches what the provider has in its cache. With providers that use OpenAI's Responses format, such as OpenAI itself, they are removed.

- [agent/chat_completion_helpers.py:2098-2100](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/chat_completion_helpers.py?plain=1#L2098-L2100) `for key in ("tools", "tool_choice", "parallel_tool_calls"):`
- [agent/chat_completion_helpers.py:2112-2114](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/chat_completion_helpers.py?plain=1#L2112-L2114) `# Keep tools and tool_choice: changing them invalidates the cached prefix (Anthropic, SGLang)`
- [turn-limit](runs/2027-01-02.json): The limit was set to three model calls and the model kept asking for tools.

<a id="c28"></a>**c28** (code or document, seen). The model's request for tools is saved before any of them runs. If it cannot be saved, none of these tools runs and the turn ends as failed.

- [agent/turn_tool_round.py:148-152](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/turn_tool_round.py?plain=1#L148-L152) `# Persist the tool-call turn before any tool side effects so resume sees the executed # block if a destructive tool restarts Hermes.`
- [agent/turn_tool_round.py:163-176](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/turn_tool_round.py?plain=1#L163-L176) `# Canonical append failed: never project the row or run tools from process-only # state; break rather than retry.`
- [tool-round](runs/2027-01-02.json): The model asked for a file to be written; the database was read just before the tool ran.
- [unsaved-request](runs/2027-01-02.json): The same turn, with our change: saving the tool request fails.

<a id="c29"></a>**c29** (code or document). If the results of the tools cannot be saved, they do not go to the model, and the turn ends as failed. What the tools did stays done.

- [agent/turn_tool_round.py:205-215](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/turn_tool_round.py?plain=1#L205-L215) `# Tool result (or its dispatch record) could not be made canonical: never send the in-memory`

<a id="c30"></a>**c30** (code or document, partly seen). Tools that the model asks for together run side by side if they only read, or if they work on different files. At most 8 run at once. The results go back in the order asked.

- [agent/tool_executor.py:148](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/tool_executor.py?plain=1#L148-L148) `_MAX_TOOL_WORKERS = 8  # concurrent worker threads per batch`
- [agent/tool_dispatch_helpers.py:402-409](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/tool_dispatch_helpers.py?plain=1#L402-L409) `reader↔reader overlap stays parallel; any overlap involving a writer closes the run so the call starts a NEW run after the conflicting one lands.`
- [tools-together](runs/2027-01-02.json): The model asked for ten reads at once, each made to take half a second.
- [tool-plan](runs/2027-01-02.json): Hermes's planner was given five tool calls: read a, read b, write a, read b, run a command.

<a id="c31"></a>**c31** (code or document, partly seen). A tool that is not known to be safe beside others runs alone, in its place in the order. Running a command is one of these.

- [agent/tool_dispatch_helpers.py:403-405](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/tool_dispatch_helpers.py?plain=1#L403-L405) ``` ``_NEVER_PARALLEL_TOOLS``, unparseable/non-dict args, anything not parallel-safe. ```
- [tool-plan](runs/2027-01-02.json): Hermes's planner was given five tool calls: read a, read b, write a, read b, run a command.

<a id="c32"></a>**c32** (code or document, seen). A tool that fails does not by itself fail the turn. The error goes to the model as the tool's result, and the model decides what to do.

- [agent/tool_executor.py:1762](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/tool_executor.py?plain=1#L1762-L1762) `error_result=lambda e: f"Error executing tool '{function_name}': {e}",`
- [tool-error](runs/2027-01-02.json): A tool failed: the file to read does not exist.

<a id="c33"></a>**c33** (code or document). A tool call, or a group of calls that run side by side, may take 420 seconds by default. A tool that declares a longer time gets it. After that Hermes tells the model that it timed out. Hermes signals the tool to stop but does not wait for it, so it may still be at work. Starting helpers is exempt.

- [agent/tool_executor.py:151](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/tool_executor.py?plain=1#L151-L151) `_DEFAULT_CONCURRENT_TOOL_TIMEOUT_S = 420.0`
- [agent/tool_executor_deadline.py:19-25](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/tool_executor_deadline.py?plain=1#L19-L25) `a floor only ever lengthens a deadline, it never introduces one`
- [agent/tool_executor.py:885](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/tool_executor.py?plain=1#L885-L885) `_SEQUENTIAL_DEADLINE_EXEMPT_TOOLS = frozenset({"delegate_task", "manage_connections"})`
- [agent/tool_executor.py:1022-1032](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/tool_executor.py?plain=1#L1022-L1032) `# Never join a wedged worker (daemon pool also keeps it out of the atexit join).`

<a id="c34"></a>**c34** (code or document). A command may run for 180 seconds by default, and for up to 600 if the model asks. If the model asks for more, it runs in the background and the model is told when it ends.

- [tools/terminal_tool.py:1846](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/terminal_tool.py?plain=1#L1846-L1846) `Max seconds (default 180, foreground max {FOREGROUND_MAX_TIMEOUT}).`
- [tools/terminal_tool.py:83](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/terminal_tool.py?plain=1#L83-L83) `FOREGROUND_MAX_TIMEOUT = _safe_parse_import_env("TERMINAL_MAX_FOREGROUND_TIMEOUT", 600, int, "integer")`

<a id="c35"></a>**c35** (code or document, partly seen). If the model makes the same failing call again in a turn, Hermes warns it from the 2nd failure on. After 5 failures it no longer runs the call and says so. It does not end the turn for this. The count starts again when another tool has changed something in between.

- [hermes_cli/config_defaults.py:533-535](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L533-L535) `"warn_after": {"exact_failure": 2, "same_tool_failure": 3, "idempotent_no_progress": 2},`
- [agent/tool_guardrails.py:7-10](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/tool_guardrails.py?plain=1#L7-L10) `A repeated IDENTICAL call never ends the turn on any surface`
- [agent/tool_guardrails.py:445-448](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/tool_guardrails.py?plain=1#L445-L448) `a mutation since the last identical failure restarts the exact-args streak.`
- [same-call-again](runs/2027-01-02.json): The model made the same failing call eleven times and then gave up.

<a id="c36"></a>**c36** (code or document, partly seen). In chat apps and scheduled jobs, where nobody may be watching, 8 different failing calls of one tool with no success in between end the turn. In a terminal, in the desktop app, over the API and for helpers this is only a warning. Running commands or code and opening web pages are exempt.

- [hermes_cli/config_defaults.py:530-536](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L530-L536) `"non_interactive_hard_stop_enabled": True,`
- [agent/tool_guardrails.py:95-97](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/tool_guardrails.py?plain=1#L95-L97) `_ATTENDED_PLATFORMS = frozenset({"cli", "tui", "desktop", "acp", "subagent", "api_server"})`
- [agent/tool_guardrails.py:58-63](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/tool_guardrails.py?plain=1#L58-L63) `"terminal", "execute_code", "process_manage", "process", "browser_navigate", "web_extract",`
- [agent/tool_guardrails.py:469-473](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/tool_guardrails.py?plain=1#L469-L473) `and same_count >= self.config.same_tool_failure_halt_after`
- [many-failures](runs/2027-01-02.json): In a turn marked as coming from Telegram, the model made one failing call after another, each a different one.

<a id="c37"></a>**c37** (code or document). One turn may start about 50 helpers and search the web 50 times. The next such call is refused and ends the turn.

- [hermes_cli/config_defaults.py:541-542](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L541-L542) `"max_subagents": 50,`
- [agent/tool_guardrails.py:687-697](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/tool_guardrails.py?plain=1#L687-L697) `Block once a per-turn cap is reached (BEFORE the call, so the (cap+1)-th is refused)`
- [agent/turn_tool_round.py:217-221](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/turn_tool_round.py?plain=1#L217-L221) `_turn_exit_reason = "guardrail_halt"`

<a id="c38"></a>**c38** (code or document, partly seen). A turn that such a guard ends is not marked as failed. It is saved as completed, with a text that says why it stopped.

- [agent/turn_tool_round.py:217-222](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/turn_tool_round.py?plain=1#L217-L222) `final_response = agent._toolguard_controlled_halt_response(decision)`
- [agent/turn_finalizer.py:741-744](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/turn_finalizer.py?plain=1#L741-L744) `completed = ( final_response is not None and not failed and not interrupted`
- [many-failures](runs/2027-01-02.json): In a turn marked as coming from Telegram, the model made one failing call after another, each a different one.

<a id="c39"></a>**c39** (code or document, partly seen). If the provider answers with an error that may pass, such as 503, Hermes sends the same request again, up to 3 tries. If the connection itself drops, it can try more often.

- [hermes_cli/config_defaults.py:113](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L113-L113) `"api_max_retries": 3,`
- [agent/conversation_loop.py:1528](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/conversation_loop.py?plain=1#L1528-L1528) `while s.retry_count < s.max_retries:`
- [agent/turn_api_error.py:314-315](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/turn_api_error.py?plain=1#L314-L315) `"""Rebuild the primary client once per API call block; True opens a fresh attempt cycle."""`
- [retry](runs/2027-01-02.json): The provider answered 503 twice and then worked.
- [retries-run-out](runs/2027-01-02.json): The provider answered 503 every time.

<a id="c40"></a>**c40** (code or document, partly seen). Between the tries it waits about 2 seconds or a little more, and then about twice as long. If the provider says how long to wait, Hermes normally does that instead, up to 600 seconds.

- [agent/turn_recovery.py:1499-1503](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/turn_recovery.py?plain=1#L1499-L1503) `wait_time = jittered_backoff(retry_count, base_delay=2.0, max_delay=60.0)`
- [agent/retry_utils.py:451](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/retry_utils.py?plain=1#L451-L451) `RETRY_AFTER_CAP_S = 600.0`
- [retries-run-out](runs/2027-01-02.json): The provider answered 503 every time.

<a id="c41"></a>**c41** (code or document, partly seen). With providers that use OpenAI's chat format, Hermes repeats a request at once, without streaming, after a server error that came before any part of the answer. This does not count as a try. It happens at most once in 60 seconds.

- [agent/chat_completion_helpers.py:3529-3539](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/chat_completion_helpers.py?plain=1#L3529-L3539) `non-streaming probe per 60s window`
- [agent/chat_completion_helpers.py:3557-3558](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/chat_completion_helpers.py?plain=1#L3557-L3558) `return False  # replay handles chat-completions shapes only`
- [retry](runs/2027-01-02.json): The provider answered 503 twice and then worked.
- [retries-run-out](runs/2027-01-02.json): The provider answered 503 every time.

<a id="c42"></a>**c42** (code or document, partly seen). If a backup model is set up, a rate limit switches to it at once. A provider that does not answer or says that it is overloaded switches after the second try that counts. An exception is a pool of keys that may still help.

- [agent/turn_recovery.py:1838-1845](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/turn_recovery.py?plain=1#L1838-L1845) `Rate-limit/billing switches now (the primary won't recover in time); a transport failure gets one retry`
- [agent/turn_recovery.py:1705](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/turn_recovery.py?plain=1#L1705-L1705) `_TRANSPORT_FAILURE_REASONS = frozenset({FailoverReason.timeout, FailoverReason.overloaded})`
- [fallback-429](runs/2027-01-02.json): The first model answers 429 every time and a backup model is set up.
- [fallback-503](runs/2027-01-02.json): The first model answers 503 every time and a backup model is set up.

<a id="c43"></a>**c43** (code or document, partly seen). Other server errors switch to the backup only when the tries are used up. An error that a repeat cannot mend, such as a refused key, goes to the backup without more tries.

- [agent/turn_api_error.py:465-476](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/turn_api_error.py?plain=1#L465-L476) `exhausted — trying fallback...`
- [agent/turn_api_error.py:428-436](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/turn_api_error.py?plain=1#L428-L436) `_label = _NONRETRYABLE_LABELS.get(classified.reason, f"Non-retryable error (HTTP {status_code})")`
- [agent/turn_recovery.py:1872-1873](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/turn_recovery.py?plain=1#L1872-L1873) `# A 401/403 surviving credential refresh means a broken credential or endpoint:`
- [fallback-401](runs/2027-01-02.json): The first model answers 401 every time and a backup model is set up.

<a id="c44"></a>**c44** (code or document, partly seen). An error that a repeat cannot mend, such as a refused key, ends the turn as failed without more tries, if no backup is set up. Before that, Hermes renews a login once or takes the next key, if it has one.

- [agent/turn_api_error.py:443-449](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/turn_api_error.py?plain=1#L443-L449) `nonretryable_client_error_result(`
- [agent/credential_auth_recovery.py:66-67](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/credential_auth_recovery.py?plain=1#L66-L67) `"""Per-provider one-shot credential refresh on a 401`
- [agent/agent_runtime_helpers.py:566-568](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/agent_runtime_helpers.py?plain=1#L566-L568) `Auth: refresh before rotating.`
- [refused-key](runs/2027-01-02.json): The provider refused the key (401).

<a id="c45"></a>**c45** (code or document, partly seen). When tries and backups are used up after a server error, an overload or no answer at all, the turn waits and starts the tries again: 5 times by default, after about 15, 30, 60, 60 and 60 seconds. It does so only if no part of the answer has been shown yet. A rate limit gets no such waits.

- [agent/error_classifier.py:83-84](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/error_classifier.py?plain=1#L83-L84) `TRANSIENT_REASONS = frozenset({FailoverReason.timeout, FailoverReason.overloaded, FailoverReason.server_error})`
- [agent/turn_recovery_autorecover.py:90-96](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/turn_recovery_autorecover.py?plain=1#L90-L96) `if auto_recovery_cycles(agent) <= 0 or classified.reason not in TRANSIENT_REASONS:`
- [hermes_cli/config_defaults.py:116-119](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L116-L119) `"auto_recovery_cycles": 5,`
- [agent/turn_recovery_autorecover.py:3-10](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/turn_recovery_autorecover.py?plain=1#L3-L10) `no answer text has reached the user yet, the`
- [retries-run-out](runs/2027-01-02.json): The provider answered 503 every time.

<a id="c46"></a>**c46** (code or document). For one outage of a provider that still answers with errors, a chat has one hour and these 5 waits in all. This is saved, so neither its next turns nor a restart starts it again. When the provider works again or the person stops the turn, the next outage starts fresh. After giving up, Hermes also starts fresh when one more hour has passed.

- [agent/provider_outage_budget.py:3-12](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/provider_outage_budget.py?plain=1#L3-L12) `so it survives restarts and runs on the wall clock`
- [agent/provider_outage_budget.py:21-26](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/provider_outage_budget.py?plain=1#L21-L26) ``` After ``recovered`` or ``stopped`` the next outage on that chat and route opens a new record; ```
- [hermes_cli/config_defaults.py:119](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L119-L119) `"auto_recovery_cycles": 5,`
- [agent/turn_recovery_autorecover.py:10-13](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/turn_recovery_autorecover.py?plain=1#L10-L13) `one hour from the first cycle and the configured attempts, shared by the chat's later turns and neither reset nor refilled by a gateway restart`

<a id="c47"></a>**c47** (code or document). If Hermes cannot connect to the provider's address at all, as when this machine has lost the network, the turn waits after the usual tries until it can: up to 360 minutes by default for each request. This uses up no tries. If a backup can be reached, Hermes uses it instead of waiting. When the time is up, the long waits still apply.

- [agent/turn_recovery_autorecover.py:28-30](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/turn_recovery_autorecover.py?plain=1#L28-L30) `With a backup provider still pending, the same wait runs BEFORE the switch, but only while no backup's`
- [hermes_cli/config_defaults.py:120](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L120-L120) `"offline_wait_minutes": 360,`
- [agent/turn_recovery_autorecover.py:17-27](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/turn_recovery_autorecover.py?plain=1#L17-L27) `no retry, cycle or durable budget spent`

<a id="c48"></a>**c48** (code or document, partly seen). If the model answers with nothing, Hermes asks again: once if nothing seems to have been written or if the request is very long, and otherwise up to 3 times. After a tool call, or if the model only reasoned, it first asks up to three times more with a hint. Then it tries a backup, if there is one. Then it tells the person that there was no reply.

- [agent/turn_empty_response.py:1-7](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/turn_empty_response.py?plain=1#L1-L7) ``` empty-response retries (budgeted, deterministic-empty short-circuit) → fallback provider → terminal ``(empty)`` sentinel. ```
- [agent/turn_empty_response.py:347](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/turn_empty_response.py?plain=1#L347-L347) `agent._empty_response_retry_hint = _EMPTY_TOOL_RESPONSE_NUDGE`
- [agent/empty_response_guard.py:154-162](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/empty_response_guard.py?plain=1#L154-L162) `Requires >= 2 consecutive attempts with an identical (model, provider, finish_reason) signature.`
- [hermes_cli/config_defaults.py:130-131](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L130-L131) `# Also cuts the budget from 3 retries to 1 for a prompt of 50,000 input tokens or more.`
- [empty-answer](runs/2027-01-02.json): The model answered with nothing, every time, and the provider's count says that it wrote nothing.
- [empty-uncounted](runs/2027-01-02.json): The model answered with nothing, every time, and the provider gives no count.
- [empty-but-counted](runs/2027-01-02.json): The model answered with nothing, every time, although the provider's count says that it wrote something.

<a id="c49"></a>**c49** (code or document, seen). A turn that got no answer in this way still counts as complete.

- [agent/turn_failure_copy.py:143-144](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/turn_failure_copy.py?plain=1#L143-L144) `("empty_response_exhausted", "empty_response", True, False),`
- [empty-answer](runs/2027-01-02.json): The model answered with nothing, every time, and the provider's count says that it wrote nothing.
- [empty-but-counted](runs/2027-01-02.json): The model answered with nothing, every time, although the provider's count says that it wrote something.

<a id="c50"></a>**c50** (code or document). If an answer is cut off, Hermes asks the model to go on. If it is cut a 4th time, the person gets the part so far and the turn ends as unfinished. A tool call that was cut off is asked for again up to 4 times and is never run half written.

- [agent/turn_truncation.py:376](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/turn_truncation.py?plain=1#L376-L376) `if n < 4 and filled is None:`
- [agent/turn_truncation.py:420-424](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/turn_truncation.py?plain=1#L420-L424) `"Response remained truncated after 4 continuation attempts",`
- [agent/turn_truncation.py:460-464](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/turn_truncation.py?plain=1#L460-L464) `re-run the same call (up to 4×) with a boosted max_tokens`

<a id="c51"></a>**c51** (code or document). If the conversation has grown too long for the model, Hermes shortens it and tries again, up to 3 times by default. If that does not help, the turn ends as failed.

- [hermes_cli/config_defaults.py:576-578](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L576-L578) `# max_attempts: retry rounds before a turn gives up with "max compression attempts reached".`
- [agent/turn_overflow.py:183-196](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/turn_overflow.py?plain=1#L183-L196) ``` """Bump ``compression_attempts``; once the cap is exceeded, return the terminal verdict with ```

<a id="c52"></a>**c52** (code or document). An error in Hermes's own handling of an answer is tried again, but the 8th in a turn ends it as failed. If the fault is plainly in its own code for messages, the turn ends at once. By default it is then saved as completed, and not as failed.

- [agent/turn_failure_copy.py:150-151](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/turn_failure_copy.py?plain=1#L150-L151) `# Advisory: a deterministic local bug is not a task failure for the kanban breaker.`
- [agent/turn_loop_errors.py:182-186](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/turn_loop_errors.py?plain=1#L182-L186) ``` keeps # ``failed`` as it was (an incomplete, not failed, turn) ```
- [agent/turn_loop_errors.py:32-34](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/turn_loop_errors.py?plain=1#L32-L34) `_MAX_OUTER_LOOP_ERRORS = 8`
- [agent/turn_loop_errors.py:174-181](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/turn_loop_errors.py?plain=1#L174-L181) `_is_local_processing_error or api_call_count >= agent.max_iterations - 1 or _outer_error_count >= _outer_error_cap`

<a id="c53"></a>**c53** (code or document, seen). A turn that breaks with an error ends its row as failed, and the next input runs.

- [gateway/session_authority.py:1879-1882](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/session_authority.py?plain=1#L1879-L1882) `return 'The admitted turn failed.', 'failed'`
- [turn-breaks](runs/2027-01-02.json): A turn raised an error while another input waited behind it.

<a id="c54"></a>**c54** (code or document). A turn without any sign of progress for 600 seconds is interrupted by a watchdog. A tool that is still running counts as progress.

- [hermes_cli/config_defaults.py:261-267](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L261-L267) `"turn_liveness": {"timeout_s": 600.0, "poll_s": 15.0},`
- [agent/tool_executor.py:594-596](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/tool_executor.py?plain=1#L594-L596) ``` ``stop_event`` is set, so the gateway inactivity watchdog never abandons a turn whose tool runs silently. ```

<a id="c55"></a>**c55** (code or document, partly seen). A turn ends in one of four ways: interrupted, stopped at a limit with a summary, unfinished or complete. An unfinished turn is saved as failed.

- [agent/turn_failure_copy.py:212](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/turn_failure_copy.py?plain=1#L212-L212) `TurnOutcome = Literal["interrupted", "budget_handoff", "unfinished", "complete"]`
- [gateway/session_results.py:71-74](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/session_results.py?plain=1#L71-L74) `"interrupted": "interrupted", "unfinished": "failed"`
- [one-answer](runs/2027-01-02.json): The model answered with words and no tool call.
- [turn-limit](runs/2027-01-02.json): The limit was set to three model calls and the model kept asking for tools.
- [stop](runs/2027-01-02.json): A person stopped the turn while the model was answering.
- [refused-key](runs/2027-01-02.json): The provider refused the key (401).

<a id="c56"></a>**c56** (code or document). Before a turn ends with words, several checks can send it back to work. One that is on by default catches a short answer that ends with certain English words for a next step, such as: let me now.

- [agent/agent_runtime_helpers.py:2715-2721](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/agent_runtime_helpers.py?plain=1#L2715-L2721) `message TAIL announcing a next action`
- [agent/turn_stop_gates.py:3-10](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/turn_stop_gates.py?plain=1#L3-L10) `When the model stops with a text answer, five gates may instead append the answer as an interim row plus a user-role nudge and continue the turn`
- [agent/turn_final_response.py:264-265](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/turn_final_response.py?plain=1#L264-L265) `# Said-continue-but-stopped guard: no tool calls but the short reply TAILS with an`
- [hermes_cli/config_defaults.py:151-155](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L151-L155) `"stall_guards": True,`

<a id="c57"></a>**c57** (code or document). Hermes has a check that asks whether changed code was tested. It is off by default.

- [hermes_cli/config_defaults.py:191-195](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L191-L195) `"verify_on_stop": False,`

<a id="c58"></a>**c58** (code or document). The finished result is saved first. Only then is the turn reported as done and the finished reply sent to a chat app. If the storage fails, Hermes tries to save again after 0.5 and 2 seconds.

- [gateway/session_settlement_recovery.py:260-263](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/session_settlement_recovery.py?plain=1#L260-L263) `_SETTLE_RETRY_DELAYS_S = (0.5, 2.0)`
- [gateway/session_settlement_recovery.py:328](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/session_settlement_recovery.py?plain=1#L328-L328) `External delivery and the waiter still follow the commit`

<a id="c59"></a>**c59** (code or document). If the result can still not be saved, the row becomes unknown. Only when the disk is full does Hermes do otherwise: the desktop app and the terminal show the reply with a warning, and Hermes keeps trying to save it.

- [gateway/session_settlement_recovery.py:260-262](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/session_settlement_recovery.py?plain=1#L260-L262) `Bounded: the attempts after the last one fall back to the unknown fence, # except on a full disk`
- [gateway/session_settlement_recovery.py:324-327](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/session_settlement_recovery.py?plain=1#L324-L327) `The viewers get the reply's terminal frame now, saying it is not saved,`

<a id="c60"></a>**c60** (code or document). Sending a reply to a chat app has a record of its own. A reply that was refused for a reason that may pass, or that a crash left unsent, is sent again, with a visible mark if it may be a duplicate. Hermes gives up after 3 such repeats or 24 hours.

- [gateway/delivery_ledger.py:35-36](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/delivery_ledger.py?plain=1#L35-L36) `MAX_ATTEMPTS = 3 STALE_AFTER_SECONDS = 24 * 60 * 60`
- [gateway/delivery_ledger.py:287-289](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/delivery_ledger.py?plain=1#L287-L289) ``` """Settle a failed send from its result: ``abandoned``, which no sweep or timer sends again, when the ```
- [gateway/delivery_ledger.py:1-11](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/delivery_ledger.py?plain=1#L1-L11) `pending = never started, redeliver plainly; attempting = crashed mid-await, platform MAY have it, redeliver WITH a visible recovered marker`

<a id="c61"></a>**c61** (code or document, partly seen). By default, work that had started is not run again after a crash. The next gateway marks its row as unknown, whatever the turn had already done.

- [persistence/sqlite/authority/_admission_store.py:575-576](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/persistence/sqlite/authority/_admission_store.py?plain=1#L575-L576) `"""Never replay started work. Spare only the declared surviving worker for the same turn."""`
- [persistence/sqlite/authority/_admission_store.py:589-590](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/persistence/sqlite/authority/_admission_store.py?plain=1#L589-L590) `marked = conn.execute("UPDATE session_admissions SET status='unknown' WHERE status!='terminal' "`
- [killed](runs/2027-01-02.json): The process was killed in the middle of a turn whose tool had already run, and a new one took over; the inputs had no mark of a chat app, so Hermes treated them like those of a client or the API.

<a id="c62"></a>**c62** (code or document, partly seen). Inputs that were still waiting survive a crash or a restart. The next gateway runs them in order by itself, unless a lost turn or a Stop holds them back. Those of a chat app wait until that app is connected again.

- [gateway/session_local_startup.py:75-78](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/session_local_startup.py?plain=1#L75-L78) `authority._schedule(SessionRef(authority.profile_id, sid))`
- [gateway/session_authority.py:1042-1051](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/session_authority.py?plain=1#L1042-L1051) `# A chat message lost across the restart settles now and its chat is told, so the queued # messages run`
- [killed](runs/2027-01-02.json): The process was killed in the middle of a turn whose tool had already run, and a new one took over; the inputs had no mark of a chat app, so Hermes treated them like those of a client or the API.
- [discarded](runs/2027-01-02.json): A person then let go of the lost turn.

<a id="c63"></a>**c63** (code or document, partly seen). In the desktop app, in the terminal and over the API, an unknown row stops the conversation. What waits behind it does not run until a person lets go of the lost turn or closes the conversation. After a crash that turn then ends as interrupted, and the next one runs. That a lost connection closes the conversation does not count.

- [gateway/session_viewer_close.py:440-441](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/session_viewer_close.py?plain=1#L440-L441) `return False  # nobody closed it: the turn waits for its user's own Discard`
- [apps/docs/content/en/developer-guide/gateway-internals.md:82-91](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/apps/docs/content/en/developer-guide/gateway-internals.md?plain=1#L82-L91) `so it neither replays the input nor lets the queued turns behind it run.`
- [gateway/session_unattended_unknown.py:15](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/session_unattended_unknown.py?plain=1#L15-L15) `Desktop, TUI and API turns keep the pause, where Retry / Discard live beside the lost turn.`
- [gateway/session_viewer_close.py:429-433](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/session_viewer_close.py?plain=1#L429-L433) `so the owner resolves it as Discard does (interrupted, never replayed,`
- [killed](runs/2027-01-02.json): The process was killed in the middle of a turn whose tool had already run, and a new one took over; the inputs had no mark of a chat app, so Hermes treated them like those of a client or the API.
- [discarded](runs/2027-01-02.json): A person then let go of the lost turn.

<a id="c64"></a>**c64** (code or document, partly seen). To let go of a lost turn, a person presses Discard beside it in the desktop app, or sends /discard with its id in the terminal. Over the API there is a request for it. The message is not run again.

- [apps/docs/content/en/user-guide/desktop.md:344](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/apps/docs/content/en/user-guide/desktop.md?plain=1#L344-L344) `the queue shows it as **Turn lost during restart** with a single **Discard** button, and the turns queued behind it wait until you discard it.`
- [apps/docs/content/en/user-guide/desktop.md:344](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/apps/docs/content/en/user-guide/desktop.md?plain=1#L344-L344) `` The gateway CLI has the same control as `/discard <admission_id>`. ``
- [gateway/platforms/api_server_runs.py:1677](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/platforms/api_server_runs.py?plain=1#L1677-L1677) `POST /v1/runs/{run_id}/resolve-unknown — acknowledge one lost owner epoch.`
- [discarded](runs/2027-01-02.json): A person then let go of the lost turn.

<a id="c65"></a>**c65** (code or document). If a row is unknown because the result could not be saved, and the same gateway still runs, letting go of the turn saves the finished result, and the turn ends as it really did.

- [gateway/session_authority.py:1273-1276](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/session_authority.py?plain=1#L1273-L1276) `commits that result instead of discarding it: the answer was produced, only its receipt was lost.`

<a id="c66"></a>**c66** (code or document). The lost turn of a chat message or of an automation does not stop the conversation. It ends as interrupted by itself, and the next input runs. For a chat message, the chat is told that it may have partly run.

- [gateway/session_unattended_unknown.py:4-16](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/session_unattended_unknown.py?plain=1#L4-L16) `settles the same way, and that chat is told in place that the turn was stopped and not re-run.`
- [agent/turn_failure_copy.py:75-79](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/turn_failure_copy.py?plain=1#L75-L79) `An earlier request in this chat was interrupted before Hermes finished it. It will not be run`

<a id="c67"></a>**c67** (code or document). An older way of recovery can continue a broken chat turn after a restart. It leaves alone every conversation that has any row, finished or not.

- [gateway/run_restored_delivery.py:95-98](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/run_restored_delivery.py?plain=1#L95-L98) `# Canonical admissions own restart decisions, including unknown pauses: legacy synthetic resume must # not race their restored FIFO.`
- [gateway/session_authorities.py:277-278](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/session_authorities.py?plain=1#L277-L278) `return authority_persistence(authority).admissions.has_pending(`
- [persistence/sqlite/authority/_admission_owner.py:353-355](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/persistence/sqlite/authority/_admission_owner.py?plain=1#L353-L355) ``` """Whether a row targets one of ``session_ids`` (any target when empty) with a status in ``statuses`` (any when ``None``). ```
- [apps/docs/content/en/developer-guide/gateway-session-lifecycle.md:348-352](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/apps/docs/content/en/developer-guide/gateway-session-lifecycle.md?plain=1#L348-L352) `synthesize MessageEvent and`

<a id="c68"></a>**c68** (code or document). A restart that was asked for waits until no work is running. A forced restart interrupts all work at once. On a stop signal from the system, scheduled jobs, API runs and helpers in the background get up to 30 seconds, and then what is left is interrupted. Chat turns get no time of their own by default, so they end at once if none of these is at work.

- [gateway/run_shutdown.py:790-793](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/run_shutdown.py?plain=1#L790-L793) `so it rides the cron floor like cron/api, not the interactive deadline.`
- [hermes_cli/config_defaults.py:100-106](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L100-L106) `` In-band restart (/restart, SIGUSR1, `hermes update`) is "restart when idle" ``
- [gateway/restart_when_idle.py:360-364](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/restart_when_idle.py?plain=1#L360-L364) ``` """A forced restart does not drain: ``stop()`` interrupts turns, delegations and processes.""" ```
- [hermes_cli/config_defaults.py:89-93](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L89-L93) `"restart_drain_timeout": 0,`
- [hermes_cli/config_defaults.py:94-99](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L94-L99) `"cron_drain_timeout": 30,`

<a id="c69"></a>**c69** (code or document). A turn that a restart interrupted is not run again by itself. In the desktop app and the terminal the person is asked to send the message again. A chat app says to send any message. If that comes within an hour, Hermes also tells the model about the broken task, so that it can go on with it if the person wants that.

- [gateway/run_turn_runner.py:1251](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/run_turn_runner.py?plain=1#L1251-L1251) `if resume_pending and (interruption_is_fresh or mark_is_fresh):`
- [hermes_cli/config_defaults.py:229](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L229-L229) `"gateway_auto_continue_freshness": 3600`
- [locales/en.yaml:1012](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/locales/en.yaml?plain=1#L1012-L1012) `Send any message after the restart and I'll try to resume where you left off.`
- [gateway/run.py:1045-1049](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/run.py?plain=1#L1045-L1049) `The user's NEW message below comes first. If it asks to continue, or steers or corrects the`
- [gateway/session_settlement_recovery.py:177-178](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/session_settlement_recovery.py?plain=1#L177-L178) `RESTART_INTERRUPT_NOTICE = ('Gateway restarting: this turn was interrupted and will not be run again. '`

<a id="c70"></a>**c70** (code or document). If two processes want to run turns in one conversation, one waits for the other, for up to 1800 seconds. After that its turn ends as failed and the message is not processed. A Stop ends the wait too. If the other process has died, its claim is taken over at once, or after 300 seconds where that cannot be seen.

- [agent/turn_facade_lease.py:3-4](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/turn_facade_lease.py?plain=1#L3-L4) `One process at a time may load -> run -> flush a session shared through state.db`
- [agent/turn_facade_lease.py:30-31](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/turn_facade_lease.py?plain=1#L30-L31) `LEASE_TTL_SECONDS = 300.0 LEASE_WAIT_SECONDS = 1800.0`
- [agent/turn_facade_lease.py:633](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/turn_facade_lease.py?plain=1#L633-L633) `Stopped waiting for another Hermes process`
- [agent/turn_facade_lease.py:655-658](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/turn_facade_lease.py?plain=1#L655-L658) `"⏳ Another Hermes process kept this session busy too long. Your message was not "`
- [persistence/sqlite/authority/coordination.py:324-329](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/persistence/sqlite/authority/coordination.py?plain=1#L324-L329) `lambda h, e: float(e) <= now or holder_process_is_dead(h), )[0] with translated(): return bool(store._execute_write(_do, patience_s=patience_s))`

<a id="c71"></a>**c71** (code or document, partly seen). The model can hand jobs to helpers, which are agents with a conversation of their own. In the desktop app, in the terminal and in chats such as Telegram, the turn does not wait for them by default. Their results come back later as a new message.

- [run_agent.py:1446-1449](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/run_agent.py?plain=1#L1446-L1449) `# Top-level MODEL delegations run in the background (handle returned, results re-enter as messages),`
- [agent/subagents/background.py:3-7](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/subagents/background.py?plain=1#L3-L7) `while idle, so results surface as a NEW turn (never mid-turn)`
- [helpers-behind](runs/2027-01-02.json): The model handed three jobs to helpers, and the second one's model call was refused.

<a id="c72"></a>**c72** (code or document). The turn does wait for its helpers in some chats, such as Signal, where Hermes sends no messages between its steps, and in scheduled jobs.

- [gateway/display_config.py:48-51](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/gateway/display_config.py?plain=1#L48-L51) `"interim_assistant_messages": False, "long_running_notifications": False, "busy_ack_detail": False,`
- [agent/subagents/config.py:132-137](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/subagents/config.py?plain=1#L132-L137) ``` ``auto`` (default) joins on a human chat whose interim assistant messages are off ```
- [plugins/platforms/signal/register.py:74](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/plugins/platforms/signal/register.py?plain=1#L74-L74) `display_tier="low",`
- [agent/subagents/batch.py:329-332](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/subagents/batch.py?plain=1#L329-L332) `"receive a detached subagent result after the turn ends (a "`

<a id="c73"></a>**c73** (code or document, partly seen). In a run that answers one question and ends, the turn waits for its helpers. It may have 2 of them in all.

- [hermes_cli/config_defaults.py:1291-1293](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L1291-L1293) `"oneshot_max_children": 2,`
- [agent/subagents/batch.py:365-370](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/subagents/batch.py?plain=1#L365-L370) `# Finite consumers need the result in this tool round.`
- [helpers-joined](runs/2027-01-02.json): Two such jobs, in a run that answers one question and ends.

<a id="c74"></a>**c74** (code or document, partly seen). One call can start up to 10 helpers, and a call that asks for more is refused. Up to 10 such calls can be at work in the background, counted over all conversations. A further call runs inside the turn, which then waits.

- [hermes_cli/config_defaults.py:1282-1283](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L1282-L1283) `# Max parallel children per batch AND concurrent background units (async beyond it runs sync). Floor 1.`
- [tools/delegate_tool_tasks.py:103-108](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/tools/delegate_tool_tasks.py?plain=1#L103-L108) `if len(tasks) > max_children:`
- [agent/subagents/background.py:1183-1186](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/subagents/background.py?plain=1#L1183-L1186) `if record["slot_key"] not in active_slots and len(active_slots) >= max_async_children:`
- [helpers-too-many](runs/2027-01-02.json): The model handed eleven jobs to helpers in one call.
- [helpers-full](runs/2027-01-02.json): The model made ten such calls, and then one more while they were at work.

<a id="c75"></a>**c75** (code or document, partly seen). If one answer of the model makes more than 10 such calls, Hermes drops the rest before the answer is saved. The model is not told. Only the log says so.

- [run_agent.py:1285-1302](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/run_agent.py?plain=1#L1285-L1302) `"""Cap delegate_task calls in one turn at max_concurrent_children (non-delegate calls all kept);`
- [hermes_cli/config_defaults.py:1283](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L1283-L1283) `"max_concurrent_children": 10,`
- [helpers-dropped](runs/2027-01-02.json): The model made eleven such calls in one answer, with one job each.

<a id="c76"></a>**c76** (code or document, seen). A helper that fails does not fail the others or the turn that started it. Its error comes back beside their results, and for helpers in the background also at once.

- [agent/subagents/batch.py:198-201](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/subagents/batch.py?plain=1#L198-L201) `return _fabricated_entry(idx, "error", str(exc), _child_by_index.get(idx))`
- [agent/subagents/batch.py:215-217](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/subagents/batch.py?plain=1#L215-L217) `# Detached unit, a sibling is still running: tell the parent NOW, not when the last one finishes.`
- [helpers-behind](runs/2027-01-02.json): The model handed three jobs to helpers, and the second one's model call was refused.
- [helpers-joined](runs/2027-01-02.json): Two such jobs, in a run that answers one question and ends.

<a id="c77"></a>**c77** (code or document). A helper that makes no progress for 450 seconds, or for 1200 seconds inside a tool, is told to stop. Waiting for the model or for a running tool counts as progress. If it does not stop within 2 more seconds, Hermes gives up on it and reports that it took too long.

- [agent/tool_executor.py:919-920](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/tool_executor.py?plain=1#L919-L920) `agent._touch_activity(f"sequential tool running ({elapsed}s): {function_name}")`
- [agent/subagents/child_run.py:38-43](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/subagents/child_run.py?plain=1#L38-L43) `_HEARTBEAT_STALE_CYCLES_IDLE = 15  # 450s idle between turns → stale`
- [agent/subagents/child_run.py:47](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/subagents/child_run.py?plain=1#L47-L47) `_STALE_RESULT_GRACE_SECONDS = 2.0`
- [agent/subagents/child_run.py:1264-1269](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/subagents/child_run.py?plain=1#L1264-L1269) `if not grace_done.wait(timeout=grace) or not future.done():`

<a id="c78"></a>**c78** (code or document). If the gateway dies while helpers run in the background, the next one reports them to the conversation as having an unknown outcome, with the results that had been saved.

- [agent/subagents/background.py:347-352](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/agent/subagents/background.py?plain=1#L347-L352) `error = "Delegation owner exited before recording a terminal result; outcome unknown."`

<a id="c79"></a>**c79** (code or document). A helper that was cut off is by default not started again. The model can have it go on.

- [hermes_cli/config_defaults.py:1300-1302](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L1300-L1302) `"auto_resume": False`
- [apps/docs/content/en/user-guide/features/delegation.md:598](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/apps/docs/content/en/user-guide/features/delegation.md?plain=1#L598-L598) `` so `continue` works after a gateway restart, a hard kill or a PC crash ``

<a id="c80"></a>**c80** (code or document). By default a helper cannot start helpers.

- [hermes_cli/config_defaults.py:1289](https://github.com/NousResearch/hermes-agent/blob/2973acab88a1580343b65a9811748f0c3e14840f/hermes_cli/config_defaults.py?plain=1#L1289-L1289) `"max_spawn_depth": 1,  # 1 = flat`
