# Faults in the prompts, one by one

Written by `promptmap` from [faults.json](faults.json). The [study](README.md) says how they were found and checked, and which matter most. **Major** means that a model which reads in good faith could do harm, stop, or leave a decision unnoticed.

## Two texts, or a text and the code, ask for opposite things

<a id="f1"></a>**f1** The away skill says authority never changes, yet tells the first mate to hold green merges that the captain's standing permission for the project already allows. *(major)*

- When: A project has yolo on. The captain types plain /afk with no words. A green, in-scope PR becomes ready. Section 7 says firstmate merges it itself; one line of the skill keeps that authority, the next says a merge the words do not call for waits for the return.
- In its defence: The more specific sentence (line 96) could be read as the rule for away time. Then line 94 is false for yolo projects. The script cannot settle it: it permits every green merge while away.
- Seen by: first mate, helper
- Where: [AGENTS.md:234](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L234-L234), [.agents/skills/afk/SKILL.md:94](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/afk/SKILL.md?plain=1#L94-L94), [.agents/skills/afk/SKILL.md:95](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/afk/SKILL.md?plain=1#L95-L95), [.agents/skills/afk/SKILL.md:96](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/afk/SKILL.md?plain=1#L96-L96), [.agents/skills/afk/SKILL.md:15](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/afk/SKILL.md?plain=1#L15-L15)

<a id="f2"></a>**f2** If the captain returns from away mode by typing /quiet, the texts disagree, and without the supervision host quiet mode is announced while the away record stays. *(major)*

- When: Codex home without the host: the captain comes back and types /quiet. The check exits 1, so the skill goes on and announces quiet mode. The record stays away: things keep waiting for a return, and the return summary is never given.
- In its defence: The entry command prints that the away posture is still recorded, and the away skill is loaded too. But the quiet skill handles a live away record only on homes with the host, and the safety skill calls the message a refresh.
- Settled by: Only the away skill's return rule, if the model applies it first: any message not starting with /afk is the return.
- Seen by: first mate
- Where: [.agents/skills/quiet/SKILL.md:31](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/quiet/SKILL.md?plain=1#L31-L31), [.agents/skills/quiet/SKILL.md:46](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/quiet/SKILL.md?plain=1#L46-L47), [.agents/skills/away-quiet-supervision/SKILL.md:21](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/away-quiet-supervision/SKILL.md?plain=1#L21-L21), [.agents/skills/afk/SKILL.md:71](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/afk/SKILL.md?plain=1#L71-L71), [bin/fm-afk-contract.sh:24](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-afk-contract.sh?plain=1#L24-L25)

<a id="f3"></a>**f3** The second mate's charter says nobody reads its chat and every captain sentence goes to the status file, yet captain messages typed there must be answered in chat. *(major)*

- When: The captain types to the second mate: fix X and tell me when it is done. When the work ends later, one text demands a status line and never chat, the other demands chat and not the status file.
- In its defence: The sentence on typed messages is more specific and clearly covers the immediate reply. But the general rule is absolute, neither names the exception, and nothing says where a later result or question from such a request goes.
- Seen by: second mate
- Where: [bin/fm-brief.sh:465](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-brief.sh?plain=1#L465-L465), [bin/fm-brief.sh:466](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-brief.sh?plain=1#L466-L466), [bin/fm-brief.sh:481](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-brief.sh?plain=1#L481-L481), [AGENTS.md:15](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L15-L15), [AGENTS.md:350](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L350-L350)

<a id="f4"></a>**f4** An ordinary automatic notification carries the same mark that tells the first mate to load the skill for entering away mode, even while the captain is present. *(minor)*

- When: On Pi, omp or OpenCode the captain is present and a normal wake arrives. It starts with the mark, so the rule says to invoke the away skill, described as entering away mode. At best a 274 line skill is loaded for nothing.
- In its defence: The entry steps are headed by the /afk command, and the skill says nothing infers away mode from chat. The safety skill names only messages from the away supervisor. AGENTS.md never explains the mark.
- Seen by: first mate, second mate
- Where: [AGENTS.md:300](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L300-L300), [.agents/skills/afk/SKILL.md:4](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/afk/SKILL.md?plain=1#L4-L4), [.agents/skills/afk/SKILL.md:23](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/afk/SKILL.md?plain=1#L23-L24), [.agents/skills/away-quiet-supervision/SKILL.md:3](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/away-quiet-supervision/SKILL.md?plain=1#L3-L3), [bin/fm-operational-input.sh:59](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-operational-input.sh?plain=1#L59-L59), [.agents/skills/afk/SKILL.md:16](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/afk/SKILL.md?plain=1#L16-L16)

<a id="f5"></a>**f5** With standing merge permission the first mate should land local work itself, but the away skill says local landing always waits for the captain. *(minor)*

- When: Away mode on a local-only project with yolo on; the worker reports a clean ready branch.
- In its defence: The skill is specific to away time, and the script refuses the supervision branch and says a parked main keeps the landing held for the return. But the script accepts the main agent, and line 15 of the skill denies any change of authority.
- Seen by: first mate
- Where: [AGENTS.md:234](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L234-L234), [.agents/skills/afk/SKILL.md:63](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/afk/SKILL.md?plain=1#L63-L63), [.agents/skills/afk/SKILL.md:15](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/afk/SKILL.md?plain=1#L15-L15), [bin/fm-merge-local.sh:9](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-merge-local.sh?plain=1#L9-L9)

<a id="f6"></a>**f6** AGENTS.md lets the captain's explicit words unlock a destructive action, but the away skill says words given before leaving never can. *(minor)*

- When: The captain leaves with "/afk when PR X lands, delete the old-data branch in project Y". It names one concrete action and object. AGENTS.md says a Firstmate-written rule must then not rigidly block it; the skill says it is never pre-authorizable and must wait.
- In its defence: An instruction for hours later is hardly current, and the captain is told at entry what will wait. But the skill calls the words an explicit instruction, and the helper's prompt seems to leave room for a discard the captain named.
- Settled by: Largely AGENTS.md lines 415 and 416 (current and recent only), and the entry announcement, which says such actions wait.
- Seen by: first mate
- Where: [AGENTS.md:419](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L419-L419), [.agents/skills/afk/SKILL.md:102](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/afk/SKILL.md?plain=1#L102-L102), [.agents/skills/afk/SKILL.md:101](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/afk/SKILL.md?plain=1#L101-L101), [.agents/skills/afk/SKILL.md:50](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/afk/SKILL.md?plain=1#L50-L50), [bin/fm-branch-prompt.sh:130](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-branch-prompt.sh?plain=1#L130-L130)

<a id="f7"></a>**f7** The shared safety skill says to treat unclear input as an exit, but quiet mode may end only when the captain plainly asks to leave it. *(minor)*

- When: In quiet mode the captain writes something like "ok, back to it". The shared skill says its facts apply to both modes and ends with a bias toward exit; the quiet skill says ordinary chat is never the exit.
- In its defence: The reason given (a present captain) makes sense only for away mode.
- Settled by: Line 22 of the same shared skill says quiet mode stays until an explicit /quiet off.
- Seen by: first mate
- Where: [.agents/skills/away-quiet-supervision/SKILL.md:12](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/away-quiet-supervision/SKILL.md?plain=1#L12-L12), [.agents/skills/away-quiet-supervision/SKILL.md:24](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/away-quiet-supervision/SKILL.md?plain=1#L24-L24), [.agents/skills/quiet/SKILL.md:53](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/quiet/SKILL.md?plain=1#L53-L54), [.agents/skills/quiet/SKILL.md:67](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/quiet/SKILL.md?plain=1#L67-L68)

<a id="f8"></a>**f8** If the captain returns from away mode by typing /ahoy, one skill demands a script first and the other forbids shell commands. *(minor)*

- When: The captain comes back and types /ahoy to hear what happened. The away skill requires bin/fm-afk-return.sh before acting on that message. Ahoy allows only the session-start check, forbids shell commands and file reads, and recaps visible history, where a parked main saw almost nothing.
- In its defence: That order is clear enough: return first, then ahoy. But ahoy names exactly one permitted preliminary step and never mentions this case, while bearings does.
- Settled by: The "before acting on the message" wording of the away skill, if followed first.
- Seen by: first mate
- Where: [.agents/skills/afk/SKILL.md:72](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/afk/SKILL.md?plain=1#L72-L72), [.agents/skills/ahoy/SKILL.md:42](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/ahoy/SKILL.md?plain=1#L42-L42), [.agents/skills/ahoy/SKILL.md:16](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/ahoy/SKILL.md?plain=1#L16-L16)

<a id="f9"></a>**f9** A refused lock must be reported with its exact diagnostic, while captain messages may not mention locks or quote tool output. *(minor)*

- When: The session starts read-only and the first message to the captain must explain why.
- In its defence: "Exact" may mean precise and not guessed, as the same sentence warns that another session is only one possible cause. Section 9 would then govern the words. No sentence joins the two.
- Seen by: first mate
- Where: [AGENTS.md:80](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L80-L80), [AGENTS.md:317](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L317-L317), [AGENTS.md:333](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L333-L333)

<a id="f10"></a>**f10** An escalated finding must state five elements, but every helper report is limited to one or two sentences. *(minor)*

- When: While the captain is away, a finding would expand the contract. The policy demands requirement, expansion, smallest alternative, both consequences and a recommendation; the report step allows a one or two sentence summary. The helper must drop parts or break the limit.
- In its defence: The limit is not enforced by the script. The return brief also lists the worker's own open decision line, so the decision is not lost, and the first mate can rebuild the five elements.
- Seen by: helper
- Where: [bin/fm-branch-prompt.sh:54](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-branch-prompt.sh?plain=1#L54-L54), [.agents/skills/ask-user-authority/SKILL.md:41](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/ask-user-authority/SKILL.md?plain=1#L41-L41)

<a id="f11"></a>**f11** The verdict list sends every ask-user finding to the captain, while the away section lets the helper decide some itself. *(minor)*

- When: Away, a finding is a plain bug fix inside accepted intent. The helper answers it with --resolve-key. Whether its report is then captain or routine is not stated.
- In its defence: An extra captain verdict is harmless, and "when genuinely in doubt, choose captain" applies.
- Settled by: For who decides: the Postures exception. For the verdict of a finding already decided: nothing; the exception names the role limits, not the verdict list.
- Seen by: helper
- Where: [bin/fm-branch-prompt.sh:85](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-branch-prompt.sh?plain=1#L85-L85), [bin/fm-branch-prompt.sh:126](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-branch-prompt.sh?plain=1#L126-L126), [bin/fm-branch-prompt.sh:113](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-branch-prompt.sh?plain=1#L113-L113)

<a id="f12"></a>**f12** On a real tie between candidates, one text says to break it without bias and the other says to stop and ask the captain. *(minor)*

- When: Two profiles have equal spendPriority and pass all gates. AGENTS.md reads as choose fairly; the skill says stop and report every tied candidate.
- In its defence: The skill can be read as the detailed form of the AGENTS.md line. But the skill says AGENTS.md owns the tie rule, and AGENTS.md says the skill owns selection.
- Settled by: The skill, which must be loaded before any choice, says stop. docs/configuration.md agrees for the automatic resolver: a genuine tie gives `escalate`.
- Seen by: first mate, second mate
- Where: [AGENTS.md:103](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L103-L103), [.agents/skills/quota-array-dispatch/SKILL.md:128](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/quota-array-dispatch/SKILL.md?plain=1#L128-L128), [.agents/skills/quota-array-dispatch/SKILL.md:16](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/quota-array-dispatch/SKILL.md?plain=1#L16-L16), [AGENTS.md:105](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L105-L105)

<a id="f13"></a>**f13** Harness notes recommend running vendor CLIs to check sign-in, while the quota skill forbids it. *(minor)*

- When: The sign-in of a Gemini or Devin candidate is in doubt. The harness file suggests a headless run or an auth status command; the skill allows only fm-vendor-auth-probe.sh, whose one registered probe is grok.
- In its defence: The ban sits in the quota procedure for arrays, and the harness notes may describe single-profile dispatch. Neither text says so.
- Seen by: first mate, second mate
- Where: [.agents/skills/quota-array-dispatch/SKILL.md:90](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/quota-array-dispatch/SKILL.md?plain=1#L90-L90), [.agents/skills/quota-array-dispatch/SKILL.md:92](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/quota-array-dispatch/SKILL.md?plain=1#L92-L92), [.agents/skills/harness-adapters/references/harness/gemini.md:44](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/harness-adapters/references/harness/gemini.md?plain=1#L44-L44), [.agents/skills/harness-adapters/references/harness/devin.md:18](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/harness-adapters/references/harness/devin.md?plain=1#L18-L18)

<a id="f14"></a>**f14** The Orca checklist names Kimi as a harness that runs there, but a Kimi spawn on Orca is refused. *(minor)*

- When: The first mate picks Kimi with the Orca backend after reading firstmate-orca; the spawn refuses at preflight.
- In its defence: The list only explains what a harness is.
- Settled by: kimi.md, once harness-adapters is loaded with the Kimi file, and the refusal itself.
- Seen by: first mate, second mate
- Where: [.agents/skills/firstmate-orca/SKILL.md:16](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/firstmate-orca/SKILL.md?plain=1#L16-L16), [.agents/skills/harness-adapters/references/harness/kimi.md:26](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/harness-adapters/references/harness/kimi.md?plain=1#L26-L26), [bin/fm-backend.sh:773](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-backend.sh?plain=1#L773-L773)

<a id="f15"></a>**f15** The Orca checklist tells the first mate to use the watcher script directly, which the guard denies. *(minor)*

- When: After an Orca spawn the first mate runs bin/fm-watch.sh. Where the guard before tool calls is installed, the call is blocked with a message naming the right scripts; elsewhere a healthy running watcher makes the call end as already running.
- In its defence: The bullet could mean only that the watcher should be running.
- Settled by: AGENTS.md section 8 and primary-hooks.md "Follow only that rendered protocol"; the skill says it does not replace AGENTS.md.
- Seen by: first mate, second mate
- Where: [.agents/skills/firstmate-orca/SKILL.md:47](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/firstmate-orca/SKILL.md?plain=1#L47-L47), [AGENTS.md:258](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L258-L258), [bin/fm-arm-command-policy.mjs:28](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-arm-command-policy.mjs?plain=1#L28-L28)

<a id="f16"></a>**f16** The Codex Desktop prompt allows only six status prefixes and then requires a rule that needs a seventh. *(minor)*

- When: The blocker of a Desktop worker clears. The brief requires a resolved line; the list forbids it, so the blocker stays open in the ledger.
- In its defence: The next line points at the brief, and a reader may treat resolved as the exception.
- Seen by: first mate, worker on a change, worker on an investigation
- Where: [.agents/skills/firstmate-codexapp/SKILL.md:64](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/firstmate-codexapp/SKILL.md?plain=1#L64-L64), [.agents/skills/firstmate-codexapp/SKILL.md:65](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/firstmate-codexapp/SKILL.md?plain=1#L65-L65), [bin/fm-brief.sh:643](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-brief.sh?plain=1#L643-L643)

<a id="f17"></a>**f17** The Claude notes say both that a recorded decline leaves the worker stuck on the trust dialog and that the spawn is refused before launch. *(minor)*

- When: A project has declined external imports. One line predicts a wedged pane to inspect; the next says no worker launches.
- In its defence: The second line is the more specific about fm-spawn.
- Settled by: The code: the spawn exits 1 when fm-claude-trust.sh fails.
- Seen by: first mate, second mate
- Where: [.agents/skills/harness-adapters/references/harness/claude.md:28](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/harness-adapters/references/harness/claude.md?plain=1#L28-L28), [.agents/skills/harness-adapters/references/harness/claude.md:30](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/harness-adapters/references/harness/claude.md?plain=1#L30-L30), [bin/fm-spawn.sh:4586](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-spawn.sh?plain=1#L4586-L4586)

<a id="f18"></a>**f18** AGENTS.md requires the harness skill before every recovery and interrupt, while the recovery skill requires it only for special cases. *(minor)*

- When: The first mate interrupts a looping worker with fm-control. One text demands loading the router and two references; the other does not.
- In its defence: The skill may only name moments when it matters most.
- Settled by: AGENTS.md is the wider rule and nothing in the skill waives it.
- Seen by: first mate, second mate
- Where: [AGENTS.md:88](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L88-L88), [.agents/skills/stuck-crewmate-recovery/SKILL.md:22](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/stuck-crewmate-recovery/SKILL.md?plain=1#L22-L22)

<a id="f19"></a>**f19** The charter says scripts already publish ready work and merges and only judgement is left to report, then orders the second mate to report ready and landed work. *(minor)*

- When: A second mate merges a PR under standing authority. By one passage the script has published it; by the other an unreported merge reaches the captain as silence, so it writes a second line for the same fact.
- In its defence: docs/secondmate-parent-channel.md calls duplicates harmless, but the second mate is not shown that, and the charter wording makes the scripts look insufficient.
- Seen by: second mate
- Where: [bin/fm-brief.sh:467](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-brief.sh?plain=1#L467-L467), [bin/fm-brief.sh:468](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-brief.sh?plain=1#L468-L468), [bin/fm-brief.sh:493](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-brief.sh?plain=1#L493-L493), [bin/fm-brief.sh:494](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-brief.sh?plain=1#L494-L494)

<a id="f20"></a>**f20** A scout may write only its report and status file outside its worktree, yet must pass a completion check whose commands change the home's task list and task record. *(minor)*

- When: A scout's report leaves one choice to the captain. Rule 2 forbids all outside writes but two. The definition of done orders the completion check, which writes the home's task list and records.
- In its defence: Running an ordered script need not count as writing a file, and the definition of done is the more specific order. The steering inbox is allowed by the worker role text; the check is not mentioned.
- Seen by: worker on an investigation
- Where: [bin/fm-brief.sh:626](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-brief.sh?plain=1#L626-L626), [bin/fm-brief.sh:652](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-brief.sh?plain=1#L652-L652), [.agents/skills/captain-hold-lifecycle/SKILL.md:25](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/captain-hold-lifecycle/SKILL.md?plain=1#L25-L25), [.agents/skills/captain-hold-lifecycle/SKILL.md:21](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/captain-hold-lifecycle/SKILL.md?plain=1#L21-L21)

<a id="f21"></a>**f21** With the no-turn waiting option on, the worker is told to reattach with --wait and a chosen duration, and also to reattach without any flags. *(minor)*

- When: A no-mistakes drive call returns after its hold with no gate. The Waiting section says axi run --wait, just under the tool limit; the definition of done says axi run without flags.
- In its defence: Both forms reattach, and the brief gives --wait a default of 8 minutes, so the bare form fits a ten-minute limit. 'Without flags' probably means without --intent. In Pi, where 45 minutes are allowed, the two cost very different numbers of turns.
- Seen by: worker on a change
- Where: [bin/fm-brief.sh:413](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-brief.sh?plain=1#L413-L413), [bin/fm-brief.sh:411](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-brief.sh?plain=1#L411-L411), [bin/fm-dod-lib.sh:350](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-dod-lib.sh?plain=1#L350-L350)

<a id="f22"></a>**f22** On a Gerrit project the worker must pass a skip option on every pipeline run command, but must rejoin a running pipeline with the same command without any options. *(minor)*

- When: In a Gerrit no-mistakes task a drive call times out. 'Every' run needs the skip list; the reattach rule forbids flags.
- In its defence: Reattaching joins an existing run, and by the brief a bare call refuses when none is active, so the harm is small. The base-branch sentence in the same file says 'that starts a run', the precise wording missing here.
- Seen by: worker on a change
- Where: [bin/fm-dod-lib.sh:445](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-dod-lib.sh?plain=1#L445-L445), [bin/fm-dod-lib.sh:356](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-dod-lib.sh?plain=1#L356-L356)

<a id="f23"></a>**f23** Workers are told to use gh-axi for GitHub operations, while the Waiting section prescribes the plain gh command for PR checks. *(minor)*

- When: With the no-turn option on, a worker waits for PR checks.
- In its defence: The Waiting line names one exact command for one purpose and is the more specific. On a Forgejo or Gerrit project the same line is still printed although gh cannot serve it.
- Seen by: worker on a change, worker on an investigation
- Where: [bin/fm-brief.sh:299](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-brief.sh?plain=1#L299-L299), [bin/fm-brief.sh:407](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-brief.sh?plain=1#L407-L407)

<a id="f24"></a>**f24** A worker on Firstmate itself is told never to add knowledge to AGENTS.md, and by the coding guidelines to put always-needed facts there. *(minor)*

- When: A Firstmate task adds a rule every session needs. The guidelines' first tier says AGENTS.md, inline; the brief allows only corrections of wrong text there.
- In its defence: If the task itself asks for an AGENTS.md change, that is the deliverable. Otherwise AGENTS.md agrees with the brief, two texts against one. The guidelines still tell the same worker to add there.
- Settled by: Partly: AGENTS.md 150-154 repeats the brief's rule for any project and calls additions a deliberate human choice. The guidelines never mention it.
- Seen by: worker on a change
- Where: [bin/fm-brief.sh:729](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-brief.sh?plain=1#L729-L729), [.agents/skills/firstmate-coding-guidelines/SKILL.md:23](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/firstmate-coding-guidelines/SKILL.md?plain=1#L23-L23), [.agents/skills/firstmate-coding-guidelines/SKILL.md:64](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/firstmate-coding-guidelines/SKILL.md?plain=1#L64-L64), [bin/fm-dod-lib.sh:133](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-dod-lib.sh?plain=1#L133-L133)

<a id="f25"></a>**f25** An ask the captain adds during validation is to be relayed to the worker and added to the intent, but the validation skill sends new requirements to follow-up work. *(minor)*

- When: While the pipeline runs the captain says: also handle empty input. AGENTS.md: append it to the brief's intent and tell the worker. The skill: a separate task unless the current work is completely invalidated.
- In its defence: The skill is loaded exactly for a mid-run requirement change and is the more specific text; AGENTS.md section 7 points to it. Neither says it limits the relay rule, and 'prefer' leaves room.
- Settled by: Largely: AGENTS.md 244 orders loading the validation skill for a requirement change during a run, and that skill is the specific rule for this moment.
- Seen by: first mate, second mate
- Where: [AGENTS.md:217](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L217-L217), [.agents/skills/validation-supervision/SKILL.md:15](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/validation-supervision/SKILL.md?plain=1#L15-L15), [.agents/skills/validation-supervision/SKILL.md:17](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/validation-supervision/SKILL.md?plain=1#L17-L17)

<a id="f26"></a>**f26** One skill calls every start-up information line finished business, while another says two such lines report an interrupted cleanup that still needs work. *(minor)*

- When: Session start prints "BOOTSTRAP_INFO: closed the backlog item for X after interrupted cleanup; its endpoint or local copy may remain". A reader of session-start-recovery alone ignores it, and the leftover worker endpoint or local copy stays.
- In its defence: The bootstrap-diagnostics description, which is always visible, names the exception, and the line itself says "should be reconciled". But nothing says which text wins, and session-start-recovery is the skill already open at that moment.
- Seen by: first mate, second mate
- Where: [.agents/skills/session-start-recovery/SKILL.md:42](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/session-start-recovery/SKILL.md?plain=1#L42-L42), [.agents/skills/bootstrap-diagnostics/SKILL.md:5](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/bootstrap-diagnostics/SKILL.md?plain=1#L5-L5), [.agents/skills/bootstrap-diagnostics/SKILL.md:53](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/bootstrap-diagnostics/SKILL.md?plain=1#L53-L53), [.agents/skills/agent-skill-trigger-index/SKILL.md:15](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/agent-skill-trigger-index/SKILL.md?plain=1#L15-L15)

<a id="f27"></a>**f27** The update skill says re-reading instructions cannot update a running agent, yet gives the first mate only that and lets it report itself as up to date. *(minor)*

- When: /updatefirstmate changes a skill the first mate has already loaded, or a start-up hook. The updater says reread-firstmate: yes; the first mate re-reads AGENTS.md only, keeps the old skill text and hooks, and tells the captain it is "on the latest".
- In its defence: A first mate cannot easily restart its own conversation, so re-reading is the best step available. In three short runs a model told the captain of its own accord that a fresh start is needed.
- Seen by: first mate
- Where: [.agents/skills/updatefirstmate/SKILL.md:21](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/updatefirstmate/SKILL.md?plain=1#L21-L21), [.agents/skills/updatefirstmate/SKILL.md:57](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/updatefirstmate/SKILL.md?plain=1#L57-L57), [.agents/skills/updatefirstmate/SKILL.md:91](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/updatefirstmate/SKILL.md?plain=1#L91-L91), [.agents/skills/updatefirstmate/SKILL.md:92](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/updatefirstmate/SKILL.md?plain=1#L92-L92)

<a id="f28"></a>**f28** For an unclear request the skill for public mentions says to start the smallest step, while AGENTS.md says to answer and ask one question. *(minor)*

- When: A mention reads "could the export be faster?". AGENTS.md: answer, ask whether to build. fmx-respond: start the smallest safe step the request implies, for example a scout.
- In its defence: The smallest step may be only a backlog entry, which is harmless, and the AGENTS.md sentence is aimed at design work. The skill does not limit the step to that, and it ranks itself above AGENTS.md only for public wording.
- Seen by: first mate
- Where: [.agents/skills/fmx-respond/SKILL.md:176](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/fmx-respond/SKILL.md?plain=1#L176-L176), [AGENTS.md:182](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L182-L182)

<a id="f29"></a>**f29** The skill for public mentions uses the last status line to tell how work stands, which AGENTS.md says it does not show. *(minor)*

- When: A mention asks how the fix is going. The last status line says blocked, but the worker has moved on; the first mate posts a stale answer in public.
- In its defence: The skill calls it "the latest status event", and AGENTS.md is always loaded, so a careful reader will check. Yet the step is headed as what the instance "genuinely knows right now" and the skill never names fm-crew-state.sh.
- Seen by: first mate
- Where: [.agents/skills/fmx-respond/SKILL.md:154](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/fmx-respond/SKILL.md?plain=1#L154-L154), [AGENTS.md:64](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L64-L64), [AGENTS.md:271](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L271-L271)

<a id="f30"></a>**f30** The project skill forbids any raw removal command and, in the next sentence, authorizes the first mate to remove the clone directly. *(minor)*

- When: The captain approves removing a project and all checks are clean. There is no removal script, so the only direct way is a deletion command on the clone, which the sentence before forbids.
- In its defence: Read in order, the ban may apply only until the preflight is clean. The ban says "never" without that limit; "raw" is not explained and no other way is named.
- Seen by: first mate
- Where: [.agents/skills/project-management/SKILL.md:101](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/project-management/SKILL.md?plain=1#L101-L101), [.agents/skills/project-management/SKILL.md:102](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/project-management/SKILL.md?plain=1#L102-L102), [AGENTS.md:32](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L32-L32)

<a id="f31"></a>**f31** For a project clone stuck on unsaved or diverged work, the playbook lets the first mate resolve it, which the first hard rule forbids. *(minor)*

- When: FLEET_SYNC reports STUCK: on a feature branch, 12 commits behind. The first mate reads "dispatch a crewmate or resolve it" and switches branch or commits in projects/<name>.
- In its defence: "Resolve it" may include asking the captain, who can approve a concrete operation.
- Settled by: AGENTS.md lists the only exceptions in hard rule 1; repairing a stuck clone is not among them without the captain's concrete approval.
- Seen by: first mate
- Where: [.agents/skills/bootstrap-diagnostics/SKILL.md:46](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/bootstrap-diagnostics/SKILL.md?plain=1#L46-L46), [AGENTS.md:29](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L29-L29)

<a id="f32"></a>**f32** The stow skill explains "safe to reset" as nothing lost from this session, but forbids saying so when any other home is over budget or unreachable. *(minor)*

- When: Everything is filed and this home is within budget, but a remote second mate is offline. The first mate must say the session is not safe to reset, although nothing it knows would be lost.
- In its defence: The conditions are explicit, so the action is clear: do not claim it. They are deliberate pressure against hiding an overrun. Still, the report misinforms the captain about the question asked.
- Seen by: first mate
- Where: [.agents/skills/stow/SKILL.md:270](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/stow/SKILL.md?plain=1#L270-L270), [.agents/skills/stow/SKILL.md:301](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/stow/SKILL.md?plain=1#L301-L301), [.agents/skills/stow/SKILL.md:294](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/stow/SKILL.md?plain=1#L294-L294), [.agents/skills/stow/SKILL.md:130](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/stow/SKILL.md?plain=1#L130-L130)

<a id="f33"></a>**f33** Changes to Firstmate itself always need an explicit merge approval in CONTRIBUTING, but follow the ordinary rule, including standing merge authority, in AGENTS.md. *(minor)*

- When: The Firstmate repository is registered with yolo on and a PR is green. AGENTS.md lets the first mate merge it, CONTRIBUTING requires an explicit approval.
- In its defence: CONTRIBUTING addresses contributors, for whom a maintainer always decides, and AGENTS.md is the file the first mate always has. But CONTRIBUTING speaks to firstmate in the same section and makes no distinction.
- Seen by: first mate, worker on a change
- Where: [CONTRIBUTING.md:85](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/CONTRIBUTING.md?plain=1#L85-L85), [AGENTS.md:49](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L49-L49), [AGENTS.md:234](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L234-L234)

<a id="f34"></a>**f34** VISION.md says the first mate never does the work itself, not even the smallest change, while AGENTS.md names two cases in which it does. *(minor)*

- When: A worker or reviewer judges a change against VISION.md, or the captain asks the first mate to edit one project file.
- In its defence: A vision states direction, not procedure, and no prompt of a running role loads it.
- Settled by: For the approved project edit: VISION.md itself says a current explicit captain instruction outranks any standing rule. For Firstmate's own files with an empty fleet nothing settles it.
- Seen by: first mate, worker on a change
- Where: [VISION.md:25](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/VISION.md?plain=1#L25-L25), [AGENTS.md:32](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L32-L32), [AGENTS.md:47](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L47-L47)

<a id="f35"></a>**f35** The test instructions make their own folder for the terminal socket, while the lab script says it is the single owner of that folder. *(minor)*

- When: A gate test starts a real first mate in a lab home. Following the YAML with $LAB/tmux bypasses the helper's short private socket folder, its permission checks and its check that the server has stopped.
- In its defence: The YAML way works when the temporary path is short enough, and it is the text the test agent sees. The script header is the stated owner.
- Seen by: agent of the review pipeline
- Where: [.no-mistakes.yaml:43](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.no-mistakes.yaml?plain=1#L43-L43), [bin/fm-lab-home.sh:18](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-lab-home.sh?plain=1#L18-L18)

<a id="f36"></a>**f36** AGENTS.md sends any saved away record to the away skill, though another skill says such a record can mean the captain is present and wants quiet. *(minor)*

- When: A session stops after the quiet record is written but before its flag is set. On restart, section 8 read literally starts the away skill, which treats the captain as absent and may replace the quiet record.
- In its defence: The gap between writing the record and the flag is short, and the start-up report says plainly that the captain is present. Only the sentence in AGENTS.md is behind.
- Settled by: The away-quiet-supervision skill, loaded whenever either record exists, says a record carrying quiet mode belongs to quiet mode; the start-up report says so too.
- Seen by: first mate, second mate
- Where: [AGENTS.md:300](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L300-L300), [AGENTS.md:301](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L301-L301), [.agents/skills/away-quiet-supervision/SKILL.md:16](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/away-quiet-supervision/SKILL.md?plain=1#L16-L16), [.agents/skills/quiet/SKILL.md:44](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/quiet/SKILL.md?plain=1#L44-L44)

## A text says something that the code does not do

<a id="f37"></a>**f37** After a restart in away mode without a daemon, the supervision block of the start report says away mode is inactive, and a later section says it is active. *(minor)*

- When: The captain typed /afk on Pi or a default Claude home and the session restarts. Only the away record exists. The start report first prints that away mode is inactive, and further down that the away posture is present and no daemon runs.
- In its defence: The later section is explicit, and on these homes ordinary supervision does continue. The first line checks only the daemon's file. Nothing in the report explains why the two lines differ.
- Settled by: AGENTS.md line 300 and the later AFK section of the same report: the record alone means away.
- Seen by: first mate, second mate
- Where: [bin/fm-supervision-instructions.sh:264](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-supervision-instructions.sh?plain=1#L264-L264), [bin/fm-session-start.sh:804](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-session-start.sh?plain=1#L804-L805), [.agents/skills/afk/SKILL.md:16](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/afk/SKILL.md?plain=1#L16-L16), [.agents/skills/afk/SKILL.md:65](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/afk/SKILL.md?plain=1#L65-L65), [bin/fm-session-start.sh:949](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-session-start.sh?plain=1#L949-L949)

<a id="f38"></a>**f38** Unread worker messages are shown only once, although the wake rule says the work stays available until it is acknowledged. *(minor)*

- When: A drain prints an UNREAD STATUS answer from a worker. The turn is interrupted before the acknowledgement. The queued wakes return at the next drain; the unread line does not.
- In its defence: "The work" may mean only the queued wakes, and the line stays in the task's status file.
- Settled by: AGENTS.md line 267 states the exception, two bullets earlier. The supervision block does not.
- Seen by: first mate, second mate
- Where: [AGENTS.md:269](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L269-L269), [AGENTS.md:269](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L269-L269), [docs/supervision-protocols/claude.md:5](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/supervision-protocols/claude.md?plain=1#L5-L5), [AGENTS.md:267](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L267-L267)

<a id="f39"></a>**f39** AGENTS.md says a running first mate loads only three places, but it also loads the supervision protocols and the tool extensions. *(minor)*

- When: An update changes only the supervision protocols or a tool extension. The updater watches the same three places, so it reports that the running first mate's instructions did not change.
- In its defence: The sentence mainly contrasts these with the public skills/ folder, and docs reach the model through a script in bin/. Extensions are loaded directly, and the block text is instruction text.
- Seen by: first mate, second mate
- Where: [AGENTS.md:400](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L400-L400), [AGENTS.md:71](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L71-L71), [docs/supervision-protocols/pi.md:41](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/supervision-protocols/pi.md?plain=1#L41-L41), [bin/fm-ff-lib.sh:232](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-ff-lib.sh?plain=1#L232-L232)

<a id="f40"></a>**f40** The prompt presents the merge-landed wake as the cleanup moment in both postures, but in attended mode that wake always goes to the first mate. *(minor)*

- When: Attended, a pull request lands. The wake is a check row, which the helper may not claim; it meets the task only through a later stale, signal or heartbeat row.
- In its defence: The same sentence also names later stale and heartbeat rows, which do reach it.
- Settled by: The Postures section says "main-owned rows never reach you" while attended, but does not say that check rows are main-owned.
- Seen by: helper
- Where: [bin/fm-branch-prompt.sh:67](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-branch-prompt.sh?plain=1#L67-L67), [bin/fm-branch-prompt.sh:68](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-branch-prompt.sh?plain=1#L68-L68), [.pi/extensions/lib/fm-branch-dispatch.ts:441](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.pi/extensions/lib/fm-branch-dispatch.ts?plain=1#L441-L441), [bin/fm-merge-outcome-lib.sh:105](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-merge-outcome-lib.sh?plain=1#L105-L105)

<a id="f41"></a>**f41** The Orca checklist says the spawn script creates the brief, but it refuses when no brief exists. *(minor)*

- When: A first mate that follows the checklist skips the brief and the spawn stops.
- In its defence: "Firstmate creates" may mean the agent; still, it is given as the result of using the spawn script.
- Settled by: AGENTS.md section 7: "Write the task-specific brief under section 11 before spawning."
- Seen by: first mate, second mate
- Where: [.agents/skills/firstmate-orca/SKILL.md:39](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/firstmate-orca/SKILL.md?plain=1#L39-L39), [bin/fm-spawn.sh:3207](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-spawn.sh?plain=1#L3207-L3207)

<a id="f42"></a>**f42** The Claude notes state the personal setup of one captain as true of every worker. *(minor)*

- When: In a home whose ~/.claude/CLAUDE.md imports nothing outside, the first mate is told that the imports dialog is the expected first-spawn case.
- In its defence: It is accurate for the home where it was observed, and the dialog advice is right when the dialog appears.
- Seen by: first mate, second mate
- Where: [.agents/skills/harness-adapters/references/harness/claude.md:23](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/harness-adapters/references/harness/claude.md?plain=1#L23-L23), [.agents/skills/harness-adapters/references/harness/claude.md:24](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/harness-adapters/references/harness/claude.md?plain=1#L24-L24)

<a id="f43"></a>**f43** The brief says each status line wakes the first mate, but the watcher swallows lines without an urgent word while the worker is provably working. *(minor)*

- When: A worker appends 'working: setup done' in the middle of a turn and expects the first mate to be told now; while it is provably working, nobody is woken.
- In its defence: It is a useful overstatement that keeps lines few; done, blocked, failed and needs-decision do wake.
- Seen by: worker on a change, worker on an investigation
- Where: [bin/fm-brief.sh:632](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-brief.sh?plain=1#L632-L632), [bin/fm-watch.sh:2984](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-watch.sh?plain=1#L2984-L2984), [bin/fm-watch.sh:3042](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-watch.sh?plain=1#L3042-L3042)

<a id="f44"></a>**f44** The landing and validation skills describe only the 'checks green' ready report, so a Gerrit worker's correct report and its publishing from its own copy do not fit them. *(minor)*

- When: A no-mistakes worker on a Gerrit project reports 'PR <change url> published for review'. The skill expects 'checks green' and says such a worker never pushes from its copy, though its brief orders it to publish from that copy.
- In its defence: The skill points to bin/fm-dod-lib.sh, whose header explains Gerrit, and the scripts accept the report. The skill text itself makes the signal depend on mode alone and never names Gerrit.
- Seen by: first mate, second mate
- Where: [.agents/skills/ship-landing/SKILL.md:11](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/ship-landing/SKILL.md?plain=1#L11-L11), [.agents/skills/ship-landing/SKILL.md:16](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/ship-landing/SKILL.md?plain=1#L16-L16), [.agents/skills/validation-supervision/SKILL.md:32](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/validation-supervision/SKILL.md?plain=1#L32-L32), [bin/fm-dod-lib.sh:399](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-dod-lib.sh?plain=1#L399-L399), [bin/fm-dod-lib.sh:390](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-dod-lib.sh?plain=1#L390-L390)

<a id="f45"></a>**f45** The playbook for start-up warnings has no entry for one warning: that a second mate was not told about changed settings. *(minor)*

- When: Inherited settings changed and the message to a running second mate failed. The start-up report prints a CONFIG_REREAD line. The first mate opens the playbook for such lines and finds nothing about it; the second mate may keep using old settings meanwhile.
- In its defence: The line says what failed, the provisioning skill explains it, and most failed messages are kept and retried at the next start. The playbook and the script header that lists the formats both leave it out.
- Seen by: first mate, second mate
- Where: [.agents/skills/bootstrap-diagnostics/SKILL.md:14](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/bootstrap-diagnostics/SKILL.md?plain=1#L14-L14), [.agents/skills/bootstrap-diagnostics/SKILL.md:5](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/bootstrap-diagnostics/SKILL.md?plain=1#L5-L5), [.agents/skills/agent-skill-trigger-index/SKILL.md:15](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/agent-skill-trigger-index/SKILL.md?plain=1#L15-L15), [bin/fm-bootstrap.sh:546](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-bootstrap.sh?plain=1#L546-L546), [.agents/skills/secondmate-provisioning/SKILL.md:142](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/secondmate-provisioning/SKILL.md?plain=1#L142-L142)

<a id="f46"></a>**f46** The bootstrap playbook calls the branch restore the only git write the first mate may start in the primary checkout, but there are others. *(minor)*

- When: After reading this, the first mate faces /updatefirstmate, which fast-forwards the same checkout, or a direct edit of shared files with an empty fleet, which AGENTS.md permits.
- In its defence: The author may mean the only hand-typed git command, since updates run inside a script. The sentence does not say that, and shipping a direct edit also needs git.
- Seen by: first mate
- Where: [.agents/skills/bootstrap-diagnostics/SKILL.md:37](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/bootstrap-diagnostics/SKILL.md?plain=1#L37-L37), [.agents/skills/updatefirstmate/SKILL.md:44](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/updatefirstmate/SKILL.md?plain=1#L44-L44), [.agents/skills/updatefirstmate/SKILL.md:102](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/updatefirstmate/SKILL.md?plain=1#L102-L102), [AGENTS.md:47](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L47-L47)

<a id="f47"></a>**f47** The layout skill still speaks as if it were AGENTS.md. *(minor)*

- When: The tree calls AGENTS.md "this file" and cites "section 10" and "section 14" without naming a document; the skill has no such sections.
- In its defence: AGENTS.md is always loaded and its section numbers still match, so a model will guess correctly.
- Seen by: first mate, second mate
- Where: [.agents/skills/operational-home-layout/SKILL.md:12](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/operational-home-layout/SKILL.md?plain=1#L12-L12), [.agents/skills/operational-home-layout/SKILL.md:22](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/operational-home-layout/SKILL.md?plain=1#L22-L22), [.agents/skills/operational-home-layout/SKILL.md:16](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/operational-home-layout/SKILL.md?plain=1#L16-L16)

<a id="f48"></a>**f48** The list of shared files leaves out the docs, the tests, the vision file and the gate settings, though these are shared too. *(minor)*

- When: The first mate wants to fix docs/configuration.md or a test while workers are live. By the list it is neither shared tracked material (delegate, load the guidelines, use the pipeline) nor private state.
- In its defence: The sense is clear, and the guidelines themselves treat docs and tests. But the list is incomplete, and three texts define their scope by it.
- Seen by: first mate, worker on a change
- Where: [AGENTS.md:46](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L46-L46), [CONTRIBUTING.md:56](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/CONTRIBUTING.md?plain=1#L56-L56), [.agents/skills/agent-skill-trigger-index/SKILL.md:34](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/agent-skill-trigger-index/SKILL.md?plain=1#L34-L34), [.agents/skills/firstmate-coding-guidelines/SKILL.md:14](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/firstmate-coding-guidelines/SKILL.md?plain=1#L14-L14)

<a id="f49"></a>**f49** The README says AGENTS.md names when each agent skill is loaded, but it never mentions at least four of them. *(minor)*

- When: Somebody looks in AGENTS.md for when to load the skill on long waiting sources, Orca, the Codex desktop app or start-up warnings, and finds none of their names.
- In its defence: The descriptions are always visible and state the conditions, so a running first mate still finds them. Only the README sentence is out of date.
- Settled by: AGENTS.md section 13 says the skill descriptions are the trigger index.
- Seen by: first mate, second mate
- Where: [README.md:201](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/README.md?plain=1#L201-L201), [AGENTS.md:406](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L406-L406), [AGENTS.md:278](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L278-L278)

## A text points at something that its reader does not have

<a id="f50"></a>**f50** AGENTS.md sends a forced watcher repair to a path in the supervision block that the Claude block does not contain. *(minor)*

- When: On Claude the automatic watcher start has failed and work is under way. AGENTS.md says to use the emitted repair action and path. The Claude block says to inspect the hook and not to start the watcher by hand, but names no repair command.
- In its defence: Inspection is the intended repair on Claude, and the next turn end tries again by itself. What to do when the inspection finds a real fault is left open, next to the rule that no turn ends blind.
- Seen by: first mate
- Where: [AGENTS.md:261](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L261-L261), [AGENTS.md:291](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L291-L291), [docs/supervision-protocols/claude.md:12](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/supervision-protocols/claude.md?plain=1#L12-L12), [docs/supervision-protocols/claude.md:13](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/supervision-protocols/claude.md?plain=1#L13-L14), [bin/fm-supervision-instructions.sh:187](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-supervision-instructions.sh?plain=1#L187-L187)

<a id="f51"></a>**f51** The quiet skill points to a section name that does not exist in the away skill. *(minor)*

- When: On /quiet off the model is sent to a section "How to exit afk"; the heading is "How to exit: the return".
- In its defence: The right section is easy to guess.
- Seen by: first mate
- Where: [.agents/skills/quiet/SKILL.md:58](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/quiet/SKILL.md?plain=1#L58-L58), [.agents/skills/afk/SKILL.md:67](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/afk/SKILL.md?plain=1#L67-L67)

<a id="f52"></a>**f52** The playbook tells the helper to recover a second mate with a spawn command that refuses the helper, whether the captain is there or away. *(minor)*

- When: The watcher relaunches a dead second mate by itself. When that stops after repeated failures, or a remote second mate is stuck alive, the playbook names only fm-spawn with --secondmate, which exits 6 for the helper in both postures. The helper can only report.
- In its defence: The refusal is loud, a surviving failure is reported with verdict captain, and fm-control can relaunch a local second mate whose endpoint still exists.
- Settled by: Largely by code: secondmate_liveness_tick in bin/fm-watch.sh relaunches dead or missing second mates, by default checked every 60 seconds.
- Seen by: helper
- Where: [.agents/skills/stuck-crewmate-recovery/SKILL.md:31](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/stuck-crewmate-recovery/SKILL.md?plain=1#L31-L31), [.agents/skills/stuck-crewmate-recovery/SKILL.md:47](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/stuck-crewmate-recovery/SKILL.md?plain=1#L47-L47), [bin/fm-branch-prompt.sh:107](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-branch-prompt.sh?plain=1#L107-L107), [bin/fm-spawn.sh:1685](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-spawn.sh?plain=1#L1685-L1685), [bin/fm-watch.sh:1096](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-watch.sh?plain=1#L1096-L1096)

<a id="f53"></a>**f53** The playbook tells the helper to load skills, which it has no tool for. *(minor)*

- When: The helper must handle a second mate or a harness quirk. It has only Bash and Read (Pi: read, bash, report), with skills off, and the prompt gives no file path for these skills.
- In its defence: A skill is a file, and the working directory is the code root, so the helper could find and Read .agents/skills/<name>/SKILL.md. The prompt never says so.
- Seen by: helper
- Where: [.agents/skills/stuck-crewmate-recovery/SKILL.md:28](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/stuck-crewmate-recovery/SKILL.md?plain=1#L28-L28), [.agents/skills/stuck-crewmate-recovery/SKILL.md:22](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/stuck-crewmate-recovery/SKILL.md?plain=1#L22-L22), [.agents/skills/stuck-crewmate-recovery/SKILL.md:21](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/stuck-crewmate-recovery/SKILL.md?plain=1#L21-L21), [bin/fm-supervision-engine-lib.sh:353](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-supervision-engine-lib.sh?plain=1#L353-L353), [.pi/extensions/fm-branch-supervision.ts:1327](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.pi/extensions/fm-branch-supervision.ts?plain=1#L1327-L1327)

<a id="f54"></a>**f54** The relaunch step of the playbook cannot work for workers on zellij, cmux or Orca, and the playbook names only the tmux refusal. *(minor)*

- When: A worker on Orca, zellij or cmux is wedged. The playbook covers these backends for inspection, then says relaunch; fm-control refuses exit and relaunch on all three, and Orca also cannot send Escape.
- In its defence: The refusal is loud and docs/agent-control.md is linked; a surviving failure is escalated.
- Seen by: helper, first mate, second mate
- Where: [.agents/skills/stuck-crewmate-recovery/SKILL.md:38](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/stuck-crewmate-recovery/SKILL.md?plain=1#L38-L38), [.agents/skills/stuck-crewmate-recovery/SKILL.md:77](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/stuck-crewmate-recovery/SKILL.md?plain=1#L77-L77), [.agents/skills/stuck-crewmate-recovery/SKILL.md:45](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/stuck-crewmate-recovery/SKILL.md?plain=1#L45-L45), [bin/fm-control.sh:120](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-control.sh?plain=1#L120-L120), [.agents/skills/firstmate-orca/SKILL.md:64](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/firstmate-orca/SKILL.md?plain=1#L64-L64)

<a id="f55"></a>**f55** For Claude, Codex and Gemini the catalogue that must be checked before dispatch is only an interactive picker. *(minor)*

- When: The skill says to confirm that the catalogue lists the model. The harness files give a first mate no listing command for these three.
- In its defence: Uncertainty keeps the candidate eligible, and codex.md mentions a models_cache.json file.
- Settled by: Partly by model-and-effort.md: "An unreachable surface establishes nothing; report uncertainty instead of a verdict."
- Seen by: first mate, second mate
- Where: [.agents/skills/quota-array-dispatch/SKILL.md:69](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/quota-array-dispatch/SKILL.md?plain=1#L69-L69), [.agents/skills/harness-adapters/references/harness/claude.md:13](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/harness-adapters/references/harness/claude.md?plain=1#L13-L13), [.agents/skills/harness-adapters/references/harness/codex.md:16](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/harness-adapters/references/harness/codex.md?plain=1#L16-L16), [.agents/skills/harness-adapters/references/harness/gemini.md:20](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/harness-adapters/references/harness/gemini.md?plain=1#L20-L20)

<a id="f56"></a>**f56** Many links in the harness files break under the rule the router gives for resolving them, and some in rovo.md break under every rule. *(minor)*

- When: The router says to resolve nested links against the skill directory. Links with five "../" work only from the directory of the file itself; the verification and model-and-effort links in rovo.md exist from neither.
- In its defence: The file names are recognisable, so a model can find them by searching.
- Seen by: first mate, second mate
- Where: [.agents/skills/harness-adapters/SKILL.md:22](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/harness-adapters/SKILL.md?plain=1#L22-L22), [.agents/skills/harness-adapters/references/harness/agy.md:5](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/harness-adapters/references/harness/agy.md?plain=1#L5-L5), [.agents/skills/harness-adapters/references/harness/rovo.md:18](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/harness-adapters/references/harness/rovo.md?plain=1#L18-L18), [.agents/skills/harness-adapters/references/harness/rovo.md:23](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/harness-adapters/references/harness/rovo.md?plain=1#L23-L23), [.agents/skills/harness-adapters/references/harness/rovo.md:69](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/harness-adapters/references/harness/rovo.md?plain=1#L69-L69)

<a id="f57"></a>**f57** The worker-helper section of the quota skill points to a procedure and gates "above" that come after it. *(minor)*

- When: A reader looks above the section for the gates and finds only the introduction.
- In its defence: The headings are easy to find further down.
- Seen by: first mate, second mate
- Where: [.agents/skills/quota-array-dispatch/SKILL.md:32](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/quota-array-dispatch/SKILL.md?plain=1#L32-L32), [.agents/skills/quota-array-dispatch/SKILL.md:34](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/quota-array-dispatch/SKILL.md?plain=1#L34-L34), [.agents/skills/quota-array-dispatch/SKILL.md:58](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/quota-array-dispatch/SKILL.md?plain=1#L58-L58)

<a id="f58"></a>**f58** A scout gets commands with relative script paths, which are missing in other projects and use the wrong home when run in a Firstmate worktree. *(minor)*

- When: In a worktree of project shop, bin/fm-captain-hold.sh does not exist. In a Firstmate worktree it exists, but without FM_HOME it takes that worktree as its home; hold writes there and complete then refuses.
- In its defence: The brief gives the skill's absolute path, from which the script can be found, and the status path shows the home. The refusal is loud and names the wrong home. Still, neither text gives the full command.
- Seen by: worker on an investigation
- Where: [.agents/skills/captain-hold-lifecycle/SKILL.md:25](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/captain-hold-lifecycle/SKILL.md?plain=1#L25-L25), [.agents/skills/captain-hold-lifecycle/SKILL.md:27](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/captain-hold-lifecycle/SKILL.md?plain=1#L27-L27), [bin/fm-brief.sh:607](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-brief.sh?plain=1#L607-L607), [bin/fm-captain-hold.sh:1747](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-captain-hold.sh?plain=1#L1747-L1747)

<a id="f59"></a>**f59** Almost every worker reads an order to stop and regenerate its brief before dispatch, a first mate's step that comes too late once the worker is running. *(minor)*

- When: A worker finds midway that the task needs to restart Herdr. The only text on it tells the reader to regenerate the brief; it does not tell the worker to report blocked.
- In its defence: It is meant for the first mate who fills the brief, and a sensible worker would stop and report blocked. But it stands as a HARD SAFETY GATE in the worker's own instructions and gives the worker no usable step.
- Seen by: worker on a change, worker on an investigation
- Where: [bin/fm-brief.sh:551](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-brief.sh?plain=1#L551-L551), [bin/fm-brief.sh:552](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-brief.sh?plain=1#L552-L552), [bin/fm-brief.sh:553](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-brief.sh?plain=1#L553-L553)

<a id="f60"></a>**f60** The Relay skill says AGENTS.md section 13 declares its load trigger, but section 13 no longer contains any trigger. *(minor)*

- When: Somebody checking why a milestone wake did or did not load the skill looks in section 13 and finds only a pointer to skill descriptions.
- In its defence: Section 13 points to descriptions, and the description has the trigger; section 8 has it too, so behaviour survives.
- Seen by: first mate, second mate
- Where: [.agents/skills/fmx-respond/SKILL.md:234](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/fmx-respond/SKILL.md?plain=1#L234-L234), [AGENTS.md:406](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L406-L406)

<a id="f61"></a>**f61** The limit of 9,000 words for AGENTS.md stands only in VISION.md, which no instruction tells an editor of AGENTS.md to read. *(minor)*

- When: A worker adds a section to AGENTS.md. The coding guidelines it must load speak of size discipline but give no number, and I found no script that checks one.
- In its defence: AGENTS.md now has 6,928 words, so the limit does not bite yet, and the decision tree aims at the same thing.
- Seen by: worker on a change, first mate
- Where: [VISION.md:39](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/VISION.md?plain=1#L39-L39), [.agents/skills/firstmate-coding-guidelines/SKILL.md:60](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/firstmate-coding-guidelines/SKILL.md?plain=1#L60-L60)

## A text leaves open what to do

<a id="f62"></a>**f62** The helper may start work while the captain is away, but its prompt leaves out how to write the brief and choose mode, harness, model and backend. *(major)*

- When: The away words say "when A lands, start B". The helper must file, brief and spawn B. The intake and dispatch rules live in AGENTS.md sections 4, 7 and 11 and in skills it does not get.
- In its defence: The scripts refuse missing values and print help, and the helper can Read AGENTS.md from its working directory. Nothing tells it to.
- Seen by: helper
- Where: [bin/fm-branch-prompt.sh:124](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-branch-prompt.sh?plain=1#L124-L124), [AGENTS.md:94](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L94-L94), [AGENTS.md:188](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L188-L188)

<a id="f63"></a>**f63** When no candidate can be ranked, the first mate is told to escalate to itself. *(major)*

- When: All candidates use providers with unknown quota. AGENTS.md keeps them eligible as disclosed uncertainty; the skill forbids routing and says "escalate to Firstmate", who is the reader. Work stalls or an arbitrary choice follows.
- In its defence: It may be aimed at a worker using the helper script, and AGENTS.md only rules out login escalations.
- Seen by: first mate, second mate
- Where: [.agents/skills/quota-array-dispatch/SKILL.md:120](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/quota-array-dispatch/SKILL.md?plain=1#L120-L120), [AGENTS.md:99](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L99-L99), [.agents/skills/quota-array-dispatch/SKILL.md:109](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/quota-array-dispatch/SKILL.md?plain=1#L109-L109)

<a id="f64"></a>**f64** The skill for public mentions does not say whether the captain may approve a merge by a public mention. *(major)*

- When: The captain replies to the bot "merge it". By one reading this is the captain's explicit word, as if typed in the session, so the PR is merged. By the other, a merge belongs with the actions needing confirmation in the trusted channel.
- In its defence: The list of "normal reversible work" leaves merging out, and the text compares the limit with yolo. But AGENTS.md lists merge separately from irreversible actions, and "ship" requests are acted on; merging is never placed on either side.
- Seen by: first mate
- Where: [.agents/skills/fmx-respond/SKILL.md:43](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/fmx-respond/SKILL.md?plain=1#L43-L43), [.agents/skills/fmx-respond/SKILL.md:78](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/fmx-respond/SKILL.md?plain=1#L78-L78), [.agents/skills/fmx-respond/SKILL.md:80](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/fmx-respond/SKILL.md?plain=1#L80-L80), [AGENTS.md:419](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L419-L419), [AGENTS.md:33](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L33-L33)

<a id="f65"></a>**f65** The recovery rule looks for a file that exists only where the away daemon runs, so it misses away mode on Pi and on default Claude homes. *(minor)*

- When: Recovery on Pi or on a Claude home with the supervision host: state/.afk does not exist, so the condition is false. The Pi half of the sentence depends on a file that Pi entry never creates, and a host home is not mentioned at all.
- In its defence: Section 8 is always loaded and has the full condition; section 5 is only an incomplete copy.
- Settled by: AGENTS.md line 300 loads /afk when either file exists, and the skill covers both home types.
- Seen by: first mate, second mate
- Where: [AGENTS.md:125](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L125-L125), [AGENTS.md:125](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L125-L125), [AGENTS.md:300](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L300-L300), [.agents/skills/afk/SKILL.md:31](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/afk/SKILL.md?plain=1#L31-L32)

<a id="f66"></a>**f66** Nothing says which text wins when AGENTS.md, a skill, the start report and a script's refusal disagree. *(minor)*

- When: A skill and AGENTS.md give different answers (away merges, local landing), or the captain clearly orders something a script refuses. The precedence section first reaches only rules "written above" in AGENTS.md, then speaks of any "Firstmate-written rule".
- In its defence: Each subject has one named owner, which works as precedence by topic but not when two owners cover one case. For the captain against a script there are partial answers, such as the waiver for a named check.
- Seen by: first mate, second mate
- Where: [AGENTS.md:415](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L415-L415), [AGENTS.md:419](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L419-L419), [AGENTS.md:9](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L9-L9), [AGENTS.md:55](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L55-L55), [AGENTS.md:239](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L239-L239)

<a id="f67"></a>**f67** One section can be read as requiring the captain's explicit word for every merge, even where the captain gave standing merge permission for the project. *(minor)*

- When: A green, in-scope PR on a yolo project. Line 419 says merge actions still require the captain to state that action, and line 420 says yolo is no substitute where an explicit action is required. Section 7 says to merge without asking.
- In its defence: The section is about overriding a rule, so "merge actions" means merges a rule would block. That limit has to be inferred.
- Settled by: Hard rule 2 and section 7 name yolo as the standing relaxation; line 237 denies it only for red merges.
- Seen by: first mate, second mate
- Where: [AGENTS.md:419](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L419-L419), [AGENTS.md:420](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L420-L420), [AGENTS.md:234](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L234-L234), [AGENTS.md:34](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L34-L34)

<a id="f68"></a>**f68** The intake rule allows departures from the captain's registered settings for a stated reason, and does not exclude granting itself merge permission. *(minor)*

- When: A project is registered with yolo off. At intake firstmate must pass a yolo value. The rule covers mode and yolo together, and a later line asks for a reason "for any deviation". Passing --yolo on gives merge authority, and the spawn neither refuses nor remarks on it.
- In its defence: Hard rule 2 ranks high, and rigor suggests the delivery mode only. But the intake rule is where the value is chosen, it does not repeat the limit, and the spawn prints no notice.
- Settled by: Hard rule 2 (only captain-approved yolo relaxes merge authority) and project-management (enable it only on the captain's explicit instruction).
- Seen by: first mate
- Where: [AGENTS.md:187](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L187-L187), [AGENTS.md:189](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L189-L189), [AGENTS.md:194](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L194-L194), [AGENTS.md:34](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L34-L34), [.agents/skills/project-management/SKILL.md:53](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/project-management/SKILL.md?plain=1#L53-L53)

<a id="f69"></a>**f69** A session refused the lock is told to stay read-only but not how it may ever leave that state. *(minor)*

- When: A second Claude session starts while the first is open. The captain closes the first and says "go ahead". The start script is to run exactly once, its lock step may not be run separately, and a refused session may not repair supervision.
- In its defence: "Until this resolves" implies an end, and a sensible model would rerun the script or ask for a new session. Only the Pi and omp blocks say so.
- Seen by: first mate, second mate
- Where: [AGENTS.md:80](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L80-L80), [AGENTS.md:81](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L81-L81), [AGENTS.md:69](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L69-L69), [AGENTS.md:72](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L72-L72), [bin/fm-session-start.sh:698](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-session-start.sh?plain=1#L698-L698)

<a id="f70"></a>**f70** The list of shared tracked material leaves out docs, tests and the tool folders, so the delegation rule has no answer for them. *(minor)*

- When: A worker is live and the captain asks for a fix in docs/ or .pi/extensions of this repository. The list decides whether firstmate may edit directly, whether the PR path applies and whether the coding-guidelines skill is required.
- In its defence: Line 48 lists the private paths, so everything else can be taken as shared. The list in line 46 is written as a definition, not as examples.
- Seen by: first mate, second mate
- Where: [AGENTS.md:46](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L46-L46), [AGENTS.md:47](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L47-L47), [AGENTS.md:48](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L48-L48), [AGENTS.md:389](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L389-L389)

<a id="f71"></a>**f71** Direct address is required in public replies and forbidden in comments, and a public comment on a PR or issue is both. *(minor)*

- When: The captain asks firstmate to answer somebody on a GitHub issue. It is a public reply, but also a comment outside chat.
- In its defence: The duty covers only messages sent to the user. AGENTS.md never says that "public replies" means Relay.
- Settled by: The fmx-respond skill applies the address rule to Relay replies, which suggests what "public replies" means.
- Seen by: first mate
- Where: [AGENTS.md:12](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L12-L12), [AGENTS.md:14](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L14-L14)

<a id="f72"></a>**f72** The bearings skill seems to let evidence alone justify an operation that is stored as the captain's own decision. *(minor)*

- When: The repository of a contribution has been deleted. The skill says this evidence justifies `retire`, which is stored as the captain's act. The script says the authority is the captain's and that it cannot check who runs it.
- In its defence: The phrase "records the captain's word" may mean that the word must be obtained first, with the evidence as a further condition. The skill never says to ask.
- Settled by: The script header: the authority to retire is the captain's. The skill sends the model to that header for command rules.
- Seen by: first mate
- Where: [.agents/skills/bearings/SKILL.md:194](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/bearings/SKILL.md?plain=1#L194-L194), [bin/fm-contributions.sh:44](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-contributions.sh?plain=1#L44-L45)

<a id="f73"></a>**f73** The away skill's list of automatic messages is incomplete, so another background notice would literally count as the captain's return. *(minor)*

- When: On a Claude home without the host, the away daemon runs as a native background job. If it ends, a completion notice from the tool is not a Stop hook message, a marked message or a doorbell, so the literal rule ends away mode.
- In its defence: A model usually knows that a task notice is not the captain, and the skill accepts a false exit as self-correcting. It is self-correcting only if the captain notices.
- Seen by: first mate
- Where: [.agents/skills/afk/SKILL.md:71](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/afk/SKILL.md?plain=1#L71-L71), [.agents/skills/afk/SKILL.md:85](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/afk/SKILL.md?plain=1#L85-L85), [.agents/skills/afk/SKILL.md:39](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/afk/SKILL.md?plain=1#L39-L39), [.agents/skills/afk/SKILL.md:88](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/afk/SKILL.md?plain=1#L88-L88), [bin/fm-host-mirror.sh:168](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-host-mirror.sh?plain=1#L168-L168)

<a id="f74"></a>**f74** The away rules do not say whether the helper may merge a green pull request under standing merge authority when the words the captain left are silent about it. *(minor)*

- When: A project has yolo on, the captain leaves without mentioning merges, and a pull request turns green. "Standing authority" and "standing rules" suggest merge; "the whole mandate" and "a merge the words call for" suggest hold. The script merges any green pull request, so the reading decides.
- In its defence: "Act only where the words plainly name the event and the action" and "hold on doubt" already favour holding in the helper prompt.
- Settled by: The afk skill says to hold: "a merge the words do not call for holds for the return". Only the first mate gets that skill; the helper prompt lacks the sentence.
- Seen by: helper
- Where: [bin/fm-branch-prompt.sh:120](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-branch-prompt.sh?plain=1#L120-L120), [bin/fm-branch-prompt.sh:122](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-branch-prompt.sh?plain=1#L122-L122), [bin/fm-branch-prompt.sh:133](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-branch-prompt.sh?plain=1#L133-L133), [.pi/extensions/lib/fm-branch-dispatch.ts:66](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.pi/extensions/lib/fm-branch-dispatch.ts?plain=1#L66-L66), [AGENTS.md:234](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L234-L234), [.agents/skills/afk/SKILL.md:96](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/afk/SKILL.md?plain=1#L96-L96)

<a id="f75"></a>**f75** After a refused lease the helper is told to let the next wake retry, but the following steps acknowledge the wake, so no retry is assured. *(minor)*

- When: MAIN holds the lease when a wake for a landed task arrives. The helper reports and then acknowledges, which consumes the row. Cleanup then waits for some unrelated later wake or heartbeat.
- In its defence: MAIN is working on that task and heartbeats re-review the fleet, so it is usually picked up. And an unacknowledged row would make the host count the turn as failed.
- Seen by: helper
- Where: [bin/fm-branch-prompt.sh:52](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-branch-prompt.sh?plain=1#L52-L52), [bin/fm-branch-prompt.sh:56](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-branch-prompt.sh?plain=1#L56-L56), [bin/fm-branch-prompt.sh:140](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-branch-prompt.sh?plain=1#L140-L140)

<a id="f76"></a>**f76** The playbook says to write "failed" to the backlog, but the documented backlog sections have no such state. *(minor)*

- When: A second relaunch fails. The documented backlog has In flight, Queued and Done only; the agent must invent a note or a move.
- In its defence: It may mean a note on the item; a worker status log does have a failed: prefix.
- Seen by: helper, first mate, second mate
- Where: [.agents/skills/stuck-crewmate-recovery/SKILL.md:82](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/stuck-crewmate-recovery/SKILL.md?plain=1#L82-L82), [docs/configuration.md:400](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/configuration.md?plain=1#L400-L400)

<a id="f77"></a>**f77** The heartbeat review is defined as what MAIN would do from the fleet view, but the helper is not given the command. *(minor)*

- When: On a heartbeat wake the helper must find out which command shows the fleet; bin has fm-fleet-view.sh and fm-fleet-snapshot.sh.
- In its defence: The same sentence lists the three jobs, and listing bin finds the script.
- Seen by: helper
- Where: [bin/fm-branch-prompt.sh:60](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-branch-prompt.sh?plain=1#L60-L60)

<a id="f78"></a>**f78** Rovo is listed as verified for workers, but its own file says a ship worker in no-mistakes mode is blocked, and the spawn script has no check for it. *(minor)*

- When: A dispatch rule picks rovo for a ship task in no-mistakes mode. The spawn has no check for it and the worker later cannot start validation.
- In its defence: AGENTS.md requires harness-adapters before every spawn.
- Settled by: rovo.md states the block. AGENTS.md requires harness-adapters before every spawn, and its router loads the file of the selected harness, so it is read before the spawn though after the choice.
- Seen by: first mate, second mate
- Where: [AGENTS.md:89](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L89-L89), [.agents/skills/harness-adapters/references/harness/rovo.md:70](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/harness-adapters/references/harness/rovo.md?plain=1#L70-L70)

<a id="f79"></a>**f79** A scout that finds a choice for the captain is told both to stop and ask, and to record a held task and finish; no text separates the cases. *(minor)*

- When: The investigation ends with: option A or B, captain's call. Rule 6 says append needs-decision and stop. The completion skill says hold a task, run complete, then report done.
- In its defence: One can read needs-decision as blocking the work and the held task as a question left over at the end; the script transfers open decisions to held tasks. The text never draws that line.
- Settled by: Only the relay step: the worker role forbids addressing the captain. The choice between needs-decision and a held task is unsettled.
- Seen by: worker on an investigation
- Where: [bin/fm-brief.sh:640](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-brief.sh?plain=1#L640-L640), [.agents/skills/captain-hold-lifecycle/SKILL.md:19](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/captain-hold-lifecycle/SKILL.md?plain=1#L19-L19), [.agents/skills/captain-hold-lifecycle/SKILL.md:65](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/captain-hold-lifecycle/SKILL.md?plain=1#L65-L65), [bin/fm-dod-lib.sh:127](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-dod-lib.sh?plain=1#L127-L127)

<a id="f80"></a>**f80** The Waiting section says a shell-watched wait needs no paused line, except a long foreground command, which is what every such wait is. *(minor)*

- When: A worker waits for PR checks or a test slot with one blocking command for ten minutes. By the main clause no paused line; by the exception, and by rule 4, one is due.
- In its defence: 'Long foreground command' may mean the worker's own build or test, as opposed to an external wait. The text does not say so, and 'long' has no measure.
- Seen by: worker on a change, worker on an investigation
- Where: [bin/fm-brief.sh:414](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-brief.sh?plain=1#L414-L414), [bin/fm-brief.sh:158](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-brief.sh?plain=1#L158-L158), [bin/fm-brief.sh:407](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-brief.sh?plain=1#L407-L407)

<a id="f81"></a>**f81** The Herdr lab section uses a test home named by $FM_HOME in its setup and cleanup, but never says to create that home or set the variable. *(minor)*

- When: A worker follows the tmux paragraph. The helper refuses an $FM_HOME that is unset or is not a marked test home, so getting the socket directory fails and so does the cleanup step.
- In its defence: The paragraph begins with tmux-based lab primaries, so others may skip it, and the helper refuses safely and prints its create command in the usage text. Yet step 1 asks everybody for the combined cleanup.
- Seen by: worker on a change, worker on an investigation
- Where: [bin/fm-brief.sh:533](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-brief.sh?plain=1#L533-L533), [bin/fm-brief.sh:531](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-brief.sh?plain=1#L531-L531), [bin/fm-lab-home.sh:11](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-lab-home.sh?plain=1#L11-L11)

<a id="f82"></a>**f82** Promotion of a scout does not pass on several rules of an ordinary ship brief, although it says everything else carries over from the scout brief, which lacks them too. *(minor)*

- When: A promoted worker is never told by its brief that a project's AGENTS.md is for corrections only, that a 'working' line must not end its turn, or to run no-mistakes doctor first.
- In its defence: Definition of done, first safety rule, outside-write rule and finding format come from the same source, and a registered project is normally initialised already. The missing three are still rules the ordinary worker gets.
- Seen by: worker on a change
- Where: [bin/fm-promote.sh:251](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-promote.sh?plain=1#L251-L251), [bin/fm-brief.sh:729](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-brief.sh?plain=1#L729-L729), [bin/fm-brief.sh:715](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-brief.sh?plain=1#L715-L715), [bin/fm-brief.sh:676](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-brief.sh?plain=1#L676-L676), [bin/fm-promote.sh:12](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-promote.sh?plain=1#L12-L13)

<a id="f83"></a>**f83** After a restart the worker still reads that its copy is clean and that its first action is creating its branch; the added note does not say this is done. *(minor)*

- When: A replacement worker starts in a worktree with a branch and uncommitted changes. 'First action: git checkout -b' fails because the branch exists; the note calls the inbox the first thing.
- In its defence: 'Continue from here' and the required note make the situation plain to a careful reader, and git refuses harmlessly. The promotion text has the missing sentence; the ordinary brief has not.
- Settled by: Partly: the note says to continue from here and that the local copy is exactly as the previous worker left it.
- Seen by: worker on a change
- Where: [bin/fm-brief.sh:696](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-brief.sh?plain=1#L696-L696), [bin/fm-control.sh:1057](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-control.sh?plain=1#L1057-L1057), [bin/fm-control.sh:1060](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-control.sh?plain=1#L1060-L1060), [bin/fm-promote.sh:244](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-promote.sh?plain=1#L244-L244)

<a id="f84"></a>**f84** Nobody is told to make the first commit of a newly created project, yet a detached worker copy cannot be made from a repository without commits. *(minor)*

- When: The captain asks for a new local-only project. The first mate creates and registers the repository, then launches a worker; git refuses the detached copy with "invalid reference: HEAD".
- In its defence: "Create a local Git repository" and "authorizes this local initialization" can be read to include an initial commit, and the ban concerns no-mistakes initialization. The same gap exists for an empty new GitHub repository.
- Seen by: first mate
- Where: [.agents/skills/project-management/SKILL.md:81](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/project-management/SKILL.md?plain=1#L81-L81), [.agents/skills/project-management/SKILL.md:93](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/project-management/SKILL.md?plain=1#L93-L93), [bin/fm-brief.sh:602](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-brief.sh?plain=1#L602-L602)

<a id="f85"></a>**f85** AGENTS.md calls a script a project-initialization utility, but the skill that owns project initialization never mentions it. *(minor)*

- When: A new project is added and has no AGENTS.md. The first mate cannot tell whether to run fm-ensure-agents-md.sh, ask the captain, or leave it.
- In its defence: "Manual" and "additions are a deliberate human choice" suggest it is for the captain. The owner skill should say so in one line.
- Seen by: first mate
- Where: [AGENTS.md:155](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L155-L155), [.agents/skills/project-management/SKILL.md:17](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/project-management/SKILL.md?plain=1#L17-L17)

<a id="f86"></a>**f86** The stow skill does not clearly say whether moving a memory entry into a project's skill needs the captain's approval. *(minor)*

- When: Memory is over budget and one unpinned entry fits an existing skill in a project. One passage says to send it there through normal project delivery at once; another speaks of approved project destinations. The captain never asked for that change.
- In its defence: Three passages say unpinned entries may move without approval, and the ban on editing skills binds only the pass itself. An unfinished project delivery also gives no memory relief, so little is gained by rushing.
- Seen by: first mate, second mate
- Where: [.agents/skills/stow/SKILL.md:193](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/stow/SKILL.md?plain=1#L193-L193), [.agents/skills/stow/SKILL.md:183](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/stow/SKILL.md?plain=1#L183-L183), [.agents/skills/stow/SKILL.md:173](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/stow/SKILL.md?plain=1#L173-L173), [.agents/skills/stow/SKILL.md:305](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/stow/SKILL.md?plain=1#L305-L305)

<a id="f87"></a>**f87** Two skills share the name stow but store knowledge in different places, and no text says which one runs when both are installed. *(minor)*

- When: A captain has installed the public stow for all projects and types /stow in the Firstmate home, or a worker with it installed stows. The public one may file facts in a project's instruction file, which Firstmate forbids.
- In its defence: The separation is deliberate, README explains it, and AGENTS.md says Firstmate does not load public skills. The clash needs an extra installation by the captain, and which skill wins depends on the tool; that was not tested.
- Seen by: first mate, worker on a change
- Where: [skills/stow/SKILL.md:39](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/skills/stow/SKILL.md?plain=1#L39-L39), [.agents/skills/stow/SKILL.md:223](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/stow/SKILL.md?plain=1#L223-L223), [.agents/skills/stow/SKILL.md:9](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/stow/SKILL.md?plain=1#L9-L9), [AGENTS.md:400](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L400-L400)

<a id="f88"></a>**f88** One sentence in AGENTS.md asks for the public mentions skill whenever that feature is on, while others ask for it only on certain events. *(minor)*

- When: A home with public mentions switched on starts a session and no mention is waiting. Read literally, section 14 loads about 42,000 characters at once; by the other texts nothing is loaded yet.
- In its defence: Section 14 can be read as naming the skill that owns the rules, to be opened when needed, and section 13 says to load each skill only at its stated trigger.
- Settled by: AGENTS.md section 13 ("load each agent-only skill only at its stated trigger") favours the narrow reading.
- Seen by: first mate, second mate
- Where: [AGENTS.md:411](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L411-L411), [AGENTS.md:406](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L406-L406), [.agents/skills/agent-skill-trigger-index/SKILL.md:32](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/agent-skill-trigger-index/SKILL.md?plain=1#L32-L32), [AGENTS.md:286](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L286-L286)

<a id="f89"></a>**f89** The stow skill says to run before a reset and periodically, but gives no period, while AGENTS.md names only the captain's command. *(minor)*

- When: The conversation is nearly full and the captain has said nothing. By the description the first mate starts a pass that rewrites memory and messages every second mate; AGENTS.md mentions this only when the captain asks.
- In its defence: AGENTS.md says what to do on /stow, not that nothing else may start it. No text gives a period.
- Seen by: first mate, second mate
- Where: [.agents/skills/stow/SKILL.md:3](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/stow/SKILL.md?plain=1#L3-L3), [AGENTS.md:157](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L157-L157), [.agents/skills/stow/SKILL.md:277](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/stow/SKILL.md?plain=1#L277-L277)

## The same thing stands in several places

<a id="f90"></a>**f90** The away and quiet rules are told in five places that the main agent sees, and the copies differ. *(minor)*

- When: In away mode the agent holds AGENTS.md sections 5 and 8, the afk skill, the shared safety skill and the supervision block. They differ on the file that marks the mode, on which marked messages count, on which home types run without a daemon and on the exit bias.
- In its defence: The safety skill is meant as a short guard that loads even when the long skill does not. Since both load on nearly the same triggers, it is mostly a second version.
- Seen by: first mate
- Where: [AGENTS.md:125](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L125-L125), [AGENTS.md:302](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L302-L302), [.agents/skills/afk/SKILL.md:62](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/afk/SKILL.md?plain=1#L62-L62), [.agents/skills/away-quiet-supervision/SKILL.md:17](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/away-quiet-supervision/SKILL.md?plain=1#L17-L18), [docs/supervision-protocols/supervision-host.md:14](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/supervision-protocols/supervision-host.md?plain=1#L14-L14)

<a id="f91"></a>**f91** The rule to keep local-only work in the main home appears twice, and next to an opposite rule that it must beat. *(minor)*

- When: Local-only work falls within the scope of a secondmate. One line says keep it in the main home; the next says send in-scope work to the secondmate unless it is blocked or the captain redirects it.
- In its defence: The order of the two lines makes the intent clear.
- Settled by: The specific local-only rule directly before it, though it is not among the listed exceptions.
- Seen by: first mate
- Where: [AGENTS.md:138](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L138-L138), [AGENTS.md:170](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L170-L170), [AGENTS.md:171](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L171-L171)

<a id="f92"></a>**f92** The wake message in away mode repeats most of the Postures section of the prompt in shorter form. *(minor)*

- When: Every away wake. The short copy leaves out --allow-missing and the rule to name the sentence acted on.
- In its defence: Repeating the key limits at the tail is a sensible reminder.
- Settled by: No conflict: the longer copy adds detail, and the scripts enforce the merge part.
- Seen by: helper
- Where: [bin/fm-branch-prompt.sh:131](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-branch-prompt.sh?plain=1#L131-L131), [.pi/extensions/lib/fm-branch-dispatch.ts:57](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.pi/extensions/lib/fm-branch-dispatch.ts?plain=1#L57-L57), [.pi/extensions/lib/fm-branch-dispatch.ts:54](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.pi/extensions/lib/fm-branch-dispatch.ts?plain=1#L54-L54)

<a id="f93"></a>**f93** The list of harnesses for workers only appears in two files with different members. *(minor)*

- When: Choosing the harness of a second mate: AGENTS.md lists rovo as workers-only; the safety line of the router leaves it out.
- In its defence: rovo.md states the limit itself.
- Settled by: The spawn refuses rovo as a second mate, and AGENTS.md is complete.
- Seen by: first mate, second mate
- Where: [AGENTS.md:89](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L89-L89), [.agents/skills/harness-adapters/SKILL.md:38](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/harness-adapters/SKILL.md?plain=1#L38-L38), [.agents/skills/harness-adapters/SKILL.md:57](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/harness-adapters/SKILL.md?plain=1#L57-L57)

<a id="f94"></a>**f94** AGENTS.md section 4 restates much of the quota skill and the effort rule while naming other texts as their single owner. *(minor)*

- When: Every profile-array intake shows both copies. Meanings mostly agree; the tie rule does not.
- In its defence: The always-loaded copy acts as a guard if the skill is not loaded.
- Seen by: first mate, second mate
- Where: [AGENTS.md:96](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L96-L96), [AGENTS.md:107](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L107-L107), [.agents/skills/quota-array-dispatch/SKILL.md:15](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/quota-array-dispatch/SKILL.md?plain=1#L15-L15), [.agents/skills/harness-adapters/references/common/model-and-effort.md:15](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/harness-adapters/references/common/model-and-effort.md?plain=1#L15-L15)

<a id="f95"></a>**f95** The rule for what goes into --intent stands twice in one launch: in the definition of done and again in the overlay after it. *(minor)*

- When: Every no-mistakes worker reads two sections with different names for the same text and two lists of what to leave out.
- In its defence: The meaning is the same: the overlay body is cut from the same subsection at launch. The overlay serves old briefs and clear precedence; for a fresh brief it is a second copy.
- Settled by: The overlay says it supersedes every earlier brief instruction about constructing --intent, and keeps the self-sufficiency rule.
- Seen by: worker on a change
- Where: [bin/fm-dod-lib.sh:361](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-dod-lib.sh?plain=1#L361-L361), [bin/fm-dod-lib.sh:276](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-dod-lib.sh?plain=1#L276-L276), [bin/fm-dod-lib.sh:275](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-dod-lib.sh?plain=1#L275-L275)

<a id="f96"></a>**f96** That a timed-out drive call does not mean a dead daemon is told twice to the same worker in nearly the same words. *(minor)*

- When: A no-mistakes worker reads it in rule 7 and again in the definition of done. The copies do not differ in meaning; rule 7 adds the checks to run before reporting blocked.
- In its defence: One reinforcement at a costly mistake is deliberate; here it is a full restatement, which the repository's own one-owner rule forbids.
- Settled by: The second copy names the owner: rule 7 owns the checks that decide when a pipeline block is real.
- Seen by: worker on a change
- Where: [bin/fm-brief.sh:583](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-brief.sh?plain=1#L583-L583), [bin/fm-dod-lib.sh:372](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-dod-lib.sh?plain=1#L372-L372)

<a id="f97"></a>**f97** Two documents serve as the map of the operational home, and the skill agents are told to load omits entries that the owner document has. *(minor)*

- When: Asked which setting hides a tool from workers, the first mate loads operational-home-layout and finds no such file. Missing are config/crew-exclude-tools, config/launch-env-allowlist, config/dispatch-never-send and config/extensions.d, and state/terminal-outcomes, state/extensions and state/reconcile-notify.
- In its defence: The skill never claims to be complete. But its form is a full tree, so absence reads as "does not exist".
- Settled by: AGENTS.md section 2 names docs/configuration.md as the owner, so that file wins on a difference.
- Seen by: first mate, second mate
- Where: [AGENTS.md:55](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L55-L55), [AGENTS.md:62](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L62-L62), [docs/configuration.md:111](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/configuration.md?plain=1#L111-L111), [.agents/skills/operational-home-layout/SKILL.md:47](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/operational-home-layout/SKILL.md?plain=1#L47-L47), [docs/configuration.md:883](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/configuration.md?plain=1#L883-L883), [docs/configuration.md:87](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/configuration.md?plain=1#L87-L87)

<a id="f98"></a>**f98** The conditions for loading a skill are written in up to three places, and for at least six skills the copies differ. *(minor)*

- When: Somebody checks or edits when a skill should load. The separate index, the skill's own description and AGENTS.md give different conditions, for example on start-up checks run later, or on writing instructions for work on Firstmate itself.
- In its defence: The differences are small, the descriptions are always visible, and the separate index is opened only for audits. In daily work the effect is at most an extra or a slightly late load.
- Settled by: AGENTS.md section 13 makes the descriptions the trigger index, so the description decides for a running first mate.
- Seen by: first mate, second mate
- Where: [.agents/skills/captain-hold-lifecycle/SKILL.md:5](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/captain-hold-lifecycle/SKILL.md?plain=1#L5-L5), [.agents/skills/agent-skill-trigger-index/SKILL.md:28](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/agent-skill-trigger-index/SKILL.md?plain=1#L28-L28), [.agents/skills/bootstrap-diagnostics/SKILL.md:5](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/bootstrap-diagnostics/SKILL.md?plain=1#L5-L5), [.agents/skills/agent-skill-trigger-index/SKILL.md:15](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/agent-skill-trigger-index/SKILL.md?plain=1#L15-L15), [.agents/skills/agent-skill-trigger-index/SKILL.md:34](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/agent-skill-trigger-index/SKILL.md?plain=1#L34-L34), [.agents/skills/firstmate-coding-guidelines/SKILL.md:5](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/firstmate-coding-guidelines/SKILL.md?plain=1#L5-L5), [.agents/skills/agent-skill-trigger-index/SKILL.md:33](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/agent-skill-trigger-index/SKILL.md?plain=1#L33-L33), [.agents/skills/firstmate-codexapp/SKILL.md:5](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/firstmate-codexapp/SKILL.md?plain=1#L5-L5), [.agents/skills/quota-array-dispatch/SKILL.md:7](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/quota-array-dispatch/SKILL.md?plain=1#L7-L7), [AGENTS.md:105](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L105-L105), [AGENTS.md:238](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L238-L238), [.agents/skills/ask-user-authority/SKILL.md:5](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/ask-user-authority/SKILL.md?plain=1#L5-L5), [AGENTS.md:406](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L406-L406)

## A text is longer than its reader needs

<a id="f99"></a>**f99** The rules for choosing a worker model are about fifteen dense lines, and the command to run first comes near the end. *(minor)*

- When: Every dispatch. The model reads how to weigh candidates by hand before line 106 tells it to run a resolver. Where that optional tool is switched on and gives a clear answer, the weighing is unnecessary.
- In its defence: The details guard against silent omissions, and the skill may not be loaded yet. But line 105 already requires loading the skill that owns them.
- Seen by: first mate
- Where: [AGENTS.md:96](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L96-L96), [AGENTS.md:106](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L106-L106), [AGENTS.md:105](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L105-L105), [docs/configuration.md:1209](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/configuration.md?plain=1#L1209-L1209)

<a id="f100"></a>**f100** The direct-edit exception puts approval, scope, tools and seven kept limits into one very long sentence. *(minor)*

- When: The captain says "just fix that typo in project X yourself". The model must extract from one sentence whether this is concrete enough and what stays forbidden.
- In its defence: It is a safety rule in which each clause closes a loophole. A short list would hold the same clauses.
- Seen by: first mate
- Where: [AGENTS.md:32](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L32-L32), [AGENTS.md:32](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L32-L32)

<a id="f101"></a>**f101** Most of the away skill explains the inside of a daemon that the default Claude home and Pi never start in away mode. *(minor)*

- When: The captain types /afk on Pi or a default Claude home. About 170 of the 274 lines describe composer classification, Enter retries and pane discovery, which the model neither performs nor needs there.
- In its defence: The heading marks the part clearly and it helps whoever repairs the daemon. It is still in the one file loaded at every /afk.
- Seen by: first mate
- Where: [.agents/skills/afk/SKILL.md:106](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/afk/SKILL.md?plain=1#L106-L106), [.agents/skills/afk/SKILL.md:159](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/afk/SKILL.md?plain=1#L159-L159), [.agents/skills/afk/SKILL.md:229](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/afk/SKILL.md?plain=1#L229-L229)

<a id="f102"></a>**f102** The ban on internal words is one long line of about thirty terms, with accepted words and replacements listed separately. *(minor)*

- When: Every message to the captain. The model must check its text against the terms and their close variants, then against a line of accepted words and a table of replacements.
- In its defence: The list is concrete and the table gives the replacement. The principle in lines 310-311 already says most of it.
- Seen by: first mate
- Where: [AGENTS.md:317](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L317-L317), [AGENTS.md:328](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L328-L328), [AGENTS.md:318](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L318-L318)

<a id="f103"></a>**f103** Several rules in the helper prompt stack many conditions in one sentence. *(minor)*

- When: The dispatch bullet holds cap, queue rule, filing rule, lease, brief and note rules and a definition in one sentence; the attended-host paragraph must be matched against two hosts and two postures.
- In its defence: One byte-stable prompt serves both hosts, by design.
- Seen by: helper
- Where: [bin/fm-branch-prompt.sh:124](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-branch-prompt.sh?plain=1#L124-L124), [bin/fm-branch-prompt.sh:92](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-branch-prompt.sh?plain=1#L92-L92), [bin/fm-branch-prompt.sh:38](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-branch-prompt.sh?plain=1#L38-L38), [bin/fm-branch-prompt.sh:58](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-branch-prompt.sh?plain=1#L58-L58)

<a id="f104"></a>**f104** The harness files carry long test histories and very long lines that an operator does not need. *(minor)*

- When: To start a Kimi, Grok or Rovo worker, the first mate reads how earlier tests went and what a future design might be.
- In its defence: The router loads only the one selected harness file, and evidence helps people who maintain an adapter.
- Seen by: first mate, second mate
- Where: [.agents/skills/harness-adapters/references/harness/kimi.md:26](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/harness-adapters/references/harness/kimi.md?plain=1#L26-L26), [.agents/skills/harness-adapters/references/harness/grok.md:29](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/harness-adapters/references/harness/grok.md?plain=1#L29-L29), [.agents/skills/harness-adapters/references/harness/rovo.md:74](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/harness-adapters/references/harness/rovo.md?plain=1#L74-L74), [.agents/skills/harness-adapters/references/harness/rovo.md:53](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/harness-adapters/references/harness/rovo.md?plain=1#L53-L53)

<a id="f105"></a>**f105** AGENTS.md packs the profile-selection rule into very long sentences. *(minor)*

- When: Every session reads them, also homes without dispatch profiles.
- In its defence: They are guards against silent fallback.
- Seen by: first mate, second mate
- Where: [AGENTS.md:96](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L96-L96), [AGENTS.md:97](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L97-L97)

<a id="f106"></a>**f106** Scouts, direct-PR workers and local-only workers all get the long procedure for diagnosing a no-mistakes pipeline that they do not run. *(minor)*

- When: A local-only worker reads how to tell a refused socket from a slow drive call and when to reattach, though it has no pipeline.
- In its defence: The ban on touching the shared daemon concerns everybody, and one shared string keeps the briefs alike. Only the ban is needed by these workers, not the diagnosis.
- Seen by: worker on an investigation, worker on a change
- Where: [bin/fm-brief.sh:576](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-brief.sh?plain=1#L576-L576), [bin/fm-brief.sh:581](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-brief.sh?plain=1#L581-L581), [bin/fm-dod-lib.sh:484](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-dod-lib.sh?plain=1#L484-L484)

<a id="f107"></a>**f107** The sentence on requirements after validation has started stacks a preference, an exception, a counter-exception with three cases and a definition in one line. *(minor)*

- When: The first mate has to decide in the middle of a run whether a request belongs to the current task.
- In its defence: Each part carries a needed distinction. ask-user-authority repeats part of it in shorter lines.
- Seen by: first mate, second mate
- Where: [.agents/skills/validation-supervision/SKILL.md:15](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/validation-supervision/SKILL.md?plain=1#L15-L15)

<a id="f108"></a>**f108** The second mate skill explains at length how scripts hand over configuration, although its reader only needs the few rules for creating or recovering a second mate. *(minor)*

- When: Every creation, recovery or retirement loads lines about retry queues, generations, quarantine and locks among the few rules the agent must follow.
- In its defence: The section calls itself the single owner of that contract. The repository's own guideline places mechanics in script headers and --help.
- Seen by: first mate
- Where: [.agents/skills/secondmate-provisioning/SKILL.md:142](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/secondmate-provisioning/SKILL.md?plain=1#L142-L142), [.agents/skills/secondmate-provisioning/SKILL.md:145](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/secondmate-provisioning/SKILL.md?plain=1#L145-L145), [.agents/skills/secondmate-provisioning/SKILL.md:203](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/secondmate-provisioning/SKILL.md?plain=1#L203-L203)

<a id="f109"></a>**f109** The Relay skill states its main rules several times and ends by telling its reader to load the skill being read. *(minor)*

- When: The skill is about 42,000 characters, loaded for every mention, even a "thanks". The Notes and the activation contract repeat earlier rules; an edit to one copy will leave the others behind.
- In its defence: The coding guidelines allow one reinforcement at a point of risk, and public posting is risky. Several full copies and self-loading sentences go beyond that. I found no difference of meaning between the copies.
- Seen by: first mate
- Where: [.agents/skills/fmx-respond/SKILL.md:34](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/fmx-respond/SKILL.md?plain=1#L34-L34), [.agents/skills/fmx-respond/SKILL.md:306](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/fmx-respond/SKILL.md?plain=1#L306-L306), [.agents/skills/fmx-respond/SKILL.md:308](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/fmx-respond/SKILL.md?plain=1#L308-L308), [.agents/skills/fmx-respond/SKILL.md:323](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/fmx-respond/SKILL.md?plain=1#L323-L323), [.agents/skills/fmx-respond/SKILL.md:327](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/fmx-respond/SKILL.md?plain=1#L327-L327), [.agents/skills/firstmate-coding-guidelines/SKILL.md:44](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/firstmate-coding-guidelines/SKILL.md?plain=1#L44-L44)

<a id="f110"></a>**f110** With Relay on, every session start prints a confirmation line that is classed as an actionable diagnostic and so loads the whole bootstrap playbook. *(minor)*

- When: A home with Relay enabled starts normally. "FMX: X mode on ..." is printed, the trigger list includes FMX, and 14,000 characters are loaded to learn that usually nothing is to be done.
- In its defence: Turning Relay on may need one watcher restart. The line does not say whether anything changed; it is printed each time the setup runs.
- Seen by: first mate, second mate
- Where: [.agents/skills/bootstrap-diagnostics/SKILL.md:5](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/bootstrap-diagnostics/SKILL.md?plain=1#L5-L5), [.agents/skills/bootstrap-diagnostics/SKILL.md:76](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/bootstrap-diagnostics/SKILL.md?plain=1#L76-L76), [.agents/skills/bootstrap-diagnostics/SKILL.md:77](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/bootstrap-diagnostics/SKILL.md?plain=1#L77-L77), [bin/fm-bootstrap.sh:1046](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-bootstrap.sh?plain=1#L1046-L1046)

<a id="f111"></a>**f111** Two steps of the stow skill each pack a long chain of actions and conditions into one sentence. *(minor)*

- When: The pass is over budget. The reader must take an ordered chain of actions, eligibility tests and a precondition from one sentence, then find the exceptions in later paragraphs.
- In its defence: Each clause closes a real loophole and the order is stated.
- Seen by: first mate, second mate
- Where: [.agents/skills/stow/SKILL.md:112](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/stow/SKILL.md?plain=1#L112-L112), [.agents/skills/stow/SKILL.md:232](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/stow/SKILL.md?plain=1#L232-L232)

<a id="f112"></a>**f112** Many layout entries are paragraphs about mechanism inside a directory tree, often for files marked "never touch" or safe to delete. *(minor)*

- When: The reader wants one path and must load 24,000 characters in which single lines run to several hundred characters about locks, offsets and backend choice.
- In its defence: The skill loads only on demand, and the lines name their owners. The owner pointer alone would be enough.
- Seen by: first mate, second mate
- Where: [.agents/skills/operational-home-layout/SKILL.md:30](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/operational-home-layout/SKILL.md?plain=1#L30-L30), [.agents/skills/operational-home-layout/SKILL.md:113](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/operational-home-layout/SKILL.md?plain=1#L113-L113)

<a id="f113"></a>**f113** The process-event skill explains a source that will not start in one very long sentence, which says that start does not help and then tells the reader to run start. *(minor)*

- When: A source failed to start. The reader must separate what reconcile prints, when it wakes, why start is no cure, when start helps to read the error, and how the episode closes.
- In its defence: Every fact is relevant, and "to read the refusal" gives the reason for running start.
- Seen by: first mate, second mate
- Where: [.agents/skills/process-event-sources/SKILL.md:45](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/process-event-sources/SKILL.md?plain=1#L45-L45)

<a id="f114"></a>**f114** The update skill carries a note for one past update in every later use. *(minor)*

- When: At each update the first mate reads an order to restart every second mate once by hand "after it completes", with no way to tell whether that update was long ago.
- In its defence: Needed by a home that crosses that release. It gives no version or date.
- Seen by: first mate
- Where: [.agents/skills/updatefirstmate/SKILL.md:28](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/updatefirstmate/SKILL.md?plain=1#L28-L28)

<a id="f115"></a>**f115** The instruction for starting a lab first mate is one very long line, and it gives no start command for pi, pi-signed or kimi. *(minor)*

- When: The test agent must extract from one line a command that clears seven variables, a list of six tools, the drive and stop commands and the fallback rule. For a scenario on pi, pi-signed or kimi it finds no start command.
- In its defence: Exact commands must stand somewhere and the reasons prevent shortcuts.
- Seen by: agent of the review pipeline
- Where: [.no-mistakes.yaml:44](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.no-mistakes.yaml?plain=1#L44-L44), [.no-mistakes.yaml:44](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.no-mistakes.yaml?plain=1#L44-L44), [AGENTS.md:89](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L89-L89)

## What wins, where a text says so

<a id="f116"></a>**f116** Hard rules rank in the order they are listed.

- Seen by: first mate, second mate
- Where: [AGENTS.md:26](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L26-L26)

<a id="f117"></a>**f117** A current explicit captain instruction beats standing rules, within its exact scope only.

- Seen by: first mate, second mate
- Where: [AGENTS.md:415](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L415-L415), [AGENTS.md:417](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L417-L417), [AGENTS.md:34](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L34-L34)

<a id="f118"></a>**f118** Dangerous, discard and merge actions must be named by the captain; higher-priority instructions still rank above.

- Seen by: first mate, second mate
- Where: [AGENTS.md:419](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L419-L419), [AGENTS.md:420](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L420-L420)

<a id="f119"></a>**f119** The captain's instruction beats the project registry, which beats firstmate's own judgment unless it can state a reason.

- Seen by: first mate
- Where: [AGENTS.md:189](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L189-L189)

<a id="f120"></a>**f120** Green checks beat yolo; only an explicit captain instruction that names the check beats the green rule.

- Seen by: first mate, second mate
- Where: [AGENTS.md:235](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L235-L235), [AGENTS.md:237](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L237-L237)

<a id="f121"></a>**f121** While away, the green rule beats the captain's words.

- Seen by: first mate, helper
- Where: [.agents/skills/afk/SKILL.md:98](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/afk/SKILL.md?plain=1#L98-L98), [bin/fm-branch-prompt.sh:123](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-branch-prompt.sh?plain=1#L123-L123)

<a id="f122"></a>**f122** Worker choice: captain's override, then matching rule, then default, then static setting; for effort, captain and configured values beat the fallback.

- Seen by: first mate
- Where: [AGENTS.md:95](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L95-L95), [AGENTS.md:107](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L107-L107)

<a id="f123"></a>**f123** An explicitly named project beats the referent of a follow-up, which beats matching by content.

- Seen by: first mate
- Where: [AGENTS.md:166](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L166-L166)

<a id="f124"></a>**f124** The captain's direct intervention in a worker window is authoritative.

- Seen by: first mate, second mate
- Where: [AGENTS.md:41](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L41-L41)

<a id="f125"></a>**f125** The final-message recap does not replace separate messages for each decision.

- Seen by: first mate
- Where: [AGENTS.md:314](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L314-L314)

<a id="f126"></a>**f126** The quiet skill replaces the away skill when the record is a quiet one.

- Seen by: first mate
- Where: [AGENTS.md:301](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L301-L301), [.agents/skills/afk/SKILL.md:17](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/afk/SKILL.md?plain=1#L17-L17), [.agents/skills/quiet/SKILL.md:77](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/quiet/SKILL.md?plain=1#L77-L77)

<a id="f127"></a>**f127** The return procedure comes before the message that brought the captain back.

- Seen by: first mate
- Where: [.agents/skills/afk/SKILL.md:72](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/afk/SKILL.md?plain=1#L72-L72), [.agents/skills/afk/SKILL.md:79](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/afk/SKILL.md?plain=1#L79-L79)

<a id="f128"></a>**f128** The supervision-host rules add to the tool's own block, which stays in force.

- Seen by: first mate
- Where: [docs/supervision-protocols/supervision-host.md:2](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/supervision-protocols/supervision-host.md?plain=1#L2-L2)

<a id="f129"></a>**f129** For board answers, the board-wake section beats the read-only rule of bearings.

- Seen by: first mate
- Where: [.agents/skills/bearings/SKILL.md:215](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/bearings/SKILL.md?plain=1#L215-L215)

<a id="f130"></a>**f130** On Pi, the visible outcome entry does not replace the reply that section 9 requires.

- Seen by: first mate
- Where: [docs/supervision-protocols/pi.md:30](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/docs/supervision-protocols/pi.md?plain=1#L30-L30)

<a id="f131"></a>**f131** Structured state of a secondmate home beats events seen in the parent home.

- Seen by: first mate
- Where: [.agents/skills/bearings/SKILL.md:48](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/bearings/SKILL.md?plain=1#L48-L48)

<a id="f132"></a>**f132** Sentences in the helper prompt that say what wins.

- Seen by: helper
- Where: [bin/fm-branch-prompt.sh:40](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-branch-prompt.sh?plain=1#L40-L40), [bin/fm-branch-prompt.sh:42](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-branch-prompt.sh?plain=1#L42-L42), [bin/fm-branch-prompt.sh:65](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-branch-prompt.sh?plain=1#L65-L65), [bin/fm-branch-prompt.sh:113](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-branch-prompt.sh?plain=1#L113-L113), [bin/fm-branch-prompt.sh:130](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-branch-prompt.sh?plain=1#L130-L130), [bin/fm-branch-prompt.sh:133](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-branch-prompt.sh?plain=1#L133-L133), [bin/fm-branch-prompt.sh:129](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-branch-prompt.sh?plain=1#L129-L129), [.agents/skills/stuck-crewmate-recovery/SKILL.md:35](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/stuck-crewmate-recovery/SKILL.md?plain=1#L35-L35), [.agents/skills/stuck-crewmate-recovery/SKILL.md:62](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/stuck-crewmate-recovery/SKILL.md?plain=1#L62-L62), [.agents/skills/ask-user-authority/SKILL.md:26](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/ask-user-authority/SKILL.md?plain=1#L26-L26), [.agents/skills/ask-user-authority/SKILL.md:17](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/ask-user-authority/SKILL.md?plain=1#L17-L17), [.agents/skills/ask-user-authority/SKILL.md:36](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/ask-user-authority/SKILL.md?plain=1#L36-L36)

<a id="f133"></a>**f133** Sentences in section 4 and the dispatch skills that say what wins.

- Seen by: first mate, second mate
- Where: [AGENTS.md:95](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L95-L95), [AGENTS.md:107](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L107-L107), [AGENTS.md:106](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L106-L106), [AGENTS.md:111](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L111-L111), [AGENTS.md:415](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L415-L415), [.agents/skills/harness-adapters/SKILL.md:32](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/harness-adapters/SKILL.md?plain=1#L32-L32), [.agents/skills/harness-adapters/SKILL.md:33](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/harness-adapters/SKILL.md?plain=1#L33-L33), [.agents/skills/harness-adapters/SKILL.md:43](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/harness-adapters/SKILL.md?plain=1#L43-L43), [.agents/skills/harness-adapters/SKILL.md:49](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/harness-adapters/SKILL.md?plain=1#L49-L49), [.agents/skills/harness-adapters/references/common/model-and-effort.md:11](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/harness-adapters/references/common/model-and-effort.md?plain=1#L11-L11), [.agents/skills/harness-adapters/references/common/dispatch.md:8](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/harness-adapters/references/common/dispatch.md?plain=1#L8-L8), [.agents/skills/quota-array-dispatch/SKILL.md:62](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/quota-array-dispatch/SKILL.md?plain=1#L62-L62), [.agents/skills/quota-array-dispatch/SKILL.md:110](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/quota-array-dispatch/SKILL.md?plain=1#L110-L110), [.agents/skills/quota-array-dispatch/SKILL.md:37](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/quota-array-dispatch/SKILL.md?plain=1#L37-L37), [.agents/skills/firstmate-orca/SKILL.md:12](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/firstmate-orca/SKILL.md?plain=1#L12-L12), [.agents/skills/firstmate-codexapp/SKILL.md:53](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/firstmate-codexapp/SKILL.md?plain=1#L53-L53)

<a id="f134"></a>**f134** The worker role wins over any other role text, and project instructions hold unless they conflict with the worker identity.

- Seen by: worker on a change, worker on an investigation
- Where: [bin/fm-dod-lib.sh:126](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-dod-lib.sh?plain=1#L126-L126), [bin/fm-dod-lib.sh:132](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-dod-lib.sh?plain=1#L132-L132), [bin/fm-dod-lib.sh:133](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-dod-lib.sh?plain=1#L133-L133), [AGENTS.md:4](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L4-L4), [AGENTS.md:11](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L11-L11), [AGENTS.md:14](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L14-L14)

<a id="f135"></a>**f135** The intent overlay wins over earlier intent instructions, and the brief wins over the no-mistakes skill on intent, while no-mistakes' own help rules the mechanics.

- Seen by: worker on a change
- Where: [bin/fm-dod-lib.sh:275](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-dod-lib.sh?plain=1#L275-L275), [bin/fm-dod-lib.sh:368](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-dod-lib.sh?plain=1#L368-L368), [bin/fm-dod-lib.sh:360](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-dod-lib.sh?plain=1#L360-L360), [bin/fm-dod-lib.sh:375](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-dod-lib.sh?plain=1#L375-L375), [bin/fm-dod-lib.sh:460](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-dod-lib.sh?plain=1#L460-L460)

<a id="f136"></a>**f136** The home's own brief additions yield to every other section of the brief.

- Seen by: worker on a change, worker on an investigation
- Where: [bin/fm-brief.sh:351](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-brief.sh?plain=1#L351-L351)

<a id="f137"></a>**f137** In the isolation check the path result wins over what the git directory commands show.

- Seen by: worker on a change
- Where: [bin/fm-brief.sh:693](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-brief.sh?plain=1#L693-L693)

<a id="f138"></a>**f138** After promotion the ship instructions win over the scout rules on delivery, outside writes and finding reports; the rest of the old brief stays.

- Seen by: worker on a change
- Where: [bin/fm-promote.sh:257](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-promote.sh?plain=1#L257-L257), [bin/fm-promote.sh:258](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-promote.sh?plain=1#L258-L258), [bin/fm-promote.sh:259](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-promote.sh?plain=1#L259-L259), [bin/fm-promote.sh:260](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-promote.sh?plain=1#L260-L260), [bin/fm-promote.sh:270](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-promote.sh?plain=1#L270-L270), [bin/fm-promote.sh:251](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-promote.sh?plain=1#L251-L251)

<a id="f139"></a>**f139** In AGENTS.md the captain's current explicit instruction beats standing rules and hard rules are ranked; apart from the channel to the captain, nothing ranks the charter against AGENTS.md.

- Seen by: first mate, second mate
- Where: [AGENTS.md:26](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L26-L26), [AGENTS.md:237](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L237-L237), [AGENTS.md:415](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L415-L415), [AGENTS.md:419](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L419-L419), [AGENTS.md:420](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L420-L420), [AGENTS.md:189](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L189-L189), [AGENTS.md:166](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L166-L166), [AGENTS.md:95](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L95-L95), [AGENTS.md:107](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L107-L107), [AGENTS.md:314](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L314-L314), [AGENTS.md:41](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L41-L41), [AGENTS.md:9](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L9-L9), [bin/fm-brief.sh:456](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-brief.sh?plain=1#L456-L456)

<a id="f140"></a>**f140** The second mate skill yields to AGENTS.md on routing and ranks launch settings.

- Seen by: first mate
- Where: [.agents/skills/secondmate-provisioning/SKILL.md:16](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/secondmate-provisioning/SKILL.md?plain=1#L16-L16), [.agents/skills/secondmate-provisioning/SKILL.md:96](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/secondmate-provisioning/SKILL.md?plain=1#L96-L96), [.agents/skills/secondmate-provisioning/SKILL.md:117](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/secondmate-provisioning/SKILL.md?plain=1#L117-L117)

<a id="f141"></a>**f141** Claude workers get a system-prompt line that makes the brief and inbox trusted, below higher safety rules, and grants no authority the brief lacks.

- Seen by: worker on a change, worker on an investigation
- Where: [bin/fm-spawn.sh:2141](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-spawn.sh?plain=1#L2141-L2141), [bin/fm-spawn.sh:2141](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/bin/fm-spawn.sh?plain=1#L2141-L2141)

<a id="f142"></a>**f142** In AGENTS.md hard rules come in order and a clear current captain instruction beats standing rules, but no general sentence ranks it against skills.

- Seen by: first mate, second mate
- Where: [AGENTS.md:26](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L26-L26), [AGENTS.md:34](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L34-L34), [AGENTS.md:415](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L415-L415), [AGENTS.md:419](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L419-L419), [AGENTS.md:420](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L420-L420), [AGENTS.md:32](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L32-L32)

<a id="f143"></a>**f143** What wins in AGENTS.md for single subjects: dispatch, effort, delivery, red merges, final messages, project choice and captain intervention.

- Seen by: first mate, second mate
- Where: [AGENTS.md:95](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L95-L95), [AGENTS.md:107](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L107-L107), [AGENTS.md:189](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L189-L189), [AGENTS.md:235](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L235-L235), [AGENTS.md:314](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L314-L314), [AGENTS.md:166](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L166-L166), [AGENTS.md:293](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L293-L293), [AGENTS.md:41](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L41-L41)

<a id="f144"></a>**f144** What wins in the Relay skill: the stricter public rule over section 9, the playbook over the text of a mention, and the direct author over the thread.

- Seen by: first mate
- Where: [.agents/skills/fmx-respond/SKILL.md:86](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/fmx-respond/SKILL.md?plain=1#L86-L86), [.agents/skills/fmx-respond/SKILL.md:103](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/fmx-respond/SKILL.md?plain=1#L103-L103), [.agents/skills/fmx-respond/SKILL.md:127](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/fmx-respond/SKILL.md?plain=1#L127-L127), [.agents/skills/fmx-respond/SKILL.md:221](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/fmx-respond/SKILL.md?plain=1#L221-L221), [.agents/skills/fmx-respond/SKILL.md:188](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/fmx-respond/SKILL.md?plain=1#L188-L188), [.agents/skills/fmx-respond/SKILL.md:91](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/fmx-respond/SKILL.md?plain=1#L91-L91), [AGENTS.md:357](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/AGENTS.md?plain=1#L357-L357)

<a id="f145"></a>**f145** Other skills mostly settle conflicts by naming one owner per subject, and only a few state which text wins.

- Seen by: first mate, second mate
- Where: [.agents/skills/stow/SKILL.md:49](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/stow/SKILL.md?plain=1#L49-L49), [.agents/skills/stow/SKILL.md:50](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/stow/SKILL.md?plain=1#L50-L50), [.agents/skills/stow/SKILL.md:216](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/stow/SKILL.md?plain=1#L216-L216), [skills/stow/SKILL.md:36](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/skills/stow/SKILL.md?plain=1#L36-L36), [skills/stow/SKILL.md:117](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/skills/stow/SKILL.md?plain=1#L117-L117), [.agents/skills/bootstrap-diagnostics/SKILL.md:16](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/bootstrap-diagnostics/SKILL.md?plain=1#L16-L16), [.agents/skills/project-management/SKILL.md:18](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/project-management/SKILL.md?plain=1#L18-L18), [.agents/skills/project-management/SKILL.md:77](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/project-management/SKILL.md?plain=1#L77-L77), [.agents/skills/process-event-sources/SKILL.md:100](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/process-event-sources/SKILL.md?plain=1#L100-L100), [.agents/skills/process-event-sources/SKILL.md:128](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/process-event-sources/SKILL.md?plain=1#L128-L128), [.agents/skills/updatefirstmate/SKILL.md:21](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.agents/skills/updatefirstmate/SKILL.md?plain=1#L21-L21)

<a id="f146"></a>**f146** In the repository documents the captain's instruction wins, reviewers may excuse a front end on three conditions, and one gate setting counts only from the default branch.

- Seen by: first mate, worker on a change, outside reviewer, agent of the review pipeline
- Where: [VISION.md:30](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/VISION.md?plain=1#L30-L30), [VISION.md:71](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/VISION.md?plain=1#L71-L71), [VISION.md:14](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/VISION.md?plain=1#L14-L14), [.greptile/rules.md:10](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.greptile/rules.md?plain=1#L10-L10), [.greptile/rules.md:19](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.greptile/rules.md?plain=1#L19-L19), [.no-mistakes.yaml:6](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.no-mistakes.yaml?plain=1#L6-L6), [.no-mistakes.yaml:47](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/.no-mistakes.yaml?plain=1#L47-L47), [CONTRIBUTING.md:63](https://github.com/kunchenguid/firstmate/blob/6407052f4c521e39401ce2305dfa45d201249827/CONTRIBUTING.md?plain=1#L63-L63)
