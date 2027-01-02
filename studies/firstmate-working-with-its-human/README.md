# How firstmate works with its human

[firstmate](https://github.com/kunchenguid/firstmate) is a tool in which one AI agent directs several others that write code. The person it works for is the *captain*. The *main agent*, which this study also calls firstmate, talks to the captain. Each *worker* does one task in its own copy of a project. This study is about the captain's side: what they do and when, what happens when a request is unclear, how much firstmate decides alone, how it reports back, and when it asks for help.

It describes one version of firstmate, commit [`6407052`](https://github.com/kunchenguid/firstmate/tree/6407052f4c521e39401ce2305dfa45d201249827). It comes from reading the source, and for 17 of its 107 claims also from [running its scripts](#what-the-runs-showed). Each statement links to a numbered claim at the end, with the exact lines behind it. Terms are explained under [Words used here](#words-used-here). The companion studies follow [a single task](../firstmate-work-handling/), [the long-running session](../firstmate-long-running-sessions/), [the agreements between agents and tools](../firstmate-protocols/), [its use of models](../firstmate-model-use/), [how it checks its own work](../firstmate-verification/), [trust and security](../firstmate-trust-and-security/), [what a person can see of it, and how its prompts are tested](../firstmate-observability-and-testing/) and [its prompts](../firstmate-prompts/).

**Most of what follows is instruction.** Firstmate is mainly a set of written rules that an AI model is told to follow. A claim marked *instruction* is such a rule. Code may support a part of it, but does not enforce it. 68 of the 107 claims are of that kind. No model ran for this study, so it can say what firstmate is told to do, and not how well a model obeys.

## The short answer

- **What the person does.** They write requests in a chat, answer questions, and say when to merge [[c5]](#c5) [[c6]](#c6). They need not talk to the workers [[c1]](#c1).
- **When a request is unclear.** Firstmate goes ahead if one reading is likely enough, and otherwise asks one short question [[c17]](#c17) [[c18]](#c18).
- **What it decides alone.** How to do the work, and when to start it [[c30]](#c30). Merging needs the captain's word, unless they switched on a setting for that project [[c33]](#c33) [[c34]](#c34).
- **How it reports.** It tells the result and not the process, and stays silent while nothing needs the captain [[c71]](#c71) [[c75]](#c75).
- **When it asks for help.** When a decision is the captain's, or when its own remedies are used up [[c74]](#c74) [[c88]](#c88). The question then waits for as long as it takes [[c89]](#c89) [[c96]](#c96).

The clearest gap is that the rule about merging is not checked. The scripts merge a finished change without asking whether the captain approved it [[c39]](#c39) [[c40]](#c40). See [Weak points](#weak-points).

## What the runs showed

On 1 January 2027 firstmate's own scripts ran in throwaway homes, called directly and without a model. So the runs show what the code allows, and not what an agent would choose. Two records, [one of the landing, leaving and starting scripts](runs/2027-01-01.json) and [one of held questions](runs/2027-01-01-holds.json), hold 27 observations, each with its time and evidence.

| Tried | What happened |
| --- | --- |
| Landing a local branch with yolo off and no approval recorded | It landed [[c39]](#c39). |
| Merging a pull request with yolo off and no approval recorded | It was merged [[c40]](#c40). |
| The same while the captain is away, with parting words about something else | It was merged [[c61]](#c61). |
| Merging with a failing check | Refused. Naming the check let it through, and while away that was refused too [[c42]](#c42). |
| The helper landing a local branch | Refused [[c52]](#c52). |
| Leaving with words that include a forbidden order | The record was written at once with the words as given [[c57]](#c57) [[c58]](#c58). |
| Landing a branch while the catch-up after a return was still open | It landed [[c69]](#c69). |
| Starting a worker with blanks in its instructions, or without saying whether yolo is on | Both were refused [[c26]](#c26) [[c36]](#c36). |
| Merging or landing a task that is held for the captain | Refused, also while away with parting words that asked for the merge. After an answer that released the hold, it went through [[c41]](#c41) [[c61]](#c61). |
| Answering a held task with a no | The branch landed afterwards, both when the answer was given with the option to release and when it closed the task. The script stores the words and does not read them [[c92]](#c92) [[c41]](#c41). |
| Lifting a hold with the general backlog command, without an answer | Firstmate's wrapper added no check. With the stand-in described below, the hold was lifted and the branch landed [[c41]](#c41). |
| Answering a question with no file, an empty one or one over 8192 bytes, or closing it on evidence when the captain had asked for no check | All were refused, and the question stayed open [[c92]](#c92). |
| A status that says "answered" while the backlog still holds the question | Firstmate was shown the contradiction, and the question stayed open [[c98]](#c98). |

GitHub was a stand-in from firstmate's own tests, and the homes for the first record had no backlog.

**The backlog was a stand-in too.** Holds live in a separate tool, tasks-axi, which could not be installed here. This repository's [lab](../../lab/src/backlog.rs) stood in for it, written from what firstmate's scripts and tests expect. So the second record shows what firstmate's own scripts do with a hold, and nothing about the real tool.

To run them again, which takes under a minute: `runs/scripts.sh <firstmate source> <record file>` and `runs/holds.sh <firstmate source> <record file> [<lab>]`. They need `bash`, `git`, `jq` and `ps`. The second also needs `perl`, and uses the installed tasks-axi, or the lab if its program is named (`cargo build -p lab` makes `target/debug/lab`).

## What the person does, and when

| When | What the captain does |
| --- | --- |
| First start | Approves the installation of missing tools [[c7]](#c7). |
| Adding a project | Confirms its source, its name, how changes are delivered and how far firstmate may act alone. Firstmate proposes a default for each [[c8]](#c8). |
| Creating a GitHub repository, or removing a project | Gives explicit consent [[c9]](#c9) [[c10]](#c10). |
| Any time | Writes a request. One message can hold several [[c6]](#c6). |
| While work goes on | Changes the request if they like. Their words go to the worker [[c12]](#c12). Once the pipeline is checking the work, a new wish usually becomes later work [[c13]](#c13). |
| When asked | Answers a question. "Later" is an answer too [[c93]](#c93). |
| When work is ready | Looks at the link and says whether to merge [[c78]](#c78) [[c33]](#c33). |
| Leaving | Types /afk, with or without instructions [[c57]](#c57). |
| Coming back | Writes anything. The first ordinary message ends the absence [[c67]](#c67). |

Six skills work as commands for the captain: /afk, /quiet, /ahoy, /bearings, /updatefirstmate and /stow [[c11]](#c11). Two ask for an account of things. /bearings gives the whole current picture [[c83]](#c83), and /ahoy tells what happened since their last message and then takes them through open decisions one by one [[c84]](#c84).

There are side doors. The captain can type straight into a worker's terminal, and firstmate treats that as authoritative [[c4]](#c4). They can leave a note while firstmate is busy [[c14]](#c14). If they switch it on, they can also ask from X or Discord, where firstmate may do ordinary work and answer in public, but not anything destructive [[c15]](#c15). Speech, email and a status command are further ways in [[c103]](#c103).

What firstmate learns about the captain's taste goes into a file that every new session reads [[c16]](#c16).

## When a request is unclear

Firstmate is told to ask seldom, and to ask about one thing at a time.

1. **Which project?** It works this out from the message, the conversation, the list of projects and the code. One confident match is enough, and it names the project as it starts. Otherwise it asks [[c17]](#c17).
2. **Is anything to be built?** A question gets an answer and not a change [[c20]](#c20). If it is unclear whether the captain wants something built, firstmate answers and may ask one question [[c18]](#c18).
3. **Is enough known?** An investigation comes first only if something unknown could change whether or what to build [[c19]](#c19). Reports that exist are read before a new one is ordered [[c21]](#c21).
4. **How carefully?** When it is unsure how much checking a change needs, more is chosen [[c25]](#c25).
5. **What exactly did they say?** The captain's words and firstmate's own additions go into separate parts of the worker's instructions [[c26]](#c26). Firstmate may not widen the request [[c27]](#c27), and the pipeline is given only the captain's part as the goal [[c28]](#c28).

If a doubt appears later, the worker writes down the options and stops [[c29]](#c29). Firstmate answers if it can, and otherwise asks the captain [[c48]](#c48) [[c49]](#c49).

An order that conflicts with firstmate's own rules wins, if it is explicit and concrete. If its reach is unclear, firstmate asks [[c23]](#c23). It may also object, with evidence [[c24]](#c24).

The study found no rule that firstmate should tell the captain how it understood an ordinary request before the work starts, apart from naming the project. Only the words given with /afk are said back [[c59]](#c59).

## How much it may decide alone

The principle is that autonomy exists only where the captain granted it [[c31]](#c31). "None found" means that the study found no code that enforces the rule itself.

| Step | Who decides | What the code does about it |
| --- | --- | --- |
| Starting work that was asked for | Firstmate, at once | It enforces a limit for a project, if one is set [[c30]](#c30). |
| Small technical choices, and a simple way to do a job | Firstmate [[c22]](#c22) [[c48]](#c48) | None found |
| Less checking than the project's setting | Firstmate, with a reason | Against a fixed setting the script prints a notice and goes on. Under the default setting it prints nothing [[c37]](#c37). |
| More checking than the chosen path has | The captain [[c38]](#c38) | None found |
| Answering a pipeline question | Firstmate if the answer follows from the request, otherwise the captain [[c47]](#c47) [[c49]](#c49) | The helper is refused while the captain is there [[c52]](#c52). |
| Merging, yolo off | The captain [[c33]](#c33) | It stops the merge only if firstmate recorded a hold [[c41]](#c41). |
| Merging, yolo on | Firstmate, if checks pass and the change is within the request [[c34]](#c34) | The merge scripts enforce the checks on GitHub [[c40]](#c40), and do not look at the setting. |
| Merging with a failing check on GitHub | The captain, naming the check | The check must be named, and it is refused while they are away [[c42]](#c42). |
| Discarding unfinished work | The captain | For a change the script wants --force, and does not ask who approved it [[c53]](#c53). |
| Anything destructive, irreversible or security-sensitive | The captain, whatever yolo says [[c35]](#c35) | No general check found. The merge script wants an extra option to bypass protection or delete a branch [[c106]](#c106). |
| Changing a project directly | Nobody, apart from named routines and exact exceptions [[c32]](#c32) | Not studied here |
| A weaker model to save money | The captain [[c56]](#c56) | None found |
| Finding its own work | Nobody, unless the captain switched that on [[c55]](#c55) [[c54]](#c54) | None found |

Yolo is the only lasting permission to merge. It is set per project, is off by default, and changes nothing else [[c34]](#c34) [[c47]](#c47). Firstmate reports each merge it makes this way in one line [[c46]](#c46).

A label does not widen the job. A finding marked "security" is evidence about the finding, and no reason to do more than was asked [[c50]](#c50). Workers may not use the pipeline's option that says yes to everything [[c51]](#c51).

### While the captain is away

Being away is not meant to give firstmate more power [[c60]](#c60). It changes what happens at a decision: the question waits, or the captain's parting words answer it.

- The words are stored as written, and no program reads them [[c58]](#c58). Firstmate says back what it took them to mean, and does not wait for a yes [[c59]](#c59).
- It uses the words only where they plainly name the event and the action. Routine work goes on. In doubt the matter waits. Some actions stay forbidden whatever the words say [[c63]](#c63).
- The merge script allows any change with passing checks, unless its task is held. Which one was meant is the model's judgement [[c61]](#c61). It is unclear whether yolo still counts while the captain is away [[c62]](#c62).
- A new task is refused once four are open, unless the captain set another number [[c65]](#c65).
- Landing a local branch always waits for the return, even if the words ask for it [[c101]](#c101).
- Each action is logged with the sentence it was based on [[c64]](#c64).

## How it reports back

**What it says.** Each message gives the result, what follows from it and the next decision. Internal words are translated [[c71]](#c71), and a worker's report is never passed on as it is [[c72]](#c72). The last message of a turn must make sense alone [[c73]](#c73). Failure is said plainly [[c79]](#c79).

**When it speaks.** Six things go to the captain at once [[c74]](#c74):

- work that is ready for review
- the findings of an investigation
- a pipeline question that needs them
- a real blocker or failure, once the remedies are used up
- anything destructive, irreversible or security-sensitive
- a login that is needed.

Retries, automatic fixes and routine progress are not reported, and the rest waits for the next reply [[c75]](#c75). Silence must never hide a failure, a decision or a risk [[c80]](#c80).

**How news reaches it.** Where a helper runs, which is so by default on Claude and Pi [[c100]](#c100), it sorts events into routine ones and ones for the captain. In real doubt it chooses the captain [[c81]](#c81). An event for the captain is shown to the main agent again until it confirms that it has dealt with it [[c82]](#c82).

**What finished work looks like.** A full link, a short summary and, where the pipeline gave one, a risk level [[c78]](#c78) [[c77]](#c77). On an optional visual board the captain can choose "Merge now", which counts as their word [[c45]](#c45).

**After an absence.** A script prints one report from the records. It begins with whether supervision itself worked, then gives the captain's own instructions and what was done under them, and then what waits for them [[c68]](#c68).

**With fewer messages.** In quiet mode the captain stays and hears less. Decisions and failures still come through [[c70]](#c70). A display setting, /calm, hides the machinery in the conversation [[c102]](#c102).

One failure shaped this part. In September 2026 four results from secondmates never reached the captain, because they were written in a chat that nobody reads. Now scripts report the facts that they have on record [[c85]](#c85).

## When it asks for help

A problem climbs one step at a time.

1. **The worker** stops when it meets the same obstacle twice, or a decision above its level [[c29]](#c29).
2. **Firstmate** looks, answers what the instructions already answer, redirects the worker, and relaunches it. After a second failed relaunch it tells the captain [[c88]](#c88).
3. **The captain** is asked when the next step needs a review, an approval, a merge or a choice of design [[c76]](#c76).

A request for help must make sense alone. It gives the evidence, what follows from it, the options and a recommendation [[c86]](#c86). A pipeline question also has to name the smallest alternative that needs no extension of the request [[c87]](#c87).

**The question is kept.** It becomes a task that is held for the captain [[c89]](#c89). An agent and not a script decides that something is a question for them [[c90]](#c90). An investigation cannot be cleaned up until firstmate has recorded which of its questions are held, or that there are none [[c91]](#c91), and clean-up never closes a question [[c95]](#c95). The captain's own words are recorded as the answer [[c92]](#c92). If a status log says that it was answered and the backlog still holds it, firstmate is shown this and nothing is closed [[c98]](#c98).

**Then it waits.** There is no deadline, and nothing decides in the captain's place. Open questions from workers are listed each time firstmate reads its queue [[c105]](#c105). A worker whose question was handed to the captain is also looked at every four hours, but only while the captain is there [[c96]](#c96). After 14 days a question without a date moves from the list of what needs the captain to the list of what comes next [[c97]](#c97).

**By default it does not reach out.** A captain who is away is told at the start that what needs them waits [[c66]](#c66). Only a request made on X or Discord gets follow-ups there [[c104]](#c104). The one built-in alarm outside the session is for broken delivery and not for questions, and it does not exist during an absence on Claude with default settings [[c99]](#c99).

## Why it is built this way

*Stated* means that the authors give the reason. *Evidenced* means that the source shows it without saying so. *Inferred* means that it is this study's reading.

**One person to talk to.** The captain talks to the main agent and to nobody else.

- Instead of: Let the captain talk to each worker's session directly.
- Cost: The captain follows one conversation. Everything they hear has passed through one agent's reading, so a wrong reading there reaches them too.
- Cost of changing it: High (inferred): the workers' instructions, the reports and the records all assume it.
- Reason: *stated*. "Without a first mate, parallel agent sessions force constant context-switching: the captain juggles a long list of sessions" ([VISION.md:12](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/VISION.md?plain=1#L12-L12)) [[c1]](#c1) [[c2]](#c2) [[c72]](#c72)

**The main agent does no project work.** Even a one-line change goes to a worker.

- Instead of: Let the main agent make small changes itself.
- Cost: The main agent stays free to answer. A tiny change costs a whole worker.
- Cost of changing it: Low (inferred): it is a rule in the instructions, and an approved exception already exists.
- Reason: *stated*. "even the smallest change is a worker's job, because trivial is a guess and command attention does not scale." ([VISION.md:25](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/VISION.md?plain=1#L25-L25)) [[c3]](#c3) [[c32]](#c32)

**Keep the captain's words apart.** The captain's request and firstmate's own build notes go into separate parts of a worker's instructions.

- Instead of: Write one merged description of the task.
- Cost: A reviewer measures the work against what the captain asked. The agent has to sort its own additions from the request each time.
- Cost of changing it: Medium (inferred): the start script and the pipeline rules depend on the two parts.
- Reason: *evidenced*. "because the reviewer treats that subsection as acceptance criteria." ([AGENTS.md:383](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L383-L383)) [[c26]](#c26) [[c27]](#c27) [[c28]](#c28)

**Ask little.** With one confident reading the agent goes ahead. Otherwise it asks one short question.

- Instead of: Ask for confirmation before every task. Never ask, and always guess.
- Cost: Short requests work and the captain is seldom interrupted. A confident wrong reading is found only in the result.
- Cost of changing it: Low (inferred): it is a rule in the instructions.
- Reason: *inferred*. [[c17]](#c17) [[c18]](#c18) [[c23]](#c23)

**Autonomy is a grant.** Merging alone is off for each project until the captain switches it on.

- Instead of: Merge on passing checks by default. Judge by the size of the change.
- Cost: Nothing lands because the agent thought that it was fine. The captain has to answer for every change unless they set the option.
- Cost of changing it: Low (inferred): it is one setting per project.
- Reason: *evidenced*. "new capability ships as an option to enable, never as behavior that assumes consent." ([VISION.md:23](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/VISION.md?plain=1#L23-L23)) [[c31]](#c31) [[c33]](#c33) [[c34]](#c34)

**The worker never answers its own question.** A pipeline question goes to firstmate, or through it to the captain.

- Instead of: Let the worker decide. Use the pipeline's option that answers everything.
- Cost: Somebody who did not write the code judges the question. The work waits for that answer.
- Cost of changing it: Low (inferred): it is a rule in the workers' instructions.
- Reason: *evidenced*. "It auto-resolves every gate including ask-user findings with no escalation, and answering your own ask-user finding is a hard rule violation." ([bin/fm-dod-lib.sh:380](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-dod-lib.sh?plain=1#L380-L380)) [[c47]](#c47) [[c51]](#c51)

**In doubt, tell the captain.** When it is unsure whether an event matters, the helper passes it on.

- Instead of: Stay silent unless sure.
- Cost: Some messages will be needless. Few that matter should be lost.
- Cost of changing it: Low (inferred): it is one line of the helper's instructions.
- Reason: *stated*. "When genuinely in doubt, choose captain: a spurious escalation costs a glance, a swallowed one costs trust." ([bin/fm-branch-prompt.sh:91](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-branch-prompt.sh?plain=1#L91-L91)) [[c81]](#c81) [[c75]](#c75)

**A question is a held task.** An open question for the captain is an ordinary task with a hold, and not a record of its own kind.

- Instead of: Keep a separate list of decisions. Leave questions in the chat.
- Cost: A question outlives the conversation, and every report finds it in one place. The agent must remember to create the hold.
- Cost of changing it: High (inferred): the merge scripts, the clean-up and the reports read it. An older separate kind of record is still supported.
- Reason: *evidenced*. "decisions pending, and the captain's preferences live in durable records, never in chat memory." ([VISION.md:43](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/VISION.md?plain=1#L43-L43)) [[c89]](#c89) [[c95]](#c95) [[c97]](#c97)

**Typing /afk is the permission.** The absence starts at once. What the agent understood is said afterwards.

- Instead of: Read the plan back and wait for a yes.
- Cost: The captain can leave straight away. A misunderstanding may not be seen until they return.
- Cost of changing it: Low (inferred): a waiting step existed before and was removed.
- Reason: *stated*. "because the captain who typed /afk may not look at the screen again." ([bin/fm-afk-contract.sh:29](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-afk-contract.sh?plain=1#L29-L29)) [[c57]](#c57) [[c59]](#c59)

**No program reads the captain's words.** Scripts store the parting words and check only what needs no reading.

- Instead of: Turn the words into a list of permissions.
- Cost: The captain can write as they like. Whether a merge was the one they meant rests on a model's judgement.
- Cost of changing it: Medium (inferred): an earlier version kept a list of permitted merges, which the scripts no longer use.
- Reason: *evidenced*. "A rigid script must never adjudicate meaning, and intelligence must never be spent on what a script can do exactly and repeatably." ([VISION.md:35](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/VISION.md?plain=1#L35-L35)) [[c58]](#c58) [[c61]](#c61) [[c90]](#c90)

**No reminders to an absent captain.** While the captain is away nothing looks again at a question held for them.

- Instead of: Look at it every few hours, as when they are there.
- Cost: No work is wasted on a question that nobody can answer. The question waits until they return, however long that is.
- Cost of changing it: Low (inferred): it is one condition in the watcher.
- Reason: *stated*. "there is nobody to answer it, the return brief lists it, and a recheck would only churn" ([bin/fm-watch.sh:409-410](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-watch.sh?plain=1#L409-L410)) [[c96]](#c96) [[c66]](#c66) [[c68]](#c68)

**Scripts report a secondmate's facts.** The script that records a result also reports it upwards.

- Instead of: Remind the secondmate to report.
- Cost: A result no longer depends on a model's memory. Each kind of result needs its own code.
- Cost of changing it: Medium (inferred): each kind of result has its own place in the scripts.
- Reason: *stated*. "because every one of them depended on the mate model remembering to write one line." ([docs/secondmate-parent-channel.md:14](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/secondmate-parent-channel.md?plain=1#L14-L14)) [[c85]](#c85)

## Weak points

Each has the strongest defence the study could find.

1. **The captain's word to merge is not checked** (severity major, impact high, effort to fix moderate). With yolo off, the scripts merged a pull request and landed a local branch with no approval recorded [[c40]](#c40) [[c39]](#c39). They stop a task that is held for the captain, but the words of the answer do not matter: in the runs the branch landed after a no, whether that no released the task or closed it. It also landed after the hold was lifted by a command that records no answer [[c41]](#c41) [[c92]](#c92). The only authority they know is whether the captain is there or away [[c43]](#c43). Firstmate has to create the hold, and the study found no instruction to do so for every finished change. What it found are steps for lifting a hold that exists [[c45]](#c45) [[c41]](#c41). So the first promise to the captain rests on a model obeying a rule.
   *Defence:* Where the code can see that a person's approval would be faked, on the Gerrit forge, it refuses [[c44]](#c44). A general rule says to hold pending decisions that are worth tracking [[c107]](#c107). The rule about merging is short, comes second among the hard rules and is repeated where merging is explained [[c33]](#c33) [[c34]](#c34). Code does stop the helper, which acts while nobody is looking [[c52]](#c52), and a failing check [[c42]](#c42). A script could not tell a real approval from one that the same agent wrote down.
2. **A wrong reading of a request shows late** (severity major, impact medium, effort to fix low). Firstmate goes ahead on one confident reading and names only the project [[c17]](#c17). The captain is not shown what it wrote down as their request, so a confident mistake is found in the finished change. The words given with /afk are said back [[c59]](#c59), which shows that the authors know the technique.
   *Defence:* Nothing lands without the captain's word by default [[c33]](#c33), so a mistake costs work and not damage. The request is kept in the captain's own words [[c26]](#c26) [[c27]](#c27). Asking for approval of every plan would bring back the interruptions that firstmate is meant to end. Saying the reading in one line, without waiting, would avoid that.
3. **A question can wait without a sound** (severity major, impact medium, effort to fix moderate). By default nothing tells a captain who has left the terminal that work has stopped for them [[c66]](#c66). While they are there, the four-hour check wakes firstmate and not them [[c96]](#c96). A whole night can pass on one yes or no.
   *Defence:* The captain hears this when they leave [[c66]](#c66), and can answer expected questions in advance [[c60]](#c60). Other work goes on meanwhile [[c30]](#c30). Waiting is safer than guessing.
4. **Old questions drop off the list** (severity minor, impact medium, effort to fix low). After 14 days a question without a date is no longer among the things that need the captain [[c97]](#c97). That is the list a busy person reads.
   *Defence:* It is not lost. The report still shows it further down with the reason, and an option brings back all of them [[c97]](#c97). A captain who says "later" should have got a date [[c93]](#c93).
5. **While away, one judgement stands between the words and a merge** (severity major, impact high, effort to fix moderate). The record allows every change with passing checks that is not held, including those of projects with yolo off [[c61]](#c61). In the run that merged a change without a hold, the parting words were about something else. Whether a sentence covers a merge is for the model to judge, and the captain sees its reading only if they stay to read it [[c59]](#c59).
   *Defence:* The authors chose this and say so in the code and its tests [[c61]](#c61). The instructions forbid acting by analogy and tell the agent to wait when in doubt [[c63]](#c63). Failing checks always stop a merge while the captain is away [[c42]](#c42), and each action is accounted for afterwards [[c64]](#c64).
6. **The catch-up after a return is hardly enforced** (severity minor, impact low, effort to fix low). Other work is meant to wait until blockers are cleared, but the study found only two scripts that look at the gate, and a branch landed while it was shut [[c69]](#c69).
   *Defence:* The captain is back by then and can see what happens. The report names each open blocker [[c68]](#c68).
7. **How it speaks depends on the model** (severity minor, impact medium, effort to fix high). What to say, what to leave out and which words to avoid are all instructions [[c71]](#c71) [[c75]](#c75) [[c73]](#c73). The study found no check that a message to the captain has what it should, and a swallowed event looks the same as a quiet day.
   *Defence:* Meaning cannot be checked by a script, and the vision document says that it should not be. Where a fact can be recorded, a script reports it [[c85]](#c85), and events for the captain are shown again until they are dealt with [[c82]](#c82).

## A request as a set of states

This follows one request from the message to the end. "Agent" means that the captain, firstmate or a worker decides by reading. "Code" means that a script checks a fixed condition. The machine-readable form is in [model.json](model.json).

```mermaid
stateDiagram-v2
  [*] --> idle
  idle --> received: t1
  received --> clarifying: t2
  clarifying --> received: t3
  received --> done: t4
  received --> under_way: t5
  under_way --> under_way: t6
  under_way --> worker_stopped: t7
  worker_stopped --> under_way: t8
  worker_stopped --> worker_stopped: t9
  worker_stopped --> with_captain: t10
  with_captain --> under_way: t11
  with_captain --> done: t12
  with_captain --> deferred: t13
  deferred --> with_captain: t14
  with_captain --> with_captain: t15
  with_captain --> aged: t16
  aged --> with_captain: t17
  under_way --> ready: t18
  under_way --> done: t19
  ready --> done: t20
  ready --> done: t21
  ready --> under_way: t22
  worker_stopped --> held_for_return: t23
  ready --> held_for_return: t24
  ready --> done: t25
  held_for_return --> with_captain: t26
  done --> [*]
```

| | From | To | What happens | Who decides | Claims |
| --- | --- | --- | --- | --- | --- |
| t1 | idle | received | The captain writes what they want. | agent | [[c5]](#c5) [[c6]](#c6) |
| t2 | received | clarifying | The agent cannot tell which project is meant, or whether something should be built. It asks one short question. | agent | [[c17]](#c17) [[c18]](#c18) [[c23]](#c23) |
| t3 | clarifying | received | The captain answers. | agent | [[c17]](#c17) [[c18]](#c18) |
| t4 | received | done | The request was a question, and what is already known answers it. | agent | [[c21]](#c21) [[c20]](#c20) |
| t5 | received | under-way | The agent writes instructions and starts a worker. The start script refuses blanks. | agent, then code | [[c30]](#c30) [[c26]](#c26) [[c36]](#c36) |
| t6 | under-way | under-way | The captain changes the request, and their words go to the worker. Once the pipeline is running, a new wish usually becomes later work. | agent | [[c12]](#c12) [[c13]](#c13) |
| t7 | under-way | worker-stopped | The worker meets an obstacle twice, or a decision that is not its own. It reports this and stops. | agent | [[c29]](#c29) [[c47]](#c47) |
| t8 | worker-stopped | under-way | Firstmate answers by itself, because the answer follows from what was already accepted. | agent | [[c48]](#c48) [[c88]](#c88) [[c94]](#c94) |
| t9 | worker-stopped | worker-stopped | The worker is still stuck. Firstmate relaunches it with its instructions and a note. | agent | [[c88]](#c88) |
| t10 | worker-stopped | with-captain | The matter belongs to the captain, or relaunching failed twice. Firstmate tells them, with evidence, options and a recommendation. | agent | [[c49]](#c49) [[c88]](#c88) [[c89]](#c89) [[c86]](#c86) |
| t11 | with-captain | under-way | The captain answers. Their words are recorded and sent to the worker. | agent | [[c92]](#c92) [[c94]](#c94) |
| t12 | with-captain | done | The captain's answer is to merge. The hold is lifted and the script merges. | agent, then code | [[c45]](#c45) [[c41]](#c41) [[c40]](#c40) |
| t13 | with-captain | deferred | The captain says "later". The question gets a date. | agent | [[c93]](#c93) |
| t14 | deferred | with-captain | The date arrives and the question returns to the list. | code | [[c93]](#c93) |
| t15 | with-captain | with-captain | After four hours firstmate is told that a worker whose question was handed over is still waiting. The captain is not. | code | [[c96]](#c96) |
| t16 | with-captain | aged | After 14 days a question without a date leaves the list of what needs the captain. | code | [[c97]](#c97) |
| t17 | aged | with-captain | The captain asks for every decision, and it is shown again. | agent | [[c97]](#c97) |
| t18 | under-way | ready | A change is finished. The captain gets a link and a short summary. | agent | [[c78]](#c78) [[c74]](#c74) [[c77]](#c77) |
| t19 | under-way | done | An investigation is finished. The captain gets the findings, and its open questions are held. | agent, then code | [[c74]](#c74) [[c91]](#c91) |
| t20 | ready | done | The captain says to merge, and the script checks the change and merges it. The script does not check that they said so. | agent, then code | [[c33]](#c33) [[c40]](#c40) [[c42]](#c42) [[c39]](#c39) |
| t21 | ready | done | Yolo is on. Firstmate merges by itself and says so in one line. | agent | [[c34]](#c34) [[c46]](#c46) [[c35]](#c35) |
| t22 | ready | under-way | The captain wants something different, and the worker goes on. | agent | [[c12]](#c12) |
| t23 | worker-stopped | held-for-return | The captain is away and their words do not settle the question. It waits for them. | agent | [[c66]](#c66) [[c63]](#c63) |
| t24 | ready | held-for-return | The captain is away, and their words do not call for this merge. It waits for them. | agent | [[c61]](#c61) [[c62]](#c62) [[c63]](#c63) |
| t25 | ready | done | The captain is away and their words call for this pull request to be merged. It is merged and logged. A local branch waits. | agent, then code | [[c61]](#c61) [[c64]](#c64) [[c101]](#c101) |
| t26 | held-for-return | with-captain | The captain returns. A report lists what waits for them. | agent | [[c67]](#c67) [[c68]](#c68) |

### Failures that nothing in the model handles

- Firstmate is confident and wrong about what a request means; nothing tells it to show its reading before work starts, beyond naming the project. [[c17]](#c17) [[c26]](#c26)
- A question waits while the captain is not at the terminal; by default nothing reminds them. [[c96]](#c96) [[c66]](#c66) [[c99]](#c99)
- Firstmate merges without the captain's word; if it recorded no hold, no script stops it. [[c39]](#c39) [[c40]](#c40) [[c41]](#c41)

## Limits of this study

- No AI model ran for this study. Firstmate's scripts were run directly, so what an agent is told to do was read and was never seen. Most rules about how firstmate talks, asks and decides are of that kind.
- The tool tasks-axi, which keeps the backlog, could not be installed, because the package registry was out of reach. A stand-in from this repository's lab took its place in the runs of held questions, so they show firstmate's scripts and not the real tool. Holding again with a date, the list of what needs the captain and the four-hour check were only read, and so were closing on evidence after a request and the routes that carry answers from chat and the board to the script. GitHub was a stand-in from firstmate's own tests.
- The states follow one request. A real message can hold several, and each then has its own state. The captain can also act at any time, for example by typing to a worker, and the table does not show that.
- Some statements are about something not found, and no line can prove them: that firstmate is not told to show its reading of an ordinary request before work starts, that no code enforces a rule where the table says "none found", that the merge scripts do not look at yolo or at a record of approval other than a hold, that no instruction says to hold every finished change for the captain, that only two scripts consult the return gate, and that by default nothing reminds the captain outside the session. They rest on searches of the source, outside its tests, for words such as restate, read-back and confirm, for every mention of yolo and of the gate, and for the names of notification services.
- The source here has no version history, so the study cannot say when or why a rule changed unless a comment or document says it. Claims that rest on a script's own description or on a document say what the authors wrote.

## Words used here

| Word | Meaning |
| --- | --- |
| captain | The person firstmate works for. [[c1]](#c1) |
| main agent | The AI that the captain talks to. It directs the workers. This study also calls it firstmate. [[c1]](#c1) [[c3]](#c3) |
| worker | An AI coding tool that does one task in its own copy of a project. Firstmate's own word is crewmate. [[c2]](#c2) [[c3]](#c3) |
| secondmate | A second, lasting firstmate with its own records. The main one gives it work. [[c54]](#c54) |
| helper | A separate AI process or conversation that handles routine events so that the main conversation is not disturbed. Not every home has one. Firstmate calls it the supervision branch or host. [[c52]](#c52) [[c81]](#c81) [[c100]](#c100) |
| hold | A mark on a task that says it waits for the captain. [[c89]](#c89) |
| yolo | A setting, off by default, that lets firstmate merge work on a project without asking each time. [[c34]](#c34) |
| no-mistakes | A separate tool that reviews, tests and publishes a change. Firstmate can send a change through it. [[c25]](#c25) [[c28]](#c28) |
| finding | A question or fault that the no-mistakes pipeline raises. Some need a person's answer. [[c47]](#c47) |
| away | The recorded state after the captain types /afk. [[c57]](#c57) [[c60]](#c60) |
| green | A change whose automatic checks all pass. [[c40]](#c40) |
| land | To become part of the project's main branch. [[c39]](#c39) |

## Claims

Every claim was read in the source. *Partly seen* means that a run also showed what the listed observations say, and no more. *Code or document* means that the cited lines are code, a script's own description of itself, or firstmate's documentation.

<a id="c1"></a>**c1** (instruction). The main agent is told that it is the captain's only point of contact for all software work, and the vision document says that the captain talks to it and to nobody else.

- [AGENTS.md:21](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L21-L21) `You are the captain's only point of contact for all software work across all of their projects.`
- [VISION.md:14](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/VISION.md?plain=1#L14-L14) `The captain talks to the first mate and to nobody else; every worker reports through the first mate and never addresses the captain directly.`

<a id="c2"></a>**c2** (instruction). Workers are told never to address the captain. What they have to say goes to the main agent.

- [AGENTS.md:11](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L11-L11) `Ship and scout workers never address the captain; all of their communication flows through firstmate.`
- [AGENTS.md:39](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L39-L39) `**Crewmates never address the captain.**`

<a id="c3"></a>**c3** (instruction). The main agent is told to hand project work to a worker or a secondmate. The vision document says that even the smallest change is a worker's job, because calling a change trivial is a guess.

- [AGENTS.md:23](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L23-L23) `delegate coding, investigation, planning, bug reproduction, and audits to a crewmate you spawn and supervise`
- [VISION.md:25](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/VISION.md?plain=1#L25-L25) `even the smallest change is a worker's job, because trivial is a guess and command attention does not scale.`

<a id="c4"></a>**c4** (instruction). The captain can watch a worker's terminal or type into it. The main agent is told to treat such typing as authoritative and to catch up with it at its next review.

- [README.md:45](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/README.md?plain=1#L45-L45) `experimental Orca terminal you can watch or type into; the first mate reconciles.`
- [AGENTS.md:41](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L41-L41) `Treat direct captain intervention in a crewmate window as authoritative and reconcile it at the next supervision review.`

<a id="c5"></a>**c5** (code or document). The README's diagram shows one line from the captain to firstmate. It is a chat that carries requests, decisions and the word to merge.

- [README.md:151](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/README.md?plain=1#L151-L151) `chat: requests, decisions, "merge it"`

<a id="c6"></a>**c6** (code or document). The README's example is a single message that names a project and asks for a fix and a feature. Later firstmate sends the link of a pull request with its risk and its check result, and the captain answers that it may merge.

- [README.md:131](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/README.md?plain=1#L131-L131) `> ahoy! look at my github project xyz, then fix the flaky login test and add dark mode`
- [README.md:137](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/README.md?plain=1#L137-L137) `PR ready for review, captain: https://github.com/you/xyz/pull/42`
- [README.md:138](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/README.md?plain=1#L138-L138) `(fix flaky login test - risk: low - CI green)`
- [README.md:140](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/README.md?plain=1#L140-L140) `> alright merge it`

<a id="c7"></a>**c7** (instruction). Missing tools are installed only after the captain approves in the current session.

- [.agents/skills/session-start-recovery/SKILL.md:38](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/session-start-recovery/SKILL.md?plain=1#L38-L38) `Bootstrap detects first, asks for consent, and installs only after the captain approves in the current session.`

<a id="c8"></a>**c8** (instruction). When a project is added, the agent confirms its source, its name, how its changes are delivered and how far firstmate may act alone. It states a default for each, so that the captain need not invent one.

- [.agents/skills/project-management/SKILL.md:67](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/project-management/SKILL.md?plain=1#L67-L67) `Confirm the source URL, local project name, delivery posture, and autonomy posture, stating the resolved default for each rather than asking the captain to invent one.`
- [.agents/skills/project-management/SKILL.md:48](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/project-management/SKILL.md?plain=1#L48-L48) `State that resolved default while confirming the source, local name, and posture instead of asking the captain to choose from scratch`

<a id="c9"></a>**c9** (instruction). Before it creates a GitHub repository the agent needs the captain's explicit consent to the exact name, owner, visibility and delivery. Stating a default does not count as consent.

- [.agents/skills/project-management/SKILL.md:77](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/project-management/SKILL.md?plain=1#L77-L77) `then obtain the captain's explicit consent for those exact values; a stated default never replaces that consent.`

<a id="c10"></a>**c10** (instruction). Removing a project counts as destructive. It needs the captain's explicit decision and then a check for unfinished work.

- [.agents/skills/project-management/SKILL.md:99](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/project-management/SKILL.md?plain=1#L99-L99) `First obtain the captain's explicit removal decision, then inspect the current digest and authoritative repositories for in-flight or queued work`

<a id="c11"></a>**c11** (code or document). Firstmate's README lists six skills that the captain calls as commands: /afk, /quiet, /ahoy, /bearings, /updatefirstmate and /stow.

- [README.md:186](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/README.md?plain=1#L186-L186) `` | `/afk`             | ``
- [README.md:187](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/README.md?plain=1#L187-L187) `` | `/quiet`           | ``
- [README.md:188](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/README.md?plain=1#L188-L188) `` | `/ahoy`            | ``
- [README.md:189](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/README.md?plain=1#L189-L189) `` | `/bearings`        | ``
- [README.md:190](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/README.md?plain=1#L190-L190) `` | `/updatefirstmate` | ``
- [README.md:191](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/README.md?plain=1#L191-L191) `` | `/stow`            | ``

<a id="c12"></a>**c12** (instruction). When the captain changes a request while work is going on, the agent adds the captain's own words to the worker's instructions and passes those words on.

- [AGENTS.md:217](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L217-L217) `` When the captain adds or changes an ask mid-task, append the captain's words without added speaker labels or direct address to that brief's `## Captain's intent` and relay those words to the worker ``

<a id="c13"></a>**c13** (instruction). Once the no-mistakes pipeline is checking the work, a new wish should become later work, unless it makes the work being checked pointless.

- [.agents/skills/validation-supervision/SKILL.md:15](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/validation-supervision/SKILL.md?plain=1#L15-L15) `Once validation starts, prefer routing new requirements to follow-up work rather than expanding the current task, unless a new requirement completely invalidates the work being validated`

<a id="c14"></a>**c14** (code or document). A side channel lets the captain leave a note while the main agent is busy. The note is written to disk and presented at the agent's next look at its queue.

- [bin/fm-inbox.sh:2](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-inbox.sh?plain=1#L2-L2) `fm-inbox.sh - the captain's out-of-band capture surface.`
- [bin/fm-inbox.sh:7-9](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-inbox.sh?plain=1#L7-L9) `` note    Queue an idea for firstmate while firstmate is mid-turn and cannot answer. Writes a durable record and appends ONE `check` wake, so the note survives a crash and is presented at firstmate's next drain. ``

<a id="c15"></a>**c15** (instruction). An optional service lets the captain ask from X or Discord. Turning it on is consent to public replies and ordinary work without asking. Destructive, irreversible or security-sensitive work still has to be confirmed in a trusted channel.

- [.agents/skills/fmx-respond/SKILL.md:32](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/fmx-respond/SKILL.md?plain=1#L32-L32) `**is** the standing authorization for autonomous replies and normal-lifecycle actions from eligible mention requests.`
- [.agents/skills/fmx-respond/SKILL.md:33](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/fmx-respond/SKILL.md?plain=1#L33-L33) `It is not authorization for destructive, irreversible, or security-sensitive work; those still require trusted-channel confirmation first.`
- [docs/configuration.md:1560](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/configuration.md?plain=1#L1560-L1560) `` It covers both public surfaces the relay supports: `@myfirstmate` mentions on X, and mentions of the myfirstmate bot in a Discord server where it is installed. ``

<a id="c16"></a>**c16** (code or document). The captain's lasting preferences are kept in a file that is printed into every new session. The agent is told to keep it up to date and to add a line only for a new and lasting preference.

- [docs/configuration.md:634](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/configuration.md?plain=1#L634-L634) `it is gitignored and printed in the session-start context digest`
- [docs/configuration.md:635](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/configuration.md?plain=1#L635-L635) `add a new bullet only for a genuinely new durable preference.`
- [AGENTS.md:146](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L146-L146) `` Home-domain captain preferences and working style belong in `data/captain.md` after inspect-then-update. ``

<a id="c17"></a>**c17** (instruction). The agent works out which project a request is about. With one confident match it goes ahead and names the project in plain language. With several or none it asks one short question.

- [AGENTS.md:166](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L166-L166) `An explicit project wins, a clear follow-up inherits its referent, and otherwise match the request against the registry, work under way, and project code or README.`
- [AGENTS.md:167](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L167-L167) `Proceed on one confident match while naming the project in plain language; ask one concise question when multiple or no projects plausibly match.`

<a id="c18"></a>**c18** (instruction). When it is unclear whether the captain wants something built, the agent answers what was asked and, when that is useful, asks one short question. It does not start design work on a guess.

- [AGENTS.md:182](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L182-L182) `when implementation intent is unclear, answer and ask one concise implementation question when useful rather than dispatching speculative design work.`

<a id="c19"></a>**c19** (instruction). A change is the default kind of work. An investigation comes first only when the captain asks for one, or when something unknown could change whether or what to build.

- [AGENTS.md:179](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L179-L179) `once implementation is authorized, dispatch a ship and keep any remaining bounded research inside it unless unresolved uncertainty could materially change whether or what to build.`
- [AGENTS.md:180](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L180-L180) `when the captain explicitly requests a separate knowledge or design deliverable or unresolved uncertainty could materially change whether or what to build.`

<a id="c20"></a>**c20** (instruction). A question about a fault, a report or a recommendation does not permit a change to the code.

- [AGENTS.md:184](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L184-L184) `A diagnostic request, report, recommendation, or implementation-ready finding is evidence, not authorization to change code.`
- [VISION.md:28](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/VISION.md?plain=1#L28-L28) `Evidence is never authorization: a diagnosis, a report, or a recommendation authorizes nothing by itself.`

<a id="c21"></a>**c21** (instruction). Before it orders an investigation the agent looks at reports and evidence that already exist.

- [AGENTS.md:176](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L176-L176) `Before commissioning an investigation, consult existing reports and established evidence.`

<a id="c22"></a>**c22** (instruction). For a one-off job the agent starts with the simplest direct way.

- [AGENTS.md:173](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L173-L173) `For one-off or infrequent operational work, start with the simplest direct end-to-end path.`

<a id="c23"></a>**c23** (instruction). A current, explicit and concrete instruction from the captain beats firstmate's own rules, and only as far as it says. If its scope is unclear, the agent asks one short question before it acts.

- [AGENTS.md:415](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L415-L415) `A current, explicit, concrete captain instruction overrides any conflicting standing rule written above.`
- [AGENTS.md:417](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L417-L417) `Never infer an override, broaden its scope, apply it by analogy, carry it to another object or action, or convert one request into standing authority.`
- [AGENTS.md:418](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L418-L418) `Ambiguous scope or conflict still requires one concise clarification before action.`

<a id="c24"></a>**c24** (instruction). The agent is told to object or question with evidence, and not to give way without support.

- [AGENTS.md:339](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L339-L339) `Use the same evidence-first form for objections or clarifying challenges rather than unsupported deference.`

<a id="c25"></a>**c25** (instruction). Doubt about how carefully to check a change is settled towards more checking. Under the default setting for projects with a remote, uncertain work goes through the full pipeline, and so does work on an unregistered project.

- [AGENTS.md:192](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L192-L192) `` while product-facing, mixed, and uncertain work ships `no-mistakes` ``
- [AGENTS.md:193](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L193-L193) `` An unregistered project or absent registry resolves to `no-mistakes` with yolo off, and the registration gap goes to the captain. ``
- [.agents/skills/project-management/SKILL.md:47](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/project-management/SKILL.md?plain=1#L47-L47) `` `no-mistakes-prod-only` is the default for a newly added or created remote-backed project when the captain specifies nothing ``

<a id="c26"></a>**c26** (code or document; read, and partly seen in a run). A worker's instructions keep the captain's request and firstmate's own build notes in two separate parts. The script that starts a worker refuses when the blanks are unfilled, when a part is empty, or when a line of the captain's part opens with a label or an address. Instructions in an older form, with one undivided part, are still accepted.

- [bin/fm-brief.sh:10](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-brief.sh?plain=1#L10-L10) `` under `## Firstmate spec` (build instructions, which are never the captain's ``
- [bin/fm-spawn.sh:3212](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-spawn.sh?plain=1#L3212-L3212) `still contains {TASK} or {FIRSTMATE_SPEC}; fill ## Captain's intent and ## Firstmate spec before spawn`
- [bin/fm-spawn.sh:3216](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-spawn.sh?plain=1#L3216-L3216) `must contain nonempty ## Captain's intent and ## Firstmate spec subsections`
- [bin/fm-spawn.sh:3220](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-spawn.sh?plain=1#L3220-L3220) `## Captain's intent has an operator-address line`
- [bin/fm-dod-lib.sh:287](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-dod-lib.sh?plain=1#L287-L287) `briefs predating that contract remain valid when their # Task body has content.`
- [start-2](runs/2027-01-01.json), 16:44 UTC: Starting a worker from a brief with its blanks unfilled was refused.
- [start-3](runs/2027-01-01.json), 16:44 UTC: A new brief has separate parts for the captain's words and for firstmate's own.

<a id="c27"></a>**c27** (instruction). The agent is told never to widen the request when it writes it down. Extra hardening that the captain did not ask for is noted as later work.

- [AGENTS.md:383](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L383-L383) `never widen the ask there into a general goal or an enumerated coverage list, because the reviewer treats that subsection as acceptance criteria.`
- [AGENTS.md:384](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L384-L384) `a generalization, consistency sweep, or extra hardening the captain did not ask for is follow-up work to note, not scope to add.`

<a id="c28"></a>**c28** (instruction). The worker is told to give the no-mistakes pipeline only the captain's request and later words as the goal, and not firstmate's build notes. If the request points to a report or a decision, the worker writes out what that says.

- [bin/fm-dod-lib.sh:367](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-dod-lib.sh?plain=1#L367-L367) `` write the substance of the referenced items into `--intent` in the captain's terms, not only the pointer ``
- [bin/fm-dod-lib.sh:361](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-dod-lib.sh?plain=1#L361-L361) `` pass `--intent` as only this brief's `## Captain's intent` subsection body, not its heading, plus any later words the captain actually said. ``
- [bin/fm-dod-lib.sh:365](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-dod-lib.sh?plain=1#L365-L365) `` Do not include `## Firstmate spec`, later Firstmate build constraints, or your own decisions and tradeoffs. ``

<a id="c29"></a>**c29** (instruction). A worker that meets the same obstacle twice reports that it is blocked and stops. One that meets a decision above its level, such as a product choice, writes down the options and stops.

- [bin/fm-brief.sh:718](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-brief.sh?plain=1#L718-L718) `` 5. If you hit the same obstacle twice, append `blocked [at=<epoch>]: {why}` and stop; firstmate will help. ``
- [bin/fm-brief.sh:719-720](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-brief.sh?plain=1#L719-L720) `` 6. If a decision belongs above the implementation worker (product choices, destructive actions), append `needs-decision [at=<epoch>]: {summary of options}` and stop. Firstmate will reply with the decision. ``

<a id="c30"></a>**c30** (instruction). Work that can be done on its own is started at once, with no general limit on how many jobs run together. If a limit is set for a project, the start script enforces it and further work stays queued.

- [bin/fm-spawn.sh:3202](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-spawn.sh?plain=1#L3202-L3202) `already hold a place ($FM_PROJECT_CAPACITY_OCCUPANT_IDS); task $ID was not launched and its backlog item stays queued`
- [AGENTS.md:196](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L196-L196) `dispatch isolated work immediately with no concurrency cap when each change can be independently implemented and validated`

<a id="c31"></a>**c31** (instruction). The vision document makes the captain the default authority for every gate. Autonomy exists only where the captain granted it.

- [VISION.md:23](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/VISION.md?plain=1#L23-L23) `The captain is the default authority for every gate; autonomy exists only as an explicit grant, never as a default`

<a id="c32"></a>**c32** (instruction). The agent is told never to change a project itself, apart from a few named routines. The captain can approve an exception that needs no interpretation, and it gives no lasting permission.

- [AGENTS.md:28](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L28-L28) `**Never write to a project.**`
- [AGENTS.md:32](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L32-L32) `performs exactly that approval with its own file tools, never infers or broadens it, and gains no standing authority`

<a id="c33"></a>**c33** (instruction). The agent is told never to merge a pull request without the captain's explicit word. The one lasting exception is a setting called yolo, which the captain approves for a project.

- [AGENTS.md:33](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L33-L33) `**Never merge a PR without the captain's explicit word.**`
- [AGENTS.md:34](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L34-L34) `` A project's captain-approved `yolo` posture is the only standing relaxation for merge authority ``

<a id="c34"></a>**c34** (instruction). Yolo is about merging only. When it is off, the captain approves every merge. When it is on, firstmate merges work that passes its checks and is within the request. It is off unless the captain explicitly asks for it.

- [AGENTS.md:234](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L234-L234) `` `yolo` governs merge authority only: with it off, the captain approves every PR merge and every local-only landing; with it on, firstmate merges green, in-scope work itself. ``
- [.agents/skills/project-management/SKILL.md:53](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/project-management/SKILL.md?plain=1#L53-L53) `Default it off for every project and every posture, and enable it only on the captain's explicit instruction.`

<a id="c35"></a>**c35** (instruction). Destructive, irreversible and security-sensitive steps go to the captain under either yolo setting.

- [AGENTS.md:236](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L236-L236) `Destructive, irreversible, and security-sensitive merges still escalate.`
- [VISION.md:26](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/VISION.md?plain=1#L26-L26) `Merging, discarding work, and anything destructive, irreversible, or security-sensitive require the captain's explicit word.`

<a id="c36"></a>**c36** (code or document; read, and partly seen in a run). The script that starts a worker on a change refuses to guess how the change is delivered or whether yolo is on. Both must be stated for each task.

- [bin/fm-spawn.sh:940](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-spawn.sh?plain=1#L940-L940) `error: ship spawns require --mode <no-mistakes|direct-PR|local-only>; resolve it at intake`
- [bin/fm-spawn.sh:944](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-spawn.sh?plain=1#L944-L944) `error: ship spawns require --yolo <on|off>; it is this task's merge authority, not a project lookup`
- [start-1](runs/2027-01-01.json), 16:44 UTC: Starting a worker without saying who may merge was refused.

<a id="c37"></a>**c37** (code or document). Starting a task with less checking than the project's fixed setting prints a notice. It is not refused. Under the default setting for projects with a remote, which leaves the choice to each task, no such notice is printed.

- [bin/fm-spawn.sh:3353-3354](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-spawn.sh?plain=1#L3353-L3354) `The registry holds the captain's standing posture, so dropping below it is allowed (a current explicit captain instruction wins) but never silent.`
- [bin/fm-spawn.sh:3357](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-spawn.sh?plain=1#L3357-L3357) `conditional policy is excluded: both of its legs are legitimate classifications.`
- [bin/fm-spawn.sh:3360](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-spawn.sh?plain=1#L3360-L3360) `less rigor than the captain's standing posture; proceed only on a current explicit captain instruction or an intake judgment you can state" >&2`

<a id="c38"></a>**c38** (instruction). The agent is told not to add reviews of its own to a faster delivery path. If the risk seems too high for that path, it asks the captain.

- [AGENTS.md:226](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L226-L226) `If fast-path risk needs more rigor, escalate whether to use no-mistakes instead of inventing a manual gate.`

<a id="c39"></a>**c39** (code or document; read, and partly seen in a run). The script that lands a local branch checks that the main copy is clean, that the branch is a plain step forward, and that the task is not held for the captain. Its description says that it runs only after the captain approves or when yolo is on. In a run it landed a branch with yolo off and no approval recorded.

- [bin/fm-merge-local.sh:9](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-merge-local.sh?plain=1#L9-L9) `only after the captain approves (or yolo=on`
- [bin/fm-merge-local.sh:112](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-merge-local.sh?plain=1#L112-L112) `has a dirty working tree; refusing to merge into it`
- [bin/fm-merge-local.sh:118](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-merge-local.sh?plain=1#L118-L118) `is not a fast-forward of $DEFAULT (it has diverged).`
- [bin/fm-merge-local.sh:129](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-merge-local.sh?plain=1#L129-L129) `is still held for the captain; release it before merging`
- [merge-1](runs/2027-01-01.json), 16:44 UTC: With yolo off, no hold and no approval recorded anywhere, the script put the branch on main.
- [hold-2](runs/2027-01-01-holds.json), 19:35 UTC: The script that lands a local branch refused a held task.
- [release-1](runs/2027-01-01-holds.json), 19:35 UTC: An answer with the option to release lifted the hold and left the task open. The same branch then landed.

<a id="c40"></a>**c40** (code or document; read, and partly seen in a run). The script that merges a pull request on GitHub reads the forge at that moment and refuses unless the request is open, free of conflicts and passing its checks. It also refuses a task that is still held for the captain. In a run it merged a request with yolo off and no approval recorded.

- [bin/fm-pr-merge.sh:17-19](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-pr-merge.sh?plain=1#L17-L19) `A GitHub merge is refused unless every pre-merge condition holds, each read live at merge time rather than taken from recorded metadata: the pull request is open, not a draft, mergeable, free of conflicts, every unwaived check`
- [bin/fm-pr-merge.sh:1331](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-pr-merge.sh?plain=1#L1331-L1331) `is still held for the captain; release it before merging`
- [pr-1](runs/2027-01-01.json), 16:44 UTC: With yolo off and no approval recorded, a pull request with a passing check was merged.
- [hold-3](runs/2027-01-01-holds.json), 19:35 UTC: A pull request with a passing check was not merged while its task was held, and was merged after the release.

<a id="c41"></a>**c41** (code or document; read, and partly seen in a run). The merge scripts refuse a task with an open hold for the captain. A task that was never held looks to them the same as an approved one. Both descriptions say that an approval must be recorded by lifting the hold before they run. In runs they let a branch land after the hold was lifted by an answer that said no, and after it was lifted with no answer recorded. They let it land as well after such a no had closed the task.

- [bin/fm-pr-merge.sh:1334](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-pr-merge.sh?plain=1#L1334-L1334) `1|3) return 0 ;;`
- [bin/fm-pr-merge.sh:134-135](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-pr-merge.sh?plain=1#L134-L135) `` so a captain approval must be recorded as an `answer --release` before this entrypoint is invoked. ``
- [bin/fm-merge-local.sh:15-16](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-merge-local.sh?plain=1#L15-L16) `` so a captain approval must be recorded as an `answer --release` before this entrypoint is invoked. ``
- [hold-2](runs/2027-01-01-holds.json), 19:35 UTC: The script that lands a local branch refused a held task.
- [release-1](runs/2027-01-01-holds.json), 19:35 UTC: An answer with the option to release lifted the hold and left the task open. The same branch then landed.
- [release-2](runs/2027-01-01-holds.json), 19:35 UTC: An answer that said no, given with the option to release, lifted the hold as well, and the branch landed. The script did not read the words.
- [release-4](runs/2027-01-01-holds.json), 19:35 UTC: The same no without the option to release closed the task. A closed task does not count as held, so its branch landed.
- [release-3](runs/2027-01-01-holds.json), 19:35 UTC: The hold was lifted with firstmate's general backlog command, with no answer recorded, and the branch landed.
- [hold-3](runs/2027-01-01-holds.json), 19:35 UTC: A pull request with a passing check was not merged while its task was held, and was merged after the release.

<a id="c42"></a>**c42** (code or document; read, and partly seen in a run). A failing check blocks a GitHub merge. An option lets one named check be ignored, for use on the captain's explicit instruction. The script refuses that option while the captain is away.

- [bin/fm-pr-merge.sh:49](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-pr-merge.sh?plain=1#L49-L49) `An attended --allow-red <check-name> may be passed once,`
- [bin/fm-pr-merge.sh:1387](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-pr-merge.sh?plain=1#L1387-L1387) `error: --allow-red is attended-only; while the away-posture record exists the green check is absolute`
- [AGENTS.md:235](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L235-L235) `unless a current explicit captain instruction names the GitHub check to waive`
- [pr-3](runs/2027-01-01.json), 16:44 UTC: A pull request with a failing check was refused.
- [pr-4](runs/2027-01-01.json), 16:44 UTC: Naming the failing check in the command let the merge through.
- [pr-5](runs/2027-01-01.json), 16:44 UTC: The same command was refused while the away record existed.

<a id="c43"></a>**c43** (code or document). The code knows only two kinds of authority for a merge that it makes: the captain is there, or the captain is away. It no longer records yolo as a third.

- [bin/fm-merge-authority-lib.sh:13](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-merge-authority-lib.sh?plain=1#L13-L13) `<authority>                 away | attended`
- [bin/fm-merge-authority-lib.sh:18-20](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-merge-authority-lib.sh?plain=1#L18-L20) `The retired values yolo and away-grant are still accepted when an existing record is read, so a merge persisted before the words model landed is still consumed, but they are never written again.`

<a id="c44"></a>**c44** (code or document). On the Gerrit forge firstmate refuses to act as the approver, because a vote there claims that a named person approved.

- [bin/fm-spawn.sh:3346-3348](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-spawn.sh?plain=1#L3346-L3348) `a Code-Review+2 is a positive attributed claim that a named human approved, and firstmate must not manufacture one.`
- [bin/fm-spawn.sh:3350](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-spawn.sh?plain=1#L3350-L3350) `error: --yolo on is refused for $ID: $PROJ_NAME is registered forge=gerrit`

<a id="c45"></a>**c45** (instruction). On the visual board, choosing "Merge now" counts as the captain's explicit word for that one pull request. The agent asks for no second confirmation. It checks again that the request is open and passing, and records the answer before it merges. An answer with a note never merges by itself.

- [.agents/skills/bearings/SKILL.md:143](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/bearings/SKILL.md?plain=1#L143-L143) `an answer carrying a freeform note is the captain's instruction text to read and act on with judgment, never an auto-merge.`
- [.agents/skills/bearings/SKILL.md:142](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/bearings/SKILL.md?plain=1#L142-L142) `before invoking the merge; proceed only when that release succeeds`
- [.agents/skills/bearings/SKILL.md:141](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/bearings/SKILL.md?plain=1#L141-L141) `A board "Merge now" answer IS the captain's explicit merge word for that one exact PR; ask no second confirmation.`
- [.agents/skills/bearings/SKILL.md:142](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/bearings/SKILL.md?plain=1#L142-L142) `re-verify at wake time that the PR is still open and CI-green`

<a id="c46"></a>**c46** (instruction). After it merges on its own authority the agent tells the captain in one line.

- [AGENTS.md:240](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L240-L240) `After an autonomous merge, give the captain a one-line full-URL or local-main outcome.`

<a id="c47"></a>**c47** (instruction). When the pipeline raises a question for a person, the worker may not answer it. Firstmate decides by written criteria, and yolo plays no part in them.

- [.agents/skills/ask-user-authority/SKILL.md:17](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/ask-user-authority/SKILL.md?plain=1#L17-L17) `` Finding authority is determined by the criteria below, not by `yolo`. ``
- [.agents/skills/ask-user-authority/SKILL.md:20](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/ask-user-authority/SKILL.md?plain=1#L20-L20) `The implementation worker never decides or answers its own ask-user finding.`

<a id="c48"></a>**c48** (instruction). Firstmate decides such a question itself when the answer plainly follows from what was already accepted, even when the fix is hard.

- [.agents/skills/ask-user-authority/SKILL.md:31](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/ask-user-authority/SKILL.md?plain=1#L31-L31) `Decide the finding when it is unambiguous toward the accepted design`
- [.agents/skills/ask-user-authority/SKILL.md:31](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/ask-user-authority/SKILL.md?plain=1#L31-L31) `even when the correction is technically difficult or requires complex architecture the captain explicitly requested.`

<a id="c49"></a>**c49** (instruction). It passes the question to the captain when a fix would promise more than was asked, when a product or design choice is not settled, when the same kind of finding keeps coming back because small fixes are keeping a doubtful design alive, or when the choice is destructive, irreversible or security-sensitive.

- [.agents/skills/ask-user-authority/SKILL.md:33](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/ask-user-authority/SKILL.md?plain=1#L33-L33) `a Fix that would materially expand the contract by adding a new guarantee, threat model, subsystem`
- [.agents/skills/ask-user-authority/SKILL.md:34](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/ask-user-authority/SKILL.md?plain=1#L34-L34) `a product or architecture call not settled by accepted intent`
- [.agents/skills/ask-user-authority/SKILL.md:35](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/ask-user-authority/SKILL.md?plain=1#L35-L35) `repeated same-theme findings when incremental corrections are preserving a questionable abstraction`
- [.agents/skills/ask-user-authority/SKILL.md:36](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/ask-user-authority/SKILL.md?plain=1#L36-L36) `destructive, irreversible, and genuinely security-sensitive choices, which always escalate`

<a id="c50"></a>**c50** (instruction). A label such as "security" or "high-risk" on a finding is treated as evidence. It does not permit a bigger task.

- [.agents/skills/ask-user-authority/SKILL.md:37](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/ask-user-authority/SKILL.md?plain=1#L37-L37) `Treat labels such as correctness, security, fail-closed, high-risk, or required as evidence about the finding, never as authority to broaden the task.`

<a id="c51"></a>**c51** (instruction). Workers are forbidden to use the pipeline's option that answers every question automatically.

- [bin/fm-dod-lib.sh:379](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-dod-lib.sh?plain=1#L379-L379) `` NEVER pass `--yes` (or `-y`) to `no-mistakes axi run` or `no-mistakes axi respond`. It is banned fleet-wide. ``

<a id="c52"></a>**c52** (code or document; read, and partly seen in a run). The helper that handles routine events may not merge, start new tasks or close a decision with an answer while the captain is there. The scripts refuse it. It may relaunch a worker, and it may never land a local branch.

- [bin/fm-branch-prompt.sh:106](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-branch-prompt.sh?plain=1#L106-L106) `` merge a PR or land local-only work (`bin/fm-pr-merge.sh` and `bin/fm-merge-local.sh` refuse your actor); ``
- [bin/fm-branch-prompt.sh:107](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-branch-prompt.sh?plain=1#L107-L107) `` spawn new tasks or workers (`bin/fm-spawn.sh` refuses your actor); ``
- [bin/fm-branch-prompt.sh:108](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-branch-prompt.sh?plain=1#L108-L108) `` answer a decision or an ask-user finding (`bin/fm-send.sh --resolve-key` refuses your actor for a decision key) ``
- [bin/fm-lease-lib.sh:273](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-lease-lib.sh?plain=1#L273-L273) `refused - the supervision branch never performs this action; report the outcome and leave it to main`
- [bin/fm-branch-prompt.sh:127](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-branch-prompt.sh?plain=1#L127-L127) `` `bin/fm-merge-local.sh` still refuses you: local-only landing waits for the captain in both postures. ``
- [bin/fm-spawn.sh:1631-1632](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-spawn.sh?plain=1#L1631-L1632) `A relaunch of an existing task is legitimate branch recovery`
- [merge-2](runs/2027-01-01.json), 16:44 UTC: The same script, called as the supervision helper, refused and the branch did not land.

<a id="c53"></a>**c53** (code or document). For a task that changes a project, the clean-up script refuses to throw away work that has not landed, unless it is given --force. Its description allows that only when the captain said to discard the work. The helper may not use it. The copy used for an investigation counts as scratch and is not checked in this way.

- [bin/fm-teardown.sh:202-203](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-teardown.sh?plain=1#L202-L203) `Only use it when the captain has explicitly said to discard the work.`
- [bin/fm-teardown.sh:2023](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-teardown.sh?plain=1#L2023-L2023) `has work not on any remote and not landed." >&2`
- [bin/fm-teardown.sh:440](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-teardown.sh?plain=1#L440-L440) `error: forced teardown refused - the supervision branch cannot discard work`
- [bin/fm-teardown.sh:1970](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-teardown.sh?plain=1#L1970-L1970) `secondmate|scout) return 0 ;;`
- [AGENTS.md:38](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L38-L38) `A scout worktree is declared scratch and may be discarded only after its report exists`

<a id="c54"></a>**c54** (instruction). A secondmate does not look for work of its own. It works on what the main firstmate sends, finishes what it already had after a restart, and obeys a captain who types to it directly. An empty queue does not permit it to look for work.

- [AGENTS.md:140](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L140-L140) `A secondmate is idle by default and acts only on work routed by the main firstmate.`
- [AGENTS.md:141](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L141-L141) `an empty queue never authorizes a survey, audit, or self-directed improvement sweep.`
- [AGENTS.md:141](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L141-L141) `It reconciles its own work under way after restart, then waits silently`
- [bin/fm-brief.sh:481](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-brief.sh?plain=1#L481-L481) `A message with NO marker is the captain typing directly into your pane: treat it as authoritative captain intervention`

<a id="c55"></a>**c55** (instruction). The vision document allows initiative beyond a request only where the captain has written a precise vision and has switched such initiative on.

- [VISION.md:29](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/VISION.md?plain=1#L29-L29) `Initiative beyond a stated request is legitimate only where the captain has committed a vision precise enough to adjudicate it, and even then only as an explicit opt-in.`

<a id="c56"></a>**c56** (instruction). When paid capacity is short the agent does not quietly choose a weaker model. If the strong class of model cannot go on, it stops and reports the choice.

- [AGENTS.md:102](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L102-L102) `preserve the captain's strongest-reasoning class rather than silently downgrading it solely to conserve quota; stop and report the tight choice if that class cannot proceed.`

<a id="c57"></a>**c57** (code or document; read, and partly seen in a run). Typing /afk is itself the permission to go on alone. The record is written in the same turn and no further answer is awaited.

- [bin/fm-afk-contract.sh:27-29](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-afk-contract.sh?plain=1#L27-L29) `` ENTRY IS THE GO. `/afk` itself is the captain's go: `enter` writes the record in the same turn, before any other work, and never waits for a further human response, because the captain who typed /afk may not look at the screen again. ``
- [.agents/skills/afk/SKILL.md:18](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/afk/SKILL.md?plain=1#L18-L18) `no read-back gates it or asks for a go.`
- [away-1](runs/2027-01-01.json), 16:44 UTC: One call wrote the away record, needed no answer, and stored the words as given, including an order that is never allowed.

<a id="c58"></a>**c58** (code or document; read, and partly seen in a run). The captain's parting words are stored exactly as given. No program reads their meaning. The supervising agent decides when an event is the one they name.

- [bin/fm-afk-contract.sh:34-35](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-afk-contract.sh?plain=1#L34-L35) `are recorded verbatim, read back as plain sentences by firstmate after entry, and acted on by the supervision session's own judgment`
- [bin/fm-afk-contract.sh:38-39](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-afk-contract.sh?plain=1#L38-L39) `execution rules). NO PARSER, TOKENIZER, CLASSIFIER, OR GRAMMAR READS THE WORDS HERE, BY THE CAPTAIN'S MANDATE`
- [away-1](runs/2027-01-01.json), 16:44 UTC: One call wrote the away record, needed no answer, and stored the words as given, including an order that is never allowed.

<a id="c59"></a>**c59** (instruction). After it has recorded the words the agent says back, sentence by sentence, what it takes them to mean, and which of them it cannot act on. This does not wait for a reply.

- [.agents/skills/afk/SKILL.md:49](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/afk/SKILL.md?plain=1#L49-L49) `` Then give your own plain-sentence restatement of the words in `AGENTS.md` section 9 language - what you read them as asking for, sentence by sentence ``
- [.agents/skills/afk/SKILL.md:50](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/afk/SKILL.md?plain=1#L50-L50) `Say plainly which sentence, if any, you could not act on while away`
- [.agents/skills/afk/SKILL.md:51](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/afk/SKILL.md?plain=1#L51-L51) `This read-back is informational: the record already stands, so never ask for a go or wait for a reply`

<a id="c60"></a>**c60** (instruction). Being away changes how the captain is told things and what happens at a decision that is theirs. It does not change who approves what.

- [.agents/skills/afk/SKILL.md:14](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/afk/SKILL.md?plain=1#L14-L14) `Being away changes exactly two things: how the captain is informed, and what happens at a captain-owned decision point`
- [.agents/skills/afk/SKILL.md:94](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/afk/SKILL.md?plain=1#L94-L94) `"Away" never means "approves more" or "approves less."`

<a id="c61"></a>**c61** (code or document; read, and partly seen in a run). While the away record exists the merge script lets through any pull request on GitHub that is ready to merge at once and has passing checks, unless its task is held for the captain. Which one the words meant is left to the agent, and it is told to keep for the return any merge that the words do not call for.

- [bin/fm-pr-merge.sh:137-140](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-pr-merge.sh?plain=1#L137-L140) `merges stay attended: bin/fm-afk-contract.sh mode) any green merge may proceed under away authority: the record's presence is the whole mechanical fact, and which merge the captain's away words meant is the supervision session's reading`
- [bin/fm-pr-merge.sh:142](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-pr-merge.sh?plain=1#L142-L142) `neither posture releases a captain hold`
- [.agents/skills/afk/SKILL.md:96](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/afk/SKILL.md?plain=1#L96-L96) `a merge the words do not call for holds for the return.`
- [tests/fm-pr-merge.test.sh:3568-3569](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/tests/fm-pr-merge.test.sh?plain=1#L3568-L3569) `No yolo, no per-task grant: the record's presence is the whole mechanical fact, so a green merge proceeds and the ledger tags it away.`
- [bin/fm-pr-merge.sh:147](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-pr-merge.sh?plain=1#L147-L147) `queued paths are refused while away.`
- [pr-2](runs/2027-01-01.json), 16:44 UTC: With an away record whose words did not mention it, the same pull request was merged.
- [hold-4](runs/2027-01-01-holds.json), 19:35 UTC: While the captain was away the same happened, although their parting words asked for the merge.

<a id="c62"></a>**c62** (instruction). The away instructions say that a merge keeps its usual authority, and also that a merge which the parting words do not call for waits for the return. They do not say which holds for a project with yolo on.

- [.agents/skills/afk/SKILL.md:95](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/afk/SKILL.md?plain=1#L95-L95) `` A PR ready for merge keeps the merge authority from `AGENTS.md` section 7 ``
- [.agents/skills/afk/SKILL.md:96](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/afk/SKILL.md?plain=1#L96-L96) `a merge the words do not call for holds for the return.`

<a id="c63"></a>**c63** (instruction). While the captain is away the agent uses the parting words only where they plainly name the event and the action. It goes on with routine work and with pipeline questions that it may decide anyway. In doubt it leaves the matter for their return. Destructive, irreversible and security-sensitive actions stay forbidden whatever the words say.

- [bin/fm-branch-prompt.sh:128](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-branch-prompt.sh?plain=1#L128-L128) `Never by analogy: act only where the words plainly name the event and the action; the words cover nothing they do not say.`
- [bin/fm-branch-prompt.sh:129](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-branch-prompt.sh?plain=1#L129-L129) `Hold on doubt: a sentence you cannot act on with confidence`
- [bin/fm-branch-prompt.sh:130](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-branch-prompt.sh?plain=1#L130-L130) `any destructive, irreversible, or security-sensitive action are refused whatever the words say.`
- [bin/fm-branch-prompt.sh:126](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-branch-prompt.sh?plain=1#L126-L126) `every other decision only as the ask-user-authority policy at the end of this prompt lets firstmate decide`
- [bin/fm-branch-prompt.sh:112](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-branch-prompt.sh?plain=1#L112-L112) `Ordinary teardown of a confirmed-landed task, steering, lifecycle control, PR checks, and backlog status moves are yours`

<a id="c64"></a>**c64** (instruction). Each action taken under the words is logged with the sentence it was based on, so that the return report can account for it.

- [bin/fm-branch-prompt.sh:131](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-branch-prompt.sh?plain=1#L131-L131) `Log every action taken under the words in that event's outcome summary, opening with "per your away instructions:" and naming the sentence you acted on, so the return brief can account for each one.`

<a id="c65"></a>**c65** (code or document; read, and partly seen in a run). While the captain is away the script refuses to start a new task once 4 are open in that home, unless the captain set another number. It stops nothing that already runs, and secondmates and relaunches do not count.

- [bin/fm-afk-contract.sh:140](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-afk-contract.sh?plain=1#L140-L140) `FM_AFK_CONTRACT_SPEND_DEFAULT=4`
- [bin/fm-spawn.sh:1664](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-spawn.sh?plain=1#L1664-L1664) `error: spawn refused - the away-posture record caps concurrent workers at $cap`
- [bin/fm-spawn.sh:1675](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-spawn.sh?plain=1#L1675-L1675) `spend, so both are exempt.`
- [bin/fm-spawn.sh:1664](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-spawn.sh?plain=1#L1664-L1664) `ordinary task(s) are live in this home; task $ID stays queued`
- [away-2](runs/2027-01-01.json), 16:44 UTC: The announcement named no phone channel, a cap of four workers, and the actions that no words can allow.

<a id="c66"></a>**c66** (code or document; read, and partly seen in a run). Firstmate has no set channel for telling an absent captain that something needs them. A script says so when they leave: it waits for their return.

- [bin/fm-afk-contract.sh:139](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-afk-contract.sh?plain=1#L139-L139) `No phone channel is configured; anything that needs you waits for your return.`
- [.agents/skills/afk/SKILL.md:19](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/afk/SKILL.md?plain=1#L19-L19) `Hold-for-return is the default and the only reach profile this release records: there is no phone channel`
- [away-2](runs/2027-01-01.json), 16:44 UTC: The announcement named no phone channel, a cap of four workers, and the actions that no words can allow.

<a id="c67"></a>**c67** (instruction). The captain's first ordinary message ends the absence. In doubt the agent assumes that they are back.

- [.agents/skills/afk/SKILL.md:69](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/afk/SKILL.md?plain=1#L69-L69) `` No `/back` is needed. The first genuine message is the return signal: ``
- [.agents/skills/afk/SKILL.md:88](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/afk/SKILL.md?plain=1#L88-L88) `Bias ambiguous cases toward exit: a present captain beats token savings`

<a id="c68"></a>**c68** (code or document; read, and partly seen in a run). A script then prints a report from records and not from the conversation: the supervisor's health, the captain's own instructions and what was done under them, what waits for the captain, what failed, what landed and needs clean-up, what was handled, and the cost.

- [bin/fm-afk-return.sh:13-14](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-afk-return.sh?plain=1#L13-L14) `THE RETURN BRIEF (stdout, on begin and on every check) is rendered from durable records, never from conversation memory`
- [bin/fm-afk-return.sh:17-18](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-afk-return.sh?plain=1#L17-L18) `status logs. Its order is fixed: supervisor health across the away window first, then the captain's away instructions`
- [bin/fm-afk-return.sh:23-24](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-afk-return.sh?plain=1#L23-L24) `waiting on the captain, then what was tried and failed or could not be fixed`
- [bin/fm-afk-return.sh:30](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-afk-return.sh?plain=1#L30-L30) `the away session handled, then cost.`
- [return-1](runs/2027-01-01.json), 16:44 UTC: The return brief had these seven parts in this order.

<a id="c69"></a>**c69** (code or document; read, and partly seen in a run). After the return the agent is told to clear every open blocker before it does other work. The script that prepares a status report consults that gate, and the one that starts a new absence refuses while it is shut. In a run the script that lands a local branch did its work while the gate was shut.

- [.agents/skills/afk/SKILL.md:79](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/afk/SKILL.md?plain=1#L79-L79) `Acting on the fleet - dispatching, steering, merging, or any other ordinary captain work - still waits until the check exits successfully.`
- [bin/fm-bearings-snapshot.sh:218](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-bearings-snapshot.sh?plain=1#L218-L218) `GUARD_ERR=$("$SCRIPT_DIR/fm-afk-return.sh" guard 2>&1 >/dev/null) || GUARD_RC=$?`
- [bin/fm-afk-launch.sh:350](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-afk-launch.sh?plain=1#L350-L350) `return catch-up is still pending; run bin/fm-afk-return.sh check before re-entering away mode`
- [return-2](runs/2027-01-01.json), 16:44 UTC: While the catch-up gate was shut, the merge script still landed a branch.

<a id="c70"></a>**c70** (instruction). A quiet mode is for a captain who stays and wants fewer messages. It is used only when asked for, leaves decisions and failures visible, and does not change who approves what.

- [.agents/skills/quiet/SKILL.md:72](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/quiet/SKILL.md?plain=1#L72-L72) `Quiet mode changes how aggressively firstmate surfaces things, never who approves what.`
- [.agents/skills/quiet/SKILL.md:83-84](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/quiet/SKILL.md?plain=1#L83-L84) `mode, but review-ready work, findings, decisions, failures, and credentials escalate every time`
- [.agents/skills/quiet/SKILL.md:85](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/quiet/SKILL.md?plain=1#L85-L85) `Quiet mode is opt-in and never the unconsented default`

<a id="c71"></a>**c71** (instruction). Every message to the captain states the result for the project, what follows from it and the next decision. Internal words such as worktree, watcher or brief are to be translated.

- [AGENTS.md:311](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L311-L311) `Every captain-facing message must translate internal state into the project outcome, consequence, and next decision.`
- [AGENTS.md:317](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L317-L317) `- Do not expose internal terms such as startup machinery, locks, watchers, polling, crewmates, task ids, briefs, worktrees`

<a id="c72"></a>**c72** (instruction). Reports from workers and output from tools are never passed on word for word. The agent reads them as evidence and writes its own sentence.

- [AGENTS.md:333](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L333-L333) `Never relay worker reports, status lines, tool output, validation-state labels, or decision records verbatim into captain chat.`
- [AGENTS.md:334](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L334-L334) `Read them as evidence, then send the plain-English outcome and consequence.`

<a id="c73"></a>**c73** (instruction). The last message of a turn must make sense alone, because the captain may see only that one.

- [AGENTS.md:312](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L312-L312) `its **final response message** must stand alone with all key information from the whole turn`
- [AGENTS.md:313](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L313-L313) `The captain may see only the final message; repeat the essentials there`

<a id="c74"></a>**c74** (instruction). Six things go to the captain at once: work ready for review, findings of an investigation, pipeline questions that need them, a real blocker or failure once the remedies are used up, anything destructive, irreversible or security-sensitive, and a login that is needed.

- [AGENTS.md:341](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L341-L341) `Reach the captain immediately for:`
- [AGENTS.md:343](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L343-L343) `- Work ready for their review, with the PR's recorded URL.`
- [AGENTS.md:344](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L344-L344) `- Finished investigation findings, relayed as findings rather than only a completion notice.`
- [AGENTS.md:345](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L345-L345) `` - Gate findings that `ask-user-authority` escalates. ``
- [AGENTS.md:346](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L346-L346) `- A real blocker or failure after the relevant playbook is exhausted.`
- [AGENTS.md:347](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L347-L347) `- Anything destructive, irreversible, or security-sensitive.`
- [AGENTS.md:348](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L348-L348) `- A needed credential or login.`

<a id="c75"></a>**c75** (instruction). Automatic fixes, retries and routine progress are not reported. Waiting is silent, and other news that is not urgent goes into the next reply.

- [AGENTS.md:351](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L351-L351) `Do not surface automatic fixes, retries, routine progress, or internal supervision mechanics.`
- [AGENTS.md:289](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L289-L289) `Waiting on a healthy supervision cycle is silent`
- [AGENTS.md:355](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L355-L355) `Batch non-urgent updates into the next natural reply.`

<a id="c76"></a>**c76** (instruction). For work that is under way the agent asks for the captain's word only when the next step needs a review, an approval, a merge or a choice of design. Other rules let it ask one short question about an unclear request, and report a login that is needed.

- [AGENTS.md:354](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L354-L354) `Ask for the captain's word only when the next step requires a review, approval, merge, or design pick.`
- [AGENTS.md:167](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L167-L167) `ask one concise question when multiple or no projects plausibly match.`
- [AGENTS.md:348](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L348-L348) `- A needed credential or login.`

<a id="c77"></a>**c77** (instruction). A pull request is always given with its full link, copied from a record and never put together from memory. If no record has the link, the agent gives only the identifier that it has.

- [AGENTS.md:357](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L357-L357) `` copied verbatim from the task's ready status or `pr=` metadata and never assembled from memory ``
- [AGENTS.md:357](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L357-L357) `when neither source has one, report only the identifier you actually have.`

<a id="c78"></a>**c78** (instruction). When work is ready, the captain gets the link, a short summary and, where the pipeline gave one, the risk level.

- [.agents/skills/ship-landing/SKILL.md:18](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/ship-landing/SKILL.md?plain=1#L18-L18) `a concise outcome summary, and the no-mistakes risk level when applicable.`

<a id="c79"></a>**c79** (instruction). If work failed, the agent is told to say so plainly and show the evidence.

- [AGENTS.md:43](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L43-L43) `If work failed, say so plainly with the evidence.`

<a id="c80"></a>**c80** (instruction). The vision document says that silence and batching may never hide a failure, a decision or a risk.

- [VISION.md:17](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/VISION.md?plain=1#L17-L17) `batching and silence are presentation choices, and never hide a failure, a decision, or a risk.`

<a id="c81"></a>**c81** (instruction). The helper sorts each event as routine or for the captain. A finished result that the captain asked for is always for the captain. In real doubt it chooses the captain.

- [bin/fm-branch-prompt.sh:78](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-branch-prompt.sh?plain=1#L78-L78) `Report verdict captain for the finished result of work the captain requested, even when that result is healthy.`
- [bin/fm-branch-prompt.sh:91](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-branch-prompt.sh?plain=1#L91-L91) `When genuinely in doubt, choose captain: a spurious escalation costs a glance, a swallowed one costs trust.`

<a id="c82"></a>**c82** (code or document). According to the document on the supervision host, while the captain is there an event marked for them wakes the main agent once, and is shown to it again until it confirms that it has dealt with it. A routine event does not wake it. During an absence this section is not shown.

- [docs/supervision-host.md:202](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/supervision-host.md?plain=1#L202-L202) `wakes main once, through the owner's ordinary wake path`
- [docs/supervision-host.md:205](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/supervision-host.md?plain=1#L205-L205) `presents unprocessed captain outcomes again until main acknowledges them, so an ignored outcome costs no extra turn and is never lost.`
- [docs/supervision-host.md:211](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/supervision-host.md?plain=1#L211-L211) `Routine outcomes never open a main turn`
- [docs/supervision-host.md:213](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/supervision-host.md?plain=1#L213-L213) `and never while the away record exists.`

<a id="c83"></a>**c83** (instruction). The command /bearings gives the whole current picture in four parts: what needs the captain, what landed, what is under way and what comes next. It changes no work.

- [.agents/skills/bearings/SKILL.md:148](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/bearings/SKILL.md?plain=1#L148-L148) `` Every `/bearings` chat response renders EXACTLY these four sections, in THIS order ``
- [.agents/skills/bearings/SKILL.md:166](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/bearings/SKILL.md?plain=1#L166-L166) `is a complete current snapshot, never a delta against a prior report.`
- [.agents/skills/bearings/SKILL.md:150](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/bearings/SKILL.md?plain=1#L150-L150) `1. **Captain's Call** - ONLY unsuppressed items that need the captain's own action now`
- [.agents/skills/bearings/SKILL.md:156](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/bearings/SKILL.md?plain=1#L156-L156) `2. **Recently Landed**`
- [.agents/skills/bearings/SKILL.md:158](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/bearings/SKILL.md?plain=1#L158-L158) `3. **Underway**`
- [.agents/skills/bearings/SKILL.md:160](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/bearings/SKILL.md?plain=1#L160-L160) `4. **Charted Next**`
- [.agents/skills/bearings/SKILL.md:21](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/bearings/SKILL.md?plain=1#L21-L21) `During that invocation it never tears down a task, merges a PR, dispatches new work`

<a id="c84"></a>**c84** (instruction). The command /ahoy tells what happened since the captain's last message. Then it takes them through open decisions one at a time, the most important first, each with options and a recommendation. It uses only the visible conversation. As the captain's first message it gives the /bearings report instead.

- [.agents/skills/ahoy/SKILL.md:34](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/ahoy/SKILL.md?plain=1#L34-L34) `recap what happened after that message and before the current invocation.`
- [.agents/skills/ahoy/SKILL.md:47](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/ahoy/SKILL.md?plain=1#L47-L47) `presenting only the single open decision judged most impactful by the first mate.`
- [.agents/skills/ahoy/SKILL.md:49](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/ahoy/SKILL.md?plain=1#L49-L49) `the decision, why it matters, the options, and a recommendation.`
- [.agents/skills/ahoy/SKILL.md:41](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/ahoy/SKILL.md?plain=1#L41-L41) `The normal recap branch is session-history-only`
- [.agents/skills/ahoy/SKILL.md:31](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/ahoy/SKILL.md?plain=1#L31-L31) `If no prior real captain message exists, load`

<a id="c85"></a>**c85** (code or document). In September 2026 four results from secondmates never reached the captain, because the secondmates wrote to their own chat, which nobody reads. Scripts now report the facts that they have on record, and the secondmate itself reports its judgement and its answers to requests.

- [docs/secondmate-parent-channel.md:10](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/secondmate-parent-channel.md?plain=1#L10-L10) `On 2026-09-02 four outcomes across two mate homes never reached the captain.`
- [docs/secondmate-parent-channel.md:9](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/secondmate-parent-channel.md?plain=1#L9-L9) `and nobody reads its chat`
- [docs/secondmate-parent-channel.md:20](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/secondmate-parent-channel.md?plain=1#L20-L20) `the scripts report facts, the mate reports judgement.`
- [bin/fm-brief.sh:474](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-brief.sh?plain=1#L474-L474) `respond via the STATUS/ESCALATION path below, never only in this chat`

<a id="c86"></a>**c86** (instruction). A message that asks the captain for something must make sense alone. It gives the evidence, what follows from it, the options where there are any, and a recommendation.

- [AGENTS.md:337](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L337-L337) `Every escalation must stand alone and remain concise.`
- [AGENTS.md:338](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L338-L338) `Lead directly with concrete evidence, then the consequence, options when applicable, and a recommendation.`

<a id="c87"></a>**c87** (instruction). A pipeline question is passed on in five parts: the original requirement, the proposed extension, the smallest alternative without it, what follows from accepting and from declining, and a recommendation.

- [.agents/skills/ask-user-authority/SKILL.md:41](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/ask-user-authority/SKILL.md?plain=1#L41-L41) `State all five of these elements in one concise, evidence-first escalation:`
- [.agents/skills/ask-user-authority/SKILL.md:45](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/ask-user-authority/SKILL.md?plain=1#L45-L45) `The smallest alternative that complies with the accepted contract without the expansion.`
- [.agents/skills/ask-user-authority/SKILL.md:46](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/ask-user-authority/SKILL.md?plain=1#L46-L46) `The concrete consequences of accepting and declining the expansion.`

<a id="c88"></a>**c88** (instruction). Before it bothers the captain about a stuck worker, the agent looks at it and then, as needed, answers what the worker's instructions already answer, interrupts and redirects it, and relaunches it. If a second relaunch fails too, it tells the captain plainly. If the shared pipeline service is really down, it tells the captain without these steps.

- [.agents/skills/stuck-crewmate-recovery/SKILL.md:74](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/stuck-crewmate-recovery/SKILL.md?plain=1#L74-L74) `1. Peek the pane`
- [.agents/skills/stuck-crewmate-recovery/SKILL.md:75](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/stuck-crewmate-recovery/SKILL.md?plain=1#L75-L75) `2. If the crewmate is waiting on a question its brief already answers, answer in one line`
- [.agents/skills/stuck-crewmate-recovery/SKILL.md:76](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/stuck-crewmate-recovery/SKILL.md?plain=1#L76-L76) `3. If the crewmate is confused or looping, interrupt`
- [.agents/skills/stuck-crewmate-recovery/SKILL.md:77](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/stuck-crewmate-recovery/SKILL.md?plain=1#L77-L77) `4. If the crewmate is genuinely wedged after redirection, relaunch it`
- [.agents/skills/stuck-crewmate-recovery/SKILL.md:82](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/stuck-crewmate-recovery/SKILL.md?plain=1#L82-L82) `` 5. If a second relaunch fails too, write `failed` to the backlog and tell the captain the plain failure ``
- [.agents/skills/stuck-crewmate-recovery/SKILL.md:68](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/stuck-crewmate-recovery/SKILL.md?plain=1#L68-L68) `Only positive socket refusal or absence is a daemon-down finding; escalate that finding`

<a id="c89"></a>**c89** (instruction; read, and partly seen in a run). An open question for the captain is stored as a task in the backlog that is held for them. The question and its options go into the reason for the hold.

- [AGENTS.md:365](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L365-L365) `A decision is simply a task held for the captain`
- [.agents/skills/captain-hold-lifecycle/SKILL.md:23](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/captain-hold-lifecycle/SKILL.md?plain=1#L23-L23) `Put the question and its options in the hold reason, and keep one held task per genuine gate`
- [hold-1](runs/2027-01-01-holds.json), 19:35 UTC: A question with no task of its own became a task in the backlog, held for the captain, and its two options read back from the reason unchanged.

<a id="c90"></a>**c90** (code or document). The script that holds tasks never reads prose to guess whether the captain owes an answer. The agent decides that.

- [bin/fm-captain-hold.sh:5-7](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-captain-hold.sh?plain=1#L5-L7) `This script never reads report, visual-review, chat, or terminal prose to guess whether the captain owes an answer.`
- [.agents/skills/captain-hold-lifecycle/SKILL.md:15](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/captain-hold-lifecycle/SKILL.md?plain=1#L15-L15) `because scripts must not infer captain calls from report prose`

<a id="c91"></a>**c91** (code or document). An investigation cannot be cleaned up, unless forced, until it has a report and the agent has recorded which held tasks carry its questions, or that none is open. The script does not read the report, so it cannot tell whether the agent missed one.

- [bin/fm-teardown.sh:3455](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-teardown.sh?plain=1#L3455-L3455) `if [ "$KIND" = scout ] && [ "$FORCE" != "--force" ]; then`
- [bin/fm-teardown.sh:3464](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-teardown.sh?plain=1#L3464-L3464) `REFUSED: scout task $ID has not passed the captain-call completion gate.`
- [bin/fm-captain-hold.sh:138-139](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-captain-hold.sh?plain=1#L138-L139) `` `--none` is an explicit semantic attestation that the just-reviewed surface has no unresolved captain call ``
- [bin/fm-teardown.sh:3458](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-teardown.sh?plain=1#L3458-L3458) `REFUSED: scout task $ID has no report at $REPORT.`

<a id="c92"></a>**c92** (code or document; read, and partly seen in a run). The direct command for recording an answer needs a file with the captain's words, of at most 8192 bytes. Another command takes answers from chat and the board. The agent is told to close a held question only with those words, or with evidence. Closing on evidence is refused unless the captain asked for a check on the board. The command cannot tell whose words the file holds, and it does not read them: in a run an answer that said no, given with the option to release, lifted the hold.

- [bin/fm-captain-hold.sh:60-61](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-captain-hold.sh?plain=1#L60-L61) `` `answer` records the captain's exact words and resolves the call in the same act. It requires a non-empty captain decision file of at most 8192 bytes ``
- [.agents/skills/captain-hold-lifecycle/SKILL.md:30](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/captain-hold-lifecycle/SKILL.md?plain=1#L30-L30) `` Only `answer` with the captain's words or an evidence-backed `reconcile close` may resolve it. ``
- [.agents/skills/captain-hold-lifecycle/SKILL.md:44](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/captain-hold-lifecycle/SKILL.md?plain=1#L44-L44) `Both outcomes refuse unless that task still has the pending request created by the captain's board selection`
- [bin/fm-captain-hold.sh:83](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-captain-hold.sh?plain=1#L83-L83) `identically no matter which channel the answer arrived on.`
- [answer-1](runs/2027-01-01-holds.json), 19:35 UTC: An answer without a file, with an empty one and with one of 8193 bytes was refused, and the question stayed open.
- [answer-2](runs/2027-01-01-holds.json), 19:35 UTC: Closing the question on evidence was refused, because the captain had not asked for a check on the board.
- [answer-3](runs/2027-01-01-holds.json), 19:35 UTC: An answer closed the question, and the words are in the task as given.
- [answer-4](runs/2027-01-01-holds.json), 19:35 UTC: The command for answers from chat closed a question from one line with its name and the answer. No file was given.
- [release-2](runs/2027-01-01-holds.json), 19:35 UTC: An answer that said no, given with the option to release, lifted the hold as well, and the branch landed. The script did not read the words.
- [release-4](runs/2027-01-01-holds.json), 19:35 UTC: The same no without the option to release closed the task. A closed task does not count as held, so its branch landed.

<a id="c93"></a>**c93** (instruction). The agent is told that "later" counts as an answer: it holds the question again with a date. The status script then keeps it off the list of what needs the captain until that date.

- [.agents/skills/captain-hold-lifecycle/SKILL.md:36](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/captain-hold-lifecycle/SKILL.md?plain=1#L36-L36) `When the captain says "later", that is an answer too: re-hold with`
- [bin/fm-fleet-snapshot.sh:569](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-fleet-snapshot.sh?plain=1#L569-L569) `elif .hold_until != null and .hold_until > $today then "dated"`

<a id="c94"></a>**c94** (code or document). When firstmate sends an answer and names the question that it answers, the script closes that question at the same moment, so it does not depend on the worker tidying up. Firstmate is told to name it.

- [bin/fm-send.sh:153-156](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-send.sh?plain=1#L153-L156) `fm-send itself appends the closing resolved line to that status file, so the captain-facing OPEN DECISIONS record closes at answer time and never depends on the busy worker writing a matching resolved line.`
- [AGENTS.md:212](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L212-L212) `` pass `fm-send`'s `--resolve-key` so the answer itself closes that decision record at answer time ``

<a id="c95"></a>**c95** (code or document). Where the scripts manage the backlog, clean-up never closes a question that is still open for the captain. If it cannot tell, it refuses.

- [bin/fm-teardown.sh:653-654](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-teardown.sh?plain=1#L653-L654) `Cleanup never closes a captain call (see the header). Asked here, before any destructive step, so "cannot tell" can refuse while everything is intact.`
- [bin/fm-teardown.sh:656-657](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-teardown.sh?plain=1#L656-L657) `if [ "$TEARDOWN_BACKLOG_APPLIES" = 1 ]; then TEARDOWN_CAPTAIN_OPEN_STATUS=0`

<a id="c96"></a>**c96** (code or document). A worker whose status says that its question was handed to the captain is looked at again every 14400 seconds, which is four hours, while the captain is there. That wakes firstmate and not the captain. While they are away there is no such check. For a secondmate, a hold that is only in the backlog does not start it.

- [bin/fm-classify-lib.sh:124](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-classify-lib.sh?plain=1#L124-L124) `FM_PAUSE_RESURFACE_SECS_DEFAULT=14400`
- [bin/fm-classify-lib.sh:114-115](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-classify-lib.sh?plain=1#L114-L115) `invisibly - it re-surfaces once for a recheck every window. Four hours by default`
- [bin/fm-watch.sh:1614](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-watch.sh?plain=1#L1614-L1614) `verified hold transfer, rechecked on a long cadence not a wedge; answer the held decision or release the hold`
- [bin/fm-watch.sh:1610](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-watch.sh?plain=1#L1610-L1610) `absorbed stale (captain-held, never rechecked while the away-posture record exists)`
- [bin/fm-watch.sh:3065-3067](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-watch.sh?plain=1#L3065-L3067) `` A hold recorded only in the backlog while the mate still says `working:` or `done:` is outside this guard ``

<a id="c97"></a>**c97** (code or document). A held question without a date leaves the list of what needs the captain after 14 days by default. The status report then shows it among the things that come next, with the reason, and an option brings it back.

- [bin/fm-fleet-snapshot.sh:36-37](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-fleet-snapshot.sh?plain=1#L36-L37) `else "aged" when an undated hold is at least FM_SNAPSHOT_UNDATED_HOLD_AGE_DAYS old (default 14;`
- [bin/fm-fleet-snapshot.sh:45-47](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-fleet-snapshot.sh?plain=1#L45-L47) `Renderers keep every non-live bucket out of the default Captain's Call, project it as a Charted Next gate stating why, and disclose it in omitted[]; --all-decisions reveals every captain hold`
- [.agents/skills/bearings/SKILL.md:54](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/bearings/SKILL.md?plain=1#L54-L54) `` Aging is only a presentation safety net, and re-holding with `--until` remains the durable deferral. ``

<a id="c98"></a>**c98** (code or document; read, and partly seen in a run). If a status log says that a question is resolved and the backlog still holds it for the captain, firstmate is shown the contradiction and nothing is closed automatically.

- [bin/fm-wake-drain.sh:563](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-wake-drain.sh?plain=1#L563-L563) `RECORD DIVERGENCE (answered in the status log, still held in the backlog - nothing was closed automatically)`
- [.agents/skills/captain-hold-lifecycle/SKILL.md:54](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/captain-hold-lifecycle/SKILL.md?plain=1#L54-L54) `it closes nothing, because a captain call closed wrongly leaves review entirely, which is worse than the noise.`
- [differ-1](runs/2027-01-01-holds.json), 19:35 UTC: A worker's status said that the question was answered while the backlog still held it. Reading the queue showed this, and the question stayed open.

<a id="c99"></a>**c99** (code or document). One alarm can reach the captain outside the terminal. It fires when the away-mode daemon cannot deliver its messages. By default it shows a banner on macOS and nothing outside the terminal elsewhere, and the captain can set a command that reaches a phone. During an absence that daemon does not run on Pi, nor on Claude with default settings.

- [docs/wedge-alarm.md:4](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/wedge-alarm.md?plain=1#L4-L4) `` When injection cannot confirm a submit past `FM_MAX_DEFER_SECS`, `inject_wedge_alarm` raises a loud, rate-limited alarm ``
- [docs/wedge-alarm.md:21](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/wedge-alarm.md?plain=1#L21-L21) `` An absent `config/wedge-alarm` behaves as `auto`, which is default-on on macOS. ``
- [docs/wedge-alarm.md:19](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/wedge-alarm.md?plain=1#L19-L19) `allowing delivery to a phone or pager service.`
- [docs/wedge-alarm.md:16](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/wedge-alarm.md?plain=1#L16-L16) `Other platforms have no built-in OS channel`
- [.agents/skills/afk/SKILL.md:32](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/afk/SKILL.md?plain=1#L32-L32) `The away daemon is no longer launched on Pi`
- [.agents/skills/afk/SKILL.md:36](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/afk/SKILL.md?plain=1#L36-L36) `` `bin/fm-afk-launch.sh start` and `start-native` refuse the away daemon on that home. ``
- [docs/supervision-host.md:23](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/supervision-host.md?plain=1#L23-L23) `The host runs by default on a Claude primary`

<a id="c100"></a>**c100** (code or document). The helper does not run in every home. On Pi it is a second conversation. On Claude it is the default, and on five other AI tools it must be switched on. While the captain is there, the version outside Pi works on Claude and Cursor only. Without it, the main agent gets the events, or during an absence a daemon sorts them by fixed rules.

- [docs/configuration.md:309](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/configuration.md?plain=1#L309-L309) `Otherwise a Claude primary runs the host by default`
- [docs/configuration.md:310](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/configuration.md?plain=1#L310-L310) `` A Cursor, OpenCode, omp, Grok, or Codex primary runs the host only while `config/supervision-host` exists ``
- [docs/configuration.md:311](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/configuration.md?plain=1#L311-L311) `and a Pi primary keeps its in-process supervision branch whatever either file says.`
- [docs/supervision-host.md:25](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/supervision-host.md?plain=1#L25-L25) `away on all six, and attended on Claude and Cursor`
- [.agents/skills/afk/SKILL.md:164](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/afk/SKILL.md?plain=1#L164-L164) `classifies each presented record in bash`

<a id="c101"></a>**c101** (instruction). Landing a local branch always waits for the captain's return, whatever the parting words say. The script enforces this against the helper and not against the main agent.

- [.agents/skills/afk/SKILL.md:63](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/afk/SKILL.md?plain=1#L63-L63) `local-only landing always waits for the captain`
- [bin/fm-merge-local.sh:47-48](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-merge-local.sh?plain=1#L47-L48) `so a parked main keeps it held for the captain's return.`
- [bin/fm-merge-local.sh:52](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-merge-local.sh?plain=1#L52-L52) `fm_lease_forbid_branch "local-only landing (fm-merge-local)"`

<a id="c102"></a>**c102** (code or document). A display setting called /calm hides the machinery in the conversation, on Pi and behind an early-access flag on Claude Code. It is off by default.

- [docs/calm.md:3](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/calm.md?plain=1#L3-L3) `Calm is Firstmate's conversation-only transcript presentation toggle.`
- [docs/calm.md:11](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/calm.md?plain=1#L11-L11) `| Claude Code | Available behind that harness's default-off early-access function-hooks flag`
- [docs/calm.md:13](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/calm.md?plain=1#L13-L13) `Calm is off by default.`

<a id="c103"></a>**c103** (code or document). There is also a spoken interface that answers from records and queues requests, a way to read and send email, and a status command that does not disturb firstmate.

- [docs/voice-relay.md:33](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/voice-relay.md?plain=1#L33-L33) `The relay reads records and queues work. It never changes a project`
- [docs/configuration.md:1512](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/configuration.md?plain=1#L1512-L1512) `reads unseen IMAP messages and sends one SMTP message.`
- [bin/fm-inbox.sh:15-16](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-inbox.sh?plain=1#L15-L16) `Reads no network and appends NO wake, so it never interrupts work`

<a id="c104"></a>**c104** (instruction). For a request made on X or Discord the agent may post up to three follow-ups in the same thread within 7 days, for news that the captain would want.

- [.agents/skills/fmx-respond/SKILL.md:66](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/fmx-respond/SKILL.md?plain=1#L66-L66) `Firstmate gets up to **three** follow-ups per mention, within a 7-day window, chained in the same thread`

<a id="c105"></a>**c105** (code or document). Questions and blockers that are still open in the workers' status logs are listed each time the main agent reads its queue, unless the list is cut for length.

- [bin/fm-wake-drain.sh:453-454](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-wake-drain.sh?plain=1#L453-L454) `Print the consolidated OPEN DECISIONS section: every still-open needs-decision/blocked, fleet-wide, folded from the durable status logs`
- [bin/fm-wake-drain.sh:459-460](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-wake-drain.sh?plain=1#L459-L460) `Runs on every drain`

<a id="c106"></a>**c106** (code or document). The merge script refuses to bypass a branch's protection, to delete a branch or to merge automatically later, unless it is given an extra option. The option is meant for an explicit instruction from the captain, and the script does not ask for proof of one.

- [bin/fm-pr-merge.sh:381](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-pr-merge.sh?plain=1#L381-L381) `[ "$ATTENDED_OVERRIDE" = true ] && return 0`
- [bin/fm-pr-merge.sh:168](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-pr-merge.sh?plain=1#L168-L168) `explicit captain instruction and never skips the live green check`

<a id="c107"></a>**c107** (instruction). A general rule tells the agent to file and hold a pending decision that is worth tracking.

- [AGENTS.md:366](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L366-L366) `When a main-side thread such as a pending captain decision or relay reminder is worth durable tracking, file it as its own work item and hold it through that wrapper.`
