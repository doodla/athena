# How firstmate handles long-running sessions

[firstmate](https://github.com/kunchenguid/firstmate) is a tool in which one AI agent directs several others that write code. The person it works for is the *captain*. The *main agent* talks to the captain, and each *worker* does one task in its own copy of a project. A *secondmate* is a second, lasting firstmate with its own records. This kind of work goes on for days, so the main agent's session will end, crash, fill up or fall out of date while tasks are still open. This study explains what firstmate does about that.

It describes one version of firstmate, commit [`6407052`](https://github.com/kunchenguid/firstmate/tree/6407052f4c521e39401ce2305dfa45d201249827). It comes from reading the source, and for 59 of its 102 claims also from [running it](#what-the-runs-showed). Each statement links to a numbered claim at the end, with the exact lines behind it. A claim marked *instruction* is something the agent is told to do and no code enforces. Terms are explained under [Words used here](#words-used-here). The companion studies follow [a single task](../firstmate-work-handling/), [the agreements between agents and tools](../firstmate-protocols/), [its use of models](../firstmate-model-use/), [how it checks its own work](../firstmate-verification/), [trust and security](../firstmate-trust-and-security/), [what a person can see of it, and how its prompts are tested](../firstmate-observability-and-testing/) and [its prompts](../firstmate-prompts/).

## The short answer

Firstmate does not try to keep a session alive. It makes losing one cheap.

- **State** is in files, so a new session starts from those and not from the old conversation [[c1]](#c1) [[c3]](#c3).
- **Resuming** means running one script that prints what the agent needs to start [[c11]](#c11).
- **Crashes** lose little, because events wait in a queue on disk until they have been handled [[c29]](#c29).
- **Working unattended** is a recorded state with limits, and something other than the main conversation does the routine work [[c51]](#c51) [[c57]](#c57).
- **Updates** happen on request. Secondmates are restarted and the main agent is not [[c76]](#c76) [[c80]](#c80) [[c82]](#c82).
- **Drift** is found by comparing records, and most of what is found is reported and not silently fixed [[c85]](#c85) [[c88]](#c88).
- **Context rot**, where a long conversation fills with stale or irrelevant text, is kept down by sending routine events to a helper, where one runs [[c58]](#c58). Cleaning the main conversation is mostly left to the captain [[c95]](#c95).

The clearest gap is that nothing restarts a dead main session, and nothing limits a long one. See [Weak points](#weak-points).

## What the runs showed

On 1 January 2027 firstmate ran in throwaway homes, with real Claude Code sessions (2.1.358) and its own hooks and scripts. The model was replaced by a program that answers by fixed rules. So the runs show what code does, and not what a model would decide. The [first record](runs/2027-01-01.json) holds 61 observations of the main session, in homes without tmux. The [second](runs/2027-01-01-with-tmux.json) holds 29 of workers, secondmates and the daemon, which ran in the windows of a real tmux. Each observation has its time and evidence.

| Event | What happened |
| --- | --- |
| Crash | The waiting event and the task record were still on disk [[c29]](#c29). In the ten seconds watched, nothing opened a new session. |
| Restart | A new session took the dead one's lock, and its report held the waiting event and the task [[c7]](#c7) [[c11]](#c11). |
| Compaction | The hook printed the lighter report, with the waiting event in it [[c21]](#c21) [[c23]](#c23). |
| Absence | A question for the captain went to a separate Claude process, and the main conversation was not woken [[c57]](#c57). A session opened during the absence was told of it [[c74]](#c74). |
| Update | The main copy moved forward and the same main session went on [[c77]](#c77) [[c82]](#c82). A main copy in any of five unsafe conditions was left alone. A secondmate was restarted after it had answered that its open work was written down, and was left running when it did not answer [[c81]](#c81). |
| A worker dies | No code started it again in the 90 seconds watched, and the main agent was told of it [[c44]](#c44). The relaunch command put a new agent in the same window and working copy, with the brief and the note [[c46]](#c46). |
| A secondmate dies | The watcher started it again within about a minute, three times. After the fourth death it gave up. The next session start started it all the same [[c41]](#c41) [[c43]](#c43). |
| Absence with the daemon | It handled a progress line by itself, and sent a question and a blocker to the main agent in one message [[c66]](#c66). With a half-typed line in the way it kept the question for 300 seconds and then left a marker [[c68]](#c68). |

**Six things were not as the source had suggested:**

- **The report does not arrive whole.** Claude Code sent the agent the first 2 KB of about 13.5 KB, and the name of a file with the rest. Waiting events were in that part and live tasks were not [[c15]](#c15). An instruction tells the agent to read the file ([AGENTS.md:76](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L76-L76)).
- **A hard kill leaves the watcher running**, with no session to wake. It queues the next event and then ends [[c36]](#c36).
- **A watcher that cannot start wakes the agent again and again.** The warning that should come after three failures had not come after more than ten [[c39]](#c39).
- **A changed AGENTS.md does reach a running agent.** Claude Code itself sends the changed lines with the next message [[c79]](#c79).
- **A secondmate in a separate clone is not moved at start-up** if that clone lacks the new version [[c83]](#c83).
- **The daemon does not slow down when its watcher keeps crashing.** The long pause needs more crashes in a minute than the default settings allow [[c67]](#c67).

To run it again, which takes about ten minutes and makes no paid request: `cargo build -p lab`, then `target/debug/lab run <firstmate source> <record file>`. It needs Linux, `claude`, `git`, `jq`, `node`, `script` and `tmux`. Names of scenes after the record file run only those; the second record holds the scenes from `worker` to `heartbeat`.

## State

Each kind of record has its own directory, and git ignores them all, so an update cannot overwrite them [[c2]](#c2).

A worker's status file is a list of events and not its current state. A worker that quietly resumes writes nothing, so the last line can be out of date. A separate script works out the real state by fixed rules, without an AI [[c4]](#c4).

One session owns a home at a time. Its process id is written in a lock file [[c6]](#c6). A second session is refused while that process lives, and takes over if it is dead [[c7]](#c7). The general lock, which the watcher uses, follows the same idea [[c10]](#c10). A refused session still gets the start-up report, and every step that changes something is skipped [[c8]](#c8). From then on only an instruction tells the agent to change nothing [[c9]](#c9). Each secondmate has its own home and its own lock [[c5]](#c5).

## Starting and resuming

One script prints one report in nine stages [[c11]](#c11) [[c12]](#c12). Four details show experience with failure:

- **The lock comes first.** In an older order, a second session could change things before it learned that it should not [[c13]](#c13).
- **The report has a time limit.** If it runs out, a banner names the stages that are missing [[c14]](#c14).
- **Live tasks come before memory.** AI tools cut long output from the end, and that once cut a report just before the list of live tasks. In the runs Claude Code cut it earlier still, so this order did not help [[c15]](#c15).
- **Nothing waits for the network.** Those checks run on the side, and an unfinished check is never shown as passed [[c16]](#c16) [[c17]](#c17).

The report is kept short [[c18]](#c18), gives a quick check of each worker's terminal [[c19]](#c19), and tells the agent not to read the same files again [[c20]](#c20).

What happens next depends on how the session opened [[c21]](#c21):

| The session was | What the agent gets |
| --- | --- |
| started new | the full report, or a request to run it |
| cleared or compacted, where a hook runs the script | a lighter re-print, or the full report if the first start never finished [[c22]](#c22) |
| resumed, reloaded or forked | at most a short instruction, because its context came back. Cursor and omp differ: see the claim. |

The lighter re-print skips repairs that were already done, but it checks the lock again and still delivers waiting wakes [[c23]](#c23).

None of this reaches every AI tool equally. On most of them a hook runs the script. On Grok and OpenCode the agent is only asked to. Codex's interactive screen has neither [[c24]](#c24), so it gets no new report after a compaction either. Nor does a session on Cursor, Grok or OpenCode [[c25]](#c25) [[c26]](#c26).

## Surviving a crash

**Events.** A background script, the *watcher*, notices changes in the workers. An event that needs attention becomes a *wake*: a row in a queue on disk [[c27]](#c27). For a status change, the watcher writes the row before it marks the change as seen [[c28]](#c28), and the row stays until the agent acknowledges it, or the task is cleaned up [[c29]](#c29). So a crash in between repeats the work and does not lose it.

**The watcher.** It exits after each wake [[c30]](#c30), so something must start it again. On five AI tools a hook or an extension does that; on Codex and Grok the model does it, following written steps [[c31]](#c31). On Claude it is a hook at the end of each turn [[c34]](#c34), which tries twice by default before it reports failure [[c35]](#c35). A watcher that is alive but stuck is found by the age of a file it should keep touching, and replaced [[c32]](#c32) [[c33]](#c33). As a last check, a second hook objects when a turn is about to end while nothing is watching; on Claude, Codex, omp and current Grok it can hold the turn open [[c38]](#c38). Codex and Grok do this once per turn. Claude goes on until the watcher runs, or until its start is recorded as having failed. With a broken watcher, in a run, it did not stop even then [[c39]](#c39).

**Secondmates.** Code starts a dead secondmate again [[c41]](#c41), but only on proof that it is dead [[c42]](#c42), and the watcher tries only a few times an hour [[c43]](#c43).

**Workers.** The main agent recovers these itself, by following written instructions [[c44]](#c44) [[c49]](#c49). A new worker gets the same working copy, the brief and a progress note [[c46]](#c46). Firstmate does not resume the old conversation, except for Pi on Herdr [[c45]](#c45). If the new worker does not launch, the earlier record is kept [[c47]](#c47). If the worker's terminal itself has vanished, this works on Herdr and is refused on tmux [[c48]](#c48).

**The backlog.** At start-up, the script finishes the closing of a task that a crash interrupted, and marks a queued task as in progress if it already has a worker [[c50]](#c50).

**The main session.** If it dies, the next session can carry on from the files. The study found nothing that starts that next session for the top-level firstmate.

## Working unattended

The captain types `/afk`, with any parting words. That writes a file, and the file is what says that the captain is away [[c51]](#c51). So a session that restarts in the night still knows [[c74]](#c74).

The words are stored exactly as written, and no script tries to interpret them [[c52]](#c52). The limits around them are separate. Scripts cap the number of workers [[c56]](#c56) and refuse to merge a change whose checks fail [[c55]](#c55). Instructions say that destructive or irreversible actions are never approved in advance [[c53]](#c53). Whatever needs the captain, and is not answered by their words, waits for their return [[c54]](#c54).

One of three helpers does the routine work while the captain is away [[c57]](#c57):

| Part | Where | What it is |
| --- | --- | --- |
| Branch | Pi | a second conversation in the same program |
| Supervision host | Claude by default, five others by choice [[c60]](#c60) | a separate Claude process for each wake, with two tools and a time limit [[c61]](#c61) |
| Daemon | elsewhere | a shell script that handles routine events without an AI and sends on whatever it is unsure about [[c66]](#c66) |

The first two are not only for absences. On Pi, and on Claude and Cursor with the host on, they also take routine wakes while the captain is present [[c58]](#c58). So that the main agent and its helper do not change the same task at once, a small file says which one has it [[c59]](#c59).

The host does not take its AI's word for success. The process must end cleanly, file a report and acknowledge every row [[c62]](#c62). Otherwise the wake goes to the main conversation [[c63]](#c63). After two engine errors in a row, the host pauses [[c64]](#c64). It also ends its own wait before Claude's time limit for hooks, because Claude would otherwise drop the message that wakes the agent [[c65]](#c65). The daemon restarts a crashed watcher. It is meant to slow down if the crashes continue, but with the default settings it never does [[c67]](#c67). If it cannot deliver its messages, it leaves a marker file and, where an alert is available, raises one [[c68]](#c68). A timer scans the status logs in case an event was wrongly ignored [[c69]](#c69).

The captain's first ordinary message ends the absence [[c70]](#c70). They get an account built from records on disk [[c71]](#c71), and the agent is told to settle open blockers before new requests [[c72]](#c72). A crash during the return leaves the catch-up still to be done [[c73]](#c73). *Quiet mode* is for a captain who stays; it starts the daemon only where no helper already keeps routine events away [[c75]](#c75).

## Updating itself

Firstmate updates when the captain asks [[c76]](#c76). The main copy only moves forward along the official history, and a copy with local changes is skipped and reported [[c77]](#c77). A secondmate's copy that has gone its own way is moved only if its changes are already in the official version [[c78]](#c78).

By firstmate's own account, new files do not change the instructions an agent has already loaded, though in the runs Claude Code did pass on changed lines of AGENTS.md [[c79]](#c79). So every secondmate that is now on the new version is listed for a restart, even if it already had it, or for a message to re-read where a restart cannot be proved [[c80]](#c80). First it is asked to write down the open work that only its conversation holds. No answer means no restart [[c81]](#c81).

The main agent is treated differently: it is told to read its instructions again [[c82]](#c82).

Between updates, each full session start that holds the lock moves secondmates to the version the main copy is on, where that is safe and their clone already holds it [[c83]](#c83). An optional check reports new versions of other tools and installs nothing [[c84]](#c84).

## Drift

Drift is two things that should agree and no longer do. Firstmate looks for it in several places:

| What can drift | What firstmate does |
| --- | --- |
| A status log and the worker's real state | works out the real state separately [[c4]](#c4) |
| The status log and the backlog, about a question to the captain | prints a notice and leaves the decision to the agent [[c85]](#c85) |
| The backlog and the workers that exist | repairs the backlog at start-up [[c50]](#c50) |
| A secondmate's version and the main one | moves it forward at start-up [[c83]](#c83) |
| A project copy and its remote | moves it forward if that is safe, otherwise reports it as stuck [[c88]](#c88) |
| The main copy left on a work branch | warns [[c89]](#c89) |
| The instructions in memory and those on disk | on Pi, prints the current file after a compaction if it has changed or cannot be compared [[c86]](#c86); on Claude, relies on the tool reading it afresh [[c87]](#c87) |
| Notes that go out of date | tells the agent not to write such notes [[c90]](#c90) |

## Context rot

Firstmate has three defences.

**Keep noise out.** The watcher ignores a worker's routine events when it has evidence that the worker is still working, or, after a first notice, that it is only waiting [[c91]](#c91). On Pi, and on Claude and Cursor with the host on, a helper takes most of the remaining routine wakes even while the captain is present [[c58]](#c58).

**Start helpers afresh.** The host changes conversation after 20 turns by default, and after any failure [[c93]](#c93). On Pi, the branch gets a new conversation with each main session, so that an old rule cannot outweigh today's [[c92]](#c92).

**Let memory age.** Three memory files are printed at every full start and share a measured budget [[c100]](#c100). The `/stow` clean-up asks the agent to write down what only the conversation holds and to trim those files [[c95]](#c95). Entries that nobody has confirmed for a set time must be confirmed again or archived, and the captain's preferences never age [[c96]](#c96) [[c99]](#c99). To confirm an entry, the agent must name evidence from the current session [[c97]](#c97). If the files are still too big, the captain must decide [[c101]](#c101). All of this is instruction, apart from the measuring. It happens only when `/stow` is run [[c98]](#c98), and the daily reminder is optional [[c102]](#c102).

For workers, firstmate relies on the AI tool's own compaction [[c94]](#c94).

## Why it is built this way

*Stated* means that the authors give the reason. *Evidenced* means that the source shows it without saying so. *Inferred* means that it is this study's reading.

**State lives in files, not in the conversation.** Firstmate restarts from files and a live list of terminals. It does not rely on getting the old conversation back.

- Instead of: Resume the AI tool's own saved session (for workers, the cited document says that this does not work the same way on every tool).
- Cost: Any new session, on any supported AI tool, can take over. What the agent never wrote down is lost.
- Cost of changing it: High (inferred): the start-up report, recovery and relaunch all depend on it.
- Reason: *stated*. "A restart must be a non-event because durable state and live backend inventory, not conversation memory, are authoritative." ([AGENTS.md:127](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md#L127-L127)) [[c1]](#c1) [[c45]](#c45) [[c95]](#c95)

**Take the lock before anything else.** The start-up script takes the session lock before it runs any step that changes shared state.

- Instead of: Run the start-up steps first and take the lock afterwards, which is the older order.
- Cost: A session that is refused skips the repairs, so a read-only report was added to keep it informed.
- Cost of changing it: Low (inferred): it is the order of two steps in one script.
- Reason: *stated*. "Two sessions racing those sweeps is exactly the hazard the lock exists to prevent" ([bin/fm-session-start.sh:121](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-session-start.sh#L121-L122)) [[c13]](#c13) [[c8]](#c8)

**Run the report from a hook instead of asking.** Where the AI tool allows it, a hook runs the start-up report. The agent is not asked to run it.

- Instead of: Print an instruction and let the agent run the script, which is still what happens on Grok and OpenCode.
- Cost: The agent cannot put it off, but opening a session now waits for the script, so the script needs a time limit.
- Cost of changing it: Moderate (inferred): each AI tool has its own hook.
- Reason: *stated*. "The run tier exists because the nudge can only ask." ([docs/sessionstart-nudge.md:50](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/sessionstart-nudge.md#L50-L52)) [[c24]](#c24) [[c14]](#c14)

**Print live tasks before memory.** The report prints live tasks before the memory files.

- Instead of: Print memory first. The comment says fleet state "now" runs before context, so the order used to be different.
- Cost: If the report is cut short, memory is lost first. It can be read again with one command.
- Cost of changing it: Low (inferred): it is the order of sections in one script.
- Reason: *stated*. "What a truncated tail drops must therefore be the CHEAPEST thing to lose." ([bin/fm-session-start.sh:99](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-session-start.sh#L99-L100)) [[c15]](#c15) [[c18]](#c18)

**Code starts the watcher again, not the model.** On five AI tools, hooks and extensions start the watcher again after each wake, so the model does not have to remember it. On Codex and Grok the model still does it.

- Instead of: Tell the model to start it after every wake, which earlier versions did.
- Cost: Supervision does not depend on the model's memory, but each AI tool needs its own hook or extension, and each has its own failure cases.
- Cost of changing it: High (inferred): each of the five has its own code for this.
- Reason: *stated*. "Must-work continuity now lives above that process boundary instead of depending on the model remembering a re-arm step." ([docs/watcher-continuity.md:7](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/watcher-continuity.md#L7-L7)) [[c30]](#c30) [[c31]](#c31) [[c38]](#c38)

**Restart a secondmate only on proof.** A secondmate is restarted by code only when a check proves that its agent is not running.

- Instead of: Restart it when it seems to have gone.
- Cost: Two agents never share one home because of a bad reading. A secondmate that cannot be read stays down until someone looks.
- Cost of changing it: Low (inferred): one list of accepted states.
- Reason: *stated*. "relaunching on inconclusive evidence could create a second endpoint beside a live one" ([bin/fm-secondmate-liveness-lib.sh:25](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-secondmate-liveness-lib.sh#L25-L26)) [[c42]](#c42) [[c43]](#c43)

**No script reads the captain's parting words.** The captain's parting words are stored as written, and only the supervising agent interprets them.

- Instead of: Parse the words into clauses and a list of permitted merges. An older record format had these, and the script still accepts it.
- Cost: The captain can say anything. What they meant rests on one model's judgment, inside limits that scripts enforce only in part.
- Cost of changing it: Moderate (inferred): the older format was already retired once.
- Reason: *stated*. "NO PARSER, TOKENIZER, CLASSIFIER, OR GRAMMAR READS THE WORDS HERE, BY THE CAPTAIN'S MANDATE" ([bin/fm-afk-contract.sh:37](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-afk-contract.sh#L37-L39)) [[c52]](#c52) [[c53]](#c53) [[c56]](#c56) [[c55]](#c55)

**Restart after an update, but save first.** After an update a secondmate is restarted, and only once it has confirmed that its open work is written down.

- Instead of: Ask it to re-read its instructions, which is still done when a restart cannot be proved.
- Cost: The new agent certainly runs the new instructions. The price is the old conversation, and a secondmate that does not answer keeps running with the old ones.
- Cost of changing it: Moderate (inferred): the update skill and two scripts depend on it.
- Reason: *stated*. "The cost of that guarantee is the conversation, which is why this command runs in two phases" ([bin/fm-secondmate-restart.sh:19](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-secondmate-restart.sh#L19-L20)) [[c79]](#c79) [[c80]](#c80) [[c81]](#c81)

**Start the helper conversation afresh.** The conversation that handles routine wakes on Pi starts anew with each main session.

- Instead of: Keep one conversation going for weeks.
- Cost: Old rules in it cannot outlive the main session. Nothing is carried over except what was written to the outcome records. A main session that stays open for weeks still has a branch conversation of the same age.
- Cost of changing it: Low (inferred): it is a choice made when the session starts.
- Reason: *stated*. "rather than from weeks of accumulated thread, where a superseded rule could still outweigh today's" ([docs/pi-supervision-branch.md:155](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/pi-supervision-branch.md#L155-L155)) [[c92]](#c92) [[c93]](#c93)

**The main agent re-reads instead of restarting.** After an update the main agent reads AGENTS.md again and is not restarted.

- Instead of: Restart it too, as is done for secondmates.
- Cost: The captain's conversation is kept. The main agent may hold two versions of its instructions, and its launch settings stay old.
- Cost of changing it: Moderate (inferred): something outside the main session would have to restart it.
- Reason: *inferred*. [[c82]](#c82) [[c79]](#c79)

## Weak points

Each has the strongest defence the study could find.

1. **Nothing limits the main conversation** (severity major, impact high, effort to fix moderate). The supervision host changes its conversation after 20 turns [[c93]](#c93), but the study found nothing that measures the main conversation or starts a new one. The same is true of secondmates, whose conversations last until an update or a relaunch, and of Pi's branch, which lasts as long as the main session [[c92]](#c92).
   *Defence:* Routine events are kept out of it [[c91]](#c91) [[c58]](#c58), a compaction triggers a fresh report where a hook exists [[c21]](#c21), and everything important is meant to be on disk [[c1]](#c1).
2. **The main agent misses what an update changes** (severity major, impact medium, effort to fix moderate). The update skill says that reading instructions again cannot replace a restart [[c79]](#c79), and then tells the main agent to do exactly that [[c82]](#c82). In the runs Claude Code sent it the changed lines of AGENTS.md, which makes this milder. Skills it has already loaded, and its launch settings, stay old until somebody restarts it. Secondmates get the same treatment when an ordinary session start moves them forward [[c83]](#c83).
   *Defence:* The main agent is in conversation with the captain, and a running session cannot easily restart itself. The authors do not give this reason; it is inferred.
3. **A dead main session stays dead** (severity major, impact high, effort to fix moderate). The study found nothing that opens a new top-level main session when the old one dies. On Claude, ending the session also ends the watcher that its hook waits on. After a hard kill the watcher lasts until the next event, but there is nobody to wake [[c36]](#c36). So a crash during a night away can leave the workers unsupervised until somebody returns.
   *Defence:* Records survive: wakes, records and the away state are on disk [[c29]](#c29) [[c74]](#c74). Workers run in their own terminals, which the next session checks [[c19]](#c19). Where a daemon runs, it is a separate script and can raise an alert [[c66]](#c66) [[c68]](#c68). Secondmates have sessions of their own [[c5]](#c5).
4. **A read-only session is held back by instruction** (severity minor, impact high, effort to fix low). A session that is refused the lock is told not to start workers, merge or take wakes [[c9]](#c9). The study found no check of the session lock in the scripts that do those things, so a confused agent could still run them.
   *Defence:* The start-up script and the hooks that start the watcher do check the lock [[c8]](#c8) [[c37]](#c37), and a large banner states the rule at each start. Another check, the per-task file, covers the main agent and its helper [[c59]](#c59).
5. **Memory ages only if somebody runs /stow** (severity minor, impact medium, effort to fix low). Ageing, archiving and the budget all depend on a clean-up that no code starts [[c95]](#c95) [[c98]](#c98). The check that would remind them is off by default [[c102]](#c102).
   *Defence:* The start-up report prints memory last, so an oversized file pushes out nothing more important [[c15]](#c15).
6. **Protection depends on the AI tool** (severity minor, impact medium, effort to fix high). Codex's interactive screen has no start-up hook [[c24]](#c24). Neither it nor Cursor, Grok and OpenCode get the report again after a compaction [[c25]](#c25) [[c26]](#c26). On Codex and Grok the model must remember to start the watcher [[c31]](#c31). On tmux a worker whose window has vanished cannot be relaunched [[c48]](#c48).
   *Defence:* The documents name most of these gaps openly. The limits belong to the other tools, and refusing is safer than guessing.
7. **The last guard can be silently off** (severity minor, impact low, effort to fix low). Without the jq program the end-of-turn guard allows everything and prints nothing [[c40]](#c40).
   *Defence:* A guard that blocks on input it cannot read could trap a session for good.
8. **On Claude the start-up report arrives cut** (severity major, impact medium, effort to fix moderate). A hook runs the report so that the agent cannot put it off [[c24]](#c24), but the agent is sent only the first 2 KB [[c15]](#c15). Whether it learns of live tasks depends on its opening a file, which is an instruction again.
   *Defence:* Waiting events come early enough to arrive. The cut text names the file, and AGENTS.md says to read it.
9. **A wake that is not settled repeats without a limit** (severity minor, impact medium, effort to fix low). An agent that ignored a wake was woken again each time it ended a turn [[c34]](#c34), and so was one whose watcher could not start [[c39]](#c39). Each time costs a model request and makes the conversation longer. The study found no limit in the runs, which were short.
   *Defence:* Repeating is safer than losing an event. A real model would probably act on the message, and the lab's was made to ignore it.
10. **The daemon's brake on a crashing watcher never acts** (severity minor, impact low, effort to fix low). It needs more than 10 crashes in 60 seconds, and the daemon's own pauses allow at most 10 [[c67]](#c67). So a watcher that always fails is started about every 6 seconds for as long as the daemon runs, and the log never says that it keeps crashing.
   *Defence:* One start every 6 seconds is cheap and asks no AI anything. Each single failure is logged, and the daemon still scans the status logs by itself [[c69]](#c69).

## The session as a set of states

Each row is one move. *Who decides* says whether the agent's judgment or a script starts it.

```mermaid
stateDiagram-v2
  [*] --> no_session
  no_session --> starting: t1
  starting --> attended: t2
  starting --> read_only: t3
  read_only --> attended: t4
  attended --> context_lost: t5
  context_lost --> attended: t6
  attended --> unwatched: t7
  unwatched --> attended: t8
  unwatched --> unwatched: t9
  attended --> attended: t10
  attended --> away: t11
  away --> away: t12
  away --> away: t13
  starting --> away: t14
  away --> return_catch_up: t15
  return_catch_up --> attended: t16
  attended --> no_session: t17
  away --> no_session: t18
  attended --> attended: t19
  away --> unwatched: t20
  unwatched --> away: t21
  away --> context_lost: t22
  context_lost --> away: t23
  return_catch_up --> no_session: t24
```

| | From | To | What happens | Who decides | Claims |
| --- | --- | --- | --- | --- | --- |
| t1 | no-session | starting | A session opens. On most AI tools a hook runs the start-up script; on Grok and OpenCode the agent is asked to run it. | code | [[c11]](#c11) [[c24]](#c24) [[c21]](#c21) |
| t2 | starting | attended | No other live session owns the home, so this one takes the lock and repairs the backlog. The watcher is started afterwards. | code | [[c13]](#c13) [[c7]](#c7) [[c50]](#c50) [[c41]](#c41) |
| t3 | starting | read-only | Another live session owns the home. This one still gets the report but must change nothing. | code | [[c7]](#c7) [[c8]](#c8) [[c9]](#c9) |
| t4 | read-only | attended | On Claude and Cursor, once the session that owned the home has died, the hook at the end of a turn takes the lock for this one. On Claude it does so only if the daemon is not in charge and there is work to watch. | code | [[c37]](#c37) |
| t5 | attended | context-lost | The conversation is cleared or compacted, so the agent has lost what the start-up report told it. | code | [[c21]](#c21) [[c23]](#c23) |
| t6 | context-lost | attended | The hook prints the report again. Cursor after a compaction, Grok, OpenCode and Codex's interactive screen do not do this. | code | [[c21]](#c21) [[c22]](#c22) [[c23]](#c23) [[c24]](#c24) [[c25]](#c25) [[c26]](#c26) |
| t7 | attended | unwatched | The watcher has stopped and nothing has started another, so changes in the workers go unnoticed. | code | [[c30]](#c30) [[c32]](#c32) |
| t8 | unwatched | attended | On five AI tools code starts a new watcher; on Codex and Grok the model does. On Claude the hook tries twice by default before it reports a failure. | code | [[c31]](#c31) [[c34]](#c34) [[c35]](#c35) [[c37]](#c37) [[c33]](#c33) |
| t9 | unwatched | unwatched | The agent is stopped from ending its turn, or on OpenCode, Pi and Cursor gets one more message, so that it repairs the watcher. On most AI tools this happens once per turn; Claude keeps refusing until the watcher runs or its start is recorded as failed. | code | [[c38]](#c38) [[c39]](#c39) [[c40]](#c40) |
| t10 | attended | attended | The watcher starts a dead secondmate again, at most 3 times an hour. After that it waits until the secondmate is seen alive. A full session start tries regardless of that count. | code | [[c41]](#c41) [[c42]](#c42) [[c43]](#c43) |
| t11 | attended | away | The captain types /afk. Their words are stored as written, and the away state begins at once. | agent | [[c51]](#c51) [[c52]](#c52) [[c56]](#c56) |
| t12 | away | away | A wake is handled by the host's own AI process, and the main conversation stays asleep. | code | [[c57]](#c57) [[c61]](#c61) [[c62]](#c62) [[c93]](#c93) |
| t13 | away | away | The wake goes to the main conversation, and rows not yet acknowledged stay queued. After two engine errors in a row the host pauses. | code | [[c63]](#c63) [[c64]](#c64) [[c93]](#c93) |
| t14 | starting | away | A session restarts while the captain is away. It learns that from the file and continues as away. | code | [[c74]](#c74) [[c7]](#c7) |
| t15 | away | return-catch-up | The captain's first ordinary message ends the away state and starts the catch-up. | agent | [[c70]](#c70) [[c71]](#c71) [[c73]](#c73) |
| t16 | return-catch-up | attended | Ordinary requests start again once every open blocker is settled. | agent | [[c71]](#c71) [[c72]](#c72) |
| t17 | attended | no-session | The main session dies. Records and unacknowledged wakes stay on disk until somebody opens a new session. | code | [[c1]](#c1) [[c36]](#c36) [[c29]](#c29) |
| t18 | away | no-session | The main session dies while nobody is there. The away file stays, but the study found nothing that opens a new session. | code | [[c1]](#c1) [[c36]](#c36) [[c74]](#c74) |
| t19 | attended | attended | The helper handles a routine wake while the captain is present, and the main conversation is not woken. | code | [[c58]](#c58) [[c59]](#c59) |
| t20 | away | unwatched | The watcher stops while the captain is away. The daemon starts it again where a daemon runs. | code | [[c30]](#c30) [[c32]](#c32) [[c67]](#c67) |
| t21 | unwatched | away | Supervision starts again and the captain is still recorded as away. | code | [[c67]](#c67) [[c31]](#c31) [[c74]](#c74) |
| t22 | away | context-lost | A compaction can also happen while the captain is away. | code | [[c21]](#c21) [[c23]](#c23) |
| t23 | context-lost | away | The report is printed again and says that the captain is away. | code | [[c21]](#c21) [[c23]](#c23) [[c74]](#c74) |
| t24 | return-catch-up | no-session | The main session dies during the catch-up. The catch-up file stays, so the work is still pending. | code | [[c73]](#c73) |

Failures that nothing in the model handles:

- the main session's process dies and nobody opens a new one; the study found no code that does [[c36]](#c36) [[c1]](#c1)
- a session on Cursor, Grok, OpenCode or Codex's interactive screen is compacted and does not get the report again [[c25]](#c25) [[c26]](#c26) [[c24]](#c24)
- a worker's tmux window vanishes, so relaunch refuses [[c48]](#c48)

## Limits of this study

- The runs covered Claude only, in short scenes, with a scripted model. In the first record no tmux ran and task records were written by hand; in the second, firstmate's own script started the workers and secondmates in five of the ten scenes. In both the lab wrote the status lines. In the second record's sandbox, tmux's two halves spoke through a local network port, and a stand-in for treehouse made the working copies. The supervision host was turned off in nearly all scenes of the second record, so the daemon was watched on Claude. It was not watched on the AI tools that use it by default. Claims about other AI tools, other terminal programs and remote machines, and about what an agent decides, are only read. An observation covers what its sentence says and no more, and most claims were seen only in part. Several claims rest on firstmate's own script headers and documents, so they say what the authors wrote.
- The states follow one home and its main session. There is no final state, because a home is meant to run for as long as it is used. A session that ends returns to no-session.
- The states simplify the differences between AI tools. The step t8 is mostly written for Claude. The steps t8 and t21 are marked code, but on Codex and Grok the model takes them. A step marked code can still be set off by the captain, as t5 can, or by an accident, as t17 can. The steps t12 and t13 describe a home that runs the supervision host; Pi uses its branch and other homes use the daemon, as claims [[c57]](#c57), [[c66]](#c66) and [[c67]](#c67) say.
- Four statements are about something not found, and no line can prove them: that nothing opens a new top-level main session, that nothing measures or resets the main conversation, that the clean-up /stow is never started automatically, and that the scripts for starting, steering, merging and reading the queue do not check the session lock. They rest on searches of the whole source, outside its tests, for service managers and schedulers (systemd, launchd, cron), for context-size fields and compaction calls, for every mention of /stow, and for every script that reads the lock file. Two libraries that those scripts load do read the lock file, but to judge per-task claims and the health of the watcher, and not to refuse a session that does not hold the lock. The matches for the first three were about other things: a worker on a secondmate's remote Mac, cost records, and the hooks that react to a compaction.
- The source here has no version history, so the study cannot say when or why a design changed unless a comment or document says it.

## Words used here

| Word | Meaning |
| --- | --- |
| captain | The person firstmate works for. [[c70]](#c70) [[c95]](#c95) |
| main agent | The AI that the captain talks to. It runs in the main session and directs the workers. [[c82]](#c82) |
| worker | An AI coding tool that does one task in its own working copy. Firstmate's own word is crewmate. [[c44]](#c44) |
| secondmate | A second, lasting firstmate with its own home. The main one gives it work. [[c5]](#c5) |
| home | The directory that holds one firstmate's records. [[c5]](#c5) [[c2]](#c2) |
| session | One run of the main agent, from opening its AI tool to closing it. [[c6]](#c6) |
| watcher | A shell script that loops in the background, looks for changes in the workers and exits when one needs attention. [[c30]](#c30) [[c32]](#c32) [[c91]](#c91) |
| wake | A message that something needs attention. It is a row in a queue on disk until somebody acknowledges it. [[c27]](#c27) [[c29]](#c29) |
| backlog | The list of tasks, kept on disk. [[c50]](#c50) |
| brief | The written instructions a worker starts from. [[c45]](#c45) |
| hook | A command that an AI tool runs by itself at a fixed moment, such as the start of a session or the end of a turn. [[c34]](#c34) [[c24]](#c24) |
| compaction | An AI tool shortening its own conversation to make room. Details are lost. [[c23]](#c23) |
| branch | On Pi, a second conversation inside the same program that handles wakes for the main one. [[c57]](#c57) |
| supervision host | A script that hands wakes to a separate Claude process, so that the main conversation can sleep. [[c61]](#c61) [[c60]](#c60) |
| daemon | A shell script that handles routine wakes where neither the branch nor the host runs. [[c66]](#c66) [[c57]](#c57) |
| Pi, omp, OpenCode, Cursor, Codex, Grok | AI coding tools that firstmate can run on, as it can on Claude. [[c24]](#c24) |
| Herdr, tmux | Programs that host the workers' terminals. [[c48]](#c48) |

## Claims

Every claim was read in the source. Where a run also bears on a claim, the entry says so: *seen* means all of it, *partly seen* means only what the listed observations say, and *differed* means that a run showed something else, which the claim now states. *Code or document* means that the cited lines are code, a script's own description of itself, or firstmate's documentation.

<a id="c1"></a>**c1** (instruction). Firstmate's instructions say a restart must be a non-event, because files and the live list of worker terminals are the authority, not what the conversation remembers.

- [AGENTS.md:127](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L127-L127) `A restart must be a non-event because durable state and live backend inventory, not conversation memory, are authoritative.`

<a id="c2"></a>**c2** (code or document; read, and partly seen in a run). Each kind of state has its own directory: data/ for durable private records, state/ for runtime records and append-only status events, config/ for local choices. Git ignores all three, so updating the tracked files does not touch them.

- [AGENTS.md:60](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L60-L60) `` `data/` holds durable private fleet records; `state/` holds runtime records and append-only status events; `config/` holds local operating choices ``
- [.gitignore:2-3](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.gitignore?plain=1#L2-L3) `state/`
- [.gitignore:13](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.gitignore?plain=1#L13-L13) `config/`
- [bin/fm-update.sh:13-15](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-update.sh?plain=1#L13-L15) `A tracked-files update never touches the gitignored operational`
- [update-3](runs/2027-01-01.json), 16:18 UTC: A private file under data/ was untouched.

<a id="c3"></a>**c3** (code or document). The state a new session needs is spread over the terminal backend that hosts each worker, the run records of the no-mistakes pipeline, the status logs, markdown files under data/, and the homes of secondmates.

- [docs/architecture.md:506](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/architecture.md?plain=1#L506-L506) `Fleet state lives in each task's session-provider backend`

<a id="c4"></a>**c4** (code or document). A task's status file is a log of events, not its current state. A worker that quietly resumes writes nothing, so the last line goes stale. A separate script works out the current state from the pipeline run or the worker's terminal, when it can read either, and checks the log against it. It uses fixed rules and no AI model.

- [bin/fm-crew-state.sh:4-12](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-crew-state.sh?plain=1#L4-L12) `last EVENT, not the current STATE.`
- [bin/fm-crew-state.sh:4-12](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-crew-state.sh?plain=1#L4-L12) `current state from a tail of the log: it reads the authoritative source`
- [bin/fm-crew-state.sh:16-18](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-crew-state.sh?plain=1#L16-L18) `with no heuristics and no LLM.`

<a id="c5"></a>**c5** (code or document). Each secondmate has its own isolated home, with its own state, backlog, projects and session lock.

- [AGENTS.md:57](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L57-L57) `` Each secondmate has a persistent isolated `FM_HOME`, including its own state, backlog, projects, and session lock. ``

<a id="c6"></a>**c6** (code or document; read, and partly seen in a run). One session at a time owns a home. The first line of state/.lock is the process id of the owning session's AI tool, which lives as long as the session does.

- [bin/fm-lock.sh:4-8](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-lock.sh?plain=1#L4-L8) `Line 1 of state/.lock is the owning session's anchor pid`
- [bin/fm-lock.sh:4-8](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-lock.sh?plain=1#L4-L8) `process found by walking the shell's ancestry, which lives as long as the`
- [restart-1](runs/2027-01-01.json), 16:18 UTC: Before a word was typed, the hook had run the start-up script and the lock named Claude Code's own process.

<a id="c7"></a>**c7** (code or document; read, and partly seen in a run). If the recorded process is alive, is a known AI tool and belongs to another session, the lock script refuses. If that process is dead or is not a known AI tool, the script writes the new session's process id in its place.

- [bin/fm-lock.sh:182-190](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-lock.sh?plain=1#L182-L190) `operate read-only until resolved`
- [bin/fm-lock.sh:198-200](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-lock.sh?plain=1#L198-L200) `if fm_harness_pid_alive "$old"; then`
- [bin/fm-lock.sh:222-229](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-lock.sh?plain=1#L222-L229) `refuse_live_owner "$old"`
- [bin/fm-lock.sh:248](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-lock.sh?plain=1#L248-L248) `printf '%s\n' "$me" > "$LOCK"`
- [bin/fm-session-lock-lib.sh:166-173](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-session-lock-lib.sh?plain=1#L166-L173) `True if $1 is a live process that looks like a verified harness.`
- [restart-5](runs/2027-01-01.json), 16:18 UTC: A second session in the same home was refused the lock. It still got the report, with a read-only banner.
- [restart-10](runs/2027-01-01.json), 16:18 UTC: A new session took the dead session's lock. Its report held the waiting event and the task.

<a id="c8"></a>**c8** (code or document; read, and partly seen in a run). A session that does not get the lock still receives the start-up report, but the startup script skips every step that changes shared state and prints a banner telling the agent to stay read-only.

- [bin/fm-session-start.sh:687-701](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-session-start.sh?plain=1#L687-L701) `READ-ONLY SESSION - FLEET LOCK OWNERSHIP WAS NOT VERIFIED`
- [bin/fm-session-start.sh:687-701](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-session-start.sh?plain=1#L687-L701) `Skipping every mutating step`
- [bin/fm-session-start.sh:126-137](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-session-start.sh?plain=1#L126-L137) `must not`
- [restart-5](runs/2027-01-01.json), 16:18 UTC: A second session in the same home was refused the lock. It still got the report, with a read-only banner.

<a id="c9"></a>**c9** (instruction). The agent is told that a session refused the lock must not start work, steer workers, merge, or take wakes from the queue.

- [AGENTS.md:81](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L81-L81) `A lock-refused session must not spawn, steer, merge, drain the wake queue`

<a id="c10"></a>**c10** (code or document; read, and partly seen in a run). Firstmate's general lock uses the same idea: a lock whose holder is alive is left alone, and one whose holder is dead is taken over. Taking over the watcher's lock also records that the watcher was down. A watcher that is alive but stuck is the exception: claim [[c33]](#c33).

- [bin/fm-wake-lib.sh:1193-1196](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-wake-lib.sh?plain=1#L1193-L1196) `if fm_pid_alive "$pid"; then`
- [bin/fm-wake-lib.sh:1242-1255](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-wake-lib.sh?plain=1#L1242-L1255) `_fm_recovery_marker_publish "$STATE/.watcher-down" downtime`
- [bin/fm-wake-lib.sh:1242-1255](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-wake-lib.sh?plain=1#L1242-L1255) `FM_LOCK_RECOVERED_PID=$cur`
- [watcher-2](runs/2027-01-01.json), 16:18 UTC: The watcher was killed. Code started another one, with no command from the model.

<a id="c11"></a>**c11** (code or document; read, and partly seen in a run). Starting a session runs one script that prints one ordered report, in place of six or more separate reads by the agent.

- [bin/fm-session-start.sh:4-12](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-session-start.sh?plain=1#L4-L12) `producing ONE ordered digest, so a session starts in one or two turns`
- [bin/fm-session-start.sh:4-12](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-session-start.sh?plain=1#L4-L12) `instead of the six-plus separate reads the old docs required`
- [restart-2](runs/2027-01-01.json), 16:18 UTC: One script printed one report with nine parts in this order.
- [restart-10](runs/2027-01-01.json), 16:18 UTC: A new session took the dead session's lock. Its report held the waiting event and the task.

<a id="c12"></a>**c12** (code or document; read, and seen in a run). The report is built in nine stages, in this order: lock, bootstrap, wake queue, supervision instructions, read-once rule, fleet state, network checks, context files, next step.

- [bin/fm-session-start.sh:69-70](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-session-start.sh?plain=1#L69-L70) `Those nine names are also the runtime-bound stage list below`
- [bin/fm-session-start.sh:278](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-session-start.sh?plain=1#L278-L278) `lock bootstrap wake-queue supervision-instructions read-once fleet-state network-checks context next-step`
- [restart-2](runs/2027-01-01.json), 16:18 UTC: One script printed one report with nine parts in this order.

<a id="c13"></a>**c13** (code or document). The lock is taken before anything that changes shared state. In the older order a second session could run those changes before it found that the home was taken.

- [bin/fm-session-start.sh:117-124](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-session-start.sh?plain=1#L117-L124) `SECOND concurrent session run bootstrap's mutating sweeps`
- [bin/fm-session-start.sh:117-124](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-session-start.sh?plain=1#L117-L124) `hole outright: only the session that actually wins the lock ever touches`

<a id="c14"></a>**c14** (code or document; read, and partly seen in a run). The whole report has a time limit, 120 seconds by default. If the script hits the limit or dies, a banner names the stage that stopped and every stage after it. The command still exits 0, so the agent sees the partial report.

- [bin/fm-session-start.sh:291-296](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-session-start.sh?plain=1#L291-L296) `SESSION_START_BUDGET=${FM_SESSION_START_TIMEOUT:-120}`
- [bin/fm-session-start.sh:327-345](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-session-start.sh?plain=1#L327-L345) `STARTUP TRUNCATED - SESSION START HIT ITS %ss RUNTIME BOUND`
- [bin/fm-session-start.sh:327-345](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-session-start.sh?plain=1#L327-L345) `STARTUP TRUNCATED - SESSION START DIED UNEXPECTEDLY`
- [bin/fm-session-start.sh:357](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-session-start.sh?plain=1#L357-L357) `exit 0`
- [stuck-watcher-3](runs/2027-01-01.json), 16:19 UTC: With the limit set to one second, the report ended in a banner that named every missing part, and the command still gave 0.

<a id="c15"></a>**c15** (code or document; read, and a run differed). Live tasks are printed before the memory files, because the AI tool cuts an oversized report from the end. The authors record a report of 578 lines that arrived cut at line 435. In the runs, with Claude Code 2.1.358, the cut came much earlier. The agent was sent the first 2 KB of a report of about 13.5 KB, which ended before the live tasks, and the name of a file with the rest.

- [bin/fm-session-start.sh:96-106](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-session-start.sh?plain=1#L96-L106) `1-435 of 578, cutting off eight lines before the live-task inventory.`
- [bin/fm-session-start.sh:96-106](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-session-start.sh?plain=1#L96-L106) `recovery depends on. So fleet state goes first and the memory files absorb the`
- [restart-3](runs/2027-01-01.json), 16:18 UTC, **differed**: Claude Code gave the agent only the first 2 KB of the report and the name of a file with the rest. The live tasks were not in those 2 KB.
- [compaction-4](runs/2027-01-01.json), 16:18 UTC, **differed**: After /compact the agent was again sent only the first 2 KB. The waiting event was in them and the part with live tasks was not.
- [compaction-7](runs/2027-01-01.json), 16:18 UTC, **differed**: After /clear the agent was again sent only the first 2 KB. The waiting event was in them and the part with live tasks was not.

<a id="c16"></a>**c16** (code or document). No step of the report waits for the network. In a session that holds the lock, network checks run in a separate background process with its own limit, 120 seconds by default, and the report names any check that has not finished.

- [bin/fm-session-start.sh:80-84](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-session-start.sh?plain=1#L80-L84) `So no step between here and the last line below makes an external-network`
- [bin/fm-session-start.sh:92-94](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-session-start.sh?plain=1#L92-L94) `It never reports an unconfirmed check as passed.`
- [bin/fm-startup-network.sh:108-110](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-startup-network.sh?plain=1#L108-L110) `The whole stage is bounded by FM_STARTUP_NETWORK_TIMEOUT (default 120s)`
- [.agents/skills/session-start-recovery/SKILL.md:33](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/session-start-recovery/SKILL.md?plain=1#L33-L33) `A read-only session runs no network checks at all and says so.`

<a id="c17"></a>**c17** (code or document). If those checks finish too late for the report and found something to act on, the result arrives as a wake. A late clean result only goes to a file.

- [bin/fm-startup-network.sh:28-37](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-startup-network.sh?plain=1#L28-L37) `` `check: startup-network` wake. ``
- [bin/fm-startup-network.sh:28-37](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-startup-network.sh?plain=1#L28-L37) `never becomes a wake row; it is still durable`

<a id="c18"></a>**c18** (code or document). The report is kept short. It never lists finished tasks. By default it shows at most 20 of the tasks that are ready to start, and the last 5 lines of each status log. Work in progress, held work and blocked work is always listed.

- [bin/fm-session-start.sh:141-151](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-session-start.sh?plain=1#L141-L151) `` `done` rows are never listed. ``
- [bin/fm-session-start.sh:141-151](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-session-start.sh?plain=1#L141-L151) `so they are never bounded`
- [bin/fm-session-start.sh:386-389](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-session-start.sh?plain=1#L386-L389) `STATUS_TAIL=${FM_SESSION_START_STATUS_TAIL:-5}`
- [bin/fm-session-start.sh:386-389](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-session-start.sh?plain=1#L386-L389) `QUEUED_LIMIT=${FM_SESSION_START_QUEUED_LIMIT:-20}`

<a id="c19"></a>**c19** (code or document; read, and partly seen in a run). For every task record, the report gives the result of one quick check of the worker's terminal: alive, dead, error if the check timed out or crashed, or unknown if no terminal was recorded. Dead here means only that the check failed; it is not proof. One bad check does not stop the rest.

- [bin/fm-session-start.sh:888-916](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-session-start.sh?plain=1#L888-L916) `endpoint: alive (backend=%s window=%s)`
- [bin/fm-session-start.sh:888-916](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-session-start.sh?plain=1#L888-L916) `endpoint: dead (backend=%s window=%s)`
- [bin/fm-session-start.sh:888-916](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-session-start.sh?plain=1#L888-L916) `the digest continued past it`
- [bin/fm-session-start.sh:903-912](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-session-start.sh?plain=1#L903-L912) `is the probe's own verdict that the endpoint is gone.`
- [bin/fm-session-start.sh:914-916](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-session-start.sh?plain=1#L914-L916) `endpoint: unknown (no window recorded)`
- [.agents/skills/stuck-crewmate-recovery/SKILL.md:33](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/stuck-crewmate-recovery/SKILL.md?plain=1#L33-L33) `as a presence signal, not proof`
- [restart-11](runs/2027-01-01.json), 16:18 UTC: The report called the worker's terminal dead. The lab has no tmux at all, so this was a failed check and no proof.

<a id="c20"></a>**c20** (instruction). The report tells the agent not to read those files again in full, except in listed cases such as a file reported absent or a report that was cut short.

- [bin/fm-session-start.sh:859-878](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-session-start.sh?plain=1#L859-L878) `Do NOT re-read any of them after reading this digest`
- [bin/fm-session-start.sh:859-878](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-session-start.sh?plain=1#L859-L878) `or a STARTUP TRUNCATED banner named the stage that would have printed it`

<a id="c21"></a>**c21** (code or document; read, and partly seen in a run). How the session opened decides what runs, where the AI tool reports it. A new session gets the full report. A cleared or compacted one gets a lighter re-print, if its full start-up completed, and otherwise the full report. A resumed, reloaded or forked one gets at most a short instruction, because its earlier context was restored. Cursor does not report how the session opened, so a resumed Cursor session gets the full report; omp treats a resume or fork inside the running program as a clear.

- [bin/fm-sessionstart-run.sh:27-35](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-sessionstart-run.sh?plain=1#L27-L35) `a completed full startup; otherwise a full digest,`
- [bin/fm-sessionstart-run.sh:27-35](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-sessionstart-run.sh?plain=1#L27-L35) `restored on these, so re-running is redundant when`
- [bin/fm-sessionstart-run.sh:140-154](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-sessionstart-run.sh?plain=1#L140-L154) `--reemit --source "$SOURCE"`
- [docs/sessionstart-nudge.md:344-345](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/sessionstart-nudge.md?plain=1#L344-L345) `So a resume re-runs the full digest.`
- [docs/sessionstart-nudge.md:359-363](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/sessionstart-nudge.md?plain=1#L359-L363) `` A later in-process start (`/new`, `/resume`, `/fork`) ``
- [compaction-2](runs/2027-01-01.json), 16:18 UTC: After /compact the hook printed the lighter report. It checked the lock again and delivered the waiting event.
- [compaction-5](runs/2027-01-01.json), 16:18 UTC: After /clear the hook printed the lighter report. It checked the lock again and delivered the waiting event.
- [compaction-8](runs/2027-01-01.json), 16:18 UTC: With the proof of a finished start removed, a compaction ran the full report again.
- [compaction-9](runs/2027-01-01.json), 16:19 UTC: A resumed conversation got one instruction to run the script and no report. Until the agent did so, the lock named the dead session.

<a id="c22"></a>**c22** (code or document; read, and partly seen in a run). "Completed" is proved by a file: the script records the lock owner's process id after the last stage, and the lighter path is used only when that id matches the current lock.

- [bin/fm-session-start.sh:1065-1079](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-session-start.sh?plain=1#L1065-L1079) `COMPLETION_RECORDED=1`
- [bin/fm-sessionstart-run.sh:102-111](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-sessionstart-run.sh?plain=1#L102-L111) `[ "$completion_pid" = "$lock_pid" ]`
- [restart-4](runs/2027-01-01.json), 16:18 UTC: After the last part, the script had written the lock owner's process id to a file.
- [compaction-2](runs/2027-01-01.json), 16:18 UTC: After /compact the hook printed the lighter report. It checked the lock again and delivered the waiting event.
- [compaction-5](runs/2027-01-01.json), 16:18 UTC: After /clear the hook printed the lighter report. It checked the lock again and delivered the waiting event.
- [compaction-8](runs/2027-01-01.json), 16:18 UTC: With the proof of a finished start removed, a compaction ran the full report again.

<a id="c23"></a>**c23** (code or document; read, and partly seen in a run). The lighter re-print skips the clean-up steps the first start already did, but it checks the lock again and still delivers waiting wakes.

- [bin/fm-session-start.sh:207-222](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-session-start.sh?plain=1#L207-L222) `only lost its context (a /clear or a compaction). Skip the`
- [bin/fm-session-start.sh:207-222](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-session-start.sh?plain=1#L207-L222) `Wake-queue presentation is NOT skipped`
- [bin/fm-session-start.sh:207-222](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-session-start.sh?plain=1#L207-L222) `ownership must be re-verified rather than assumed`
- [compaction-2](runs/2027-01-01.json), 16:18 UTC: After /compact the hook printed the lighter report. It checked the lock again and delivered the waiting event.
- [compaction-5](runs/2027-01-01.json), 16:18 UTC: After /clear the hook printed the lighter report. It checked the lock again and delivered the waiting event.

<a id="c24"></a>**c24** (code or document; read, and partly seen in a run). How the report reaches the agent depends on the AI tool. On Claude, codex exec, Pi, omp and Cursor a hook runs it. On Grok and OpenCode a hook only asks the agent to run it. Codex's interactive screen has neither, only the general instruction in AGENTS.md.

- [docs/sessionstart-nudge.md:29-32](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/sessionstart-nudge.md?plain=1#L29-L32) `` Claude, `codex exec`, Pi / pi-signed, omp, Cursor ``
- [docs/sessionstart-nudge.md:29-32](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/sessionstart-nudge.md?plain=1#L29-L32) `Grok, OpenCode, and run-tier sources routed to the nudge`
- [docs/sessionstart-nudge.md:29-32](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/sessionstart-nudge.md?plain=1#L29-L32) `Codex's interactive TUI has no tracked session-open, compaction, or re-emit channel`
- [AGENTS.md:73](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L73-L73) `run it yourself when it is not`
- [restart-1](runs/2027-01-01.json), 16:18 UTC: Before a word was typed, the hook had run the start-up script and the lock named Claude Code's own process.

<a id="c25"></a>**c25** (code or document). A Cursor session that is compacted does not get the report again; it keeps whatever context survived.

- [docs/sessionstart-nudge.md:370-378](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/sessionstart-nudge.md?plain=1#L370-L378) `A Cursor primary does not re-emit its digest after a compaction.`
- [docs/sessionstart-nudge.md:370-378](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/sessionstart-nudge.md?plain=1#L370-L378) `So a compacted Cursor session keeps whatever context survived`

<a id="c26"></a>**c26** (code or document). On Grok and OpenCode the hook's script prints nothing when the session already holds the lock, and OpenCode's hook reacts only to a new session. So after a compaction there the agent gets neither a report nor a reminder from it.

- [bin/fm-sessionstart-nudge.sh:48](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-sessionstart-nudge.sh?plain=1#L48-L48) `lock_is_in_ancestry && exit 0`
- [.opencode/plugins/fm-primary-sessionstart-nudge.js:40](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.opencode/plugins/fm-primary-sessionstart-nudge.js?plain=1#L40-L40) `if (event.type !== "session.created") return;`
- [.grok/hooks/fm-primary-sessionstart-nudge.json:3-9](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.grok/hooks/fm-primary-sessionstart-nudge.json?plain=1#L3-L9) `fm-sessionstart-nudge.sh`

<a id="c27"></a>**c27** (code or document; read, and partly seen in a run). A wake is appended, under a lock and with an increasing sequence number, to the file state/.wake-queue. The same step marks that there is work to recover.

- [bin/fm-wake-lib.sh:2133-2139](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-wake-lib.sh?plain=1#L2133-L2139) `fm_wake_append_locked "$@" || status=$?`
- [bin/fm-wake-lib.sh:2158-2173](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-wake-lib.sh?plain=1#L2158-L2173) `_fm_recovery_marker_publish "$recovery_marker" downtime`
- [bin/fm-wake-lib.sh:2158-2173](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-wake-lib.sh?plain=1#L2158-L2173) `seq=$((seq + 1))`
- [bin/fm-wake-lib.sh:2158-2173](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-wake-lib.sh?plain=1#L2158-L2173) `>> "$FM_WAKE_QUEUE"`
- [restart-6](runs/2027-01-01.json), 16:18 UTC: The watcher put the event in the queue file and ended.

<a id="c28"></a>**c28** (code or document). For a status change that needs attention, the watcher writes the wake to the queue before it marks the change as seen. A crash between the two repeats the wake and does not lose it.

- [bin/fm-watch.sh:2961](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-watch.sh?plain=1#L2961-L2961) `Actionable -> enqueue, advance .seen-* markers, exit.`
- [bin/fm-watch.sh:2985-3009](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-watch.sh?plain=1#L2985-L3009) `fm_wake_append signal "$(basename "$f")" "$file_reason" || exit 1`
- [bin/fm-watch.sh:2985-3009](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-watch.sh?plain=1#L2985-L3009) `fm_wake_status_reported_commit`

<a id="c29"></a>**c29** (code or document; read, and partly seen in a run). Reading the queue does not empty it. The agent removes rows by acknowledging them by sequence number, and is told to do so only after handling them. Cleaning up a finished task also removes that task's waiting rows.

- [bin/fm-wake-drain.sh:1072-1073](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-wake-drain.sh?plain=1#L1072-L1073) `WAKE_ACK_REQUIRED: after handling completes run bin/fm-wake-drain.sh --ack-through %s`
- [bin/fm-wake-drain.sh:908-911](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-wake-drain.sh?plain=1#L908-L911) `$2 > cutoff || !($2 in owned) { print }`
- [AGENTS.md:269](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L269-L269) `interruption before that acknowledgement deliberately leaves the work durable for idempotent re-handling`
- [bin/fm-wake-lib.sh:2314-2318](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-wake-lib.sh?plain=1#L2314-L2318) `Prune pending durable wakes for <task-id>`
- [bin/fm-teardown.sh:3377](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-teardown.sh?plain=1#L3377-L3377) `fm_wake_queue_prune_task`
- [restart-7](runs/2027-01-01.json), 16:18 UTC: Claude Code was killed before the agent had acknowledged the event. The event and the task record were still on disk.
- [restart-10](runs/2027-01-01.json), 16:18 UTC: A new session took the dead session's lock. Its report held the waiting event and the task.
- [restart-12](runs/2027-01-01.json), 16:18 UTC: The event left the queue when the agent acknowledged it, and not before.
- [ignored-wake-1](runs/2027-01-01.json), 16:19 UTC: The agent was made to ignore a wake. The row stayed in the queue, and the hook woke the agent again each time it ended its turn.
- [killed-idle-2](runs/2027-01-01.json), 16:19 UTC: A worker's event came after that. The left-over watcher put it in the queue, then it and the host ended. Nobody was told.

<a id="c30"></a>**c30** (code or document; read, and partly seen in a run). The watcher exits after one wake that needs attention. Something outside it must start it again, and that is meant to be the surrounding code, not the model's memory.

- [docs/watcher-continuity.md:6-7](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/watcher-continuity.md?plain=1#L6-L7) `one actionable reason closes one watcher cycle`
- [docs/watcher-continuity.md:6-7](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/watcher-continuity.md?plain=1#L6-L7) `instead of depending on the model remembering a re-arm step`
- [restart-6](runs/2027-01-01.json), 16:18 UTC: The watcher put the event in the queue file and ended.

<a id="c31"></a>**c31** (code or document; read, and partly seen in a run). On Pi, omp, OpenCode, Cursor and Claude, a hook or extension starts the watcher again. On Codex and Grok the model still does it, following written steps: Codex waits in the foreground for a limited time, and Grok runs the wait as a background task that notifies it.

- [docs/watcher-continuity.md:22-31](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/watcher-continuity.md?plain=1#L22-L31) `On Pi, omp, OpenCode, Cursor, and Claude primaries, one component owns re-arming the watcher.`
- [docs/watcher-continuity.md:199-204](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/watcher-continuity.md?plain=1#L199-L204) `The model no longer re-arms after ordinary wakes.`
- [docs/watcher-continuity.md:199-204](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/watcher-continuity.md?plain=1#L199-L204) `Codex retains its bounded foreground checkpoint protocol.`
- [docs/watcher-continuity.md:199-204](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/watcher-continuity.md?plain=1#L199-L204) `Grok retains its tracked background-task notification protocol.`
- [docs/supervision-protocols/codex.md:7-9](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/supervision-protocols/codex.md?plain=1#L7-L9) `handle that wake, then start the next checkpoint.`
- [docs/supervision-protocols/grok.md:28](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/supervision-protocols/grok.md?plain=1#L28-L28) `Ordinary wake: re-arm the next cycle`
- [watcher-2](runs/2027-01-01.json), 16:18 UTC: The watcher was killed. Code started another one, with no command from the model.

<a id="c32"></a>**c32** (code or document; read, and seen in a run). The watcher loops every 15 seconds by default and touches a file on each pass, so other scripts can tell a working watcher from one that is merely alive.

- [bin/fm-watch.sh:266-269](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-watch.sh?plain=1#L266-L269) `POLL=${FM_POLL:-15}`
- [bin/fm-watch.sh:2715-2717](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-watch.sh?plain=1#L2715-L2717) `touch "$STATE/.last-watcher-beat"`
- [watcher-1](runs/2027-01-01.json), 16:18 UTC: With the default setting, the watcher touched its file about every 15 seconds.

<a id="c33"></a>**c33** (code or document; read, and partly seen in a run). A watcher that is alive but stuck is replaced. When that file is older than three times the allowed age, the next watcher checks the stuck one's identity, asks it to stop, and takes its place once it has exited. If it does not exit, the new one stops with an error. The allowed age is 300 seconds by default, or more if the loop is slow.

- [bin/fm-wake-lib.sh:136-154](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-wake-lib.sh?plain=1#L136-L154) `${FM_WATCHER_STALL_BOUND:-$((grace * 3))}`
- [bin/fm-wake-lib.sh:136-154](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-wake-lib.sh?plain=1#L136-L154) `derived=300`
- [bin/fm-watch.sh:2441-2456](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-watch.sh?plain=1#L2441-L2456) `is never touched; TERM only, never KILL`
- [bin/fm-watch.sh:2465-2474](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-watch.sh?plain=1#L2465-L2474) `evict_stalled_holder "$FM_LOCK_HELD_PID"`
- [bin/fm-watch.sh:2475-2476](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-watch.sh?plain=1#L2475-L2476) `inspect or stop that watcher before re-arming`
- [stuck-watcher-1](runs/2027-01-01.json), 16:18 UTC: The watcher's file was made 20 minutes old and a second watcher was started. The first one could still answer a request to stop, and it was replaced.
- [stuck-watcher-2](runs/2027-01-01.json), 16:19 UTC: The watcher's file was made 20 minutes old and a second watcher was started. The first one was frozen, and the second one stopped with an error.

<a id="c34"></a>**c34** (code or document; read, and partly seen in a run). On Claude, a hook that runs each time the agent ends a turn starts the watcher, waits on it, and wakes the agent when it exits with something to act on. In a home that runs the supervision host, which is the default on Claude ([[c60]](#c60)), the hook runs the host in its place. The hook may run for 28800 seconds.

- [docs/configuration.md:314](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/configuration.md?plain=1#L314-L314) `the primary's arm owner runs it in place of the watcher arm`
- [.claude/settings.json:57-60](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.claude/settings.json?plain=1#L57-L60) `"asyncRewake": true`
- [.claude/settings.json:57-60](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.claude/settings.json?plain=1#L57-L60) `"timeout": 28800`
- [bin/fm-claude-stop-autoarm.sh:39-42](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-claude-stop-autoarm.sh?plain=1#L39-L42) `Foreground arm: the owner runs bin/fm-watch-arm.sh as a tracked child it`
- [watcher-2](runs/2027-01-01.json), 16:18 UTC: The watcher was killed. Code started another one, with no command from the model.
- [ignored-wake-1](runs/2027-01-01.json), 16:19 UTC: The agent was made to ignore a wake. The row stayed in the queue, and the hook woke the agent again each time it ended its turn.

<a id="c35"></a>**c35** (code or document; read, and partly seen in a run). That hook tries 2 times by default, and at most 3, before it reports that it could not start the watcher.

- [bin/fm-claude-stop-autoarm.sh:144-148](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-claude-stop-autoarm.sh?plain=1#L144-L148) `AUTOARM_ATTEMPTS=${FM_CLAUDE_AUTOARM_ATTEMPTS:-2}`
- [bin/fm-claude-stop-autoarm.sh:144-148](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-claude-stop-autoarm.sh?plain=1#L144-L148) `1|2|3) : ;;`
- [docs/turnend-guard.md:387](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/turnend-guard.md?plain=1#L387-L387) `retries a bounded number of times before reporting a genuine failure`
- [broken-watcher-1](runs/2027-01-01.json), 16:18 UTC: The watcher was made unable to start. The hook tried twice and then told the agent.

<a id="c36"></a>**c36** (code or document; read, and a run differed). Claude owns that hook's processes, so ending the Claude session also ends the watcher that the hook is waiting on. To cover the time while the agent handles a wake, a separate watcher can be started that outlives the hook. Without the supervision host the hook starts it; with the host, the host does. In the runs the first sentence held for /exit and for a closed terminal. When Claude Code was killed outright while it was idle, the watcher and the host were still running half a minute later. They queued the next event and then ended.

- [bin/fm-claude-stop-autoarm.sh:39-42](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-claude-stop-autoarm.sh?plain=1#L39-L42) `shell &); Claude owns the process group, so its timeout/session teardown`
- [bin/fm-claude-stop-autoarm.sh:39-42](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-claude-stop-autoarm.sh?plain=1#L39-L42) `kills arm and watcher together`
- [bin/fm-claude-stop-autoarm.sh:51-60](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-claude-stop-autoarm.sh?plain=1#L51-L60) `this hook cannot outlive the exit-2 rewake, so the successor is launched`
- [bin/fm-claude-stop-autoarm.sh:519](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-claude-stop-autoarm.sh?plain=1#L519-L519) `if [ "$HOST_MODE" -eq 0 ]; then`
- [docs/supervision-host.md:110-111](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/supervision-host.md?plain=1#L110-L111) `does not stop it`
- [handling-a-wake-1](runs/2027-01-01.json), 16:19 UTC: While the agent handled a wake, a watcher ran without the hook and the host that usually wait on it.
- [killed-idle-1](runs/2027-01-01.json), 16:19 UTC, **differed**: Claude Code was killed outright while it was idle. Half a minute later the watcher and the host were still running, with no session to wake.
- [closed-idle-1](runs/2027-01-01.json), 16:19 UTC: Claude Code was sent the signal of a closed terminal while it was idle. The watcher and the host ended too.
- [left-idle-1](runs/2027-01-01.json), 16:19 UTC: The session was ended with /exit while it was idle. The watcher and the host ended too.

<a id="c37"></a>**c37** (code or document; read, and partly seen in a run). If the lock names a dead session, the same hook takes the lock for the current one, but only when the file state/.afk is absent and there is work to watch. Cursor's hook takes over a dead session's lock too. The lines cited take the lock and do not run the start-up report.

- [bin/fm-claude-stop-autoarm.sh:207-232](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-claude-stop-autoarm.sh?plain=1#L207-L232) `fm_harness_pid_alive "$LOCK_PID" && exit 0`
- [bin/fm-claude-stop-autoarm.sh:207-232](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-claude-stop-autoarm.sh?plain=1#L207-L232) `"$SCRIPT_DIR/fm-lock.sh" >/dev/null 2>&1 || exit 0`
- [bin/fm-claude-stop-autoarm.sh:207-232](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-claude-stop-autoarm.sh?plain=1#L207-L232) `[ -e "$STATE/.afk" ] && exit 0`
- [bin/fm-turnend-guard-cursor.sh:265-274](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-turnend-guard-cursor.sh?plain=1#L265-L274) `case, delegated to bin/fm-lock.sh so acquisition keeps its single owner.`
- [restart-9](runs/2027-01-01.json), 16:18 UTC: When the second session next ended a turn, its hook took the dead session's lock. No start-up report came with it.

<a id="c38"></a>**c38** (code or document; read, and partly seen in a run). A second hook checks each end of turn. If there is something to watch, no healthy watcher, and no sign that recovery is under way or is another session's job, it exits with a refusal and prints TURN WOULD END BLIND. Claude, Codex, omp and current versions of Grok then keep the turn open. OpenCode, Pi and Cursor, which cannot be blocked, get one follow-up message.

- [bin/fm-turnend-guard.sh:13-16](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-turnend-guard.sh?plain=1#L13-L16) `Claude and codex can block directly by preserving exit status 2 and stderr.`
- [bin/fm-turnend-guard.sh:13-16](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-turnend-guard.sh?plain=1#L13-L16) `follow-up because their turn-end events are passive.`
- [bin/fm-turnend-guard.sh:219-234](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-turnend-guard.sh?plain=1#L219-L234) `if [ "$FM_SUP_NEEDED" = false ]; then`
- [bin/fm-turnend-guard.sh:219-234](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-turnend-guard.sh?plain=1#L219-L234) `if fm_watcher_healthy`
- [bin/fm-turnend-guard.sh:263-282](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-turnend-guard.sh?plain=1#L263-L282) `TURN WOULD END BLIND - SUPERVISION IS OFF`
- [bin/fm-turnend-guard.sh:263-282](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-turnend-guard.sh?plain=1#L263-L282) `exit 2`
- [docs/turnend-guard.md:258-264](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/turnend-guard.md?plain=1#L258-L264) `Blocking hook that compels one continuation`
- [docs/turnend-guard.md:258-264](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/turnend-guard.md?plain=1#L258-L264) `Cannot block, so it parks and returns at most one follow-up`
- [bin/fm-turnend-guard.sh:67-79](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-turnend-guard.sh?plain=1#L67-L79) `diagnostic instead of blocking a session that cannot repair supervision`
- [turn-end-1](runs/2027-01-01.json), 16:19 UTC: There was work and no watcher. The check for the end of a turn refused.

<a id="c39"></a>**c39** (code or document; read, and a run differed). On Codex and Grok there is at most one refusal per turn. On Claude, after 3 in a row by default, one turn may end with a loud warning, but only if starting the watcher is recorded as having failed. Otherwise the guard keeps refusing. In a run where the watcher could not start, the hook woke the agent again after every failure, more than ten times in a row, and the loud warning did not come.

- [bin/fm-turnend-guard.sh:82-91](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-turnend-guard.sh?plain=1#L82-L91) `(default 3) consecutive blocks per session`
- [bin/fm-turnend-guard.sh:82-91](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-turnend-guard.sh?plain=1#L82-L91) `fail-open only for an already verified failure episode.`
- [bin/fm-turnend-guard.sh:50-58](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-turnend-guard.sh?plain=1#L50-L58) `That bounds those harnesses to at most one forced continuation per turn`
- [bin/fm-turnend-guard.sh:549-550](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-turnend-guard.sh?plain=1#L549-L550) `FIRSTMATE SUPERVISION IS GENUINELY DOWN`
- [bin/fm-turnend-guard.sh:469-475](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-turnend-guard.sh?plain=1#L469-L475) `! failure_episode_verified`
- [bin/fm-turnend-guard.sh:505-514](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-turnend-guard.sh?plain=1#L505-L514) `failed|failed-suppressed) return 0 ;;`
- [bin/fm-turnend-guard.sh:552-553](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-turnend-guard.sh?plain=1#L552-L553) `block_stop`
- [broken-watcher-2](runs/2027-01-01.json), 16:19 UTC, **differed**: The start of the watcher went on failing for 30 seconds more. Each failure woke the agent again, well past three, and the turn that may end with a loud warning did not come.

<a id="c40"></a>**c40** (code or document; read, and seen in a run). The guard needs the jq program to read its input. Without jq it lets every turn end and prints nothing.

- [bin/fm-turnend-guard.sh:157-160](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-turnend-guard.sh?plain=1#L157-L160) `command -v jq >/dev/null 2>&1 || exit 0`
- [bin/fm-turnend-guard.sh:157-160](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-turnend-guard.sh?plain=1#L157-L160) `fail open, not noisy.`
- [turn-end-2](runs/2027-01-01.json), 16:19 UTC: The same check, in the same turn and without jq, allowed the end and printed nothing.

<a id="c41"></a>**c41** (code or document; read, and partly seen in a run). A secondmate whose agent has died is started again by code. Each full session start that holds the lock checks, and the watcher checks every 60 seconds by default.

- [docs/architecture.md:508](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/architecture.md?plain=1#L508-L508) `confirmed-dead secondmate agent endpoints are closed and relaunched through the same secondmate spawn path`
- [bin/fm-watch.sh:357-358](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-watch.sh?plain=1#L357-L358) `SECONDMATE_LIVENESS_SECS=60`
- [bin/fm-watch.sh:1066-1069](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-watch.sh?plain=1#L1066-L1069) `secondmate_liveness_tick()`
- [secondmate-1](runs/2027-01-01-with-tmux.json), 17:34 UTC: A secondmate's agent was killed while no main session was open. The next session start started another one, in a window of the same name, before any watcher ran.
- [secondmate-3](runs/2027-01-01-with-tmux.json), 17:38 UTC: The program that ran in the dead agent's window was stopped, so that only a shell was left. The watcher then started another agent.
- [dying-secondmate-1](runs/2027-01-01-with-tmux.json), 17:37 UTC: A secondmate's agent was killed three times while the main session was open. Each time the watcher started another one and woke the main agent.

<a id="c42"></a>**c42** (code or document; read, and partly seen in a run). Only proof that the agent is not running allows that restart. If the check cannot tell, the secondmate is left alone, because a restart could create a second copy beside a live one.

- [bin/fm-secondmate-liveness-lib.sh:22-27](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-secondmate-liveness-lib.sh?plain=1#L22-L27) `` Only `dead` and `missing` are recovery-authorizing states ``
- [bin/fm-secondmate-liveness-lib.sh:22-27](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-secondmate-liveness-lib.sh?plain=1#L22-L27) `relaunching on inconclusive evidence could create a second endpoint beside a`
- [update-10](runs/2027-01-01.json), 16:18 UTC: A start could not tell whether the secondmate's agent was running, because the lab has no tmux. It left the secondmate alone.
- [secondmate-2](runs/2027-01-01-with-tmux.json), 17:37 UTC: The agent was killed and another program ran in its window. In 130 seconds the watcher started no agent there, because it could not tell whether that program was one.
- [secondmate-3](runs/2027-01-01-with-tmux.json), 17:38 UTC: The program that ran in the dead agent's window was stopped, so that only a shell was left. The watcher then started another agent.

<a id="c43"></a>**c43** (code or document; read, and partly seen in a run). By default the watcher makes at most 3 such attempts in 3600 seconds for one secondmate. After that it sends one wake and stops trying until it next sees the secondmate alive. The start-up repair does not check that limit.

- [bin/fm-watch.sh:366-369](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-watch.sh?plain=1#L366-L369) `SECONDMATE_LIVENESS_MAX_ATTEMPTS=3`
- [bin/fm-watch.sh:366-369](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-watch.sh?plain=1#L366-L369) `SECONDMATE_LIVENESS_WINDOW_SECS=3600`
- [bin/fm-watch.sh:1085-1092](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-watch.sh?plain=1#L1085-L1092) `relaunch it manually or retire the route`
- [bin/fm-watch.sh:1106-1115](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-watch.sh?plain=1#L1106-L1115) `fm_secondmate_liveness_ledger_add "$id" rearmed`
- [bin/fm-bootstrap.sh:761-762](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-bootstrap.sh?plain=1#L761-L762) `if fm_secondmate_liveness_relaunch`
- [dying-secondmate-2](runs/2027-01-01-with-tmux.json), 17:40 UTC: It was killed a fourth time. The watcher sent one wake and left the dead secondmate alone for 130 seconds more.
- [dying-secondmate-3](runs/2027-01-01-with-tmux.json), 17:40 UTC: A new session start started the secondmate's agent all the same, before any watcher ran.
- [dying-secondmate-4](runs/2027-01-01-with-tmux.json), 17:40 UTC: When the watcher next saw the agent alive, it wrote down that it may try again.

<a id="c44"></a>**c44** (instruction; read, and partly seen in a run). An ordinary worker that has died is recovered by the agent, following a skill. The agent must first prove that no live agent owns the task. Then it resumes or relaunches the worker in the same working copy, with the same brief and a short progress note. Whether and when to do this is the agent's choice.

- [AGENTS.md:121](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L121-L121) `` For an ordinary direct report whose endpoint is dead or metadata has no window, load `stuck-crewmate-recovery` ``
- [.agents/skills/stuck-crewmate-recovery/SKILL.md:41-42](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/stuck-crewmate-recovery/SKILL.md?plain=1#L41-L42) `prove that no live agent still owns the recorded task`
- [.agents/skills/stuck-crewmate-recovery/SKILL.md:41-42](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/stuck-crewmate-recovery/SKILL.md?plain=1#L41-L42) `in that existing worktree with the same brief plus a concise progress note`
- [worker-1](runs/2027-01-01-with-tmux.json), 17:36 UTC: A worker's agent was killed. The main agent was woken about that window. In 90 seconds no code started the worker again.
- [worker-4](runs/2027-01-01-with-tmux.json), 17:36 UTC: With a note, a new agent started in the same window and the same working copy, where an uncommitted file still was. It was a new conversation, and it was sent the brief with the note added.

<a id="c45"></a>**c45** (code or document; read, and partly seen in a run). Firstmate has no command to resume a worker's old conversation. A relaunch starts from the brief on disk, because resuming does not work the same way on every AI tool. There is one exception: for Pi on the Herdr backend, a relaunch passes Pi's recorded session back to it.

- [docs/agent-control.md:61-63](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/agent-control.md?plain=1#L61-L63) `` `resume` is not a verb. ``
- [docs/agent-control.md:61-63](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/agent-control.md?plain=1#L61-L63) `It is not deterministic across the verified adapters`
- [docs/agent-control.md:61-63](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/agent-control.md?plain=1#L61-L63) `` `relaunch` uses the brief on disk - not a harness-private session ``
- [docs/herdr-backend.md:741](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/herdr-backend.md?plain=1#L741-L741) `` passes it back as Pi's own `--session <path-or-id>` ``
- [bin/fm-control-lib.sh:266-273](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-control-lib.sh?plain=1#L266-L273) `pi|pi-signed)`
- [worker-2](runs/2027-01-01-with-tmux.json), 17:36 UTC: The control script was asked to resume the worker. It knows no such command.
- [worker-4](runs/2027-01-01-with-tmux.json), 17:36 UTC: With a note, a new agent started in the same window and the same working copy, where an uncommitted file still was. It was a new conversation, and it was sent the brief with the note added.

<a id="c46"></a>**c46** (code or document; read, and partly seen in a run). Relaunching an ordinary worker needs a progress note. The authors' reason is that the new one inherits the files but none of the conversation.

- [docs/agent-control.md:83](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/agent-control.md?plain=1#L83-L83) `because the replacement inherits the local copy but none of the conversation`
- [worker-3](runs/2027-01-01-with-tmux.json), 17:36 UTC: A relaunch without a progress note was refused, and nothing changed.
- [worker-4](runs/2027-01-01-with-tmux.json), 17:36 UTC: With a note, a new agent started in the same window and the same working copy, where an uncommitted file still was. It was a new conversation, and it was sent the brief with the note added.

<a id="c47"></a>**c47** (code or document; read, and partly seen in a run). A relaunch keeps a journal and the earlier record. If the new agent fails to launch after the old one was stopped, the earlier record stays and the command reports that no agent is running. If the new record had already been published, that one stays, and the command reports that no running agent could be confirmed.

- [docs/agent-control.md:68](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/agent-control.md?plain=1#L68-L68) `` it runs as a transaction with a journal at `state/<id>.control-relaunch` ``
- [docs/agent-control.md:150](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/agent-control.md?plain=1#L150-L150) `restores the prior durable record`
- [docs/agent-control.md:150](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/agent-control.md?plain=1#L150-L150) `reports plainly that no agent is running`
- [docs/agent-control.md:151](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/agent-control.md?plain=1#L151-L151) `the new record is kept`
- [bin/fm-control.sh:864-873](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-control.sh?plain=1#L864-L873) `no running agent could be confirmed`
- [worker-5](runs/2027-01-01-with-tmux.json), 17:36 UTC: The lab killed the agent and moved the window's shell to another directory. The next relaunch therefore failed before it launched a new agent. The task's record was unchanged, and the command said that no agent was running.
- [worker-6](runs/2027-01-01-with-tmux.json), 17:37 UTC: A running worker was relaunched while the program `claude` was broken. The old agent was stopped, the new record stayed, and the command said that no running agent could be confirmed.

<a id="c48"></a>**c48** (code or document; read, and partly seen in a run). If a worker's terminal itself has vanished, only the Herdr backend can prove it and relaunch. On tmux the command refuses, because a missing window may be on a tmux server it cannot see.

- [docs/agent-control.md:100](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/agent-control.md?plain=1#L100-L100) `` **Reclaim is Herdr-only.** On tmux, both verbs refuse a `missing` endpoint ``
- [docs/agent-control.md:115-117](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/agent-control.md?plain=1#L115-L117) `so a server-wide read cannot tell a destroyed window from one on a server this process cannot address`
- [worker-7](runs/2027-01-01-with-tmux.json), 17:37 UTC: The worker's tmux window was closed. A relaunch was refused.

<a id="c49"></a>**c49** (instruction). If a second relaunch of a stuck worker also fails, the agent is told to record the task as failed and tell the captain.

- [.agents/skills/stuck-crewmate-recovery/SKILL.md:82](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/stuck-crewmate-recovery/SKILL.md?plain=1#L82-L82) `` If a second relaunch fails too, write `failed` to the backlog and tell the captain ``

<a id="c50"></a>**c50** (code or document). Each full session start that holds the lock repairs the backlog: it finishes a close that a crash interrupted, and marks as in progress a queued item that already has a worker, unless the item is held or blocked.

- [bin/fm-bootstrap.sh:89-100](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-bootstrap.sh?plain=1#L89-L100) `crash window inside those scripts and for drift a home was already`
- [bin/fm-bootstrap.sh:89-100](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-bootstrap.sh?plain=1#L89-L100) `item this home already owns a worker for.`
- [bin/fm-bootstrap.sh:1295-1299](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-bootstrap.sh?plain=1#L1295-L1299) `if [ "$row" = "queued no no" ]; then`

<a id="c51"></a>**c51** (code or document; read, and partly seen in a run). When the captain leaves, /afk writes a file, state/.afk-contract, and firstmate reads the away state from that file. Nothing infers it from chat. Typing /afk is the go-ahead; the script asks for no confirmation.

- [bin/fm-afk-contract.sh:6-8](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-afk-contract.sh?plain=1#L6-L8) `state/.afk-contract and never inferred from chat.`
- [bin/fm-afk-contract.sh:27-31](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-afk-contract.sh?plain=1#L27-L31) `ENTRY IS THE GO.`
- [bin/fm-afk-contract.sh:27-31](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-afk-contract.sh?plain=1#L27-L31) `never waits for a further human`
- [absence-2](runs/2027-01-01.json), 16:18 UTC: The away command wrote the file at once and asked nothing.

<a id="c52"></a>**c52** (code or document; read, and partly seen in a run). The captain's parting words are stored exactly as written. No script interprets them; the supervising agent reads them and judges when they apply.

- [bin/fm-afk-contract.sh:33-42](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-afk-contract.sh?plain=1#L33-L42) `NO PARSER, TOKENIZER, CLASSIFIER, OR GRAMMAR READS THE WORDS`
- [bin/fm-afk-contract.sh:33-42](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-afk-contract.sh?plain=1#L33-L42) `and acted on by the supervision session's own judgment`
- [absence-3](runs/2027-01-01.json), 16:18 UTC: Parting words with quotes, a dollar sign, a blank line and double spaces came back unchanged.

<a id="c53"></a>**c53** (instruction). Whatever those words say, the agent may not treat destructive, irreversible or security-sensitive actions as approved in advance.

- [.agents/skills/afk/SKILL.md:102](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/afk/SKILL.md?plain=1#L102-L102) `Destructive, irreversible, and security-sensitive actions are never pre-authorizable whatever the words say.`

<a id="c54"></a>**c54** (instruction). Firstmate has no phone channel for reaching the captain. The agent is told that anything that needs the captain, and that their parting words do not already answer, waits for their return.

- [.agents/skills/afk/SKILL.md:19](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/afk/SKILL.md?plain=1#L19-L19) `Hold-for-return is the default and the only reach profile this release records: there is no phone channel`
- [.agents/skills/afk/SKILL.md:61](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/afk/SKILL.md?plain=1#L61-L61) `anything else that needs the captain holds for their return`

<a id="c55"></a>**c55** (code or document). While the captain is away the merge script can accept a pull request whose checks pass, and refuses the options that would allow a failing or missing check. A hold by the captain still stops a merge. Which pull request the captain meant is left to the agent's reading.

- [bin/fm-pr-merge.sh:57-58](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-pr-merge.sh?plain=1#L57-L58) `refused while the away-posture record exists`
- [bin/fm-pr-merge.sh:135-143](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-pr-merge.sh?plain=1#L135-L143) `an away record exists (a quiet-mode record is a present captain`
- [bin/fm-pr-merge.sh:135-143](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-pr-merge.sh?plain=1#L135-L143) `captain's away words meant is the supervision session's reading`

<a id="c56"></a>**c56** (code or document; read, and partly seen in a run). The away file sets a limit on ordinary workers, 4 by default. The script that starts workers refuses a new one once that many are on record. A relaunch is not refused, and secondmates do not count.

- [bin/fm-afk-contract.sh:140](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-afk-contract.sh?plain=1#L140-L140) `FM_AFK_CONTRACT_SPEND_DEFAULT=4`
- [bin/fm-spawn.sh:1646-1667](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-spawn.sh?plain=1#L1646-L1667) `[ "$KIND" != secondmate ] || return 0`
- [bin/fm-spawn.sh:1646-1667](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-spawn.sh?plain=1#L1646-L1667) `the away-posture record caps concurrent workers at $cap`
- [absence-4](runs/2027-01-01.json), 16:18 UTC: With the limit set to one worker and one on record, the script refused to start another.

<a id="c57"></a>**c57** (code or document; read, and partly seen in a run). While the captain is away, something other than the main conversation takes wakes first. On Pi it is a second conversation inside the same program, called the branch. In a home that runs the supervision host it is that host. Elsewhere it is a background script, the daemon. What these cannot handle still reaches the main conversation.

- [.agents/skills/afk/SKILL.md:31-46](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/afk/SKILL.md?plain=1#L31-L46) `With the record present main is parked: the supervision branch takes every safe actionable wake`
- [.agents/skills/afk/SKILL.md:31-46](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/afk/SKILL.md?plain=1#L31-L46) `` The supervision host (`docs/supervision-host.md`) is the away session there ``
- [.agents/skills/afk/SKILL.md:31-46](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/afk/SKILL.md?plain=1#L31-L46) `It is the single owner of the daemon terminal`
- [docs/configuration.md:311](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/configuration.md?plain=1#L311-L311) `a Pi primary keeps its in-process supervision branch`
- [docs/supervision-host.md:230](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/supervision-host.md?plain=1#L230-L230) `hands that wake to main`
- [.agents/skills/afk/SKILL.md:33](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/afk/SKILL.md?plain=1#L33-L33) `only a wake the branch declines`
- [absence-5](runs/2027-01-01.json), 16:18 UTC: A question for the captain came while they were away. The host gave it to a separate Claude conversation, and the main one was not woken.

<a id="c58"></a>**c58** (code or document; read, and partly seen in a run). The helper also works while the captain is present. On Pi, on Claude with the host on, and on Cursor if it is switched on, it takes most routine wakes. A wake goes to the main conversation if it needs a decision, comes from a check, or cannot be safely matched to a task. On OpenCode, omp, Grok and Codex the host passes every wake on while the captain is present.

- [docs/supervision-host.md:29-31](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/supervision-host.md?plain=1#L29-L31) `never wakes main for a routine outcome`
- [docs/supervision-host.md:29-31](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/supervision-host.md?plain=1#L29-L31) `the host is a pass-through`
- [docs/supervision-host.md:109](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/supervision-host.md?plain=1#L109-L109) `a check trigger, a decision-owned signal or stale trigger, and a scan that is unsafe`
- [docs/pi-supervision-branch.md:32-35](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/pi-supervision-branch.md?plain=1#L32-L35) `Supervision is default-on.`
- [absence-1](runs/2027-01-01.json), 16:18 UTC: The captain was present. The host gave a routine event to its helper, and the main conversation was not woken.

<a id="c59"></a>**c59** (code or document). The main agent and its helper could both act on the same worker. A small file per task says which of them is changing it, and the scripts for steering, stopping and cleaning up refuse the other one.

- [bin/fm-lease-lib.sh:9-15](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-lease-lib.sh?plain=1#L9-L15) `merge-conflict analog: a small per-task file saying which actor is changing`

<a id="c60"></a>**c60** (code or document). The supervision host is on by default when the main agent runs on Claude, and a home can switch it off. On Cursor, OpenCode, omp, Grok and Codex a home must opt in.

- [bin/fm-supervision-engine-lib.sh:67-77](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-supervision-engine-lib.sh?plain=1#L67-L77) `Claude primary runs the host at its default engine and every other primary`
- [docs/supervision-host.md:23-25](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/supervision-host.md?plain=1#L23-L25) `Today it runs beside a Claude, Cursor, OpenCode, omp, Grok, or Codex primary`

<a id="c61"></a>**c61** (code or document; read, and partly seen in a run). For each wake that it takes, the host runs a turn in a separate Claude process with no screen. By default it uses the sonnet model and is stopped after 1200 seconds. It may use only the Bash and Read tools.

- [bin/fm-supervision-engine-lib.sh:86-91](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-supervision-engine-lib.sh?plain=1#L86-L91) `claude) printf 'sonnet\n' ;;`
- [bin/fm-supervision-engine-lib.sh:352-354](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-supervision-engine-lib.sh?plain=1#L352-L354) `--tools Bash,Read --permission-mode dontAsk --allowedTools Bash Read`
- [bin/fm-supervision-host.sh:218](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-supervision-host.sh?plain=1#L218-L218) `FM_SUPERVISION_HOST_TURN_TIMEOUT:-}" 1200`
- [absence-5](runs/2027-01-01.json), 16:18 UTC: A question for the captain came while they were away. The host gave it to a separate Claude conversation, and the main one was not woken.

<a id="c62"></a>**c62** (code or document; read, and partly seen in a run). The host accepts a wake that it gave to its AI as handled only if the process ended cleanly, recorded at least one report and acknowledged every queue row it was given.

- [bin/fm-supervision-host.sh:987-998](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-supervision-host.sh?plain=1#L987-L998) `if [ "$ENGINE_ERROR" -eq 0 ] && [ "${receipts:-0}" -gt 0 ] && [ -z "$unacked" ]; then`
- [docs/supervision-host.md:172-176](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/supervision-host.md?plain=1#L172-L176) `The turn left none of its granted rows in the wake queue.`
- [absence-6](runs/2027-01-01.json), 16:18 UTC: That conversation filed a report and acknowledged the event, and the host logged it as handled.
- [absence-7](runs/2027-01-01.json), 16:18 UTC: Next time the helper only said that it was done. The host did not accept that and woke the main conversation.

<a id="c63"></a>**c63** (code or document; read, and partly seen in a run). If it was not handled, the wake goes to the main conversation. Rows that were not yet acknowledged stay in the queue.

- [docs/supervision-host.md:230-235](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/supervision-host.md?plain=1#L230-L235) `Every path that cannot finish a wake the engine took hands that wake to main`
- [docs/supervision-host.md:230-235](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/supervision-host.md?plain=1#L230-L235) `the wake stays durable in the queue`
- [bin/fm-supervision-host.sh:1014-1017](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-supervision-host.sh?plain=1#L1014-L1017) `the engine turn recorded no outcome for its wake`
- [absence-7](runs/2027-01-01.json), 16:18 UTC: Next time the helper only said that it was done. The host did not accept that and woke the main conversation.

<a id="c64"></a>**c64** (code or document; read, and partly seen in a run). After two engine errors in a row, every wake goes to the main conversation for five minutes. Then one wake tests the engine again. Each test that ends in an engine error doubles the pause, up to one hour. The cited text sets no limit on the number of tests.

- [docs/supervision-host.md:257](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/supervision-host.md?plain=1#L257-L257) `Two consecutive engine errors latch the session: every wake reaches main for a five-minute cooldown`
- [docs/supervision-host.md:257](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/supervision-host.md?plain=1#L257-L257) `doubles the cooldown up to one hour`
- [bin/fm-supervision-host.sh:222-223](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-supervision-host.sh?plain=1#L222-L223) `COOLDOWN_MAX=3600`
- [away-restart-2](runs/2027-01-01.json), 16:18 UTC: After two errors from the helper's model in a row, the host paused for 300 seconds.

<a id="c65"></a>**c65** (code or document). Claude does not deliver a wake from a hook that it stopped for running too long. So the host ends its own wait at 27000 seconds, before the hook's limit of 28800, and wakes the agent once to start again.

- [docs/supervision-host.md:283-291](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/supervision-host.md?plain=1#L283-L291) `Claude drops the exit 2 of a Stop hook it terminated at the hook timeout`
- [docs/supervision-host.md:283-291](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/supervision-host.md?plain=1#L283-L291) `sets that boundary (default 27,000)`
- [docs/supervision-host.md:283-291](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/supervision-host.md?plain=1#L283-L291) `28,800`
- [docs/supervision-host.md:296-301](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/supervision-host.md?plain=1#L296-L301) `Main drains and acknowledges, and the owner starts the next park`

<a id="c66"></a>**c66** (code or document; read, and partly seen in a run). The daemon is plain shell code. It handles routine wakes without an AI turn and sends the rest to the agent's terminal in batches, only while the file state/.afk exists. What it cannot confidently call routine it sends on.

- [bin/fm-supervise-daemon.sh:4-10](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-supervise-daemon.sh?plain=1#L4-L10) `either SELF-HANDLES the routine majority in bash (no firstmate turn) or`
- [bin/fm-supervise-daemon.sh:17-21](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-supervise-daemon.sh?plain=1#L17-L21) `injects ONLY when the durable away-mode flag state/.afk is present`
- [bin/fm-supervise-daemon.sh:49-50](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-supervise-daemon.sh?plain=1#L49-L50) `Fail-safe-to-escalate: any wake the classifier cannot confidently mark`
- [daemon-1](runs/2027-01-01-with-tmux.json), 17:37 UTC: A worker reported progress while the captain was away. The daemon handled it alone, and no agent was asked anything.
- [daemon-2](runs/2027-01-01-with-tmux.json), 17:38 UTC: A question and, 20 seconds later, a blocker were sent to the main agent's terminal together, in one message.
- [daemon-4](runs/2027-01-01-with-tmux.json), 17:41 UTC: With the file state/.afk removed, the next question was kept in a file and not sent, for 130 seconds.

<a id="c67"></a>**c67** (code or document; read, and a run differed). If the daemon's watcher crashes, the daemon starts it again after 5 seconds. After more than 10 crashes in 60 seconds it is meant to wait 60 seconds. With the default settings, and a clock that is not set back, that wait cannot be reached: the loop also sleeps 1 second in each round, so a round takes at least 6 seconds and ten of them already fill the 60. In a run with a watcher that always failed, the daemon went on about every 6 seconds. With 2 seconds instead of 5, the long wait did come.

- [bin/fm-supervise-daemon.sh:239-242](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-supervise-daemon.sh?plain=1#L239-L242) `CRASH_THRESHOLD_DEFAULT=10`
- [bin/fm-supervise-daemon.sh:239-242](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-supervise-daemon.sh?plain=1#L239-L242) `CRASH_NORMAL_SLEEP_DEFAULT=5`
- [bin/fm-supervise-daemon.sh:1891-1908](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-supervise-daemon.sh?plain=1#L1891-L1908) `if [ "${#crash_times[@]}" -gt "$CRASH_THRESHOLD" ]; then`
- [bin/fm-supervise-daemon.sh:1945-1951](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-supervise-daemon.sh?plain=1#L1945-L1951) `record_crash`
- [bin/fm-supervise-daemon.sh:1971-1976](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-supervise-daemon.sh?plain=1#L1971-L1976) `sleep 1`
- [daemon-3](runs/2027-01-01-with-tmux.json), 17:38 UTC: The daemon's watcher was killed. The daemon started another one after 5 seconds.
- [daemon-crashes-1](runs/2027-01-01-with-tmux.json), 17:39 UTC, **differed**: The watcher was made to fail at every start, with the default settings. In 130 seconds the daemon started it again about every 6 seconds and never waited longer.
- [daemon-fast-crashes-1](runs/2027-01-01-with-tmux.json), 17:39 UTC: The same with a pause of 2 seconds before each restart instead of 5. After the eleventh crash the daemon waited 60 seconds.

<a id="c68"></a>**c68** (code or document; read, and partly seen in a run). If the daemon cannot deliver a batch for 300 seconds by default, it makes another attempt. If that fails too, it writes a marker file and attempts an alert. On macOS the alert is a notification by default; elsewhere one has to be configured.

- [bin/fm-supervise-daemon.sh:219-222](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-supervise-daemon.sh?plain=1#L219-L222) `MAX_DEFER_SECS_DEFAULT=300`
- [bin/fm-supervise-daemon.sh:64-67](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-supervise-daemon.sh?plain=1#L64-L67) `writes state/.subsuper-inject-wedged and attempts a configurable active`
- [docs/wedge-alarm.md:15-21](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/wedge-alarm.md?plain=1#L15-L21) `Other platforms have no built-in OS channel`
- [stuck-daemon-1](runs/2027-01-01-with-tmux.json), 17:40 UTC: A half-typed line stood in the main agent's terminal, so the daemon could not deliver a question. After 300 seconds it wrote a marker file. No alert was configured, and none was sent.
- [stuck-daemon-3](runs/2027-01-01-with-tmux.json), 17:40 UTC: The half-typed line was removed. The daemon then delivered the question.
- [stuck-daemon-alert-1](runs/2027-01-01-with-tmux.json), 17:37 UTC: The same with a limit of 60 seconds and a command configured as the alert. The daemon ran the command.

<a id="c69"></a>**c69** (code or document; read, and partly seen in a run). The watcher also scans the status logs of all tasks on a timer, in case it wrongly ignored something. The gap starts at 600 seconds and doubles while nothing changes, up to 7200. While the daemon is in charge, it makes its own scan instead, every 300 seconds by default.

- [bin/fm-watch.sh:283-284](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-watch.sh?plain=1#L283-L284) `HEARTBEAT=${FM_HEARTBEAT:-600}`
- [bin/fm-watch.sh:283-284](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-watch.sh?plain=1#L283-L284) `HEARTBEAT_MAX=${FM_HEARTBEAT_MAX:-7200}`
- [bin/fm-watch.sh:3269-3276](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-watch.sh?plain=1#L3269-L3276) `hb=$(( HEARTBEAT * (1 << streak) ))`
- [bin/fm-watch.sh:3287-3288](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-watch.sh?plain=1#L3287-L3288) `Backstop: a captain-relevant event the per-wake path absorbed by mistake.`
- [bin/fm-watch.sh:3281-3287](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-watch.sh?plain=1#L3281-L3287) `wants`
- [bin/fm-supervise-daemon.sh:217](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-supervise-daemon.sh?plain=1#L217-L217) `HEARTBEAT_SCAN_SECS_DEFAULT=300`
- [stuck-daemon-2](runs/2027-01-01-with-tmux.json), 17:40 UTC: The daemon wrote down the time of its scan of the status logs. Two scans were a little over 300 seconds apart.
- [heartbeat-1](runs/2027-01-01-with-tmux.json), 17:39 UTC: With a first gap of 5 seconds and a longest one of 20, the watcher doubled the gap while nothing changed and then kept it.

<a id="c70"></a>**c70** (instruction). The captain's first ordinary message counts as their return. The agent must run the return script before acting on that message.

- [.agents/skills/afk/SKILL.md:69-72](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/afk/SKILL.md?plain=1#L69-L72) `The first genuine message is the return signal`
- [.agents/skills/afk/SKILL.md:69-72](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/afk/SKILL.md?plain=1#L69-L72) `` Run `bin/fm-afk-return.sh` before acting on the message that brought the captain back. ``

<a id="c71"></a>**c71** (code or document; read, and partly seen in a run). The return script builds its account of the absence from records on disk, never from the conversation.

- [bin/fm-afk-return.sh:13-17](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-afk-return.sh?plain=1#L13-L17) `records, never from conversation memory`
- [bin/fm-afk-return.sh:33-38](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-afk-return.sh?plain=1#L33-L38) `durable reason, before an ordinary captain request may proceed.`
- [away-restart-3](runs/2027-01-01.json), 16:18 UTC: The return script printed the captain's words and the open blocker, which were written before this session existed.

<a id="c72"></a>**c72** (instruction). The agent is told to hold ordinary requests until the return script reports that every open blocker is closed or reclassified. A question about the overall status may still be answered.

- [bin/fm-afk-return.sh:33-38](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-afk-return.sh?plain=1#L33-L38) `durable reason, before an ordinary captain request may proceed.`
- [.agents/skills/afk/SKILL.md:79](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/afk/SKILL.md?plain=1#L79-L79) `still waits until the check exits successfully.`

<a id="c73"></a>**c73** (code or document; read, and partly seen in a run). The return script writes its catch-up file before it stops the daemon, so a crash during the return leaves the catch-up pending.

- [bin/fm-afk-return.sh:47-51](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-afk-return.sh?plain=1#L47-L51) `The durable state/.afk-return-catchup file is written BEFORE daemon shutdown,`
- [bin/fm-afk-return.sh:47-51](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-afk-return.sh?plain=1#L47-L51) `so a crash between stopping, wake presentation, and blocker handling fails`
- [away-restart-4](runs/2027-01-01.json), 16:18 UTC: The session was killed before the blocker was settled. The catch-up was still pending.

<a id="c74"></a>**c74** (code or document; read, and partly seen in a run). If a session restarts while the captain is away, the start-up report says so from the file, so the new session continues as away.

- [bin/fm-session-start.sh:944-960](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-session-start.sh?plain=1#L944-L960) `present - away posture recorded at %s`
- [.agents/skills/afk/SKILL.md:65](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/afk/SKILL.md?plain=1#L65-L65) `so a restart re-enters the posture from the record, not from memory`
- [away-restart-1](runs/2027-01-01.json), 16:18 UTC: A session opened while the captain was away. Its report said so.

<a id="c75"></a>**c75** (instruction). Quiet mode is for a captain who stays and wants fewer interruptions. On Pi, and where the host already works while the captain is present, /quiet starts nothing because routine wakes are already kept away. Elsewhere it starts the daemon. Ordinary chat does not end it; the captain has to say so, for example with /quiet off.

- [.agents/skills/quiet/SKILL.md:53-57](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/quiet/SKILL.md?plain=1#L53-L57) `ordinary chat is never the exit signal`
- [.agents/skills/quiet/SKILL.md:53-57](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/quiet/SKILL.md?plain=1#L53-L57) `` Only an explicit `/quiet off` ``
- [.agents/skills/quiet/SKILL.md:25-31](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/quiet/SKILL.md?plain=1#L25-L31) `On Pi or pi-signed, enter nothing`
- [docs/supervision-host.md:139-141](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/supervision-host.md?plain=1#L139-L141) `` `/quiet` is a statement that enters nothing ``

<a id="c76"></a>**c76** (instruction). Firstmate updates itself when the captain asks, with /updatefirstmate or in words.

- [AGENTS.md:401](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L401-L401) `` When the captain invokes `/updatefirstmate` or asks to update firstmate, load the `/updatefirstmate` skill. ``

<a id="c77"></a>**c77** (code or document; read, and seen in a run). The update of the main copy only moves forward along the official history. It skips, and reports, a copy that has no remote, cannot fetch, is on another branch or has uncommitted changes.

- [bin/fm-ff-lib.sh:406-438](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-ff-lib.sh?plain=1#L406-L438) `skipped: no origin remote`
- [bin/fm-ff-lib.sh:406-438](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-ff-lib.sh?plain=1#L406-L438) `skipped: fetch failed`
- [bin/fm-ff-lib.sh:406-438](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-ff-lib.sh?plain=1#L406-L438) `skipped: on $cur, expected $default`
- [bin/fm-ff-lib.sh:406-438](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-ff-lib.sh?plain=1#L406-L438) `skipped: dirty working tree`
- [bin/fm-ff-lib.sh:489](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-ff-lib.sh?plain=1#L489-L489) `merge --ff-only "$base"`
- [update-1](runs/2027-01-01.json), 16:18 UTC: The update moved the main copy forward and told the agent to read its instructions again.
- [update-5](runs/2027-01-01.json), 16:18 UTC: A main copy with uncommitted changes was skipped and reported.
- [update-6](runs/2027-01-01.json), 16:18 UTC: A main copy with another branch was skipped and reported.
- [update-7](runs/2027-01-01.json), 16:18 UTC: A main copy with a commit of its own was skipped and reported.
- [update-8](runs/2027-01-01.json), 16:18 UTC: A main copy with an unreachable remote was skipped and reported.
- [update-9](runs/2027-01-01.json), 16:18 UTC: A main copy with no remote was skipped and reported.

<a id="c78"></a>**c78** (code or document; read, and seen in a run). A secondmate's copy that has gone its own way is moved only when a check shows that its changes are already in the official version. If they are not, it is skipped and the script tries to leave a record that the copies need reconciling.

- [bin/fm-ff-lib.sh:454-484](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-ff-lib.sh?plain=1#L454-L484) `divergence_is_redundant "$dir" "$local_rev" "$base_rev"`
- [bin/fm-ff-lib.sh:454-484](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-ff-lib.sh?plain=1#L454-L484) `reset --keep "$base"`
- [bin/fm-ff-lib.sh:454-484](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-ff-lib.sh?plain=1#L454-L484) `reconciliation required (record: $marker)`
- [update-13](runs/2027-01-01.json), 16:18 UTC: A secondmate's copy with a commit of its own was skipped, and a record was left.
- [update-14](runs/2027-01-01.json), 16:18 UTC: Once the official version held the same change, the copy was moved.

<a id="c79"></a>**c79** (code or document; read, and a run differed). New files on disk do not change the instructions that a running agent has already loaded. The update skill says that AGENTS.md and loaded skills are frozen at launch, and that none of the supported AI tools can reload them. In the runs, Claude Code 2.1.358 did send the running agent the changed lines of AGENTS.md with its next message. Loaded skills were not tested.

- [.agents/skills/updatefirstmate/SKILL.md:20](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/updatefirstmate/SKILL.md?plain=1#L20-L20) `frozen from the moment it launched, and no verified harness offers a reload`
- [.agents/skills/updatefirstmate/SKILL.md:21-22](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/updatefirstmate/SKILL.md?plain=1#L21-L22) `A re-read cannot substitute`
- [compaction-1](runs/2027-01-01.json), 16:18 UTC, **differed**: A line was added to AGENTS.md on disk. With the next message Claude Code told the running agent, unasked, that the file had changed and showed it the line.
- [update-4](runs/2027-01-01.json), 16:18 UTC, **differed**: Before the agent had read anything again, Claude Code itself had sent it the changed lines of AGENTS.md.

<a id="c80"></a>**c80** (code or document; read, and partly seen in a run). So the update script lists for restart every live secondmate that is now on the new version, even one that already had it, because launch settings cannot be seen in a file comparison. One whose AI tool cannot prove a restart is listed for a message to re-read instead. The agent is told to act on both lists.

- [bin/fm-update.sh:37-43](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-update.sh?plain=1#L37-L43) `current behavior, so an ALREADY-CURRENT home restarts too.`
- [bin/fm-update.sh:51-53](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-update.sh?plain=1#L51-L53) `honest re-read steer and is reported as a nudge, never as a reload.`
- [.agents/skills/updatefirstmate/SKILL.md:60-67](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/updatefirstmate/SKILL.md?plain=1#L60-L67) `**Restart every second mate the updater named.**`
- [secondmate-restart-1](runs/2027-01-01-with-tmux.json), 17:34 UTC: The update found nothing new. It listed the running secondmate for a restart all the same.
- [secondmate-restart-2](runs/2027-01-01-with-tmux.json), 17:34 UTC: With an AI tool on record that firstmate cannot restart a secondmate on, the same secondmate was listed for a message instead.

<a id="c81"></a>**c81** (code or document; read, and partly seen in a run). The restart script first asks each secondmate to write down the open work that exists only in its conversation. It restarts one only after it answers. If no answer comes in 900 seconds, by default, that secondmate is not restarted and is asked to re-read its instructions.

- [bin/fm-secondmate-restart.sh:22-34](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-secondmate-restart.sh?plain=1#L22-L34) `The gate is that answer, never a wall clock`
- [bin/fm-secondmate-restart.sh:98](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-secondmate-restart.sh?plain=1#L98-L98) `PERSIST_WAIT=${FM_SECONDMATE_PERSIST_WAIT:-900}`
- [bin/fm-secondmate-restart.sh:353-364](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-secondmate-restart.sh?plain=1#L353-L364) `so its conversation was not spent`
- [secondmate-restart-3](runs/2027-01-01-with-tmux.json), 17:35 UTC: The secondmate was asked to write down its open work. It did not answer, and the limit was set to 20 seconds. It was not restarted and was sent a message to read its instructions again.
- [secondmate-restart-4](runs/2027-01-01-with-tmux.json), 17:35 UTC: The next time it answered after 20 seconds. It was restarted then, and not before.

<a id="c82"></a>**c82** (instruction; read, and partly seen in a run). The main agent is not restarted. When AGENTS.md, bin/ or its skills changed, the update script says so and the agent is told to read AGENTS.md again.

- [.agents/skills/updatefirstmate/SKILL.md:55-57](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/updatefirstmate/SKILL.md?plain=1#L55-L57) `**Re-read AGENTS.md if your own instructions changed.**`
- [.agents/skills/updatefirstmate/SKILL.md:55-57](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/updatefirstmate/SKILL.md?plain=1#L55-L57) `` **Read `AGENTS.md` now** ``
- [bin/fm-update.sh:244-246](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-update.sh?plain=1#L244-L246) `echo "reread-firstmate: $reread_firstmate"`
- [update-1](runs/2027-01-01.json), 16:18 UTC: The update moved the main copy forward and told the agent to read its instructions again.
- [update-2](runs/2027-01-01.json), 16:18 UTC: The main session was not restarted: the same process still owned the home.

<a id="c83"></a>**c83** (code or document; read, and a run differed). At each full session start that holds the lock, and where it is safe, the secondmates' copies are moved to the version the main copy is on, without contacting the official source. A running secondmate whose instructions changed is asked to re-read them. In a run, a secondmate whose home was a separate clone was skipped, because the new version was not in that clone.

- [bin/fm-bootstrap.sh:377-386](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-bootstrap.sh?plain=1#L377-L386) `primary checkout's current default-branch commit. The local path is purely`
- [bin/fm-bootstrap.sh:377-386](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-bootstrap.sh?plain=1#L377-L386) `Startup sends reread nudges only for RUNNING secondmates whose instruction`
- [update-11](runs/2027-01-01.json), 16:18 UTC, **differed**: The secondmate's home was a separate clone, as firstmate's own script makes one at a given path. The start could not move it, because the new version was not in that clone, and said so.
- [update-12](runs/2027-01-01.json), 16:18 UTC: With the new version fetched into that clone by hand, the next start moved its copy to it.

<a id="c84"></a>**c84** (code or document). For its other tools, firstmate has an optional check that reports available updates. It installs nothing.

- [bin/fm-tool-update-check.sh:11-17](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-tool-update-check.sh?plain=1#L11-L17) `` `arm` writes ``
- [bin/fm-tool-update-check.sh:38-42](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-tool-update-check.sh?plain=1#L38-L42) `What this script never does: it reports, and it repairs nothing.`

<a id="c85"></a>**c85** (code or document). When a worker's log says a question to the captain is settled but the backlog still holds the task, reading the wake queue prints a notice about it. Nothing is closed automatically; the agent decides which record is right.

- [.agents/skills/session-start-recovery/SKILL.md:26](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/session-start-recovery/SKILL.md?plain=1#L26-L26) `nothing is closed for you`
- [AGENTS.md:268](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L268-L268) `as a contradiction between two records of one captain call, never as proof the captain ruled`

<a id="c86"></a>**c86** (code or document). On Pi, a new session stores a fingerprint of AGENTS.md. After a compaction, if the file has changed since, or the fingerprint is missing or belongs to another session, the whole current file is printed and declared to replace the old one.

- [bin/fm-session-start.sh:625-646](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-session-start.sh?plain=1#L625-L646) `pi:compact|pi-signed:compact) ;;`
- [bin/fm-session-start.sh:625-646](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-session-start.sh?plain=1#L625-L646) `current_hash=$(hash_file_sha256 "$FM_ROOT/AGENTS.md"`
- [bin/fm-session-start.sh:651-658](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-session-start.sh?plain=1#L651-L658) `The complete on-disk AGENTS.md below supersedes the instruction copy this session`

<a id="c87"></a>**c87** (code or document; read, and partly seen in a run). The other AI tools do not get that refresh. A comment says Claude reads the file afresh on a reset and that Codex has no way to deliver it in its interactive screen.

- [bin/fm-session-start.sh:636-646](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-session-start.sh?plain=1#L636-L646) `working Firstmate delivery path arrive here. Claude fresh-reads on reset, and`
- [bin/fm-session-start.sh:636-646](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-session-start.sh?plain=1#L636-L646) `*) return 1 ;;`
- [compaction-3](runs/2027-01-01.json), 16:18 UTC: After /compact Claude Code sent the agent AGENTS.md as it was on disk, with the new line.
- [compaction-6](runs/2027-01-01.json), 16:18 UTC: After /clear Claude Code sent the agent AGENTS.md as it was on disk, with the new line.

<a id="c88"></a>**c88** (code or document). Copies of projects are refreshed from their remotes at session start and after merges. A copy with local changes or its own commits is reported as STUCK and left alone.

- [docs/architecture.md:486-489](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/architecture.md?plain=1#L486-L489) `refresh remote-backed project clones when the clone is safe to move`
- [docs/architecture.md:486-489](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/architecture.md?plain=1#L486-L489) `` are reported as `STUCK:` with their behind count and left untouched ``

<a id="c89"></a>**c89** (code or document). A guard script, called by the supervision scripts, warns if firstmate's own main copy has been left on a work branch. It only warns and never blocks.

- [bin/fm-guard.sh:2-7](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-guard.sh?plain=1#L2-L7) `non-default branch, because that means firstmate-on-itself work landed in the`
- [bin/fm-guard.sh:47](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-guard.sh?plain=1#L47-L47) `Always exits 0: the guard warns, it never blocks.`

<a id="c90"></a>**c90** (instruction). The agent is told to keep notes free of things that go out of date, such as temporary paths and version numbers.

- [AGENTS.md:375](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L375-L375) `Keep free-form notes free of temporary paths, moving versions, ephemeral identifiers, and copied state that will rot.`

<a id="c91"></a>**c91** (code or document). In normal mode the watcher keeps routine events of ordinary workers away from the agent. In general it ignores an event without a stated need when it has evidence that the worker is still working, or when a quiet worker has declared that it is waiting, which it checks again later. The first notice of such a wait still wakes the agent, and so does everything else. An idle secondmate counts as healthy.

- [bin/fm-watch.sh:3-13](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-watch.sh?plain=1#L3-L13) `and keeps blocking; it queues and exits only for actionable wakes.`
- [bin/fm-watch.sh:3-13](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-watch.sh?plain=1#L3-L13) `separate idle absorb case and re-surfaces only on its long bounded cadence`
- [bin/fm-watch.sh:3-13](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-watch.sh?plain=1#L3-L13) `The no-verb signal and stale path is absorb-only-on-positive-evidence`
- [bin/fm-watch.sh:3062-3071](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-watch.sh?plain=1#L3062-L3071) `An idle secondmate endpoint is healthy by design`

<a id="c92"></a>**c92** (code or document). On Pi, the branch gets a new conversation with every main session, so that an old rule in a long thread cannot outweigh the current one. Within one main session it keeps the same conversation, even when its model changes.

- [docs/pi-supervision-branch.md:152-155](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/pi-supervision-branch.md?plain=1#L152-L155) `The branch conversation lasts for exactly one main session.`
- [docs/pi-supervision-branch.md:152-155](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/pi-supervision-branch.md?plain=1#L152-L155) `where a superseded rule could still outweigh today's`
- [docs/pi-supervision-branch.md:157-158](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/pi-supervision-branch.md?plain=1#L157-L158) `Only such a rebuild continues that session's own conversation`

<a id="c93"></a>**c93** (code or document). The supervision host keeps one conversation for at most 20 turns by default. It also starts a new one for each main session, for a changed engine or model, and after a turn that failed.

- [bin/fm-supervision-host.sh:219](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-supervision-host.sh?plain=1#L219-L219) `FM_SUPERVISION_HOST_ROTATE_TURNS:-}" 20`
- [bin/fm-supervision-host.sh:729-745](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-supervision-host.sh?plain=1#L729-L745) `[ "$turns" -lt "$ROTATE_TURNS" ]`
- [bin/fm-supervision-host.sh:1000-1002](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-supervision-host.sh?plain=1#L1000-L1002) `conversation, so whatever went wrong in this one is not carried forward.`

<a id="c94"></a>**c94** (instruction). A worker that is low on context is not treated as stuck. The agent is told that modern AI tools compact their own context and carry on.

- [.agents/skills/stuck-crewmate-recovery/SKILL.md:80](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/stuck-crewmate-recovery/SKILL.md?plain=1#L80-L80) `A low context reading is not wedging; modern harnesses auto-compact and keep going.`

<a id="c95"></a>**c95** (instruction). /stow is the clean-up before a deliberate reset. The agent writes down what exists only in the conversation and trims the memory files. The captain starts it; the skill also suggests it before a compaction or from time to time. Started in the main home, it goes on to every secondmate.

- [.agents/skills/stow/SKILL.md:13](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/stow/SKILL.md?plain=1#L13-L13) `Sweep this session for durable knowledge and open-work record state that exist only in conversation`
- [AGENTS.md:157](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L157-L157) `` When the captain invokes `/stow`, load the `stow` skill ``
- [docs/architecture.md:509](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/architecture.md?plain=1#L509-L509) `` Use `/stow` before an intentional reset ``
- [.agents/skills/stow/SKILL.md:3](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/stow/SKILL.md?plain=1#L3-L3) `before a session reset or context compaction, or periodically`
- [.agents/skills/stow/SKILL.md:277](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/stow/SKILL.md?plain=1#L277-L277) `` every `/stow` cascades to every registered secondmate ``

<a id="c96"></a>**c96** (instruction). Memory entries age. By default an operational fact not confirmed for 30 days, or a short-lived one for 7, must be confirmed again or archived. The captain's preferences do not age.

- [.agents/skills/stow/SKILL.md:37-39](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/stow/SKILL.md?plain=1#L37-L39) `greater than or equal to 30 days since its last-reinforced date is stale`
- [.agents/skills/stow/SKILL.md:37-39](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/stow/SKILL.md?plain=1#L37-L39) `greater than or equal to 7 days since its last-reinforced date is stale`
- [.agents/skills/stow/SKILL.md:45](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/stow/SKILL.md?plain=1#L45-L45) `because preferences and authority boundaries do not age`

<a id="c97"></a>**c97** (instruction). To confirm an entry, the agent must name evidence from this session. That the entry sounds right does not count.

- [.agents/skills/stow/SKILL.md:99](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/stow/SKILL.md?plain=1#L99-L99) `reinforcement requires independent evidence from this session that you can name in the receipt`

<a id="c98"></a>**c98** (instruction). Ageing happens only when someone runs /stow.

- [.agents/skills/stow/SKILL.md:55](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/stow/SKILL.md?plain=1#L55-L55) `Decay advances only when a pass runs`

<a id="c99"></a>**c99** (instruction). A stale entry is moved to an archive file that is never loaded at start-up. It is not deleted.

- [.agents/skills/stow/SKILL.md:134](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/stow/SKILL.md?plain=1#L134-L134) `Stale never means deleted`
- [.agents/skills/stow/SKILL.md:134](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/stow/SKILL.md?plain=1#L134-L134) `append-only, never-injected cold tier`

<a id="c100"></a>**c100** (code or document). The three memory files loaded at start-up share a budget of 7500 estimated tokens by default. A script measures it, counting one token for every 3 bytes, rounded up.

- [bin/fm-startup-memory-budget-lib.sh:12](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-startup-memory-budget-lib.sh?plain=1#L12-L12) `FM_STARTUP_MEMORY_BUDGET_DEFAULT="7500"`
- [bin/fm-startup-memory-budget-lib.sh:147-160](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-startup-memory-budget-lib.sh?plain=1#L147-L160) `tokens=$((bytes / 3))`
- [bin/fm-startup-memory-budget.sh:7-9](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-startup-memory-budget.sh?plain=1#L7-L9) `data/captain.md, data/captain-shared.md, and data/learnings.md together.`

<a id="c101"></a>**c101** (instruction). If the files are still over budget after a /stow pass, the agent must ask the captain to decide; it may not simply accept the excess.

- [.agents/skills/stow/SKILL.md:119-126](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/stow/SKILL.md?plain=1#L119-L126) `Finish at or below the effective budget, or open a concrete captain decision before ending the pass.`
- [.agents/skills/stow/SKILL.md:119-126](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/stow/SKILL.md?plain=1#L119-L126) `Never end a pass over budget as an accepted exception.`

<a id="c102"></a>**c102** (code or document). An optional daily check reports when the memory or instruction files have grown or passed the budget. It has to be switched on, and it only recommends a review.

- [bin/fm-startup-growth-check.sh:10-12](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-startup-growth-check.sh?plain=1#L10-L12) `` `check` evaluates at most once every 86400 seconds, one daily evaluation. ``
- [docs/configuration.md:672-690](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/configuration.md?plain=1#L672-L690) `A home can arm a lightweight daily growth monitor`
- [docs/configuration.md:672-690](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/configuration.md?plain=1#L672-L690) `A reported review need is only a recommendation, not cleanup authority.`
