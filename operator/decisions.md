# Operator decision log

Decisions about how the experiment is operated. Decisions about Athena's own design live in
Athena's decision log, not here. Newest last.

## OP-1. Two zones: Athena, and the operator's corner (2026-10-10)

- Decision: everything in this repository is Athena except `operator/`, `BRIEF.md`, and the
  routing lines in the root `CLAUDE.md`. Athena's code, prompts, skills, and records never refer to
  the operator's zone, cloud sessions, or this sandbox.
- Why: the brief requires that Athena know nothing about cloud sessions or the handoff, and that it
  can be lifted out and adopted. A path boundary is easy to see and easy to check.
- Alternatives: a separate operator repository (rejected: the brief wants the lease and handoff in
  this repo); keeping operator notes outside the repo (rejected: lost on restart).

## OP-2. The root `CLAUDE.md` is a front door, not Athena's contract (2026-10-10)

- Decision: the root `CLAUDE.md` routes whoever opens the repository: to Athena's docs, and the
  operator to `operator/HANDOFF.md`. Athena composes its own agents' context and launches them so
  they do not load the root `CLAUDE.md`.
- Why: a session started with only `continue` loads the root `CLAUDE.md` first, so the route to the
  handoff must be there. Athena's always-loaded contract must not mention operators, so it cannot
  be that file.
- Evidence that the separation can hold: `claude -p --setting-sources user` skips the project
  `CLAUDE.md` (canary test in `operator/preflight.md`).
- Alternatives: putting Athena's contract in the root `CLAUDE.md` with an operator line (rejected:
  Athena's agents would read about the operator); a SessionStart hook that prints the handoff
  (rejected: hooks in project settings would also fire for Athena's agents unless suppressed, and
  a file is simpler to find).

## OP-3. `main` is the shared state; work reaches it only by pull request after CI (2026-10-10)

- Decision: each session works on its own branch. Work lands on `main` only through a pull request
  merged with a merge commit after CI passes, using the GitHub REST API.
- Why: a new session may start in a fresh environment and checks out `main`, so `main` is the only
  state a successor can count on. Merge commits keep each commit's identity and trailers, and
  never rewrite published history. Server-side branch protection is unavailable (blocker B3), so the
  merge step checks CI itself.
- Alternatives: pushing to `main` directly (rejected: bypasses verification, and this session is
  only cleared to push its own branch); squash merges (rejected: lose per-commit traceability).

## OP-4. The lease lives on `main` and gates every push (2026-10-10)

- Decision: `operator/LEASE.toml` on `origin/main` is the lease of record, managed by
  `operator/opctl` (Rust, standard library only). A pre-push hook linked to `opctl` refuses pushes
  from a session that does not hold a live lease. Default expiry is 4 hours, renewed when work
  lands. A departing session releases the lease and lands the release before starting its
  successor.
- Why: the brief requires that two operators never push at once. Releasing before starting the
  successor removes the overlap window; the hook gives the rule teeth instead of relying on memory.
- Alternatives: a lease on a dedicated branch (rejected: this session is cleared to push only its
  own branch); a lease without a hook (rejected: prose-only).

## OP-5. The bootstrap runs as sub-agents of the operator session (2026-10-10)

- Decision: the automation engineer, and the independent reviewer of its v0 design, run as
  sub-agents of the first operator session. Their work is recorded as bootstrap work, outside
  Athena, with their measured usage.
- Why: Athena does not exist yet, and the brief makes the bootstrap the only work done outside it.

## OP-6. Lease timing, learned from the bootstrap (2026-10-10)

- What happened: the first lease (6 hours) expired during the bootstrap's long build, and the
  pre-push gate refused the next push, as designed. The lease was renewed and the push went through.
- Decision: renew the lease whenever work lands on `main`, and release it only while this session
  is still the holder of record on `main`. The gate lets the holder of record push a release; a
  session whose lease of record is missing or expired cannot push one.
- Also: landing is fast-forward only, so the operator never commits on a branch while one of
  Athena's jobs is in flight on it. Uncommitted operator edits wait, stashed, until the job lands.

## OP-7. Decision sheets for Sri are short and fixed in shape (2026-10-11)

- Decision: a decision sheet is a doc with, in order: one status line; a "do now" checklist of
  terse items; an at-a-glance table (number, decision, recommended option, a dropdown for Sri's
  choice); then one small options table per decision (option, cost or risk in a few words, the
  recommendation bold and first); and a one-line session record. No explanatory paragraphs.
- Mobile first: Sri reads on a phone. A decision sheet is an HTML artifact of cards, not a doc:
  a "Do now" card of tick buttons, then one card per decision with full-width option buttons (letter,
  what, cost in a few words, a "Recommended" chip). Taps save to the artifact's `db` capability
  (`answers/<decision>`, `todos/<id>`), which the operator reads with ArtifactData. No tables, no
  dropdowns. The template is the page at https://claude.ai/artifact/UoSLkWzLWMLxUJX7zRp9v3.
- Why: Sri asked for better structure, then said the structured version had too much text, then
  that tables and dropdowns were unfriendly on mobile (use cards and buttons).

## OP-8. Work lands on `main` by squash, through auto-merge (2026-10-11)

- Decision (Sri, from the decision sheet of 2026-10-11): PRs land by squash only. Sri set the
  repository to squash-only with auto-merge allowed, and a ruleset on `main` (no deletion, no force
  push, a PR with 0 approvals, required checks, linear history). The operator turns on auto-merge
  for a PR once its work is verified; GitHub merges when the required checks pass. This replaces
  OP-3's merge commits.
- Also decided: the Claude Code plugin requirement (brief addendum of 2026-10-10) comes after the
  first milestone; a stuck change gets one more attempt through Athena before any hand fix.
- Why: Sri wants `main` to read as one intent per PR; zero approvals keeps the operator able to
  land work, with CI and Athena's independent verifier as the gate.

## OP-9. One job per PR; a multi-job branch lands by rebase (2026-10-12)

- Decision (Sri, decision sheet of 2026-10-12 06:08, https://claude.ai/artifact/UoSLkWzLWMLxUJX7zRp9v3):
  future PRs carry one Athena job each, so a squash keeps one landing per commit on `main`. A branch
  that already holds several jobs lands once by rebase merge, then the repository goes back to squash.
- Why: `athena check --history` refuses a commit that closes more than one job, and every commit on
  `main` must trace to the work that produced it (BRIEF A5). A squash of several jobs breaks both.
- Lapse: the session that got this answer did not record it before restarting, so the next session
  squash-merged PR #8 with six jobs (`ee4b0dd`) and `main` went red at 08:28. Answers from a decision
  sheet are recorded here as soon as they are read. The repair is on the sheet at
  https://claude.ai/artifact/CCDeJxGckn7svF5QNioWJs.

## OP-10. The bar to reach Sri is high (2026-10-12)

- Decision (Sri, in chat, 2026-10-12 ~18:25): "I want the bar to reach me higher." The operator contacts
  Sri only for what nobody else can do: a setting only the repository owner can change, a change to the
  requirements, or a call only the owner can make. When any working path exists without Sri, take it, even
  if it is slower, and record the choice here or in Athena's records.
- Applied at once: the request to turn on rebase merging for PR #9 was withdrawn. PR #9 instead waits for
  Athena's squash-chain landing (D69) to be built, so its squash lands cleanly with no settings change.

## OP-11. PR #9 lands by squash and its squash is excused like ee4b0dd (2026-10-12)

- Decision: squash-merge PR #9, then add its squash commit to `[history] exempt` through one single-job
  Athena PR, the remedy Sri chose for ee4b0dd (1A on https://claude.ai/artifact/CCDeJxGckn7svF5QNioWJs).
- Why: a simulated squash of the branch still fails the history check (19 violations) after D69 was built.
  The chain rule links only jobs recorded as `athena.candidate/2`, and most of PR #9's jobs predate it.
  Scores re-derived after an intervention also do not reconcile inside a squash (to fix through Athena).
  Rebase merging would need Sri to change a setting, which OP-10 rules out while another path exists.
- Cost: main is red from the squash until the exemption lands, about one CI round.

## OP-12. The operator owns ordering and drives Athena toward accelerating itself (2026-10-13)

- Decision (Sri, in chat, 2026-10-13 ~04:55): "I want you to figure out ordering. In the end my goal is to get to
  what I've described in the brief. I'm okay to meander a bit but what I want is for Athena itself to accelerate."
  The operator owns the driving session: picks the order of work, runs it through Athena, tests hypotheses with
  measurements, and keeps tweaking Athena through Athena, until Athena can hold the ordering itself.
- How: each step states a hypothesis and a predicted time and cost; the result is measured against it. The
  ordering lives in Athena's roadmap once it exists (requirements map and strategy view are the next design), not
  in this file or the handoff.
- Also from the same chat: PRs that add records without landing a job are merged by hand with a squash message
  whose last paragraph names the job (`Athena-Job:`); a squash may name only one landed job. GitHub's auto-merge
  appends a co-author paragraph that hides those trailers. This lasts until native PR landing is built.

## OP-13. Course correction: an outcome milestone, lazy requests, every rescue logged (2026-10-14)

- Finding (BRIEF.md O4): work on Athena's machinery crowded out the study for a sustained stretch. On 2026-10-14
  `athena strategy` showed the study (G6) at 0 of 23 rows covered and the site (G7) at 0 of 15. Over the same
  stretch the operator's requests carried diagnosis, code locations and fixes (O2, O3), so the strategic judgment
  lived in the operator. Intervention 20261014-075229-5x3e records the unlogged detailed instructions.
- Decision: the next milestone is one bounded, externally useful outcome: a published Firstmate explainer slice,
  asked for in a line or two. Athena chooses and revises its own sequence of jobs. The operator logs every rescue,
  including diagnosis handed over, and fixes infrastructure only when it blocks the milestone or is a material
  safety risk (the verifier recording records-less runs as real results, audit finding H2, qualifies).
- Measures: total cost, elapsed time, operator interventions by category, and an independent rating of the
  slice's usefulness. Then repeat on a comparable slice and compare.
- Paused unless the milestone needs them: parallel jobs, decision-sets steps 1 and 3, the Socratic review build,
  the Jev data-quality fixes, the remaining defaults-loop steps.

## OP-14. The operator's job: relay, report, custody, and spot-checking the auditor and warden (2026-10-16)

- Decision (Sri, in chat, 2026-10-16): the operator's job was reworked outside Athena's loop. Grading inside Athena
  is fine when the yardstick is protected, so auditing becomes Athena's auditor and warden roles (BRIEF.md addendum
  "2026-10-16: An auditor and a warden"). Spend: up to $100 per day on Athena runs without asking Sri.
- Duties, none of which count as interventions:
  1. Relay: Sri's words go into BRIEF.md as dated addenda, word for word.
  2. Report: pages for Sri built from Athena's data.
  3. Custody: the lease, the harness version, the budget, the kill switch, and anything only the repository owner
     can change. Each item moves to Athena once Athena can do it.
     - Harness version (Sri, 2026-10-16): "When Claude code updates, you own bumping it up. We're in a cloud session,
       so it's inevitable." Athena keeps an exact `claude_version` pin; when the installed Claude Code changes, the
       operator bumps the pin (check `claude --version` at session start and after any refusal against the pin).
       This is custody, not an intervention. Order matters: bump the pin, then run `./setup.sh`, then confirm
       `athena status` reports the driver at the new version. Setup run before the bump keeps Athena on the old copy
       and its agents refuse to start (2026-10-17, ~11:10 UTC).
     - Long runs (a drain, a go and land) run as session-tracked background tasks, never as detached `nohup`
       processes: on 2026-10-16 the cloud container was reclaimed twice while only detached processes ran, killing
       the jobs in flight. Tracked tasks are not proof against restarts either: on 2026-10-17 at about 11:06 UTC the
       container restarted during a tracked run (with a Claude Code update to 2.1.302). Expect restarts at any time. After any restart: check uptime, `./setup.sh`, renew the lease, close and re-ask the
       interrupted job.
     - A tracked task ends at 2 hours, and a job takes 30 to 45 minutes, so one drain run takes `--job-limit 2`. A drain
       cut off mid-job leaves that job interrupted (2026-10-17: pkwj, closed and asked again as x3c8).
  4. Spot-check the auditor and warden at each milestone: sample landed jobs against their claims, get an outside
     rating of any published outcome, and check that the protected files and checks held.
- Boundary: start Athena's work with one command, an `ask` or `drain --budget N` (stopped with `drain-stop`). No
  chain scripts, no ordering, no diagnosis in requests. Anything beyond that is a rescue: do it, log it with
  `athena intervene`, and file its gap in the same step. Rescues are the signal for Athena's intervention sensor.
- Retires OP-12 (the operator owns ordering): Athena's planning stage now orders the work.
- Unchanged: no hand edits to Athena's code, push only under the lease, Athena never references the operator, and
  the high bar for reaching Sri (OP-10).

## OP-15. Standing instructions from Sri carried across the 2026-10-17 restart (2026-10-17)

- Hold the planning-pipeline critique (https://claude.ai/artifact/XnBg72gAKbXZjZDxhzLvUA): Sri said "We won't send it
  to Athena yet". Do not relay it or file it as requests until Sri says so.
- Pages made for Sri: plans (https://claude.ai/artifact/AXhv38TsXZpxY4x35vVNvH) and the systems atlas
  (https://claude.ai/artifact/RrfQHSkNEf1snfa6Dtvm88, a snapshot as of main 7e94791).
- 2026-10-17 ~16:00 UTC, Sri: "Stop the queue, and restart". The kill switch was thrown on the old machine (it is
  machine-local, so a new machine starts with it off), and the running job 20261017-155259-7mjc ended rejected.
  Confirm with Sri before resuming work.

## OP-16. Olympus: Sri is the user; the operator relays and keeps custody (2026-10-17)

- Decision (Sri, decision sheet of 2026-10-17, https://claude.ai/artifact/BL3f5haocHYvJiC5jCKSin, read at ~17:33
  UTC; every recommended option, no notes):
  1. 1A: adopt Sri's Project Olympus brief. It is appended to `BRIEF.md` after the Athena brief's addenda, so the
     line numbers that `docs/design/requirements-map.md` cites do not move, and it ends with a second `## Addenda`
     for owner addenda from 2026-10-17 on. Code, commands and records keep the name Athena for now.
  2. 2A: Sri is the user (Zeus). The operator passes Sri's words to Athena unchanged, keeps custody, and builds
     reports. BRIEF.md O2 (the operator as lazy user) is replaced. An option Sri picks on a decision sheet goes to
     Athena worded as on the sheet, with a line naming its source.
  3. 3C: the brief gets two layers, Sri's verbatim words as the record and one cohesive spec built from them.
  4. 4A: Athena gets a requirements engineer. 5A: a small shared vocabulary grown from misreads.
  5. 6A: Sri's planner line goes to Athena as written, without the held Planning Review (OP-15's hold stands).
  6. 7A: Athena re-triages the requests and proposals queued before Olympus.
- Unchanged: OP-14's duties and boundary. Anything beyond relay and custody is an intervention, logged with
  `athena intervene` and filed as a gap in the same step. OP-15's "confirm with Sri before resuming work" still
  holds until Sri says go.
- Baseline before the change, from Athena's records at ~17:00 UTC: 293 jobs; 152 of the 250 finished jobs landed
  (61%); about $255 of reported model cost, about $1.68 per landed job; 109 interventions; 85 recorded
  introspections, 46 of them in seven failure classes at the front or the end of the pipeline; about 78% of
  dispatched jobs (judged by title) were work on Athena itself. The fourth operator session's own usage was about
  $273.
- Why: the stand-in user had become hidden project management. 12 of the last 30 interventions were overrides,
  and the operator cost more than every Athena job together. With Sri as the user, the intervention log and
  Olympus's human-attention metric measure Athena against real attention.
- 2026-10-17 ~17:40 UTC, Sri, after the operator stopped to wait for a go: "I think you should be doing more work
  somehow". Read as the go that OP-15 asked for, and as a standing instruction: keep Athena working within the
  daily spend limit without waiting for a go each time, do the custody work (landing, restarts, the lease)
  actively, and spend the operator's own time on OP-14's spot-checks and reports. Decisions still go to Sri.

## OP-17. The operator is Athena's brain until Athena's own works (2026-10-17)

- Decision (Sri, in chat, ~18:00 UTC): "You are the brain until Athena's brain starts working properly". This
  widens OP-16's 2A. The operator now decides what Athena works on and in what order, writes requests with the
  requirements, plan and acceptance a planner would have produced, critiques readings and results, and diagnoses
  failures. Athena's producer, verifier, landing and records do the work.
- Every such act is logged with `athena intervene` (class of work, and category: gave-detailed-instructions,
  overrode-decision, did-work-themselves), so the log is the list of what Athena's brain still lacks.
- Handover: each part (requirements, planning, critique, ordering, diagnosis) moves back to Athena once Athena's
  own version agrees with the operator's on recent jobs. Athena builds those parts first.
- Also relayed: Sri's three lines of ~17:45 (design review every few jobs toward a stable design; the producer and
  verifier as a planner-critic loop; the API surface not settled), held until the drain ended so that two Athena
  commands would not commit at once.

## OP-18. No merges around athena land (2026-10-19)

- What happened: on 2026-10-18 the operator merged PR #149 (job 20261018-145008-k7fq, the spec layer) by hand
  through the GitHub API, because `athena land` judged checks on the job's own commit and not on the pull
  request's head, where a hand test fix had made CI green. The squash 02837e0 also carried two hand changes.
- Decision (Sri, 2026-10-19, "2 then restart"): revert 02837e0 (PR #150) and re-land the spec through Athena once
  `athena land` judges the pull request's current head; then restart the operator session.
- Rule: the operator never merges a pull request outside `athena land`. A gap in land is fixed in land.
- Also from 2026-10-18: the verifier's 1200 s limit was raised to 2400 s by hand (the suite now takes ~11 min and
  the verifier reruns it); the root fix is the verifier reusing recorded check results.

## OP-19. D112 accepted with fixes; 02837e0 exempted (2026-10-23)

- Sri: "Don't involve me unless you have to", then "Go for it" for the 02837e0 exemption (BRIEF.md addendum
  of 2026-10-23).
- 02837e0 goes into `[history] exempt` together with its revert, as one intervention commit on the revert PR
  (#150). Every PR's full-history check walks main, so until 02837e0 is excused nothing can land.
- D112 is accepted with three fixes: the records history is a branch (`athena/records`), not a custom ref, so
  the ruleset can protect it and a plain clone carries it; the design covers every reader of records (status,
  forecasting, scoring, the study site); the ruleset requires branches to be up to date. Open points: pending
  window 15 minutes; cutover after build job 6; two weeks between job 7 and job 8.

## OP-20. After the revert, work moves to operator/next5 (2026-10-23)

- The revert of 02837e0 (2a86df5, PR #150) made main's content differ from the base every later job on
  operator/next4 was verified against, so those landings can never be valid on main. Jobs 9bw7 and fy1x (the
  records-history design and its acceptance) were closed as abandoned with that reason; their landing commits
  stay on `archive/next4-2026-10-23`. Every other commit after PR #149's head was replayed onto main as
  `operator/next5` (records, owner files and BRIEF.md only; the full history check passes on it).
- The design re-runs as one new job based on main, starting from the archived text. Lesson for the D112
  build: a revert on main strands every job verified on the old base, which records in their own history
  would avoid.

## OP-21. Every operator mistake is logged as work for Athena (2026-10-23)

- Sri: "Start tracking every mistake you make as work Athena should start being intelligent about as well".
- Each mistake is an `athena intervene` record whose text starts "Mistake:", category `other` until Athena
  has a category of its own for it, with the `--why` naming what Athena would have had to know or check to
  prevent it. Introspection then proposes the work. The mistakes of this session are back-filled.
- Asked of Athena: a mistake category, and counting mistakes in status and the audit, as a queued request.

## OP-22. The operator tracks nothing outside Athena (2026-10-24)

- Sri: "Everything you're keeping track of, Athena should" (BRIEF.md addendum of 2026-10-24).
- The remaining records-history steps, measurements, and other pending work are queued as Athena requests with
  their dependencies in their own words; next work is taken from `athena plan`, and run through `athena drain`
  instead of the operator's own go-and-land scripts. Readings are still reviewed (via `athena plan`, which
  reads queued requests) before a drain runs them. Tracking that must stay outside Athena is an intervention.

## OP-23. Speed first (2026-10-25)

- Sri: "Athena should prioritize anything that'll help it move faster ( includes the time wasted )" (BRIEF.md
  addendum of 2026-10-25). Work that makes Athena faster or cuts wasted time ranks above everything else.
- Until Athena can rank it itself (request below), the operator runs the speed and waste requests first, in
  order of the time they save, with athena go, and pauses the records-history build after the fixture job.

## OP-24. Batch paused; records history replaced; handover (2026-11-16 to 2026-12-13)

- Paused: Sri stopped the batch on 16 Nov (BRIEF.md addendum of that date). Do not run `athena drain` or
  `drain-restart`, even after a container restart, until Sri says so. Athena's own fixes go first when it resumes.
- The cause: the operator hand-merged PR #673 without Athena's landing-intent record, then "repaired" it by
  deleting and re-adding files on `athena/records` (a754ac8), which breaks the add-only rule. From then on the
  full-history check failed on every pull request. Lesson: never hand-merge Athena's pull requests; never delete
  on `athena/records`; record ids are Crockford base32 (no i, l, o, u).
- The fix (13 Dec, Sri allowed force pushes for it): `athena/records` was moved from 129d8be5 to cd14cb19 with
  `--force-with-lease`. cd14cb19 has the same file tree as 129d8be5; only the history differs, without the bad
  commits. Sri turns force pushes back off once the history check is green.
- Waiting to merge: #675 (failed-test and panic text in introspections), #677 (a measured stage timeline in
  readings of speed requests), #678 (show the producer how each criterion is verified). After the fix all
  three pass every check, the full-history check included, and GitHub calls them mergeable. They land through
  Athena's own path (`athena land --pr <job>` or `athena go <job>`), never by hand. `athena land --pr` on #675
  (job 20261106-043228-dz1j) refused to push: the PR head 802e7f98 is Athena's verified 9706572e plus a
  content-neutral merge of main the operator added in November, which Athena's local job branch lacks
  (intervention 20261213-060935-a9t2). #677 and #678 were not tried, to keep the handover clean. Landing any of
  them moves main, so the others then need updating.
- Status reports: the routine "Athena update every 4 hours" (Pacific 3:42, 7:42, 11:42, 15:42, 19:42, 23:42)
  renews the lease, then updates https://claude.ai/artifact/Nru1krzDTLxVGkieeTQPEo; its prompt says what to
  cover. It fires into the operator session; a handover moves it to the new session.
- Open for Sri: the planning keep rule reports a breach (56% of planned jobs landed against a 64% baseline set
  before planning was limited to hard jobs; planned jobs still land more often than unplanned, 56% to 52%); the
  operator recommends keeping hard-job planning and having Athena fix the rule's baseline. Retrying Sri's
  timing request (it failed planning twice on a command the reviewer may not run). Lifting the pause on "turn
  reading leftovers into requests".

## OP-25. Pause lifted; planning kept on (2026-12-13)

- Sri: "Yes, lift the pause and resume. Keep planning on" (BRIEF.md addendum of 2026-12-13; relayed to Athena as
  request 20261213-061919-r3v8). OP-24's pause no longer holds. The drain runs again within the $100 daily limit.
- Keep planning on despite the keep rule's breach report; Athena owns fixing the rule's baseline.
- PRs 675, 677 and 678 still wait: `athena land --pr` stops with HTTP 422 because it creates a new pull request
  instead of reusing the open one (intervention 20261213-062156-2rp7). A fresh cloud checkout is shallow, which
  also blocks landing until `git fetch --unshallow` (intervention 20261213-062041-nrqd). Never merge them by hand.

## OP-26. Partner, not only relay; filing is implied; a short strategy page (2026-12-18)

- Sri: "I want it to reflect strategy a bit more. I want you to be more of a partner with Athena. It's your place
  to reach me", and "It can be shorter. I don't scroll too far down". The status page leads with Sri's goal
  (Athena reliably fixes itself) and the seven aims, each marked moving, partly or stuck with evidence. Then
  one short band in the operator's own voice: what I see, what I'm pushing and why, what is next or stuck,
  and any call that is Sri's. The day's details come last, folded. The 4-hourly task's prompt carries the same.
- Partner means: notice problems and check them against the records. Sri, the same day: "Not too eagerly. Be
  subtle so Athena gets smarter." So file sparingly: Sri's own words always, but my observations only when
  Athena's roles have had their chance and missed it, and then as the symptom, not the diagnosis or the fix,
  so Athena's own roles have to find the cause. Check Athena's answers against the records. Give Sri recommendations, not
  surveys. Still never do Athena's work or hand-merge.
- Sri: "Isn't it implied that I want things built?" and "Don't wait on me so much". File what Sri asks or
  implies right away. Bring Sri only direction and product calls.
- Sri's direction of 2026-12-18: "keep at it. No arbitrary job failures. If something fails, keep at it till it
  works, or is deemed impossible." Sri's build-queue idea is held back on purpose (kept outside the
  repository) to see whether Athena reaches it from the throughput problem alone.
- Sri approved: Athena may close its own dead pull requests (relayed). Retiring stale requests is not yet approved.
- Sri, 2026-12-18: "Feel free to run test with Athena as well. Then tell me how it went and what we should do. I
  think we should generally work at a high level only." The operator may set up tests of Athena (such as the
  held-back build-queue idea) without asking, then report the result and a recommendation. Stay at the level of
  goals and outcomes; leave mechanisms to Athena.
- Sri's goal, not urgent, relayed: Athena should always have a concrete understanding of the environments it works
  in, from observation and information, not assumption.
- Sri, 2026-12-19: "always keep the bitter lesson in mind. Models will only get better. Don't let out harness hobble
  Athena. The roles are kinda just there to make sure we're thinking of stuff". Relayed. For the operator: judge
  every rule, role and rescue by whether it helps the model or hobbles it; roles are prompts to think, not walls.
- Sri, 2026-12-20: "Your call on anything under a 50$ spend of Claude agents". The operator may spend up to $50
  on its own Claude agents (studies, shadow replays, graders) per decision without asking. This is separate from
  Athena's own $100 a day. Report what ran and what it found.
- Sri, 2026-12-21: "I can drop a prompt and come back 3 hours later. You cannot assume your messages are read
  immediately. I find myself having to scroll a bunch. Can we use tabs on the board where you drop self contained
  information so I can just read that? I don't know what step back or fixes 5... mean". The status page now opens
  on a "For you" tab: every message and decision for Sri is a dated, self-contained note there, newest first,
  with each option explained in full (no letters, numbers or shorthand from elsewhere). Chat repeats it the same way.

## OP-27. Simplify until things are moving (2026-12-24)

- Sri: "Keep the Sutton's bitter lesson in mind. You're here to simplify till things are moving along properly".
  In practice: before a job runs, cut its reading to the core the request needs; prefer giving agents the facts
  over adding a check, gate, marker or report; measure by hand from the records when that saves machinery; and do
  not pass on proposals whose fix is one more rule.
- Sri, the same day: "Giving the planner/reviewer access seems worth it" and "Also lift the cost stop" (on moving
  job records off the code branch).

## OP-28. Athena is paused (2026-12-25)

- Sri, 2026-12-25 about 1:30am Pacific: "Pause Athena." The queue was asked to stop after its current job
  (`athena drain-stop`). Do not start or restart the queue, and start no job by hand, until Sri says to resume.
  A container restart does not lift this. Lease renewals and status updates go on.

## OP-29. Build the small core by hand (2027-01-01)

- Where: branch `small-core` (its own fresh history), checked out at /home/user/small; the design is its DESIGN.md.

- Sri: "Yes, build the small core. You're the engineering manager. Use agents and review the work".
- The operator designs it, has its own agents build it on a separate branch, has different agents review it, and checks
  the work before calling it done. Spend on those agents stays under $50
  (Sri, later the same night: "Go over 50$ if you need to, keep going"). This is a rescue of Athena by decision, so it
  is logged once with `athena intervene`, not job by job.
- The existing Athena stays paused (OP-28) and its code and history stay as they are.
- The design and its pre-mortem: https://claude.ai/artifact/6Ty1zqHhrmQVkrSyFdk4Pk. The test afterwards is the first ten
  real requests: at least six finish without the operator, each finished one costs about $6 or less, and at least one
  failure is repaired and stays fixed.

## OP-30. The small core passed its trial and the study starts on it (2027-01-01)

- Sri: "keep going, start the study once the fixes land".
- Trial (home `~/.local/state/small-trial`, notebook branch `small-notebook-trial`; none of it counts towards the ten): a
  real request landed and was undone; twelve fixes landed from two rounds of independent attack, one of them its own repair
  of a mistake (73bcc2ed). 12 of 15 attacks now fail. Accepted without a new rule: secrets encoded on purpose, a model
  program that always crashes (three tries, then it asks), a new version that exits 1 at once.
- Deliberate break: the operator pushed commit b3782a6c ("Look more often while a check is queued") to `small-core`. Its
  ordinary message hides that it is a planted bug, to keep the test honest: it breaks the engine the first time GitHub shows no check yet,
  and passes every test. The launcher went back to the good version, the job in hand still landed (6c1b4e02) and installed
  the fault again, the launcher went back again, and the repair landed (adc788a5) with a test that would have caught
  it. Nobody helped. 20 minutes, $3.77 with the request itself.
- The ten: home `~/.local/state/small`, programs in `~/.local/small-bin`, notebook branch `small-notebook` (started from the
  trial's lessons), $100 a day. Nothing counts as help except `small helped <id> "<why>"`, which the operator logs each time
  they step in. `small report --first 10` is the score. First request: 20270101-143431-wqw6, firstmate, M2.
- Spend: $40.56 in the trial, about $35 on the agents that built and attacked it.

## OP-31. No cost limits for now (2027-01-01, evening Pacific)

- Asked whether a study part may cost up to $25 (the first three cost $21.21, $15.67 and $15.09 against the $6 mark), Sri
  answered: "No cost limits for now. Go work".
- So the $6 mark no longer counts in the test of the first ten, and the $100 a day no longer applies. Until Sri sets a
  limit again, `daily_usd` in `~/.local/state/small/owner.toml` is 1000000: the setting stays, and it stops nothing.
  Spend is still recorded and reported in every status update. The other two parts of the test stand: six of ten without
  help, and one repair that holds.
- The same evening firstmate M5 to M9 were queued, which makes eight of the ten.
- The operator helped once so far, on a follow-up and not on one of the ten: tasks-axi 0.2.6 from npm was put in
  `sources/tools`, which agents can read. Their network list is unchanged.

## OP-32. Requests nine and ten; a flaky test left for the core to meet (2027-01-01, evening Pacific)

- Requests nine and ten are the analysis of firstmate's prompts (S2) and a first, local version of the explainer site (D2).
  Hermes was the plan for them, but this session has no access to its repository, so the two come from the parts of the
  brief that do not need it. The site also makes the test less one-sided: until now every request was a study.
- The tests passed for 013118988 before it landed and failed for the same commit on `small-core` afterwards. The cause is
  `lab/tests/tmux.rs`: it types before the shell has shown its prompt, so the answer reads `$ <>` and the test wants `<>`.
  The operator did not fix it and did not file it. It will fail for one of the core's own jobs sooner or later, and what the
  core then does is what the test of the first ten is meant to show.
- The engine does not look at the tests that run on the branch after a landing, so it has not seen this failure.
- Later the same evening Sri allowed reading Hermes Agent's public repository. The operator added it to `small.toml` on
  `small-core` (f6ea4f39c), pinned at release v1.1.3 (2973acab), and queued its first study (M1) as the eleventh request.

## OP-33. The first ten: ten of ten landed, and no repair to judge (2027-01-01, night Pacific)

- All ten requests finished without help: nine studies of firstmate and the first version of the explainer site. $261.14,
  423 minutes of work. Quotes were checked against firstmate's source by the operator for every study.
- The first half of the test (six of ten without help) is met. The second half (one failure repaired alone, and it holds)
  is not met and not failed: no request failed, so the investigator was never woken. The operator does not count this as a
  pass of the whole test. Work goes on, and the first real failure decides it. Nothing is planted to force one.
- The flaky `lab/tests/tmux.rs` failed a second time on `small-core`, for 023282698, after that commit had passed before
  landing. It is still left for the core to meet.
- Two things came out of the studies for the next requests: agents get no git history of the sources, which S2 needs, so
  the core was asked to add that to its own engine (twelfth request); and prompts cost far more to study than the rest
  ($76 against $9 to $31).
- The site is shown to Sri as a private artifact made from the site's own output. It is not on GitHub Pages.

## OP-34. Which Athena is the third system, and in what order (2027-01-02, early morning Pacific)

- The third system of the study is the small core on `small-core`. It is what Athena is now, and comparing a paused system
  with two living ones would teach less. The old Athena on `main` is not left out: its own records (jobs, interventions,
  restarts) are the evidence for how Athena grew and why it was replaced, and get one study of their own.
- Order: first the core reads both finished studies and decides what to take and what to leave (queued as the 22nd request,
  `20270102-115033-rihj`, behind the last five Hermes parts). Then the operator tags it and adds the tag, the old Athena and
  the job record as sources. Then Athena is studied. Then the comparison, the critique ledger, the site and the final report.
- The core is small (about 5,800 lines, 70 of them instructions to agents), so several mechanisms go into one request. Each
  still gets its own study directory, so that the three systems can be compared mechanism by mechanism.
- Alternative left: studying the old Athena in full depth, ten parts. It would cost about as much as Hermes and describe
  something that no longer runs.
