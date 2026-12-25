# Athena decision log

Every significant choice in Athena's design gets an entry here. Each entry contains:

- **Decision:** the choice that was made.
- **Alternatives:** the options that were considered.
- **Tradeoff:** what the choice gives up.
- **Reversal cost:** what it would take to undo it.
- **Provenance:** where the rationale comes from, labeled as one of the following:
  - **stated:** the requirement comes from the user's brief, and the entry cites where;
  - **evidenced:** the rationale rests on a measurement or experiment, cited as E1–E21 from Appendix A of
    [`docs/design/athena-v0.md`](design/athena-v0.md), or as R1–R10 from the appendix of
    [review 1](design/reviews/athena-v0-review-1.md);
  - **inferred:** the rationale is the designer's own reasoning, and is never presented as stated.
- **Bundle:** where Ryan Lopopolo's *Harness Engineering* bundle shaped the choice, or where Athena departs
  from it. The bundle is licensed CC BY 4.0 and was read at commit
  `226c8d35fb6ea3ed55467753dba6dea2b5fd5778`. This field appears only when relevant.

**How entries change.** Until the v0 design is accepted, an entry may be revised. Each revision adds a
**Revised** line that says what changed and which review finding prompted it, so the history stays
readable. After acceptance, an entry is never rewritten: a new entry supersedes it and names the entry it
replaces.

Entries D01–D37 were written in revision 1 of the v0 design, and D38–D45 were added in revision 2 after
review 1. The re-check (review 2) left five decisions to the user. They are folded into D22, D38, and D39,
and added as D46 and D47, with the provenance "user decision after review 2". With them the design was
accepted, so from here on entries are superseded, not revised. D48–D54 were added while building v0, and
amend earlier entries without rewriting them. All of these entries belong to the `bootstrap` job.

---

## D01 · Code owns the job lifecycle; agents own bounded roles

- **Decision:**
  - The core is a deterministic Rust program. It sequences, isolates, commits, gates, records, and scores.
  - Model contexts are used only for bounded judgments: reading the request, producing the change, and
    verifying it. No model context orchestrates.
  - The reader is a separate agent from the producer, for two reasons. The forecasts must not become the
    executor's targets, and the reader must stay read-only.
- **Alternatives:**
  - (a) An orchestrator agent (an LLM supervisor) that plans, dispatches, and closes the job.
  - (b) One agent for the whole job: read, pause for the user's acceptance, then produce.
  - (c) Claude Code's own sub-agent mechanism, with a parent session spawning children.
- **Tradeoff:**
  - The core cannot improvise around unforeseen situations: it fails with a precise error where an agent
    might have adapted. In return, the steps that must never be skipped are mechanisms rather than
    requests, and the orchestrating context costs zero tokens.
  - Option (b) would give the same ordering more cheaply, since the producer re-reads what the reader read.
    But it would put the forecasts, such as the predicted cost and the predicted verdict, in the executor's
    context, where they could become targets. It would also give the reader Bash.
- **Reversal cost:** Medium. The lifecycle sits behind `athena-core`'s job API, so a planner could later
  sit above it without replacing it.
- **Provenance:**
  - Stated: mechanism over hope (A8); orchestrating contexts as the scarcest resource (A6); deterministic
    work goes to code (startup notes); independent verification (A7).
  - Inferred: that lifecycle closure is deterministic work, and that forecasts should be kept from the
    executor.
- **Bundle:** Two departures from *Give one agent the whole job*:
  - code, not a trajectory, owns closure;
  - the reader/producer split, which ordering alone would not require.

  The verifier follows the bundle's own exception: a separate context earns its cost when it buys
  independent evidence, such as adversarial review.
- **Revised** (review 1, m12): the reader/producer split is now justified by forecast isolation and a
  read-only reader, rather than by ordering, and recorded as a departure from the bundle.

## D02 · The user talks to Athena through a command-line tool with ten commands

- **Decision:** The commands are `ask`, `correct`, `go`, `close`, `status [<job>]`, `intervene`,
  `restart`, `check`, `stop`, and `start`.
  - On a terminal, `ask` waits after showing the reading: Enter runs the job, `q` leaves it proposed, and
    any other line is a correction.
  - Without a terminal, `ask` commits its proposal and exits with the follow-up commands.
  - `go` also retries the landing of a blocked job.
  - `close` replaces drop and abandon.
  - `status <job>` replaces a separate trace command.
  - Every command offers `--json`.
- **Alternatives:**
  - (a) A Claude Code skill or plugin inside the user's own agent context.
  - (b) A chat service or daemon.
  - (c) An MCP server.
  - (d) A web interface.
  - (e) Revision 1's fifteen commands.
- **Tradeoff:** A CLI has no conversational memory, but the records hold the memory. Option (a) would load
  Athena's details into the user's context (O2). Options (b) and (d) add infrastructure. Option (e) carried
  commands that fold into others.
- **Reversal cost:** Low. Other front ends can wrap the `--json` interface.
- **Provenance:** Stated: a lazy one-line request, correctable in one line (A2, O2). Inferred: the
  interface.
- **Bundle:** Shaped by *Make capabilities legible*: familiar CLIs carry strong model priors, which
  matters because the user may itself be an agent.
- **Revised** (review 1, M5): fifteen commands became ten; `show`, `calibration`, `drop`, `abandon`, `land`,
  and `doctor` were folded into others or removed.

## D03 · Agents run as headless Claude Code processes, one per invocation, at a pinned version

- **Decision:** Every agent invocation is a separate `claude -p` process with `--output-format stream-json`.
  Claude Code is pinned at 2.1.299, and agents never spawn further agents.
- **Alternatives:**
  - (a) Call the Messages API directly and implement the tool loop in Athena.
  - (b) Embed the Claude Agent SDK, which runs under TypeScript or Python.
  - (c) Use a gateway's chat-completions route.
  - (d) Use `--bare` mode.
  - (e) Let one Claude Code process spawn sub-agents.
- **Tradeoff:** Each invocation pays Claude Code's startup time and about 600 tokens of host-injected
  context (E3).
  - (a) means rebuilding a mature agent loop.
  - (b) puts non-Rust code in Athena's runtime path.
  - (c) has no tools.
  - (d) failed authentication in the build environment.
  - (e) hides per-agent cost and context.
- **Reversal cost:** Medium, behind the `AgentDriver` trait.
- **Provenance:** Evidenced: headless output with usage, cost, and per-model usage (E2, E6, E16), and
  authentication needing only `HOME` and `PATH` (E7). Stated: buy before build, and Rust.
- **Bundle:** Shaped by *Hold the worker constant*: the model plus its host is a black box, pinned and
  recorded.
- **Revised** (review 1, M3): `json` output became `stream-json`, so usage is captured as it accrues (D40).

## D04 · Every agent gets a hermetic, explicitly composed context

- **Decision:** One function launches every agent with these flags: `--system-prompt-file <composed>`
  (replacing Claude Code's default system prompt), `--restricted`, `--strict-mcp-config`, an explicit
  `--tools`, `--disable-slash-commands`, and `--no-session-persistence`. It also sets the environment:
  - cleared, then rebuilt from an allow-list;
  - `CLAUDE_CODE_DISABLE_AUTO_MEMORY=1`;
  - git configuration and discovery fenced to the snapshot.
- **Alternatives:**
  - (a) Append to the default system prompt.
  - (b) `--setting-sources ""` instead of `--restricted`.
  - (c) Default flags, with instructions to ignore project files.
- **Tradeoff:**
  - Replacing the default system prompt saves about 2,300 tokens per invocation, measured with each role's
    own tools (E18). It also gives Athena ownership of, and measurements for, everything except the host's
    injected text. But it drops Claude Code's own behavioral guidance, whose effect on the producer's
    quality is unmeasured, and is listed for evaluation in §14 of the design.
  - Option (b) blocks a project `CLAUDE.md` but not auto-memory (E19).
  - Option (c) leaks both (E1, E19).
- **Reversal cost:** Low. The prompt mode is one flag.
- **Provenance:** Stated: Athena owns and composes every agent's context, and the root `CLAUDE.md` must
  never reach its agents. Evidenced: E1, E2, E7, E18, E19.
- **Bundle:** Departs from routing through the repository's `AGENTS.md`. Shaped by *Route context just in
  time*: a small fixed map, with depth retrieved on demand.
- **Revised** (review 1, m8 and n4):
  - The cost comparison now uses E18's 2,328 tokens, not E2's total, which included 25 tools.
  - `--setting-sources ""` was dropped in favor of `--restricted`, because E19 showed only the latter
    blocks auto-memory.
  - The auto-memory variable was added.

## D05 · Host-injected context is measured and contained, not owned

- **Decision:** Athena accepts that the host injects about 600 tokens of its own (E3), including the
  account's email address. Athena takes three measures:
  - it records the host's baseline per invocation;
  - it redacts email addresses from agent free text before recording it;
  - its gate refuses non-allow-listed email addresses in added lines.
- **Alternatives:**
  - (a) A direct-API driver.
  - (b) Ignore the injection.
- **Tradeoff:** v0 cannot remove text it does not control. Option (a) costs the agent loop. Option (b)
  risks personal data reaching public records.
- **Reversal cost:** Low.
- **Provenance:** Evidenced: E3. Stated: never commit personal data (Boundaries).
- **Revised** (review 1, m5): the personal-data gate on added lines was added.

## D06 · Records are immutable JSON files, one fact per file, in per-job directories sharded by month

- **Decision:**
  - Each record is a pretty-printed JSON file with a `schema` field, written once and never modified or
    deleted.
  - A job writes only under `records/jobs/<YYYY-MM>/<id>/`.
  - State is derived from which records exist.
  - New knowledge about an old fact is a new record: a re-score named after the intervention that caused
    it, a later outcome, or a resolution.
- **Alternatives:**
  - (a) SQLite.
  - (b) Append-only JSON Lines ledgers.
  - (c) A mutable `job.json`.
  - (d) git notes.
  - (e) A records branch.
  - (f) One flat jobs directory.
- **Tradeoff:** Many small files, and status computed rather than stored.
  - (a) is binary and conflicts.
  - (b) conflicts on concurrent appends.
  - (c) invites after-the-fact edits.
  - (d) is invisible by default.
  - (e) separates records from the work they explain.
  - (f) rewrites an ever-growing tree object on every commit.
- **Reversal cost:** Medium, since a migration tool could fold the files into another store. Low for
  readers.
- **Provenance:** Stated: machine-readable records in the repository (A5); diff-friendly, merge-friendly,
  and safe under parallel work (bootstrap brief). Inferred: immutability as the mechanism.
- **Bundle:** Shaped by *Make the repository teach the agent*: one owner per concept, and parse at the
  boundary.
- **Revised** (review 1, m6, m13): month shards were added, and re-scores are named after their
  intervention.

## D07 · Forecasts are committed before dispatch, and the closing commit points back to them

- **Decision:**
  - Readings, with their forecasts, are committed no later than dispatch: in a proposal commit if the
    command exits first, otherwise in the prediction commit.
  - The closing commit carries `Athena-Prediction: <commit>`.
  - CI checks that the named commit is an ancestor and added the job's accepted reading, which the
    append-only gate then protects.
- **Alternatives:**
  - (a) Commit predictions only at closing.
  - (b) git notes, or a side ref.
  - (c) File timestamps.
- **Tradeoff:** Extra commits per job. Option (a) loses the ordering proof. Option (b) is not fetched by
  default, and a side ref can be force-moved without a trace (review 1, Q1). Option (c) is easily forged.
- **Reversal cost:** Low.
- **Provenance:** Stated: predictions recorded before dispatch (A2; bootstrap brief, item 2). Inferred:
  commit order as tamper evidence, strong once the commit is shared.
- **Revised** (review 1, Q1 and M3): proposal commits and the `Athena-Prediction` trailer and check were
  added.

## D08 · Agents work in detached snapshots, each with its own throwaway repository

- **Decision:**
  - For each agent, the core writes the visible files of the source commit into a fresh directory outside
    the checkout, using a temporary index, `read-tree`, and `checkout-index`. The visible files exclude
    `records/` and `athena-exclude` paths, under the source commit's committed rules.
  - The reader gets a plain directory. The producer gets a repository with one commit, base. The verifier
    gets a repository with two commits, base and candidate.
  - The core turns the producer's edits into a candidate commit in the user's repository from the change
    list, with `--no-renames`, `hash-object -w`, a temporary index over the base's full tree, and
    `commit-tree`.
- **Alternatives:**
  - (a) Linked git worktrees with sparse checkout, which was revision 1's design.
  - (b) Full clones per job.
  - (c) Containers.
  - (d) `git archive` exports.
- **Tradeoff:** Each snapshot is a copy, and agents lose `git log` of the real history. That is the point.
  - (a) shares objects, refs, and configuration with the user's repository: `git show` reaches excluded
    content, `update-ref` moves branches, and `sparse-checkout set` rewrites shared configuration (review
    1, R1 and R2).
  - (b) copies history, including excluded files.
  - (c) imposes Docker.
  - (d) drops `export-ignore` paths and rewrites `export-subst` files.
- **Reversal cost:** Low, behind `athena-git`'s workspace function.
- **Provenance:** Stated: parallel work never corrupts other work (A5), and the root `CLAUDE.md` never
  reaches agents. Evidenced: E14 and E15 (isolation, candidate transfer, and a byte-identical
  configuration), and review 1's R1 and R2 (the worktree escapes).
- **Revised** (review 1, B1): linked worktrees were replaced by detached snapshots.

## D09 · Owner-private paths are declared with a git attribute, read from committed rules at the base commit

- **Decision:**
  - A path marked `athena-exclude` in a committed `.gitattributes` file is absent from every snapshot,
    outside the governed content, and unchangeable by jobs.
  - The rules are evaluated with `check-attr --source=<base>`, `core.attributesFile=/dev/null`, and
    `GIT_ATTR_NOSYSTEM=1`.
  - Athena refuses to run if `info/attributes` mentions an `athena-*` attribute.
  - No candidate may change any path's classification.
  - In this repository, the owner's tooling directory declares itself from inside its own zone, and the
    root `.gitattributes` marks `/CLAUDE.md`.
- **Alternatives:**
  - (a) Deny reads in the tool hook.
  - (b) List the paths in `athena.toml`.
  - (c) Rely on hermetic launch alone.
  - (d) Evaluate the attributes with git's defaults.
- **Tradeoff:** Owners learn one attribute (two, with D44).
  - (a) cannot stop Grep or Glob from surfacing contents.
  - (b) puts owner paths into Athena's own files.
  - (c) stops automatic loading but not an agent's own reads.
  - (d) lets files outside the repository, such as the per-user and system attribute files and
    `info/attributes`, change the fingerprint and the agents' view (review 1, R7; E14).
- **Reversal cost:** Low.
- **Provenance:** Stated: the root `CLAUDE.md` must never reach Athena's agents, and Athena knows nothing
  about the people and tools around it. Evidenced: E14; R7.
- **Revised** (review 1, B1, M1, m1, Q4):
  - Enforcement now rests on snapshots, not sparse checkout.
  - The rules come from committed files only, at the base commit.
  - Candidates cannot change classifications.

## D10 · Landing is fast-forward only, gated in process, and keyed on a content fingerprint under the base's rules

- **Decision:**
  - The core builds every commit with plumbing, signed with `-S` when the user's configuration asks for
    signing, and gates it with the hooks' own function.
  - It then advances the branch with `merge --ff-only`.
  - A landing requires all of the following:
    - the base commit P is an ancestor of the branch tip H;
    - every path's classification is the same under P's and H's rules;
    - the landed governed content has the fingerprint that was verified, computed under P's rules.
  - Interleavings of records or owner paths replay through `merge-tree`. Any other change makes the job
    `stale`.
- **Alternatives:**
  - (a) Porcelain commits in the user's checkout.
  - (b) A cherry-pick or merge, trusted as it comes.
  - (c) Pull requests.
  - (d) Automatic re-verification on the new base.
- **Tradeoff:** Plumbing skips hooks, so Athena gates itself (M2). Stale jobs must be asked again.
  - (a) mixes Athena's commits with the user's staged work.
  - (b) breaks the link between verification and the artifact.
  - (c) is unavailable here and adds a step.
  - (d) is left out until stale landings recur.
- **Reversal cost:** Medium.
- **Provenance:** Stated: nothing reaches main without passing verification, and parallel work never
  corrupts other work (A5). Evidenced: signing needs `-S`, and `merge-tree` preserves the fingerprint (E9,
  E15).
- **Bundle:** Shaped by *Prove the outcome* (release integrity): deliver exactly the artifact that was
  verified.
- **Revised** (review 1, B1, m1): the candidate is built from the snapshot's change list; fingerprints use
  the base's rules; the ancestry and classification checks were added.

## D11 · Records-only commits name their work in a trailer

- **Decision:** A commit that leaves the governed content unchanged needs an `Athena-Job:`,
  `Athena-Intervention:`, or `Athena-Record:` trailer naming something that exists at `HEAD`. A commit that
  touches only owner paths needs no trailer. Commits that change governed content fall under D39.
- **Alternatives:**
  - (a) Job ids in subjects.
  - (b) An index file mapping commits to jobs.
  - (c) git notes.
- **Tradeoff:** Hand commits need a trailer. Option (a) is hard to parse. Option (b) is a second source of
  truth. Option (c) is invisible by default.
- **Reversal cost:** Low.
- **Provenance:** Stated: every commit traces to the work that produced it (A5). Inferred: resolving
  trailers against `HEAD`, so records may arrive after the commits they explain.
- **Revised** (review 1, M2): for commits that change governed content, the trailer-only rule is
  superseded by D39's invariant.

## D12 · The verifier is independent by type, process, model, and snapshot

- **Decision:**
  - The verifier runs as its own process, on Opus 5.5, which is outside the producer's allowed set.
  - It works in its own snapshot repository, holding base and the exact candidate.
  - Its context is composed from `VerifierInputs`, which cannot carry the producer's report or commands.
  - The capability's checks run first, by code.
  - The final verdict is computed by code.
- **Alternatives:**
  - (a) The same model as the producer.
  - (b) A verifier that sees the producer's report.
  - (c) Self-review by the producer.
  - (d) Deterministic checks only.
- **Tradeoff:** An Opus verdict costs more, and every snapshot starts with a cold build.
  - (a) shares blind spots.
  - (b) breaks the brief.
  - (c) is the producer verifying its own work.
  - (d) cannot judge fitness to the request.
- **Reversal cost:** Low for the choice of model. High for the independence property, which is the brief's
  own.
- **Provenance:** Stated: verifiers never see the producer's reasoning, nothing verifies its own work, and
  the highest tier verifies high-stakes conclusions (A7; bootstrap brief, item 4). Inferred: model-level
  separation. Review 1 (Q2) concurred.
- **Bundle:** Follows the bundle: its whole-job closure includes adversarial review in a separate context.
- **Revised** (review 1, B1, m2): the verifier works in a snapshot, and its exercise is made mechanical (D43).
  Later (PR #59 false claim): the prompt says the snapshot lacks records/, owner files and history, so runs there are snapshot results only, never real-repository results; a test pins the wording.

## D13 · One verification round, with severities and a verdict computed by code

- **Decision:**
  - Findings are `blocker`, `major`, `minor`, or `nit`.
  - A job passes only if the agent says pass, every criterion is met, no finding is a blocker or major, and
    every check passed.
  - v0 runs exactly one round. A fail closes the job, and the user can ask again.
- **Alternatives:**
  - (a) A bounded fix-and-reverify loop.
  - (b) Unbounded iteration.
- **Tradeoff:** Some fixable jobs are rejected. Option (b) has no stopping rule.
- **Reversal cost:** Low.
- **Provenance:** Stated: a stopping rule for every loop, and findings carry severity (A7).
- **Bundle:** Shaped by *Keep review convergent*.

## D14 · Brier for events, a summed Brier over an unchosen set for deliverables, log-scale WIS for quantities

- **Decision:**
  - Events are scored with the Brier score.
  - Deliverables are scored with the *sum* of Brier terms over the union of the listed paths and the paths
    that changed. Unlisted paths count as p = 0.
  - Cost and time are 10th, 50th, and 90th percentiles, scored with WIS on natural-log values. Values are
    floored first, at $0.001 and 1 s, and out-of-order quantiles are rejected.
  - Components are stored raw and separately. Skill against the reference is computed only for aggregates
    of 10 or more jobs.
  - The models forecast is checked, not scored.
- **Alternatives:**
  - (a) The log score.
  - (b) CRPS over full distributions.
  - (c) Point predictions with absolute error.
  - (d) Interval coverage alone.
  - (e) One blended number.
  - (f) A mean Brier score over the listed deliverables, which was revision 1's design.
  - (g) Skill per job.
- **Tradeoff:**
  - (a) is harsh with small samples.
  - (b) needs whole distributions.
  - (c) is not a proper score for distributions.
  - (d) can be gamed with wide intervals.
  - (e) hides tradeoffs.
  - (f) can be gamed by padding: nine padded paths turn a complete miss of 0.81 into 0.08 (review 1, M4).
  - (g) is unstable when the reference's score is near zero.
- **Reversal cost:** Low. Raw forecasts and outcomes are stored, so history can be re-scored.
- **Provenance:** Stated: a proper scoring rule under which vague predictions do not score well (A2;
  bootstrap brief, item 6). Inferred: the rules, after Gneiting and Raftery (2007) and Bracher et al.
  (2021).
- **Bundle:** Shaped by *Measure effectiveness*: keep the dimensions separate.
- **Revised** (review 1, M4):
  - The deliverable score became a sum over an unchosen set.
  - `only_listed_paths` was dropped.
  - Floors and quantile ordering were added.
  - Skill moved to aggregates only.
  - Models are checked, not scored.

## D15 · Two forecasters: the reader, and a reference forecast computed by code

- **Decision:** The reader and the reference forecast every event and quantity, except deliverables, which
  only the reader forecasts. The reader sees the reference first, and departs from it only with a stated
  reason.
- **Alternatives:**
  - (a) The reader alone.
  - (b) The reference alone.
  - (c) Add Jev as a third forecaster, which was revision 1's design.
- **Tradeoff:** With (a), vagueness would be invisible. With (b), there is no judgment. Option (c) is moot:
  Jev's forecasts can be computed retroactively (D31).
- **Reversal cost:** Low.
- **Provenance:** Stated: calibration is tracked (A2). Inferred: the reference as the yardstick for skill.
- **Revised** (review 1, M5): three forecasters became two.

## D16 · Every quantity carries its provenance, and bounds when it is not measured

- **Decision:** Every number for tokens, time, or money is a `Quantity`:
  `{value, unit, provenance, basis, lower?, upper?}`. Provenance is one of `measured`, `reported`,
  `estimated`, or `pending`. Killed invocations record lower-bound tokens, and cost bounded by the cap.
- **Alternatives:**
  - (a) Bare numbers.
  - (b) An estimated flag on some fields only.
- **Tradeoff:** Records are wordier, but an unlabeled number cannot be written.
- **Reversal cost:** Low.
- **Provenance:** Stated: numbers are measured or labeled as estimates (Standards, A6). Evidenced: cost is
  reported at list price, and partial usage is a lower bound (E16).
- **Revised** (review 1, M3): the bounds were added.

## D17 · Secret scanning uses gitleaks, pinned and verified, and always run with Athena's own configuration

- **Decision:**
  - gitleaks 8.30.1 is installed by setup, checked against its SHA-256.
  - One gate function runs it in the `pre-commit` hook, in Athena's own commit path, and over the full
    history in CI.
  - It always gets four settings:
    - a generated `--config` that extends gitleaks' default rules with `athena.toml`'s `[secrets]`
      allow-list, taken from the parent commit, or from `HEAD` for the history scan;
    - an empty `--gitleaks-ignore-path`;
    - `--ignore-gitleaks-allow`;
    - `--max-decode-depth=5`.
  - The gate fails closed when gitleaks is missing.
  - Tests generate fake tokens at runtime.
- **Alternatives:**
  - (a) TruffleHog (AGPL-3.0, focused on verifying live credentials).
  - (b) ripsecrets (Rust, a smaller rule set, no history mode).
  - (c) detect-secrets (Python).
  - (d) The hosting service's own secret scanning.
  - (e) A regex scanner written in Rust.
  - (f) gitleaks with its defaults, which honor a `.gitleaks.toml`, a `.gitleaksignore`, and inline markers
    found in the scanned content.
- **Tradeoff:**
  - gitleaks is a Go binary used through interop; Athena's policy stays in Rust.
  - (d) cannot be configured from here and acts only after a push.
  - (e) fails buy before build.
  - (f) lets a commit carry its own exemption (E17; review 1, R5).
- **Reversal cost:** Low.
- **Provenance:** Stated: every commit gated, and CI scans the full history (bootstrap brief, item 8; A5).
  Evidenced: E11, E17.
- **Revised** (review 1, M1, n3): the scanned content can no longer relax the scan, and the allow-list
  moved into `athena.toml`, so there is no `.gitleaks.toml`.

## D18 · Git hooks are symlinks to the `athena` binary, which dispatches on its own name

- **Decision:** Setup links `pre-commit` and `commit-msg` in the common git directory to the adopted
  `athena` binary. It never overwrites a hook it did not create, and leaves other hooks alone.
- **Alternatives:**
  - (a) Committed shell shims with `core.hooksPath`.
  - (b) The `pre-commit` framework (Python).
  - (c) Hook scripts generated at setup.
- **Tradeoff:** Symlinks do not work on Windows, which v0 does not support. In return, there is no shell in
  the hooks.
- **Reversal cost:** Low.
- **Provenance:** Stated: all code is Rust. Evidenced: E13 (git invokes a symlinked hook with `argv[0]` set
  to the hook's path, also from linked worktrees).
- **Revised** (review 1, n2): the evidence is now experiment E13.

## D19 · Athena drives git through its CLI, version 2.40 or later

- **Decision:** `athena-git` wraps the `git` command with typed inputs and outputs, and setup checks for git
  2.40 or later, which `check-attr --source` and `merge-tree --merge-base` need.
- **Alternatives:**
  - (a) `git2`, the libgit2 bindings.
  - (b) `gix`, gitoxide in pure Rust.
- **Tradeoff:** Spawning a process per operation is slower, and its output must be parsed. In return,
  attributes, signing, plumbing, and configuration behave exactly as they do for the user.
- **Reversal cost:** Medium.
- **Provenance:** Evidenced: E9, E14, E15. Inferred: the comparison.
- **Revised** (review 1, m1): the minimum version was corrected from 2.38 to 2.40.

## D20 · Crates per concern, with the dependency direction checked against the documentation

- **Decision:** Ten crates ([§6 of the design](design/athena-v0.md#6-modules-and-dependency-direction)).
  Cargo forbids cycles between them. A test compares `cargo metadata` with the table in
  `docs/architecture.md`, and also requires that the core never depends on a capability.
- **Alternatives:**
  - (a) One crate with modules.
  - (b) Fewer, larger crates.
- **Tradeoff:** More manifests. In return, acyclicity and the documented direction become mechanisms.
- **Reversal cost:** Low.
- **Provenance:** Stated: focused modules, a documented dependency direction, and no cycles (A4).

## D21 · Core and capabilities meet at one trait, configured from the base commit

- **Decision:** `athena-core` defines `Capability`: a catalog card, prompt sections, tool grants, checks,
  and admission. Each method receives a `JobConfig` parsed from the job's base commit. v0's capability is
  `change`.
- **Alternatives:**
  - (a) Capabilities as configuration only.
  - (b) Hard-coding the capability in the core.
- **Tradeoff:** A new kind of work needs Rust, but it can carry typed checks and policies.
- **Reversal cost:** Low.
- **Provenance:** Stated: core separate from capabilities from day one (A4).
- **Revised** (review 1, M1): configuration comes from the base commit, never from the candidate.

## D22 · Agent tool policy in four layers, with an allow-list hook written in Rust

- **Decision:** Four layers:
  - the detached snapshot;
  - an explicit `--tools` list;
  - `--restricted`, with permission rules and `--permission-prompts none`;
  - a `PreToolUse` hook (the `athena` binary itself) whose Bash policy is an allow-list.

  The hook splits commands into segments and denies what it cannot classify. It allows `cargo` with listed
  subcommands, `ls`, and git `status`, `diff`, `log`, and `show` only. It denies `-c`, `-C`, `--git-dir`,
  `--work-tree`, and `GIT_*` overrides, paths outside the snapshot, and, for the reader and verifier, every
  write.
- **Alternatives:**
  - (a) Permissions only.
  - (b) A hook only.
  - (c) A git denylist, which was revision 1's design.
  - (d) Claude Code's built-in confinement of Bash commands.
  - (e) Containers.
- **Tradeoff:** Four layers to keep consistent, and command parsing that fails closed.
  - (a) and (b) each leave one gap open.
  - (c) missed `sparse-checkout`, `update-ref`, and `-c` (review 1, R1).
  - (d) confines the agent's Bash, but needs bubblewrap on Linux, which is not installed in the build
    environment and which setup cannot install pinned and portably. It also would not cover the checks the
    core runs (R4).
  - (e) imposes Docker.

  Options (d) and (e) are the candidates for containing executed code, which is left out of v0 with its
  pull-in evidence named.
- **Reversal cost:** Low.
- **Provenance:** Evidenced: a hook deny overrides an allow rule, and `--restricted` confines file tools
  (E4, E5); the escapes (R1). Stated: rules have teeth, using Claude Code's mechanisms (A8).
- **Bundle:** Shaped by *Maximize autonomy inside explicit authority*.
- **Revised** (review 1, B1, m11): the denylist became an allow-list, snapshots were added as a layer, and
  Claude Code's Bash confinement was evaluated and deferred.
- **Revised** (user decision after review 2, N3 and N2):
  - The producer may also run `rm`, `mv`, and `chmod`, with every path argument confined to its snapshot.
    Without them, a reading could promise a deletion that no agent could perform.
  - Cargo's `--ignored` and `--include-ignored` are denied to every role, so agents cannot start the live
    tests.

## D23 · Setup is a minimal POSIX bootstrap, then Rust

- **Decision:**
  - `./setup.sh`, about 30 lines, installs rustup only if `cargo` is missing, from a pinned `rustup-init`
    with its SHA-256 checked, and then hands off to `cargo run -p xtask -- setup`.
  - The Rust half checks the prerequisites (git 2.40 or later, a C linker, `curl`) and prefetches crates.
    It installs gitleaks, builds and adopts `athena` (D45), and links the hooks. It also checks, or
    privately installs, the pinned Claude Code, and confirms credentials with `claude auth status`.
  - Downloads use `curl`; Rust verifies checksums and extracts the archives.
- **Alternatives:**
  - (a) Require rustup to be preinstalled.
  - (b) A shell script for all of setup.
  - (c) Nix or a container image.
  - (d) An HTTP client in Rust for downloads.
  - (e) A live model call to check credentials.
- **Tradeoff:** One shell file exists as a listed exception.
  - (a) fails "a clean machine with one command".
  - (b) puts setup logic outside Rust.
  - (c) imposes a heavy tool.
  - (d) re-solves the proxy and CA handling that `curl` already does.
  - (e) is a model call outside any job.
- **Reversal cost:** Low.
- **Provenance:** Stated: one command, idempotent, pinned, credentials from the environment and never
  stored, setup in Rust (A4, bootstrap brief). Evidenced: E10, E20.
- **Bundle:** Shaped by *Dependency ownership*: one source of truth per version.
- **Revised** (review 1, M3, m1, m9, m10): prerequisite checks, crate prefetching, `claude auth status`, and
  build provenance were added. The gateway key is no longer checked, since Jev is out.

## D24 · CI is one thin GitHub Actions workflow with two jobs

- **Decision:** `ci.yml` runs on every push and pull request, and weekly. Both of its jobs check out the
  full history and run `./setup.sh --ci`:
  - `checks` runs `cargo run -p xtask -- ci`, which covers fmt, clippy, and tests;
  - `history` runs `athena check --history`, which covers secrets over every commit and the history
    invariants.

  Actions are pinned by commit SHA, the workflow has read-only permissions, and nothing is deployed.
- **Alternatives:**
  - (a) Logic in YAML.
  - (b) The official gitleaks action.
  - (c) Two workflows, which was revision 1's design.
- **Tradeoff:** One YAML file, listed as an exception. Option (b) needs a license for organization accounts
  and hides logic. Option (c) adds a file for no gain.
- **Reversal cost:** Low.
- **Provenance:** Stated: CI scans the full history; YAML only where a platform requires it. Inferred:
  thin YAML.
- **Revised** (review 1, M5): two workflows became one.

## D25 · Fixed token budgets for the contract and for each role's whole always-loaded set

- **Decision:**
  - The contract has eight rules, measured at 294 tokens, and a budget of 350.
  - Each role's always-loaded set also has a fixed budget: reader 2,000, producer 1,100, and verifier
    1,300. The reader budget was 1,800 until D93, then 1,930 until the `behavior-evidence` default.
  - The live measurement, by the delta method, is the authority. CI uses ⌈bytes/3.0⌉ as a tripwire for
    prose.
  - Every asset is compiled in and hashed into each invocation record.
- **Alternatives:**
  - (a) Load prompts at runtime from the repository.
  - (b) Budget only the contract, which was revision 1's design.
  - (c) Larger budgets.
- **Tradeoff:** Small budgets force every addition to be paid for.
  - (a) would let a stray edit change every agent without a new version.
  - (b) lets rules escape into frames (review 1, m4).
  - (c) blunts the discipline.
- **Reversal cost:** Low.
- **Provenance:** Stated: a fixed budget from day one, every addition paid for, and the defaults model held
  to the same discipline (A13; bootstrap brief). Evidenced: E8.
- **Revised** (review 1, m4, n5, Q5): budgets for each role's whole set were added, and the estimator's
  domain was stated.

## D26 · The defaults model is a versioned TOML file, read from the base commit

- **Decision:**
  - `defaults.toml` held eleven defaults when this was written (twelve now, after `root-cause`), each with an id, a statement, scope, and its source in `BRIEF.md`.
  - The reader loads all of them, within its set budget, and names the defaults that apply. Only those reach
    the briefs.
  - The file is a governance file: changing it is a job that lists it as a deliverable.
- **Alternatives:**
  - (a) Put the defaults in the contract.
  - (b) Start empty and learn only from interventions.
  - (c) JSON.
- **Tradeoff:** The seed is the designer's reading of the spec, so every entry cites its source.
  - (a) spends always-loaded budget on every job.
  - (b) wastes the written spec.
  - (c) is harder for people to edit.
- **Reversal cost:** Low.
- **Provenance:** Stated: an explicit, versioned defaults model (A2). Inferred: the seed entries.
- **Revised** (review 1, M1, m4): the model is read from the base commit and counted inside the reader's
  budget.

## D27 · Interventions are captured by mechanism wherever Athena can see them

- **Decision:** Three cases:
  - A one-line correction of a reading, or an answer to the reader's question, is recorded automatically
    as an intervention (`corrected-output` or `answered-question`, source `observed`).
  - Hand changes to governed content must be declared with an intervention record in the same commit
    (D39).
  - Everything else is recorded with `athena intervene`.
- **Alternatives:**
  - (a) Only user-reported interventions.
  - (b) Treat reading corrections as part of the normal flow.
- **Tradeoff:** Counts include cheap corrections. Never suppressing an intervention matters more than a
  low count, and the user has confirmed that a correction is an intervention.
- **Reversal cost:** Low.
- **Provenance:** Stated: what counts as an intervention, and never suppress one (O3). The user answered
  review 1's Q3.
- **Revised** (review 1, M2, m7): answered questions and declared hand work were added.

## D28 · Spend is bounded per invocation and per job, with a kill switch that reaches orphans

- **Decision:**
  - Every invocation passes `--max-budget-usd` and runs under a deadline. Termination is SIGTERM to its
    process group, then SIGKILL after 5 seconds.
  - Children get the parent-death signal on Linux.
  - Every process group is recorded in a registry. `athena stop` terminates all recorded groups, and any
    command reaps groups whose owner has died.
  - The core refuses an invocation whose cap would exceed the job's remaining budget, and refuses a sixth
    reading.
- **Alternatives:**
  - (a) Caps in prompts.
  - (b) A ledger checked after the fact.
  - (c) Polling for the kill switch only inside the running process, which was revision 1's design.
- **Tradeoff:** Claude Code's budget check is approximate within a turn, so the deadline backs it up.
  Option (c) cannot reach an agent whose parent died (review 1, M3).
- **Reversal cost:** Low.
- **Provenance:** Stated: spend is bounded, with a cap and a kill switch, both recorded (Settings).
  Evidenced: E16 (a group SIGTERM ended a run within 5 s).
- **Revised** (review 1, M3): the parent-death signal, the registry, and a `stop` that reaches every group
  were added.

## D29 · No transcripts; agent free text is redacted; personal data is gated

- **Decision:**
  - From the agents' stream, Athena keeps only usage, tool names, Bash command lines, and structured
    outputs.
  - Free text is redacted before recording: email addresses outside the allow-list, and gitleaks findings.
  - The gate refuses non-allow-listed email addresses in added lines.
- **Alternatives:**
  - (a) Redacted full transcripts.
  - (b) Transcripts kept outside the repository.
- **Tradeoff:** Without full trajectories, diagnosis is harder; transcript capture is left out until a
  failure needs it. Option (a) has a large redaction surface and grows the repository quickly.
- **Reversal cost:** Low.
- **Provenance:** Stated: never commit transcripts unredacted, or personal data. Evidenced: E3.
- **Revised** (review 1, m2, m5): Bash command lines are kept as evidence, and the added-line gate was
  added.

## D30 · Ids are time-sortable with a random suffix

- **Decision:** `YYYYMMDD-HHMMSS-xxxx`: UTC time, plus four Crockford base32 characters. The id gives the
  month shard. `bootstrap` is reserved.
- **Alternatives:**
  - (a) ULIDs.
  - (b) Sequence numbers.
  - (c) UUIDs.
- **Tradeoff:** Ids are slightly longer than sequence numbers. Option (b) needs coordination. Options (a)
  and (c) are hard to read.
- **Reversal cost:** Low.
- **Provenance:** Inferred.

## D31 · v0's model routing; Jev is left out of v0

- **Decision:**
  - The reader is Sonnet 5.5.
  - The reader picks the producer from {Haiku 5.5, Sonnet 5.5}, defaulting to Sonnet.
  - The verifier is Opus 5.5, which never produces in v0.
  - Jev is **not** part of v0.
- **Alternatives:**
  - (a) Jev as a shadow forecaster on every reading, which was revision 1's design.
  - (b) Jev as the primary forecaster.
  - (c) Opus for everything.
- **Tradeoff:** Revision 1 argued that every job run without Jev is calibration data lost. Review 1 showed
  that argument fails on the design's own data model:
  - Jev's input is built only from fields the reading record stores;
  - Jev never sees outcomes;
  - so a later job can compute Jev's forecasts for every v0 job, labeled as retroactive.

  Against that, Jev would add an HTTPS client, a credential, a driver and its fake, refusal handling, and a
  forecaster column. Option (b) would trust an uncalibrated forecaster. Option (c) costs several times more
  with no evidence that it pays.
- **Reversal cost:** Low. The retroactive forecasts are the pull-in plan: at the first calibration review,
  or with the first typed decision in the flow.
- **Provenance:** Stated: the starting routing (startup notes), and the user's default to leave Jev out
  (bootstrap brief, and its update). Evidenced: E12 (Jev works) and the review's argument. Inferred: the
  pull-in plan.
- **Revised** (review 1, M5, Q6): reversed, from including Jev as a shadow forecaster to leaving it out.

## D32 · The producer's self-report stays with its run and is never fed forward

- **Decision:** The producer's report includes mistakes, learnings, and desires (MLD). It is stored redacted
  in `candidate.json`, never given to the verifier, and never injected into a later context.
- **Alternatives:**
  - (a) No self-report.
  - (b) Feed past self-reports into later briefs.
- **Tradeoff:** Low-trust telemetry at a small output cost. Option (b) turns unverified self-commentary into
  instructions.
- **Reversal cost:** Low.
- **Provenance:** Inferred.
- **Bundle:** Adopted from *MLD: telemetry for the harness builder*.

## D33 · Non-Rust files are inventoried, and the inventory is enforced

- **Decision:** A test fails on any tracked file that is code in another language, found by extension or a
  `#!` first line. Data and documents are allowed anywhere. A short named allow-list (`setup.sh` and the CI
  workflow), each with its reason, is described in `docs/non-rust-files.md`. Owner paths are outside Athena
  and exempt.
- **Alternatives:**
  - (a) List the files in prose only.
  - (b) Refuse any file kind not in a ledger (the first version; it failed a JSON test fixture, which is
    data and not code).
- **Tradeoff:** A new kind of code could use an extension the list lacks, but the shebang check and a short
  list cover the common cases; data needs no upkeep.
- **Reversal cost:** Low.
- **Provenance:** Stated: non-Rust files only where a platform requires them, each with its reason (A4).
- **Revised** (review 1, n3, M5): there is no `.gitleaks.toml` and no `schemas/` directory.
- **Revised** (2026-10-14, common sense over rigid rules): the check aims at the intent of A4 (all code is
  Rust) instead of listing every file kind.

## D34 · A boundary test keeps Athena free of references to who runs it and where

- **Decision:** A test scans Athena's own files for terms that would tie Athena to the people or machine
  around it. It covers code, prompts, configuration, docs, setup, and workflows. The terms are assembled
  from fragments, so the test itself contains none of them. The scan excludes the user's verbatim spec,
  records, the license, `.gitattributes` declarations, and owner paths.
- **Alternatives:**
  - (a) Review by hand.
  - (b) A plain grep in CI.
- **Tradeoff:** A term list is a tripwire, not proof.
- **Reversal cost:** Low.
- **Provenance:** Stated: nothing in Athena refers to the people or tools that run it, or to the particular
  machine it runs on, and a test enforces that (bootstrap brief).

## D35 · The state of the work is derived from records, never hand-maintained

- **Decision:** `athena status [<job>]` computes everything from the records at `HEAD` and the state
  directory.
- **Alternatives:**
  - (a) A `STATUS.md` updated by jobs.
  - (b) A state file in the state directory.
- **Tradeoff:** Reading the state needs the binary, or reading the JSON directly. In return, the view
  cannot drift from the records.
- **Reversal cost:** Low.
- **Provenance:** Stated: a fresh context gets the state from the repository alone (bootstrap brief, item
  10; A11).

## D36 · Buy before build: the crates Athena adopts, and what it builds

- **Decision:**
  - Adopted:
    - `clap`;
    - `serde`, `serde_json`, and `toml`;
    - `schemars`, to generate the role output schemas at run time;
    - `jiff`;
    - `sha2`;
    - `getrandom`;
    - `regex`;
    - `anyhow` and `thiserror`;
    - `tempfile`;
    - `flate2` and `tar`, for setup;
    - `libc`, for process groups, signals, and `PR_SET_PDEATHSIG`;
    - `shell-words`, to tokenize commands in the hook, confirmed at build time.
  - Built, each too small for a dependency: the Crockford base32 encoder, the token estimator, the scoring
    rules, and the hook's command classifier on top of the tokenizer.
- **Alternatives:**
  - `chrono` or `time` instead of `jiff`.
  - `reqwest` or `ureq`, which are no longer needed now that Jev is out.
  - `tiktoken-rs`, which counts with another vendor's tokenizer.
  - `proptest`; deterministic grids suffice.
- **Tradeoff:** Each dependency is supply-chain surface. All are widely used, and all are pinned in
  `Cargo.lock`.
- **Reversal cost:** Low per crate.
- **Provenance:** Stated: buy before build, recording each call. Inferred: the selections.
- **Bundle:** Shaped by *Dependency ownership*.
- **Revised** (review 1, M5, m11): the HTTP client was removed, schemars is limited to run-time role
  schemas, and the shell tokenizer was added.

## D37 · Rust 1.97.0, edition 2024, pinned in `rust-toolchain.toml`

- **Decision:** The toolchain is pinned with clippy and rustfmt, the workspace uses edition 2024, and every
  build uses `--locked`.
- **Alternatives:**
  - (a) An unpinned stable channel.
  - (b) An older minimum supported version.
- **Tradeoff:** Upgrading is a deliberate change.
- **Reversal cost:** Low.
- **Provenance:** Stated: version-pinned setup (A4).

---

## D38 · No commit is judged by rules it changes

- **Decision:**
  - A job's configuration comes from its base commit. That covers the checks, caps, models, verifier,
    allow-lists, `[secrets]` allow-list, defaults model, and attribute rules.
  - `job.json` records the hashes of `athena.toml` and `defaults.toml`, and `go` re-reads if they changed
    since the reading.
  - Commit gates judge each commit by its parent's rules; the history secret scan uses `HEAD`'s.
  - Admission refuses a candidate that would change any path's `athena-*` classification. It also refuses
    a candidate that changes a governance file (`athena.toml`, `defaults.toml`, any `.gitattributes`,
    `.github/workflows/*`, `setup.sh`, `rust-toolchain.toml`) unless the accepted reading lists that file as
    a deliverable and an acceptance criterion names it.
- **Alternatives:**
  - (a) Read configuration from the working tree.
  - (b) Read it from the candidate.
  - (c) Leave it unspecified, as revision 1 did.
- **Tradeoff:** A legitimate change to the rules governs only later work. A gitleaks false positive is
  handled by committing its allow-list entry first.
  - (a) lets uncommitted edits decide, unrecorded.
  - (b) lets the producer choose its own checks.
  - (c) leaves both open (review 1, M1).
- **Reversal cost:** Low.
- **Provenance:** Stated: enforcement by mechanism (A8); verification before anything lands (A5).
  Evidenced: E17 (gitleaks relaxed by content); R5.
- **Bundle:** Shaped by *Maximize autonomy inside explicit authority*: one decision point, and authority
  that the worker cannot rewrite.
- **Revised** (user decision after review 2, M1):
  - The governance files now include the check tools' configuration: any `.cargo/config.toml` or
    `.cargo/config`, `rustfmt.toml` or `.rustfmt.toml`, `clippy.toml` or `.clippy.toml`, and the `[lints]`
    and `[workspace.lints]` tables of every `Cargo.toml`.
  - These are judged from the base commit. In the verifier's snapshot the working tree holds the base's
    versions, and a manifest new in the candidate inherits the workspace lints. The checks and the
    verifier's own commands therefore run under the rules in force at dispatch.
  - A test check that ran zero tests fails.
  - Evidence: review 2's R13, where each of the three files switched a failing check to a pass.

## D39 · Governed content changes only through a verified landing, a declared intervention, or the closed bootstrap range

- **Decision:** For every commit X, compare its governed-content fingerprint with its first parent's, under
  the parent's rules. If they differ, X must be one of the following:
  - (a) a landing commit, whose `Athena-Verified-Content` and `verification.json` (a pass) both match;
  - (b) a declared intervention, which carries `Athena-Intervention: <id>` and adds that record in the same
    commit, with any category;
  - (c) a bootstrap commit inside the range closed by `records/jobs/bootstrap/outcome.json`.

  A merge passes if its fingerprint equals one parent's; otherwise it needs (a) or (b). The rule is checked
  in the `commit-msg` hook, in the in-process gate, and over the history in CI. `athena intervene
  --with-staged` makes declaring hand work one command.
- **Alternatives:**
  - (a) Revision 1's trailer rule, which any existing job id satisfied.
  - (b) Branch protection, unavailable here.
  - (c) Restrict declared interventions to `did-work-themselves` and `fixed-environment`, as the review
    proposed.
- **Tradeoff:** Hand work by the user now takes one extra command. Without branch protection, CI detects a
  violating push but cannot prevent it. Option (c) would leave a hand fix of Athena's output
  (`corrected-output`) unable to declare itself, though it is the most valuable lesson to log.
- **Reversal cost:** Medium. History written under the rule stays valid.
- **Provenance:** Stated: nothing reaches main without passing verification, and every commit traces to
  its work (A5); doing work yourself is an intervention, and every intervention is logged (O3); every commit
  on main traces to accepted work (How I'll judge it). Evidenced: today's history satisfies the rule (R9,
  and every commit after the first carries `Athena-Job: bootstrap`).
- **Revised** (user decision after review 2, M2):
  - Writing `records/jobs/bootstrap/outcome.json`, which names the last bootstrap commit and carries the
    bootstrap's measured usage, is the final step of acceptance. It is written when the user asks, after
    their acceptance check.
  - Until then, `athena status` flags the open range.

## D40 · Usage is captured as it accrues, records are committed before their process exits, and costs reconcile

- **Decision:**
  - The driver reads stream-json and keeps per-message usage, de-duplicated by message id. It persists the
    running sums, so a killed invocation records lower-bound tokens and cost bounded by its cap.
  - Every command that creates records commits them before it exits: proposal, prediction, closing
    (including blocked jobs), and re-score commits.
  - `athena close` commits what an interrupted job left behind.
  - No model call happens outside a job.
  - `athena check` reconciles per-model costs with totals, requested-model tokens with usage, and job totals
    with invocation sums.
- **Alternatives:**
  - (a) Read usage only from the final result, which was revision 1's design.
  - (b) Keep uncommitted records in the state directory.
  - (c) Record calls outside jobs as a maintenance job.
- **Tradeoff:** More commits, and a stream parser to maintain. Option (a) loses the expensive, killed
  invocations. Option (b) loses records with a fresh environment. Option (c) is unnecessary once setup
  checks credentials without a model call (E20).
- **Reversal cost:** Low.
- **Provenance:** Stated: every model invocation recorded (bootstrap brief, item 5); the token records are
  complete and reconcile (How I'll judge it). Evidenced: E16, E20.

## D41 · v0 is cut to what its ten capabilities need

- **Decision:** Ten commands, two forecasters, and one workflow. The following are left out, each listed in
  §14 of the design with the evidence that would pull it back:
  - Jev;
  - the calibration view;
  - committed JSON Schemas and their freshness test;
  - the decision-log completeness test.
- **Alternatives:** Revision 1's larger surface: fifteen commands, three forecasters, two workflows, and
  committed schemas.
- **Tradeoff:** A few conveniences wait for evidence. The spine (three roles, prediction commits,
  fingerprinted landing, three-place gates, hermetic launch, append-only records, the reference forecaster,
  and the crate split) is unchanged.
- **Reversal cost:** Low per item.
- **Provenance:** Stated: keep v0 small; its size is a design choice (bootstrap brief). Inferred: review 1's
  analysis (M5), weighed and accepted by the method owner.

## D42 · Classes of work are a closed list in configuration

- **Decision:** `athena.toml` lists the classes: `code`, `tests`, `docs`, `prompts`, `config`, `build`,
  `design`, and `other`. The reader and `athena intervene` must choose from the list, and adding a class is
  a job.
- **Alternatives:** Free text, as in revision 1.
- **Tradeoff:** A new kind of work lands in `other` until a job adds its class. In return, synonyms cannot
  fragment the per-class metrics that immutable records would keep forever.
- **Reversal cost:** Low going forward. Already-recorded classes never change.
- **Provenance:** Stated: calibration and intervention trends per class of work (A2, O3, A13). Inferred
  from review 1 (m3).

## D43 · Behavior criteria must cite commands the verifier actually ran

- **Decision:**
  - The reader marks each acceptance criterion `content` or `behavior`.
  - The verifier may build and run the candidate in its snapshot.
  - Each `behavior` criterion's evidence lists exact commands. The core checks them against the Bash
    commands it saw the verifier run, and a criterion citing an unrun command counts as unmet.
- **Alternatives:**
  - (a) Trust the verifier's account.
  - (b) Rely on the capability's checks alone.
- **Tradeoff:** Exact matching may fail a verifier that ran an equivalent command; that rate is visible in
  the findings. Option (b) runs tests the producer may have written, which is not independent evidence.
- **Reversal cost:** Low.
- **Provenance:** Stated: user-facing behavior is verified by exercising it (A7). Evidenced: tool calls,
  with their commands, arrive in the stream (E16). Inferred from review 1 (m2). Amended by D63 and D115.

## D44 · Owner-maintained paths: the `athena-readonly` attribute

- **Decision:** Paths marked `athena-readonly` in committed `.gitattributes` are visible in snapshots, so
  agents read them. They are outside the governed content, and no job may change them. Edits by the owner
  need no intervention record. In this repository, `BRIEF.md` and `LICENSE` are marked this way.
- **Alternatives:**
  - (a) Treat the user's spec as governed content, so that the owner's edits must be declared as
    interventions.
  - (b) Mark it `athena-exclude`, which hides it from the reader.
- **Tradeoff:** One more attribute for owners to learn.
  - (a) would count requirement changes as interventions and let a job edit the spec, which `BRIEF.md` says
    only its owner changes.
  - (b) would hide the standing spec that Athena is meant to read.
- **Reversal cost:** Low.
- **Provenance:** Stated: "requirement changes come only from" the owner (`BRIEF.md` header), and Athena
  may read the brief as its user's standing spec. Inferred: the attribute, while answering review 1's M2.

## D45 · The adopted binary names its source commit, and dirty builds are not adopted by default

- **Decision:** Setup builds the binary with its source commit and a dirty flag embedded. It refuses to
  adopt a build from a dirty tree unless `--allow-dirty` is given. Every invocation and job record carries
  the version, the commit, and the flag.
- **Alternatives:** (a) Adopt whatever the checkout holds, as revision 1 did.
- **Tradeoff:** Adopting a local experiment takes one flag. In return, every agent's context can be
  reconstructed from the records and the source tree they name.
- **Reversal cost:** Low.
- **Provenance:** Stated: versions are adopted deliberately (A3). Inferred from review 1 (m9).

## D46 · Each job builds in its own directories

- **Decision:** The capability's environment points `CARGO_TARGET_DIR` at directories inside the job's own
  state directory, one per side: `jobs/<id>/target/produce` and `jobs/<id>/target/verify`.
  - Nothing is shared across jobs.
  - The directories are removed when the job closes.
  - Setup prefetches dependency sources with `cargo fetch --locked`.
- **Alternatives:**
  - (a) Persistent caches per side, shared across jobs, which was revision 2's design.
  - (b) One cache for everything.
  - (c) A content-addressed compiler cache such as sccache.
- **Tradeoff:** Every job compiles its workspace and dependencies cold, so jobs take longer.
  - (a) and (b) let one job's checks run another job's binaries, because cargo judges freshness by
    modification times. Review 2's R14 showed a job's `cargo test` recompiling nothing and running the
    other job's tests.
  - (c) keys outputs by content and would be safe and fast, but it is a new dependency. It is left out until
    cold builds are shown to dominate job time or cost. (Superseded by D79: the sccache exclusion no longer
    holds; per-job target directories stay.)
- **Reversal cost:** Low.
- **Provenance:** User decision after review 2 (N1): correctness over speed. Evidenced: review 2's R14.

## D47 · Nested runs use the fake driver and a scratch repository

- **Decision:** The core sets `ATHENA_NESTED=<outer job id>` in every agent environment and every check
  environment. When an `athena` process sees the marker, three things change:
  - it uses the fake agent driver, and the real Claude Code driver refuses to start;
  - it clones the repository it was started in into a scratch directory, and works there with a scratch
    state directory, never committing into the original;
  - the live tests refuse to run.

  Separately, the hook denies cargo's `--ignored` and `--include-ignored` to every agent.
- **Alternatives:**
  - (a) Record the path as a residual: narrow "every invocation is recorded" to Athena's own invocations,
    and have the reader mark criteria about model-calling commands `content`.
  - (b) Strip credentials from the agent environment.
  - (c) Forbid running `athena` inside a job.
- **Tradeoff:** A nested run exercises the candidate's real command-line behavior, but with fake agents, so
  it cannot show how real agents would behave under the change. That remains the job of live tests run by
  a person, and of later jobs.
  - (a) leaves money unrecorded and behavior criteria unpassable.
  - (b) cannot work, because authentication lives in a file under `HOME`, and the agents need `HOME`.
  - (c) makes changes to Athena's own commands unverifiable by exercise.
- **Reversal cost:** Low.
- **Provenance:** User decision after review 2 (N2): no model call may happen outside a job's records and
  budget. Evidenced: review 2's R15, a nested `claude` inside a snapshot authenticates. Stated: every model
  invocation is recorded (bootstrap brief, item 5).

---

## Entries added while building v0

The entries below record what building v0 taught. Each supersedes or amends an accepted entry, which is
left as it was. Their provenance is "build", with the evidence that prompted them.

## D48 · Secret scans read commits through the git directory; staged changes are scanned as a commit

- **Decision:** Amends D17. gitleaks scans only commits, through the repository's git directory, from an
  empty working directory, and with git's location variables removed from its environment. The
  `pre-commit` hook builds a temporary commit object from the index (never on any branch) and scans
  `HEAD..<that commit>`. Redaction runs `gitleaks stdin` from the same empty directory. Admission also scans
  the candidate commit, so a secret fails a job before verification.
- **Alternatives:**
  - (a) gitleaks' own `--pre-commit --staged` mode on the work tree, as first designed.
  - (b) Refuse to run when a `.gitleaksignore` exists in the work tree.
- **Tradeoff:** A temporary commit object per hook run; it is never referenced and is collected with other
  loose objects. (a) lets a `.gitleaksignore` in the work tree exempt a finding whatever
  `--gitleaks-ignore-path` names, so a commit could still carry its own exemption. (b) is fragile: the file
  only needs to exist when the scan runs.
- **Reversal cost:** Low.
- **Provenance:** Found while building. Evidenced: E21, found by `content_cannot_relax_the_scan`.

## D49 · Nested runs copy the working tree, can keep a named scratch, and skip the checks

- **Decision:** Amends D47.
  - Under the marker, Athena copies the working tree it was started in (tracked and untracked files, not
    ignored ones) into a fresh scratch repository, rather than cloning it, so a producer can exercise its own
    uncommitted edits.
  - `ATHENA_SCRATCH_DIR`, when set, names a scratch directory that persists across nested commands, so a
    nested `ask` and a later nested `go` see the same repository. Without it, every command gets a fresh
    copy.
  - A nested `go` records its checks as not run: the outer job runs its own checks on the same tree, and
    running them again inside would recurse.
- **Alternatives:** (a) `git clone`, as first designed, which sees only committed content, so a producer
  exercising Athena would test the base rather than its change. (b) Run the checks in nested runs too.
- **Tradeoff:** A nested `go` shows the command-line flow, not the checks; those stay the outer job's.
  (b) would run the whole test suite inside a check inside a verifier, without bound.
- **Reversal cost:** Low.
- **Provenance:** Found while building. Inferred from the producer's case, which D47 did not consider.

## D50 · Reserved domains may appear in committed content; history uses the tip's allow-lists

- **Decision:** Amends D29. `[personal_data] email_allow` entries now have three forms: a local part
  (`noreply@`), a domain (`@example.com`), and a domain suffix (`.invalid`). The reserved top-level domains
  of RFC 2606 (`.invalid`, `.test`, `.example`) are allowed, since no person can own an address there. The
  full-history check takes both sensitive-content allow-lists, `[secrets]` and `[personal_data]`, from the
  tip, as D17 already did for secrets; commit-time checks still use the parent's.
- **Alternatives:** (a) Rewrite the address in the code and accept a history that fails its own check.
  (b) Exempt the commit.
- **Tradeoff:** Allow-listing at the tip can excuse an old commit retroactively. That is the point for false
  positives, and the change is itself a reviewed governance commit.
- **Reversal cost:** Low.
- **Provenance:** Found while building. Evidenced: the first history check flagged the snapshot identity
  `snapshot@noreply.invalid` committed earlier in the bootstrap.

## D51 · Every reading is committed before Athena waits for the user

- **Decision:** Refines D40. `ask` and `correct` commit the request, the reading, its corrections and
  interventions, and the reader's invocation before showing the prompt. Pressing Enter then makes the
  prediction commit. The proposal commit is therefore the commit that introduced the accepted reading, and
  `Athena-Prediction` names it. Every closing commit of a dispatched job carries `Athena-Prediction`, not
  only landings.
- **Alternatives:** Commit the proposal only when the command exits with the job still proposed, as first
  designed.
- **Tradeoff:** One more commit per interactive job. The alternative loses the reader's invocation record
  if the user interrupts the prompt with Ctrl-C, and the brief requires every model invocation recorded.
- **Reversal cost:** Low.
- **Provenance:** Found while building. Inferred; stated requirement: every model invocation is recorded (brief, item 5).

## D52 · A blocked job closed later records `outcome-abandoned.json`; budget overruns refuse dispatch

- **Decision:** Refines D06 and D28.
  - An outcome that follows `blocked` is named after its state: `outcome-landed.json` when the retried
    landing succeeds, `outcome-abandoned.json` when the job is closed instead. Records stay append-only.
  - When the producer's and verifier's caps together exceed what is left of the job's budget, `go` refuses
    to dispatch and leaves the job proposed, rather than recording a failure; nothing was spent.
  - A landing that the in-process gate refuses closes the job as `failed`, with all its records.
- **Alternatives:** (a) Write the abandonment into `outcome-landed.json`, whose name would then mislead.
  (b) Record a failed outcome for a dispatch that never happened.
- **Tradeoff:** One more file name in the layout.
- **Reversal cost:** Low.
- **Provenance:** Found while building. Inferred.

## D53 · Agents get the machine's network settings, when set

- **Decision:** Amends D04's environment allow-list. `env_pass_if_set` includes the standard proxy and
  certificate variables (`HTTPS_PROXY`, `HTTP_PROXY`, `NO_PROXY` and their lowercase forms,
  `NODE_EXTRA_CA_CERTS`, `SSL_CERT_FILE`, `SSL_CERT_DIR`, `CARGO_HTTP_CAINFO`) and Claude Code's endpoint
  variable, `ANTHROPIC_BASE_URL`. Each passes only when set, and none carries context.
- **Alternatives:** Leave them out, which breaks agents on any network that requires a proxy.
- **Tradeoff:** More names on the list. They configure the network, not the agent.
- **Reversal cost:** Low.
- **Provenance:** Found while building. Inferred.

## D54 · Machine paths are replaced with placeholders before anything is recorded

- **Decision:** Amends D29. Besides secrets and private addresses, redaction replaces the job's state
  directory with `<job>`, the repository's state directory with `<state>`, and the home directory with `~`,
  in agent free text, commands run, denials, and check output.
- **Alternatives:** Record paths as they are, since they are not secrets.
- **Tradeoff:** A recorded path no longer says exactly where a file was on the machine; the placeholder
  says which directory it was under, which is what a reader needs.
- **Reversal cost:** Low.
- **Provenance:** Found while building. Evidenced: the first acceptance jobs recorded clippy's output with
  absolute paths under the home directory, which on a user's machine names the user.

---

## Entries added in the fix round after acceptance verification 1

The entries below answer the first independent acceptance verification,
[`design/reviews/athena-v0-acceptance-1.md`](design/reviews/athena-v0-acceptance-1.md). The user required
its two major findings and four of its minor ones fixed before v0 is accepted, a decision on the escape it
found, and every deferred finding visible in `athena status`. Each entry's provenance names its finding.

## D55 · A landing commit carries its whole job

- **Decision:** Amends D39's case (a). A commit that changes governed content is a landing only when it
  carries `Athena-Job`, `Athena-Prediction`, and an `Athena-Verified-Content` equal to its fingerprint, and
  the job's records show a job that was read, dispatched, and independently verified:
  - the job's `job.json` is on the parent commit, and the prediction commit is an ancestor that added the
    accepted reading;
  - the commit adds the job's `candidate.json`, `verification.json`, and a landed `outcome.json`, or, after
    `blocked`, its `outcome-landed.json`;
  - the candidate and the verification both hold the commit's fingerprint, and the final verdict is pass;
  - the verifier invocation that the verification names is recorded, succeeded, used the job's verifier
    model, and reconciles, and so do the outcome's totals.

  The rule runs in the `commit-msg` hook, in process, and over the history.
- **Alternatives:** (a) Sign records with a key kept outside the repository, so only Athena can write
  them. (b) Keep the one-record rule and rely on review.
- **Tradeoff:** A forger who fabricates every record of a job across two commits, with usage that
  reconciles, still passes. That is deliberate forgery of many records rather than a hand change dressed
  up with one file, and the forged job shows in `athena status` like any other. (a) would close that too,
  but a key on one machine cannot be checked in CI, and v0 has no key management.
- **Reversal cost:** Low.
- **Provenance:** Acceptance verification 1, M1: a hand change with a copied `verification.json` and two
  trailers passed both hooks and the history check (probe 2j). Evidenced by
  `a_hand_written_verification_does_not_make_a_landing`.

## D56 · Scores and outcomes follow from the job's own records

- **Decision:** Amends D06 and D14. The gate judges every record a commit adds to a job against the rest
  of the job:
  - a score must equal the score that the job's records in that commit imply, recomputed with the function
    Athena writes scores with (`athena_score::score_records`), under the rules the score names;
  - a re-score must name an intervention that the same commit adds for the same job;
  - a landed outcome comes only with a valid landing commit of its job (D55), and an outcome after
    `blocked` needs the job's blocked outcome on the parent commit.

  So that Athena and the gate always agree, Athena now computes a closing score from the records on the
  commit the closing commit is built on, once per attempt. An intervention recorded while a job runs
  therefore resolves its `user_intervenes` event, which the closing score used to miss.
- **Alternatives:** (a) Check only that a re-score's cause exists. (b) Make `athena status` ignore records
  it cannot explain.
- **Tradeoff:** Old scores must keep equaling their recomputation, so a change to the scorer needs a new
  rules version that the gate still recomputes, or the history check flags every earlier score. That is
  intended: a score is derived data, and a proper scoring rule is only as good as the record of its inputs.
  (a) leaves forged numbers in place. (b) hides a forgery instead of refusing it.
- **Reversal cost:** Medium.
- **Provenance:** Acceptance verification 1, M2: a hand-written re-score with perfect forecasts, and a
  hand-written `outcome-landed.json` for a rejected job, passed every gate and changed `athena status`
  (probes 3j and 3k).

## D57 · What agents and checks run stays inside the job

- **Decision:** Amends D04 and D47.
  - Agent and check environments set `ATHENA_STATE_DIR` inside the job's own directory, so an Athena that
    an agent or a check runs (always nested, D47) keeps its kill switch, locks, and scratch repositories
    there.
  - `xtask setup` refuses to run under the nested-run marker: it installs tools and adopts the binary that
    the git hooks run, for the whole machine.
  - After every agent run, the driver removes the folder Claude Code names after the snapshot, where it
    spills large tool results despite `--no-session-persistence`, and the run's empty session folder.
  - Setup takes the path of the binary it built from cargo's own messages, so `CARGO_TARGET_DIR` works,
    and a stale `./target` is never adopted.
- **Alternatives:** (a) Point agents' `HOME` or `CLAUDE_CONFIG_DIR` at a scratch directory, which loses
  Claude Code's login. (b) Deny `cargo run -p xtask` in the hook. (c) Redirect `ATHENA_HOME` too.
- **Tradeoff:** The cleanup depends on how Claude Code 2.1.296 names its folders, which the live tests
  re-check at each upgrade. (b) is a second layer that the refusal makes unnecessary. (c) would hide the
  pinned gitleaks from Athena's own tests, which need it, and once setup refuses, nothing nested writes to
  the install directory.
- **Reversal cost:** Low.
- **Provenance:** Acceptance verification 1, m4 and m5. The verification noted that fixing m5 alone would
  let an agent's `cargo run -p xtask -- setup` replace the user's adopted binary, so both are fixed
  together.

## D58 · Deferred work is a queued request

- **Decision:** `athena ask --later "<request>"` records the request and nothing else: no reading and no
  model call. The job is `queued`, which `athena status` lists as open work with the command that picks it
  up. `athena go` reads it first and then runs it like any proposal; `athena close` drops it. Every finding
  of acceptance verification 1 that the fix round defers is queued this way, so a fresh context finds it in
  `athena status`, from the records alone.
- **Alternatives:** (a) A new record type for deferred findings, with its own rule for closing them.
  (b) Read each deferred request now with `athena ask`, leaving it proposed. (c) The review document alone.
- **Tradeoff:** A queued job has no forecasts until it is read. That is right: a forecast made long before
  the work would score the wait, not the reader. (a) needs its own closing rule, while a queued request
  closes the way every job does. (b) spends a reading per finding, and scores readings that wait for weeks.
  (c) is what the user ruled out: capability 10 covers open work.
- **Reversal cost:** Low.
- **Provenance:** User decision for the fix round, point 3: every deferred finding must be visible to a
  fresh context through `athena status`, from Athena's own records, by the smallest mechanism that does it.

## D59 · The verifier checks documented instructions against the repository's own rules

- **Decision:** The change capability's verifier section gains one sentence: for docs, check every
  instruction against the repository's own checks and commit rules, since an instruction a reader would
  follow must work here. The escape that prompted it is recorded as an intervention (category `other`,
  class `docs`) with no job, since that job ran in a throwaway clone.
- **Alternatives:** (a) Change nothing in v0 and queue the improvement. (b) Ask the reader to keep the
  criteria that a correction does not address.
- **Tradeoff:** About 35 tokens of verifier context, within its budget, for the observed class of false
  pass (design §16.1). (b) treats the cause in the reading, but one escape is too little evidence to change
  how corrections are read.
- **Reversal cost:** Low.
- **Provenance:** Acceptance verification 1, m1: the verifier passed a CONTRIBUTING.md telling outside
  contributors to open pull requests of hand-made commits, which the commit gate and CI's history check
  refuse. The correction that made reading 2 had dropped the criterion covering Athena's workflow.

---

## Entries added after acceptance verification 2

## D60 · A history exemption names one earlier commit, in full; request outcomes carry totals

- **Decision:** Amends D39's exemption list and D06.
  - Every `[history] exempt` entry in `athena.toml` must be a full commit id (40 hexadecimal characters,
    or 64 in a SHA-256 repository); anything else makes the configuration fail to parse. The invariant
    matches entries exactly, never as prefixes.
  - A commit that adds an entry must already have the named commit in its history, so an exemption can
    only name the past, such as a commit that predates Athena.
  - The history check reports a tip whose configuration does not parse as a violation, and judges with
    the built-in configuration, instead of stopping; `athena check` and `athena status` open such a
    repository, while the commands that run agents still refuse it.
  - An outcome of a request job must record its totals; only the bootstrap's outcome has none.
- **Alternatives:** (a) Require only full-length ids, since a future commit's full id cannot be ground to
  match. (b) Drop exemptions, and with them the history before Athena.
- **Tradeoff:** (a) alone would leave an entry naming a commit that does not exist; requiring the past costs
  one ancestry query per added entry and states the rule directly. (b) would make every repository with
  earlier history fail its own check.
- **Reversal cost:** Low.
- **Provenance:** User decision after acceptance verification 2, N1: an entry `"0"`, added by a declared
  intervention, hid a later hand edit whose commit id began with 0 from `athena check --history` (11
  retries). The totals rule follows the same verification's note that an outcome with `"totals": null`
  skipped reconciliation. Evidenced by `a_short_history_exemption_does_not_hide_a_hand_change`.

## D61 · The history check reads the exempt list from the tip

- **Decision:** Amends D60. `athena check --history` takes `[history] exempt` from the tip's
  `athena.toml`, as it does `[secrets]` and `[personal_data]`. If the tip's configuration does not parse,
  the built-in list applies. Per-commit checks (pre-commit and similar) have no tip and keep judging a
  commit by its parent's configuration. D60's validation is unchanged: full ids only, and a new entry must
  name a commit already in history, so an entry still cannot cover a commit made after it.
- **Alternatives:** (a) Keep the parent's list. (b) Read the list from the commit that adds the entry.
- **Tradeoff:** (a) meant no entry ever took effect, since an entry is added after the commit it names, so
  an adopter could not excuse history from before Athena. (b) needs a second lookup per commit for the
  same result.
- **Reversal cost:** Low.
- **Provenance:** Acceptance review 3, probe 4: an entry added after the fact had no effect. Evidenced by
  `an_exemption_added_later_excuses_the_commit_it_names` and
  `an_exemption_does_not_cover_a_later_commit_or_one_not_in_history`.

## D62 · The producer brief says what the verifier can see

- **Decision:** Amends D43. `producer_brief` in `crates/athena-context/src/briefs.rs` gains a "What the
  verifier sees" section: the verifier sees only the candidate diff in a fresh snapshot; evidence must cite
  commands it can run itself, and the producer's own `git status` and `git diff` runs do not count; commit
  hashes made during verification do not exist in the real history, so none may be pinned or cited in code,
  docs, or design-revision text. D43's rule in `crates/athena-core/src/verify.rs` is unchanged.
- **Alternatives:** (a) Loosen D43 for evidence the producer reports. (b) Leave the guidance out and rely on
  the verifier's rejection.
- **Tradeoff:** (a) lets a verifier pass on evidence it never saw. (b) was the cause: the producer's brief
  never said what the verifier sees, so the design revision (job 20261012-073105-mj6d) failed twice, once
  citing `git status` and `git diff` runs the verifier never saw (D43), and once pinning BRIEF.md to a commit
  that exists only in the synthetic verification history. The section costs about 100 tokens of producer
  context.
- **Reversal cost:** Low.
- **Provenance:** User report on job 20261012-073105-mj6d. Enforced by
  `producer_briefs_say_what_the_verifier_can_see`.

## D63 · Cited commands match whole simple commands inside what the verifier ran

- **Decision:** Amends D43. `judge` in `crates/athena-core/src/verify.rs` splits each command the verifier
  ran, and each command it cites, into simple commands on `&&`, `||`, `;`, `|`, and newlines, never inside
  quotes, trims and collapses whitespace outside quotes, and drops a trailing `2>&1`. A cited command is seen when each of its simple
  commands equals a simple command the verifier ran. A different argument, filter, or package is still
  unseen, and a command never run still makes a behavior criterion unmet with the finding "cited but not
  seen running". Trailing filters such as `| tail -n 30` no longer hide the command before them.
- **Alternatives:** (a) Keep exact whole-string matching and tell verifiers to cite the full line (the
  prompt already says "exactly as you ran them"). (b) Match by prefix or substring. (c) Accept citations the
  verifier did not run.
- **Tradeoff:** (a) keeps failing verifiers that ran the command inside a chain or pipe and cited the piece.
  (b) would accept `cargo test` as evidence for `cargo test --all`, or text inside a quoted argument. (c)
  defeats D43. Splitting is a purpose-built splitter, not a shell parser: it can only make more citations
  seen when their pieces are whole commands that ran, so an unusual quoting form errs toward unseen.
- **Reversal cost:** Low: one function and its tests.
- **Provenance:** Jobs 20261012-075010-86ja and 20261012-073105-mj6d were rejected on D43 findings even
  though the producers' cited test commands (ending in `2>&1`, which the policy allows) were run. The job
  records are not available to this change, so the cause is inferred from the code: exact whole-string
  matching fails when the verifier ran the command chained or piped and cited a piece. D62 changed the
  producer brief and so could not address a matcher on the verifier side. Enforced by
  `cited_commands_match_whole_simple_commands_inside_what_ran` and
  `cited_commands_with_other_arguments_or_never_run_stay_unseen`.

## D64 · The study capability M1 design: eight decisions after review 1

- **Decision:** In [`docs/design/study-capability-m1.md`](design/study-capability-m1.md):
  1. Evidence rules (and the quote, pin, and card-completeness rules) are non-waivable; model rules are
     waivable only by a user-written reason that cites a user intervention, shown on the page.
  2. Containment of the run step is part of the capability, and no run starts without a boundary; the
     fallback is an explicit read-only downgrade.
  3. A per-run cap is enforced before the run (Athena's kill switch plus a provider-side spend limit on
     the credential); cost recorded afterwards is never the cap.
  4. The four judgment rules become structural checks (`contradicts` link, `quote` field, provenance-only
     `authors-say` field, typed `Quantity`); the rest are listed as verifier duties.
  5. The model gains model-decided guards, unhandled failures, retry changes, and no-answer rules; parallel
     regions and fan-out are named limits of M1.
  6. Every `BRIEF.md:298` stream is listed per run as native, added, or absent; absences are findings.
  7. The Pages design is a required part of M1 and is written and reviewed before the build job.
  8. "Typed records now, export to a checker later" is recorded as alternative A2-D.
- **Alternatives:** The other option in each of the review's eight questions: allow waivers of evidence
  rules with a reason; defer containment and study only trusted systems; accept cost recorded after the
  fact; relabel all judgment rules as verifier duties; extend the model for parallel regions and fan-out
  now; require every stream; write the Pages design after the build; leave A2 as it was.
- **Tradeoff:** Each choice is the more conservative option where `BRIEF.md` does not settle it, at the cost
  of more build work before a first study (containment, redaction, a spend limit) and a narrower first
  model. The design needs a re-check (review 2) before building.
- **Reversal cost:** Low now, because only the design changes. See the design's §7 for costs after a build.
- **Provenance:** Stated for decisions 2, 3, 6 and the evidence rules: `BRIEF.md:110-111`, `BRIEF.md:298-299`,
  `BRIEF.md:320-321`. Inferred, as the designer's choice of the conservative option, for 4, 5, 7 and 8. The
  user asked for all eight to be decided without being asked again.

## D65 · The study capability's first build is the validation core only

- **Decision:** The first build of the studying capability is the crate `athena-cap-study`: the typed
  `study.*/1` records, the `study.model/1` model, the eighteen validation rules of the design's §5.4 as pure
  functions, a `Capability` impl with prompts, and a git-lookup trait with an in-memory fixture. Containment,
  the run step, replay, the Pages explainer and publish step, and registration in the CLI wiring are deferred
  to later jobs. The review-2 changes (R2-m1 to R2-m3) are applied to the design in the same change. The
  `Capability` trait is unchanged; whether it fits a multi-step study job is left open until the run step is
  built. The records are not yet part of `AnyRecord` or the gate.
- **Alternatives:** (a) Build everything in the design in one job. (b) Build the crate with registration, so
  `athena ask` can start a study. (c) Fold the rules into `athena-cap-change`.
- **Tradeoff:** (a) is a large change that is hard to verify and mixes untrusted-code containment with pure
  rules. (b) would let a study start before containment exists, against D64 decision 2. (c) is rejected in
  the design's A1. The cost of this scope is that nothing runs yet: the rules are tested on fixtures, and
  their fit to real studies is unmeasured.
- **Reversal cost:** Low: a new crate with no dependents. Record shapes are the part that costs more to
  change once studies exist; they gain a new schema version then.
- **Provenance:** Inferred. The scope follows the design's order (§2, §8) and the request to build the
  capability again after an earlier attempt was not admitted; the earlier attempt's records are not
  available to this change, so why it failed is not known.

## D66 · Proposal: remedy for the history check failing on the multi-job squash ee4b0dd

- **Decision:** Proposed, awaiting the user's choice; nothing is implemented by this entry. `athena.toml`,
  workflows, code, and tests are unchanged. Recommendation: **(c) stop squash-merging pull requests that
  carry more than one job, and rewrite nothing**, with **(a) one `[history] exempt` entry for ee4b0dd** as
  the way to turn main's check green once the user accepts that this commit's content is excused.
  Implementation of either is a follow-up job.
  - *Cause (read from code, not from the failing output, which this change did not have).* `landing` in
    `crates/athena-gate/src/invariant.rs` (lines 253-259) collects the jobs whose closing records the commit
    adds (`closing_jobs`) and refuses when there is more than one: "a commit adds closing records for more
    than one job". Design §7.3 ("Merge, squash, and rebase merges", `docs/design/athena-v0.md`) describes a
    squash as one commit that adds the code and every record of *the* job, checked as one landing. A squash
    of PR #8 that carries several jobs' records is therefore refused. Even without that line, lines 340-350
    require each job's `candidate.json` fingerprint and `verification.json` verified fingerprint to equal the
    fingerprint of the whole landed tree; with several jobs, each verified only its own candidate, so at most
    one could match. The history check walks every commit, so the failure stays on main until the commit is
    excused or no longer judged.
  - *Mechanism of (a).* `check` returns no violations for a commit in the tip's `[history] exempt` list
    (`invariant.rs` lines 92-100). D60 requires a full 40-character id naming a commit already in history;
    D61 reads the list from the tip, so an entry added now excuses ee4b0dd. The full id is not in the
    snapshot this change was made from, so it must be read from `git log` on the real repository.
- **Alternatives:**
  - (a) Exempt ee4b0dd via `[history] exempt`. One line of configuration, no code. The commit's content then
    skips the whole invariant, including "nothing reaches main unverified", for every job in it. The jobs'
    own records remain in the tree and still get the per-record checks.
  - (b) Teach `landing` to accept a commit that lands several jobs when each job's records are complete.
    This needs a per-job content rule, because a combined tree cannot equal each job's fingerprint: for
    example, verify each job's candidate as a patch against the parent and require the union to equal the
    landed tree, plus an order rule between jobs. That is a new proof in the gate (design §7.3 and a new
    decision, new tests in `crates/athena-gate/src/landing_tests.rs`), and it weakens "one verified
    candidate is the landed content".
  - (c) Stop squashing multi-job PRs: land them by merge commit or rebase merge (§7.3 says both are checked
    per commit), or keep one job per PR. No history is rewritten, so ee4b0dd stays on main and still needs
    (a) to pass; (c) alone prevents a repeat.
  - (d) Rewrite main to split the squash. Rejected: out of scope, destructive, and breaks every clone.
- **Tradeoff:** (a) is the cheapest and fully reversible but is a hole for one commit whose verification
  cannot be checked by the gate; it applies to this one commit only (D60: a full id cannot cover a later
  commit). (b) fixes the class of failure but is the largest change, in the part of the gate that guards
  the main property, for a case the design chose not to support ("one commit... of the job"). (c) costs a
  merge-strategy habit and a repository setting, and is enforced by nothing unless the host restricts
  allowed merge methods. Choosing (c) with (a) leaves the invariant as strict as it is and fixes main now.
- **Reversal cost:** (a) low: delete the list entry. (b) high: a new gate rule that later history depends
  on. (c) low: a setting.
- **Provenance:** Inferred. The user reported that main's history check has failed since PR #8 was
  squash-merged as ee4b0dd with many job landings. The failing output and the full commit id were not
  available to this change, so the cause is read from `invariant.rs`, design §7.3, D60, and D61, and the
  existing squash tests in `crates/athena-gate/src/landing_tests.rs` (all single-job); no command was run
  to reproduce the failure.

## D67 · The user chose option (a) of D66: ee4b0dd is exempt from the history check

- **Decision:** Resolves D66. The user chose (a): the squash commit ee4b0dd1aa6fcd81289dc988d0f7bd38fd7a40ef
  (PR #8) is added to `[history] exempt` in `athena.toml`, the full 40-character id. Its content is excused
  from the governed-content invariant, and its jobs' own records still get the per-record checks. The entry
  is one line in `athena.toml`, with a comment that gives this reason. No code, tests, or workflows change.
  - Option (c), stop squash-merging multi-job pull requests, is **not yet adopted**. Nothing enforces it,
    and it is a repository setting, so it needs a separate decision and a follow-up.
  - Options (b) and (d) of D66 are not chosen and stay open.
- **Alternatives:** (b) Teach `landing` to accept a multi-job commit, a new gate rule. (c) Stop squashing
  multi-job pull requests. (d) Rewrite main to split the squash.
- **Tradeoff:** The exemption is the cheapest and fully reversible choice. Its cost is a hole in the
  invariant for one commit: "nothing reaches main unverified" is not checked for ee4b0dd. D60 limits the hole
  to that commit, since a full id cannot cover a later one, so any later multi-job squash needs its own entry
  or a different merge method.
- **Reversal:** Delete the `ee4b0dd1aa6fcd81289dc988d0f7bd38fd7a40ef` entry and its comment from
  `[history] exempt` in `athena.toml`. The history check then judges ee4b0dd again and fails on main until
  that is resolved by (b), (c), or (d). Reversal cost: low.
- **Provenance:** User decision on D66, given as "(a)". The full id is the one the user supplied. The cause
  is as D66 records it, read from code and not reproduced. Enforced by the existing history check and the
  `[history] exempt` validation of D60 and D61. D60 also requires the named commit to be in history already;
  the user's report places ee4b0dd on main, but this change did not check that against the real repository.

## D68 · An exemption also excuses the job records its commit adds

- **Decision:** A commit on `[history] exempt` is skipped by the job-records check as well as by the
  governed-content invariant. The records the exempt commit adds, such as a landed outcome and a score, are
  not flagged. One helper, `invariant::is_exempt`, decides this for both checks, using the tip's list in a
  history walk and the parent's list in a per-commit check. The exemption still covers only that one commit:
  records added by a later commit are judged as before.
- **Why:** D67 exempted the squash commit named there, but the history check kept reporting per-record
  violations for the jobs whose records arrived in it: "outcome says landed, but this commit is not a valid
  landing" and "score.json does not follow". Both come from the job-records check, which judges a landed
  outcome by the invariant's landing rule and a score by the job's records in the same tree. A commit the
  invariant excuses cannot satisfy either, so excusing the content but not its records left D67 ineffective.
  This also corrects D67's statement that the jobs' records "still get the per-record checks".
- **Alternatives:** Exempt only landed outcomes and keep the score check (the score would still be flagged,
  since it cannot follow from records the gate never validated). Add a separate exempt list for records
  (a second place to keep in step).
- **Tradeoff:** The hole D67 accepts for one commit grows to the records it adds: for that commit nobody
  checks that a landed outcome is a real landing or that a score follows from its records. The secrets and
  content checks, and the tip's validation and reconciliation of every record, still run.
- **Reversal:** Remove the early return in `jobs::check`; D67's entry then excuses content only. Cost: low.
- **Provenance:** Follows D66 and D67. Tests in `crates/athena-gate/src/history.rs` show hand-written landed
  outcome and score records pass in an exempt commit, are flagged in a non-exempt one, and are flagged in a
  commit after the exempt one.

## D69 · Accepted: a squash of a chain of verified jobs lands by a chain-aware landing rule

- **Status:** Accepted and implemented. The user asked for the gate rule ("now the gate rule for squash-chain
  landing") after the record and core half was built. `landing` in `crates/athena-gate/src/invariant.rs` now
  accepts a chain as described below; `landing_job` returns the set of jobs, `jobs::check` accepts every job
  of the chain, and the history walk records every one. Tests are named in `docs/enforcement.md` (M30). No
  `[history] exempt` entry, `athena.toml`, workflow, or record changed. The decision text below is the
  original proposal, kept as the reasons for the rule.
- **Decision:** (Written as a proposal; accepted as written.) **Option B** of
  `docs/design/squash-chain-landing.md`. Each job's `candidate.json` (new schema `athena.candidate/2`, loaded
  beside `/1`) gains `base_fingerprint` and `previous_job`; `landing` accepts one commit that adds the
  closing records of several jobs when they form one linear chain, in the recorded `previous_job` order,
  from the parent's fingerprint to the landed tree's fingerprint (each job's base fingerprint equals the
  previous job's candidate fingerprint), the last job's candidate and verified fingerprints equal the
  landed tree, and every job passes the other per-job checks it passes today, including that its reading
  precedes its own work. A chain of one is today's rule. Implementation (the fields, the gate change in
  `crates/athena-gate/src/invariant.rs`, tests in `landing_tests.rs`, and updates to design §7.3 and
  `docs/enforcement.md`) is a follow-up job. A chain is refused if a job changes a path classification
  rules file, or if the landing commit has more than one parent (assumed defaults after review 1, which the
  user may change). After review 2: the core derives `previous_job` as the latest landed job in the base
  commit's history (absent if none; also an assumption the user may change); one job left from a partly
  landed chain is judged by the single-job rule; a landed predecessor, including a `/1` one, is found by
  loading its records at the parent; for a merge commit the existing merge message is shown. D60-D68 stay in
  force.
- **Alternatives:**
  - (A) Per-job patch composition proof: needs the intermediate commits' blobs, which a squash discards.
  - (C) Restrict merge methods (D66 (c)): the restriction the request asks to remove, enforced only by a
    host setting.
  - (D) A `[history] exempt` entry per squash (D60, D67, D68): skips the whole invariant for the commit and
    needs a follow-up commit each time.
  - (E) Check only the last job: ignores whether the earlier jobs' records belong to this tree.
- **Tradeoff:** B keeps "nothing reaches main unverified" in the sense that the landed content equals the
  last job's verified fingerprint and each step names a passing verification; the last verifier did not
  review the whole tree. Over option E it catches accidental mismatches, not forgery. It keeps M23 (each
  job's reading precedes its own work) and needs no exemption. It costs a schema change in `candidate.json`,
  a more complex `landing`, and it proves intermediate states only by unsigned records agreeing, the same
  limit as §7.3's timestamp proof. Jobs landed before the fields exist cannot form a chain.
- **Reversal:** Before implementation: reject or edit this entry and the design. After implementation: remove
  the chain branch in `landing`, which restores the one-job-per-commit rule; `athena.candidate/2` and its
  fields can stay, since the gate keeps loading both versions. Cost: medium once chain squashes are on
  main, since history then depends on the rule (as D66 noted for (b)).
- **Provenance:** Requested by the user ("adopters choose their own merge method"). Claims about `landing`
  (the more-than-one-job refusal and the whole-tree fingerprint equality), `Candidate` fields, and §7.3 are
  read from `invariant.rs`, `crates/athena-data/src/records.rs`, and the design. The security argument and
  where the core writes the candidate are inferred; no command was run to reproduce a failure or to try the
  rule.

## D70 · The squash of PR #9, f2a8453, is exempt from the history check

- **Decision:** At the user's request, the squash commit f2a8453380196b95f2e2cc629ffa969af57e6c85 (PR #9) is
  added to `[history] exempt` in `athena.toml`, as a full 40-character id, with a comment that gives the reason.
  Most of PR #9's jobs predate `athena.candidate/2`, so the chain landing rule of D69 cannot link them: it
  needs the `base_fingerprint` and `previous_job` fields that only `/2` records carry. Following D60, D67,
  and D68, the commit's content skips the governed-content invariant and the job-records check. No code,
  test, or workflow changes.
- **Alternatives:**
  - Teach the gate to link jobs recorded before `athena.candidate/2`: a new gate rule, not chosen.
  - Restrict merge methods (D66 option c): enforced only by a host setting, and it would not excuse this
    commit, which is already on main.
  - Rewrite main (D66 option d): destructive; rejected there.
- **Tradeoff:** The cheapest and fully reversible choice. Its cost is a hole in the invariant for this one
  commit: "nothing reaches main unverified" is not checked for f2a8453. D60 limits the hole to that commit,
  since a full id cannot cover a later one.
- **Reversal:** Delete the `f2a8453380196b95f2e2cc629ffa969af57e6c85` entry and its comment from
  `[history] exempt` in `athena.toml`. The history check then judges f2a8453 again. Reversal cost: low.
- **Provenance:** User request. The full id is the one the user supplied; this change did not check that it
  names a commit in history, which D60 requires. The reason is the user's statement, not reproduced here.
  Enforced by the existing history check and the `[history] exempt` validation of D60 and D61.

## D71 · A score is recomputed from the interventions that existed when it was made

- **Decision:** `jobs::expected_score` counts only interventions whose `at` is not after the score's own
  `at`. In a squash, the job's score, its later interventions and their re-scores arrive in one tree. The
  closing score was made before those interventions, with `user_intervenes` unresolved (outcome false,
  provisional). Recomputing it from the whole tree counted them and resolved the event early, so a re-score
  that `athena intervene --job` wrote legitimately differed in that event's `outcome`, `provisional` and
  `brier` and was refused as not following from the records. A re-score is still the recomputed closing
  score passed through `athena_score::rescore`, so a forged one (for example with zeroed Brier values) is
  still refused.
- **Alternatives:** Exempt such commits from the history check (D66/D67): hides every other check too.
  Change how `athena intervene` writes scores: not needed, the written scores are correct.
- **Tradeoff:** A forged intervention record dated later than its score would be ignored for that score;
  the re-score's cause must still be an intervention the commit adds for the job, so this gives no way to
  pass a score that differs from the rules.
- **Reversal:** Remove the `at` filter in `expected_score`. Reversal cost: low.
- **Provenance:** Cause found by reading `expected_score`, `score_records` and `rescore`; reproduced by the
  new tests in `landing_tests.rs`, which fail without the filter on `events[2].brier.reader` (the
  `user_intervenes` event). The two job ids named in the request were not examined.

## D72 · Pull requests are landed natively; in a repository Athena does not own, its records stay outside it

- **Decision:** Proposed, design only: `docs/design/native-pr-landing.md`. Athena would push a job's work
  branch with a regular push on the user's explicit command, open the pull request through the user's
  authenticated host client, and observe the merge; it would not merge on its own. Two modes: in a repository
  the user owns, records travel in the pull request as now; in stealth mode the records stay in Athena's state
  directory and the pull request holds only the change. The prose-only rule "Athena does not push" would be
  replaced by "pushes only on command, only its own work branch, never non-fast-forward"; "published history
  is never rewritten" stays. No rule changes until the build exists.
- **Alternatives:** Keep landing local (fails the brief's native-PR addendum); call the host's web API with a
  token Athena holds (new secret class); push records on a side ref (visible in the third-party repository);
  keep records in a second repository (deferred).
- **Tradeoff:** Stealth gives up the repository-side audit in CI, so the proof of verification is local only.
- **Reversal:** Do not build it; nothing else depends on this document. Reversal cost: low.
- **Provenance:** `BRIEF.md` addenda of 2026-10-12 (native PRs, brownfield, stealth); D10, D69,
  `docs/enforcement.md` rows M6, M7, M23, M30. Read from those files; no command was run. This replaces an
  earlier draft of the same design that failed only the boundary scan (M19) on its wording.

## D73 · The producer brief lists the words the boundary scan rejects

- **Decision:** Amends D62's brief. `producer_brief` gains a "Words you must not write" section before the
  checks. It lists the scan's words and fragments, and says the scan is whole-word and case-insensitive and
  covers singular, plural and hyphenated forms. `athena-context` owns the brief's list
  (`briefs::boundary_words`, `briefs::boundary_fragments`), built from fragments so no tracked file contains
  the terms. The scanner in `xtask/tests/policy.rs` keeps its own list; `athena-context` is a dev-dependency
  of `xtask` only, so the documented graph (M21, which counts normal dependencies) is unchanged, and
  `the_producer_brief_lists_exactly_the_scanners_terms` fails if the two lists differ. The scan is unchanged.
- **Alternatives:** (a) Make the scanner read the brief's list: a larger change to a rule's mechanism.
  (b) Write the list in `prompts/producer.md`: the scan would reject that file. (c) Leave producers to learn
  from the failing check.
- **Tradeoff:** Two copies of the list, tied by a test. The section costs about 150 tokens of producer
  context, and it shows the producer the banned terms, which it must then avoid writing.
- **Reversal cost:** Low.
- **Provenance:** User report of repeated boundary-scan failures by producers, the latest in a design review.
  Enforced by `producer_briefs_list_the_boundary_words_before_the_checks` and the test named above. The
  token figure is an estimate.

## D74 · Only landed jobs form a squash's chain

- **Decision:** Amends D69. `closing_jobs` in the gate's landing check leaves out a job whose recorded
  outcome in the commit's tree is not landed (rejected, blocked and never landed, failed, and so on). A
  squash ships the records of a rejected try, but its work never reached the branch, so it is no link.
  Counting it made the landed retry, whose `previous_job` names the rejected try, look like a fork ("both
  follow"), and the retry's follow-up like an invalid landing. A chain head may now name a previous job
  that is not in the chain if that job's recorded outcome is not landed; the head's `base_fingerprint`
  must still equal the parent's content. A previous job that is absent, or has no outcome record, is still
  "not linked". A job with no outcome record at all stays in the set and is refused by its landing check.
  Landed jobs that really fork are still refused.
- **Alternatives:** Require rejected jobs to chain (they do not: they never landed); ignore every
  `previous_job` that is not in the commit (opens a hole for unlanded or invented work).
- **Tradeoff:** A squash made only of a rejected job no longer reports a per-job reason; it is a commit
  that lands no job, and fails as an ungoverned content change.
- **Reversal:** Drop the `not_landed` filter and the extra head case. Reversal cost: low.
- **Provenance:** Cause found by reading `closing_jobs` and `chain_problem`; reproduced by the new tests in
  `landing_tests.rs` (a rejected job, its landed retry and a follow-up). Detail in
  `docs/design/squash-chain-landing.md` §4.6.

## D75 · The core pins a study's repository ref to a commit, and mounts the tree read-only

- **Decision:** A study reads a system "at one pinned commit", so the core, not an agent, picks it. The
  `Capability` trait gains `pins_repo` (false by default; the study capability returns true). In `athena go`,
  after the budget check and before the prediction commit, a pinning capability's `repo_url` and `repo_ref`
  are read from its `[capabilities.<id>]` section of `athena.toml` at the base commit, and `Athena.pinner`
  (a `Pinner`) resolves them to a full 40-hex commit id and checks the tree out under the job's directory.
  A capability that pins but has no `repo_url` and `repo_ref`, a URL that carries credentials, a ref that
  does not resolve, or a pinner answer that is not 40-hex stops `go` with an error before anything is
  committed. The URL, ref and commit id go into the new optional `pin` field of the job record, which is
  committed with the prediction; other jobs have no `pin`. The real `GitPinner` shells out to `git`
  (`ls-remote`, a depth-1 fetch of the commit, `read-tree` and `checkout-index`), so no git library is
  added. Before each agent runs, the tree is copied to `pinned-source/` in the producer's and the verifier's
  working directories. Read-only is enforced by file permissions: every file and directory loses its write
  bits, so a process that honors them cannot edit, add or remove anything in the mount. The agents' own
  policy forbids writing there. It is not an operating-system mount, and a process with the owner's rights
  could still `chmod` it. The mount is listed in the snapshot repository's `info/exclude`, so it never
  appears in a candidate's change list. Removing a job's directories first restores write access
  (`pin::remove_tree`). The repository is named only in configuration; no Rust source names one.
- **Alternatives:** (a) Let the study producer run `git ls-remote` itself: the pin would be an agent's
  claim, not the core's, and the verifier could not rely on it. (b) A git library: a large dependency for
  two commands. (c) A bind or overlay mount: needs privileges and is not portable; permissions are enough
  for the policy-abiding agents this guards against. (d) Pin in the reader or in the prediction commit's
  text: the record field is typed and checked. (e) Pin for every capability: the change capability works on
  the user's own repository, which `base_commit` already pins.
- **Tradeoff:** Each study copies the tree twice (once per agent). The record format gains a field, which
  older readers of `athena.job/1` with `deny_unknown_fields` reject, though jobs without a pin serialize
  exactly as before. A pin failure (network, a missing ref) stops the job at `go`, leaving it proposed to
  retry.
- **Reversal cost:** Low to moderate. Remove the `pins_repo` call and `pin.rs`, the `Athena.pinner` field and
  the config keys. Job records already written keep their `pin` field, which would then need to stay
  accepted by the parser.
- **Provenance:** Inferred from the study capability's design (`docs/design/study-capability-m1.md`) and
  the code read in `run.rs`. Enforced by the dispatch tests in `run_pin_tests.rs` (one call, the commit in
  the job record, the read-only mount seen by both agents, no call without a configured repository), the
  change capability's test in `lifecycle.rs` (no call, no pin), and the real pinner's tests in `pin.rs`
  (local `file://` repositories, no network).

## D76 · The squash of PR #14, 5a73478, is exempt from the history check

- **Decision:** At the user's request, the squash commit 5a734782e76daac9b12bd8833c97a73927c8cf94 (PR #14) is
  added to `[history] exempt` in `athena.toml`, as a full 40-character id, with a comment that gives the
  reason: the commit changes `records/` but names no job. Following D60, D67, D68, and D70, the commit's
  content skips the governed-content invariant and the job-records check. No code, test, or workflow
  changes.
- **Alternatives:**
  - Add the job records that PR #14 is missing, so the commit names its work: those records were not
    available to this change, and writing them after the fact is outside this job.
  - Teach the gate to link records that name no job: a new gate rule, not chosen.
  - Rewrite main to drop or reshape the squash (D66 option d): destructive; rejected there.
- **Tradeoff:** The cheapest and fully reversible choice. Its cost is a hole in the invariant for this one
  commit: records that the history check cannot tie to a job are accepted for 5a73478 without that check.
  D60 limits the hole to that commit, since a full id cannot cover a later one.
- **Reversal:** Delete the `5a734782e76daac9b12bd8833c97a73927c8cf94` entry and its comment from
  `[history] exempt` in `athena.toml`. The history check then judges 5a73478 again. Reversal cost: low.
- **Provenance:** User request. The full id is the one the user supplied; this change did not check that it
  names a commit in history, which D60 requires. The producer's snapshot has no git history, so the check
  could not run here. The reason is the user's statement, not verified against the commit's content.
  Enforced by the existing history check and the `[history] exempt` validation of D60 and D61.

## D77 · Firstmate on main is the first configured study repository

- **Decision:** `[capabilities.study]` in `athena.toml` sets `repo_url` to
  `https://github.com/kunchenguid/firstmate.git` and `repo_ref` to `main`, so a study job can start (D75).
  The pin tests' `config()` helper in `run_pin_tests.rs` now drops any `repo_url` and `repo_ref` lines from
  the real `athena.toml` before it adds its own (or none), so duplicate TOML keys cannot occur. Running the
  study itself is a later job.
- **Alternatives:** Keep the keys commented out and pass them per job: a study would refuse to start until
  someone edits the file. Give the tests their own config text: they would stop checking the real file.
- **Tradeoff:** Every study job reads firstmate until the keys change. The helper matches lines by key
  prefix, so a future key beginning with `repo_url` or `repo_ref` would also be dropped.
- **Reversal cost:** Low. Comment the two keys out again; the helper still works.
- **Provenance:** User request, retrying a job whose pin tests failed on duplicate keys. Enforced by both
  tests in `run_pin_tests.rs`, run against the real `athena.toml`.

## D78 · The first study is kept as records, and a kept test validates it against the pinned tree

- **Decision:** `studies/firstmate-work-handling/` holds the M1 study of firstmate's work handling as typed
  records: `pin.json`, `claims.json`, `rationales.json`, `model.json`, `findings.json`, and
  `validation.json`. The pin is the full commit id the user gave; `pinned-source/` carries no git metadata,
  so the id was taken from the request and not re-derived. Tests in `rules.rs` read the records, answer the
  rules' git questions from the files of `pinned-source/` (a `MountedTree` that serves only that commit), and
  assert that every rule passes, that `validation.json` equals what the rules return, that a wrong SHA or a
  changed quote or line range is flagged, that no placeholder pin appears, that every claim text starts with
  `[mechanism]` or `[prose-only]`, and that a guard of `none` is never marked as evaluated by code. Where
  `pinned-source/` is absent (a plain checkout), the two tree-bound tests return early. The study read the
  tree only: no run, so its failure and retry edges carry a `could-not-run` finding, and a `model-limit`
  finding records that `guard_evaluated_by` has no value for "nobody", so `agent` stands in for a guard of
  `none`. `findings.json` is a sixth record file because the rules need findings and the study has no other
  place for them.
- **Alternatives:** Mark claims `observed` by running firstmate: no recorded boundary for a run was given.
  Add a "none" value to `EvaluatedBy`: a schema change outside this job. Read the tree through `git`: the
  mount has no history.
- **Tradeoff:** The tests need the mount to prove anything, and a plain checkout skips them. The enforcement
  tag lives in the claim text because `study.claim/1` has no field for it. The model is small: five states
  and eight transitions, chosen to cover dispatch, capacity, delivery, teardown and relaunch, not all of
  firstmate.
- **Reversal cost:** Low. Delete `studies/firstmate-work-handling/`, its tests, and the inventory row.
- **Provenance:** Read from the pinned tree; every citation is checked by the tests above, which fail on a
  wrong path, line range, SHA or quote.

## D79 · sccache is pinned by version and built by `cargo install --locked`; adoption in `athena.toml` follows

- **Decision:** This supersedes D46's exclusion of sccache (D46's per-job target directories are unchanged).
  - `[tools.sccache]` is an optional table of `athena.toml` holding only `version`. Absent, nothing changes.
  - When present, setup runs `cargo install --locked --version <v> --root <athena_home>/tools/sccache/<v>
    sccache`, skips it if `tools/sccache/<v>/bin/sccache` exists, and stops with a message if the install
    fails.
  - A capability's `env` values may use `{athena_home}`. `paths::sccache_binary` derives the binary path
    from the one pinned version, and a test checks that the install root and the binary share it.
  - `athena.toml` is not changed here: the installed gate cannot parse a field it does not know, so the
    configuration adopts the pin, `RUSTC_WRAPPER` and `SCCACHE_DIR` in a later job, after this build is
    adopted. (Done in D80.)
- **Alternatives:**
  - (a) Release tarballs with a SHA-256 per platform, as gitleaks has. Faster to install, but each digest
    must be fetched from upstream and checked in; no digest is guessed or placeholder-filled here.
  - (b) `cargo install --locked` (chosen). No digests; cargo's lockfile pins the dependencies.
  - (c) No cache, as D46 left it. Nothing to maintain, and every job compiles cold.
- **Tradeoff:** The first setup compiles sccache from source, which takes minutes (estimate, not measured
  here) and needs a working toolchain and network. The crate's published checksums are verified by cargo,
  but Athena pins no archive digest of its own. The speedup is not measured in this change, because nothing
  yet uses the wrapper.
- **Reversal cost:** Low. Remove the table, the setup step, and the placeholder.
- **Provenance:** User request after the first attempt at this change failed. Inferred: that the
  no-digest path avoids repeating that failure. Enforced by tests in `config.rs`, `paths.rs`, `env.rs`
  and `xtask/src/main.rs`.

## D80 · `athena.toml` adopts the pinned sccache for the change and study capabilities

- **Decision:** This completes the step D79 deferred.
  - `athena.toml` gains `[tools.sccache]` with `version = "0.10.0"` and no other field.
  - The change and study `env` tables each set `RUSTC_WRAPPER` to
    `{athena_home}/tools/sccache/0.10.0/bin/sccache`, `SCCACHE_DIR` to `{athena_home}/sccache`, and
    `CARGO_INCREMENTAL` to `0` (sccache does not cache incremental compilation).
  - `CARGO_TARGET_DIR` and `CARGO_TERM_COLOR` are unchanged, so D46's per-job target directories stand.
  - A test in `config.rs` checks that the wrapper path uses the pinned version in both capabilities.
- **Alternatives:** (a) Pin without setting the wrapper: nothing would use the cache. (b) Wire only the
  change capability: a study would compile cold. (c) Chosen: both.
- **Tradeoff:** The wrapper path is written out in two places beside the pin, so a version bump edits three
  lines; the test fails if they disagree. If the binary is not installed, builds fail until setup is run. The
  speedup is not measured here.
- **Reversal cost:** Low. Remove the pin and the three env keys from each capability.
- **Provenance:** User request, following D79. Enforced by the tests in `config.rs`.

## D81 · `setup --ci` skips the sccache install

- **Decision:** Setup step 4 prints a skip message and does not call the sccache install when `--ci` is set.
  - The choice is the pure function `skip_sccache(ci)` in `xtask/src/main.rs`, covered by a unit test.
  - Setup without `--ci` still installs the pinned sccache. `athena.toml`, the `[tools.sccache]` pin and the
    CI workflow are unchanged.
- **Alternatives:** (a) Cache the sccache build in CI: adds workflow changes and cache upkeep. (b) Drop the
  pin: the change and study capabilities would lose their cache. (c) Skip under `--ci` (chosen).
- **Tradeoff:** CI never exercises the sccache install path; only the unit tests do. CI sets no
  `RUSTC_WRAPPER`, so nothing in CI needs the binary.
- **Reversal cost:** Low. Remove the flag check in step 4.
- **Provenance:** User request: PR CI rose from about 4 to about 9 minutes (the user's figures) after D79
  and D80. Enforced by a test in `xtask/src/main.rs`.

## D82 · A retry carries the earlier reading, the user's corrections, and a discard notice

- **Decision:** The reader's "Earlier attempt" section also shows the retried job's final reading (summary,
  acceptance criteria, deliverables), the corrections and answers the user gave to its readings, and says that
  the attempt's changes were discarded and are not in the repository the reader sees.
  - `EarlierAttempt` gains the fields; `carry` in `reading.rs` fills them, redacted like the other carried text.
  - The carried request is still the original request when the retried job was itself a retry.
  - A job with no reading or no corrections renders without those headings.
- **Alternatives:** (a) Keep carrying only the request and findings: a retry then loses the scope the user
  agreed on. (b) Carry every reading: longer briefs, and earlier readings were superseded. (c) Final reading and
  all corrections (chosen).
- **Tradeoff:** The reader brief grows by one reading and the correction lines. Referenced jobs fill the same
  fields but are rendered as before.
- **Reversal cost:** Low. Remove the fields and the rendering block.
- **Provenance:** User request to retry a job whose retry lost its reading and corrections. Enforced by tests in
  `briefs.rs` and `reading.rs`.

## D83 · The roadmap puts acceleration first, with the firstmate study alongside

- **Decision:** `docs/design/roadmap.md` gains a first step, RM-0, for acceleration, and RM-6 (the firstmate
  study) is marked as running alongside it.
  - RM-0 holds the sccache hit rate, concurrent jobs (including collisions on `CHANGELOG.md` and
    `docs/decisions.md`), native pull-request landing, and timings fed back, each with a "done when" test.
  - The rows of the old RM-8 and AD-11 moved into RM-0; RM-8 no longer exists and other step numbers are kept.
- **Alternatives:** (a) Renumber all steps: breaks references. (b) Keep the old order: the brief's addendum of
  2026-10-13 (`BRIEF.md:494-496`) makes acceleration Athena's mandate. (c) New RM-0 (chosen).
- **Tradeoff:** The sccache "0 hits" figure is the user's report and is not measured in the repository. The
  roadmap stays a proposal and implements nothing.
- **Reversal cost:** Low. Docs only.
- **Provenance:** User request after the 2026-10-13 addendum. No test enforces it.

## D84 · The sccache wiring is removed from `athena.toml`; the cause of 0 hits was not reproduced

- **Decision:** This reverses D80. D79's optional `[tools.sccache]` support in code and setup stays.
  - `athena.toml` loses `[tools.sccache]` and, in both the change and study `env` tables, `RUSTC_WRAPPER`,
    `SCCACHE_DIR` and `CARGO_INCREMENTAL`. D46's per-job `CARGO_TARGET_DIR` and `CARGO_TERM_COLOR` stay.
  - Tests in `config.rs` pin the absence: no pin in `athena.toml`, none of the three keys in either `env`
    table, and the optional pin table still parses.
  - **Diagnosis status: not reproduced.** The producer for this job may run only cargo build, check, test,
    clippy, fmt, run, metadata, tree and doc, so it could not run `sccache --show-stats` before or after a
    build. No stats were collected, and the user's figures (0 hits, 644+ misses, test check about 165 to 190
    seconds) are reports, not measurements.
  - What the reading of the code supports, as hypotheses only: misses (not build failures) mean the wrapper
    ran, so the binary was installed. A per-job `CARGO_TARGET_DIR` and per-job snapshot paths put different
    absolute paths in the arguments of workspace crates, which can change their keys; the cause for registry
    crates was not identified.
- **Alternatives:** (a) Keep the wiring and measure later: every job pays for a wrapper process that, as
  reported, never hits. (b) Change D46's per-job target directories to share paths: out of scope and a larger
  design change. (c) Remove the wiring (chosen) until someone can run `sccache --show-stats` and see hits.
- **Tradeoff:** Builds are cold again, as before D80. Re-adding the cache needs a measured cause first.
- **Reversal cost:** Low. Restore the pin and the three env keys per capability, and update the tests.
- **Provenance:** User request RM-0 item 1, with the revert fallback allowed. Enforced by tests in
  `config.rs`.

## D85 · The native pull-request landing design answers review 2

- **Decision:** Amends D72; design text only, no rule changes. `docs/design/native-pr-landing.md` now says: a
  landed job is identified from records and a stored pull request number, never from the trailers of a host
  merge (review 2 F1, F6); one pull request per job, with a squash of several relying on M30 and its limits
  (F2); per-job pull requests are what it supplies for the parallel pool, and re-verification is only on the
  user's request (F3); a pre-report check that merged content equals the verified fingerprint, and stealth's
  lack of audit, are recorded (F4); stealth writes no model `Co-Authored-By` unless asked (F5); cited
  references were re-checked (F7); the four user questions of review 2 are in §9 with the assumption taken
  (F8).
- **Alternatives:** Design pull requests that hold several jobs (larger; left for a later design); re-verify
  stale jobs automatically (spends budget unasked); leave the open questions out (the review asked for them).
- **Tradeoff:** The smaller option was taken for each question the user has not answered, so the user may
  reverse any of them in §9. The roadmap order is not edited here.
- **Reversal cost:** Low. Docs only.
- **Provenance:** `docs/design/reviews/native-pr-landing-review-2.md`. The user's observations E1 and E2 are
  reported and were not reproduced. No command was run to reproduce any behavior.

## D86 · Native pull-request landing: review 3 answered, and slice 1 (owned-mode core) built

- **Decision:** Amends D72 and D85. The design now says: the merged-content check compares the governed-content
  fingerprint of the merged commit with the verified one, a refused merge is in the named state
  `merged-unverified`, and the user leaves it by re-verifying on the new tip as a new job (N1); the pull request
  number, host, repository and pushed head live in the state directory in both modes, and the records schema
  does not change (N2); the stealth body drops the job id and Athena vocabulary, the leak check covers the body,
  stealth pushes a neutral branch name, and the push guard compares against the name Athena chose (N3); a
  stealth squash of several jobs runs the per-job checks over the local store (N4). Slice 1 adds
  `crates/athena-core/src/pr.rs`: the link store, the push guard (own branch only, fast-forward only, no force
  option) and the merged-content check (found by number, never by trailers). Nothing calls it yet.
- **Alternatives:** Compare a diff instead of a fingerprint (needs a second definition; rejected); add a
  record for the number in owned mode (a path through the gate for a value known only after the push;
  rejected); build the command in the same job (too large; later slices).
- **Tradeoff:** Most merges from a moved base are refused until re-verified, so parallel jobs land in the
  host before they land in Athena's accounting. The link file sits in the job's state directory, which
  `clean_job` removes; the later command slice must keep it until the merge is observed.
- **Reversal cost:** Low. One new module with no callers; docs.
- **Provenance:** `docs/design/reviews/native-pr-landing-review-3.md`, findings N1-N4. Tests in `pr.rs`.

## D87 · Merge commits are the landing shape for pull requests; `land --pr` reruns after the merge

- **Superseded by D88** for the landing shape (merge commits only). The two rerun fixes below stand.
- **Decision:** Pull requests land as merge commits. The opt-in REST merge already requests `merge`
  (unchanged), and the design (`docs/design/native-pr-landing.md` §5.2a, `docs/design/athena-v0.md` §7.3) now
  says a user who merges by hand should pick a merge commit. The gate still accepts squash and rebase merges
  (D69, M30); nothing is exempted from the history check. Two fixes to the rerun of `athena land --pr` ride
  with it: the merged-content check fetches the merged commit from `origin` (object only, no ref moves,
  `Git::ensure_commit`) before fingerprinting it, and when the job's pull request link exists the host is asked
  about the merge before the landed commit is required on the local branch (`gh::confirm_existing_merge`).
- **Alternatives:** Keep squash and rely on the chain rule (rejected: it breaks ancestry, below); exempt the
  squash commit from the history check (rejected: weakens the check); move the work branch after a squash
  (rewrites history).
- **Tradeoff:** The history shows each job's commits and a merge commit per pull request, so it is longer than
  a squashed history. The recommendation cannot stop a user from squashing on the host.
- **Reversal cost:** Low. Docs, plus two small code paths.
- **Provenance:** Evidence reported by the user from landing PRs #39 and #40, not re-run here. Squash-merging
  PR #39 broke ancestry, and the next pull request conflicted. A simulated history of two merge-commit landings
  passed `athena check --history` with 0 violations. The new tests are in `crates/athena-core/src/pr.rs`,
  `crates/athena-core/src/gh.rs` and `crates/athena-git/src/lib.rs`.

## D88 · The merge method follows the repository; a squash is followed by a resync of the local branch

- **Decision:** Supersedes D87's "pull requests land as merge commits". Sri, the repository owner, chose to
  make Athena work on squash-only repositories rather than enable merge commits on this one, so that it works
  on any user's repository. This repository's host reports `allow_squash_merge` true, `allow_merge_commit`
  false and `allow_rebase_merge` false. Three changes (`docs/design/native-pr-landing.md` §5.2a):
  (1) the REST merge reads those three flags from `GET repos/{owner}/{repo}` and requests the first allowed
  method in the order merge, squash, rebase (so a repository that allows merge commits behaves as before), and
  fails with a clear error when none is allowed; a squash carries `commit_title` and `commit_message` built
  from the job's landed commit, with the trailers in the last paragraph and exactly one `Athena-Job`
  (`Git::squash_text`); (2) once the merge is seen and the merged content is verified, Athena rebuilds the
  local branch on the merged commit by replaying the commits after the job's landed commit, so later landed
  jobs, records and hand work are kept and the next `athena land --pr` opens a clean pull request
  (`Athena::resync_onto_merge`, `Git::replay`); (3) the docs no longer say pull requests always land as merge
  commits. D87's two rerun fixes (fetch the merged commit; ask the host before requiring the landed commit)
  stand.
- **Alternatives:** Enable merge commits on this repository (rejected by Sri: Athena would then work only on
  repositories that allow them); keep squash and rebuild the landed commit by hand after each job, as for PR
  #40 (the failure this removes); exempt the squash from the history check (weakens the check); rewrite the
  pushed work branch (Athena never forces a push beyond its own branch).
- **Tradeoff:** The resync rewrites the local branch's unpushed commits after the landed job: their ids change
  and their authors become the person running the command. A later commit that conflicts with the squash stops
  the resync with an error and leaves the branch as it was (the user rebuilds by hand, as before). The squash
  text is Athena's; whether the host appends its own text to a supplied message was not observed here, and the
  landing rule does not depend on trailers (M30).
- **Reversal cost:** Low. One host read, one message builder and one replay; docs.
- **Provenance:** Sri's choice, given in the request for this job; the flags are the host's report quoted in
  that request, not re-read here. The failure is PR #40, which needed a hand rebuild (reported, not re-run).
  Tests: `crates/athena-core/src/gh.rs` (method choice, squash-only request, none allowed),
  `crates/athena-core/src/land.rs` (resync on a real temporary repository),
  `crates/athena-git/src/lib.rs` (`replay`, `squash_text`, `reset_keep`) and
  `crates/athena-gate/src/landing_tests.rs` (history check passes on a squash built from that message).

## D89 · The deliverables list is the single statement of scope, and change readings always list CHANGELOG.md

- **Decision:** `ensure_changelog` (`crates/athena-core/src/reading.rs`) runs on every reading built from the
  reader's output. For a reading whose capability is `change`, it adds `CHANGELOG.md` (modify) to the
  deliverables and a `changelog` entry to `defaults_applied` citing BRIEF.md's "tagged releases and a
  changelog", unless each is already there. Study and declined readings are left alone. The verifier brief gains
  a scope section: the expected deliverables list is the one statement of scope, and a changed file outside it
  is the scope finding, judged against the list and not against how a criterion is worded. The rule reads no
  acceptance-criterion text.
- **Alternatives:** Tell the reader to list the changelog in `reader.md` (rejected: it put the reader prompt
  over its 1800-token budget, and a prompt line is not enforced); add a `changelog` entry to `defaults.toml`
  (rejected: the defaults model is the user's, not changed here); infer scope from the wording of criteria
  (rejected: heuristics differ between readings and cause both false findings and misses).
- **Tradeoff:** Every change reading lists `CHANGELOG.md`, including a change that has nothing to record; the
  `changelog` default shows "(not in the defaults model)" as its statement in briefs, since the entry is written
  by code.
- **Reversal cost:** Low. One function, one call and one brief section; tests.
- **Provenance:** stated: BRIEF.md line 337, "Standalone, with tagged releases and a changelog". The scope
  rule is the designer's reasoning (inferred). Tests: `crates/athena-core/src/reading.rs`
  (`ensure_changelog`) and `crates/athena-context/src/briefs.rs` (scope section).

## D90 · Repeats become proposed, versioned defaults: Jev matches in shadow, code decides, the user reviews

- **Decision:** Proposed, design only (`docs/design/defaults-loop.md`); nothing is built.
  - Jev only answers typed questions through `POST /v1/evaluate`: match probabilities of an intervention
    against each default, the assignment of a record to a cluster or failure class (or a pairwise yes/no),
    and the kind of prevention. A language model drafts the statement, `applies_to` and title. Code decides
    the thresholds, the number of distinct jobs that makes a candidate, id uniqueness, the version bump (one
    per accepted job) and validation through `DefaultsModel::parse`, and it writes the proposal record.
  - Introspection is a first-class step: every correction, intervention, rejection and failure triggers an
    introspection that Athena runs and records (what happened, failure class and earlier cases, cause beyond
    the instance, prevention, proposed next request). Athena code outside the agent snapshot reads past
    records and passes a filtered summary; a retry starts from the record; the defaults loop consumes it.
  - The case for the loop is unproved until `records/` is read; no build starts unless at least N distinct
    jobs show a repeat a default would cover.
  - A proposal has an id, a statement, `applies_to`, a version bump and `sources` citing records. It is
    review-only: Athena never edits `defaults.toml`. The user accepts by asking for a job that lists
    `defaults.toml` as a deliverable (D26).
  - Jev runs in shadow against a stronger model on a labeled set from past records, is scored against two
    references, and is promoted only on stated criteria.
  - This narrows D31: Jev may be added, in shadow, for this one use. D31 stands for everything else.
- **Alternatives:** keep noticing repeats by hand; rules without a model; a stronger model only; Jev or
  Athena applying changes itself; a separate Athena-owned defaults file; counting records instead of jobs.
  Each is weighed in the design, section 9.
- **Tradeoff:** A shadow period costs spend and a labeled set before any live use. In return, a wrong
  proposal cannot reach a brief, and D89's finding (the defaults model is the user's) is kept.
- **Reversal cost:** Low while only the design exists; docs.
- **Provenance:** stated: the request to close the defaults loop with Jev; `BRIEF.md` line 217 (shadow new
  decision types against a stronger model). The four repeats come from the job request and were not
  checked against `records/`, which was not readable when this was written (reported); D89 and D25 show
  two of them in the repository (read). The numbers in the promotion criteria are estimates. No independent
  review of the design is recorded yet.
- **Revised** (review 1, F1-F5 and the Medium and Low items; BRIEF.md addendum "Introspection on every
  correction"): Jev's role narrowed to typed questions, R2 relabelled a counter-example, the evaluate route and
  signals added, the reader budget restated, introspection added. The introspection cases come from the job
  request and are reported, not checked against records.
- **Note, added after review 1 of the pair (D90 and D91):** the "Alternatives" line above cites "the design,
  section 9". After the revision the alternatives are in `docs/design/defaults-loop.md` section 11. The line above
  is left as written; this note is the correction.

## D91 · Decisions are typed, grouped into sets by scope, and carry assumptions and failure signals

- **Decision:** Proposed, design only (`docs/design/decision-sets.md`); nothing is built. Every decision gets
  typed fields: kind (requirement, expectation, design, process), scope (classes of work, paths, phase:
  reading, producing, verifying, landing), status (active, proposed, superseded by a named decision), source and
  enforcement (code check, brief, prose only). Sets are computed from scope, and a job's active decisions are
  applied to each role's brief within its token budget, as defaults are now; defaults are the `expectation`
  kind. Each decision states its assumptions and observable signals (rejections, interventions, corrections,
  check failures, host errors). Code watches the signals in records; a signal that fires puts the decision under
  review, marked in briefs, and Athena never retires or edits a decision itself. Jev may answer two more typed
  questions (set membership, signal match), in shadow only; code matching works without it. This extends D90's
  narrowing of D31 and leaves D31 standing otherwise.
- **Alternatives:** a flat log with a status column; stored set files; all decisions in `defaults.toml`;
  automatic supersession; Jev for all membership; signals as free prose; assumptions without signals; rewriting
  D01-D90. Each is weighed in the design, section 7.
- **Tradeoff:** Each decision costs a short header and, for the ones that matter, assumptions and signals to
  write. In return a decision like D87 (which assumed merge commits were allowed and was refused with HTTP 405)
  is flagged on its first failure instead of staying applied.
- **Reversal cost:** Low while only the design exists; docs.
- **Provenance:** stated: `BRIEF.md` addendum "2026-10-13: Decision sets, and knowing when a decision is not
  working". The D87 refusal is reported in the job request and not re-run; D87 and D88 are read. Review 1
  (`docs/design/reviews/decision-sets-review-1.md`) gave accept with changes.
- **Revised** (review 1, section 6): the reader gets sets only through code-side narrowing with a cap, and a
  runtime per-job set-size check is a build item (refusal of an over-budget static set is a test, not a job-time
  check); a default's assumptions and signals are stored in a separate typed record keyed by the default's id; a
  host-error record with a status field is written by the client and landing is a watcher trigger; one evidence
  rule (one event puts a decision under review, three distinct jobs add a default); D87's example enforcement is
  `brief`; the class vocabulary is closed and landing is a phase; the under-review state is a hashed brief
  component; set membership is one boolean per decision, thresholded on the probability of the true option.
  Alternatives 9 and 10 were added to the design. No review of the revision is recorded yet.

## D92 · The Jev client rides the existing outbound wrapper, over the `curl` program, and runs only in shadow

- **Decision:** Build step 5 of `docs/design/defaults-loop.md` section 12. `crates/athena-core/src/jev.rs`
  holds a client for `POST https://ai-gateway.vercel.sh/v1/evaluate` (and no other endpoint) and a fake that
  returns the same typed response. The outbound wrapper in `gh.rs` gains a transport trait (`HttpPost`), its
  implementation over the installed `curl` program (`CurlHttp`), and the retry loop it already had in
  `GhClient::api`, now also callable on its own (`retry_transient`), with the same `Retry::STANDARD` bound and
  transient classification (500, 502, 503, 504, timeouts, resets). Auth errors and other 4xx answers are not
  retried. The chat endpoint's refusal ("a decision model, not a language model") is a build error and is not
  retried. The key is read only from `AI_GATEWAY_API_KEY`, passed to `curl` on its standard input rather than
  in its argument list, printed as `<key>`, and replaced in error text. Introspection asks Jev the failure-class
  choice and the is-repeat boolean in one call and stores both answers, the usage and the cost in an optional
  `jev` field of `athena.introspection/1`; the class, the status and every outcome come from the language model
  and code as before (`from_jev` stays false). Athena asks no Jev unless `Athena::jev` is set: tests set the
  fake, and the command line sets the real client only when `ATHENA_JEV_SHADOW=1`.
- **Alternatives:** an HTTP crate (`ureq` or `reqwest`) in the workspace; calling the chat endpoint; reading
  Jev's choice to set the recorded class; asking the two questions in two calls; making the shadow call a
  default of the command line.
- **Tradeoff:** The `curl` program is a prerequisite for the opt-in shadow call, and its stdout is parsed for a
  status line, which is less typed than a crate. In return the workspace gains no dependency (none could be
  fetched where this was built) and the guard that confines HTTP to the one wrapper keeps holding. The
  `answers` key of the reply was not in the probe notes and is an assumption until the live test has run.
- **Reversal cost:** Low: swap `CurlHttp` for a crate-backed `HttpPost`; the `jev` field is optional.
- **Provenance:** stated: the probe facts in the job request of 2026-10-14 (endpoint, body, answer shapes,
  usage, cost string, the chat refusal, the proxy). Not re-run: no network was available when this was built.

## D93 · A request's goal is carried to the verdict, and the reader budget rises from 1,800 to 1,930 tokens

- **Decision:** The reader prompt names the request's audience, requires one acceptance criterion written as an
  outcome that audience can check, forbids putting the request's own goal in out of scope, and says to read the
  output a request is about before planning a change to it. The producer prompt treats the criteria as a floor
  and serves the goal. The verifier prompt judges user-facing output as its audience would and rates a
  request-reading mismatch at least major. `judge()` enforces the rating: a non-empty
  `request_reading_mismatch` adds a major finding and a reason, so the verdict is not pass. `BudgetSet::Reader`
  rises from 1,800 to 1,930 (the reader figure in D25); the producer and verifier budgets are unchanged.
- **Measured:** The budgets test (`cargo test --locked -p athena-cli --test budgets -- --nocapture`) prints the
  reader set at 1,927 tokens with the new text (⌈bytes/3.0⌉), against 1,798 before, so the new rules cost 129
  tokens. The other sets fit: change producer 876 of 1,100, change verifier 1,148 of 1,300, study producer 1,092
  of 1,100, study verifier 1,297 of 1,300, contract 326 of 350.
- **Why removals cannot pay for it:** The reader set was 2 tokens under budget, and its remaining text is the
  schema-bound rules each output field needs, the defaults model and the capability catalog, which are not
  prose to cut. Removing 129 tokens would delete rules the reader needs to produce a valid reading. The producer
  and verifier sets were also full (study producer 1,099 of 1,100 before), so they paid for their additions by
  trimming wording instead.
- **Alternatives:** Keep 1,800 and drop reader rules (the goal is lost again); move the rules into the contract
  (moving rules between components escapes nothing, M18).
- **Tradeoff:** A larger reader prompt on every job, 129 tokens, in return for a request's goal being named,
  checkable and enforced at the verdict. The 3-token headroom is as thin as before.
- **Reversal cost:** Low: restore 1,800 and remove the rules.
- **Provenance:** measured: the budgets test above; read: `crates/athena-context/src/lib.rs`.

## D94 · A job may not mark its own requirement rows Covered, and a cited document is checked by the verifier

- **Case:** Job 20261014-174815-7bf8 landed a steward that never calls a model. Its request cited a `BRIEF.md`
  addendum, but the verifier judged only the reading's criteria and never compared the change with the
  addendum. The same job moved its own rows A9-1 and A10-1 of `docs/design/requirements-map.md` to Covered, and
  nobody checked that independently.
- **Decision:** Two rules. (1) *Code:* `judge()` takes the map text at the base and at the candidate. For each
  row that is Covered at the candidate and was not Covered at the base (moved from Partial or Not covered, or
  added already Covered) it adds an Athena-sourced major finding naming the row ID and a reason, so the final
  verdict is not pass. Rows that stay Covered or move away from Covered add nothing. `run.rs` reads both texts
  from the verifier's snapshot (`HEAD~1` and `HEAD`). The producer prompt states the rule. (2) *Prose only:*
  the verifier prompt says that when the request cites a document, the verifier reads it and compares the
  change with it, and that falling short is a `request_reading_mismatch` (already rated major by D93). Rows
  A9-1 and A10-1 are put back to Partial, each with its reason (the steward never calls a model; cost and
  yield tracking, reshaping and retiring are not built).
- **Alternatives:** (a) Only reset the two rows (fixes the instance, not the gap). (b) Reuse the CLI's
  `strategy::parse_map` (core cannot depend on the CLI) or move it into `athena-data` (a larger change for one
  small parser; the duplicate is about twenty lines and is tested). (c) Detect cited documents mechanically
  (the request is free text; no reliable rule tells a cited document from a mentioned one). (d) Hard-block the
  landing beyond the normal fail verdict (a major finding already stops it).
- **Tradeoff:** A row can no longer reach Covered inside the job that builds it, so a truly finished row stays
  Partial until a later change or the user marks it; in return nobody grades their own work. The map parser is
  duplicated, so a change to the row format must change both. The document comparison depends on the
  verifier reading the request, and nothing checks that it did. The prompts grew, and the producer and
  verifier sets were kept inside their budgets by trimming wording (change producer 881 of 1,100, change
  verifier 1,148 of 1,300, study producer 1,097 of 1,100, study verifier 1,298 of 1,300, measured with the
  budgets test).
- **Reversal cost:** Low: remove the check in `judge()` and the two prompt lines.
- **Provenance:** read: the request of this job and the map rows; measured: the budgets test.

## D95 · The producer must run the full `cargo test --locked`, and a report without it is sent back once

- **Replaced by D113:** the full-suite requirement and its send-back were removed; the text below is history.
- **Case:** The producer prompt said the producer "may" run the checks. A docs, TOML or data-only candidate could
  therefore reach verification with the full test suite never run, although policy and config tests read tracked
  non-Rust files: boundary words, unlisted file kinds, `defaults.toml` and the study `model.json`.
- **Decision:** (1) *Prose:* the producer frame requires the full `cargo test --locked` before finishing, for
  every change, with the reason, and says `not-run` is not an acceptable finish. (2) *Code:*
  `produce_and_verify` in `run.rs` inspects the producer's `checks_run`. Unless the entry with the command
  `cargo test --locked` has the result `pass` or `fail`, the producer is re-invoked once in the same working
  directory with a "Sent back" section appended to its brief. If the second report still lacks it, the job fails
  with a reason naming the command, before admission, checks and the verifier. A capability that pins a repository
  (the study) is exempt. The producer budget rises from 1,100 to 1,300 tokens, because the frame is shared and the
  study producer set was at 1,097 of 1,100; measured now: change producer 1,033, study producer 1,249.
- **Alternatives:** (a) Prose only (an unenforced request). (b) Make Athena's check runner always run tests (the
  verifier path already does; the gap is the producer finishing without feedback). (c) Fail at once with no
  send-back (wastes a producer run for a fixable omission). (d) More than one send-back (unbounded cost).
- **Tradeoff:** The gate trusts the producer's own report: it proves the producer claimed a result, not that it
  ran, and Athena's checks still run the suite afterwards. A producer that reports a different spelling of the
  command is sent back. The study set has a longer frame than it needs, and a higher budget for all producers.
- **Reversal cost:** Low: remove the gate, the prompt line and restore the budget.
- **Provenance:** read: `run.rs`, the producer frame; measured: the budgets test and the lifecycle tests.

## D96 · Agents get GitHub credentials, when set, so the steward's `gh` can read

- **Case:** The steward reported that `gh run list` exited 4 and asked for `gh auth login` or `GH_TOKEN`. Cause,
  read from `crates/athena-agent/src/env.rs` and `athena.toml`: an agent starts from an empty environment, only
  `HOME` and `PATH` always pass, and `env_pass_if_set` named no GitHub variable. `gh` therefore had no token
  unless a `gh` config happened to sit under `HOME`.
- **Decision:** Follows D04 and D53 in using the allow-list. `env_pass_if_set` includes `GH_TOKEN`, `GITHUB_TOKEN`, `GH_HOST` and
  `GH_ENTERPRISE_TOKEN`. Each passes only when set and non-empty; a test in `env.rs` pins this. The owner
  exports a read-only token before running Athena. Without one, the steward reports the `github` blind spot.
  `GH_CONFIG_DIR` is not passed. The `gh` read-only command policy in `policy.rs` is unchanged.
- **Alternatives:** (a) Rely on a `gh` config under `HOME`: it depends on the owner's machine, holds a login
  that may carry write scope, and was absent here. (b) No access, with the blind spot recorded: safe but leaves
  CI, pull requests and deploys unread.
- **Tradeoff:** The token reaches every agent role's environment, not only the steward's, although policy lets
  only the steward run `gh`. A read-only token limits the damage; a token with write scope should not be used.
- **Reversal cost:** Low: remove the four names.
- **Provenance:** read: `env.rs`, `athena.toml`, `roles-and-ladder.md`. Whether the owner's shell has a token set
  was not checked.

## D97 · After a merge, `land --pr` watches the Pages deploy and re-runs it once

- **Case:** Transient 5xx and timeout retries with a per-retry report line already live in the one `gh`
  wrapper (`GhClient::api`, `Retry::STANDARD`, three attempts). What was missing was the deploy after a merge:
  the `pages` workflow can time out or be cancelled, and nothing looked.
- **Decision:** When `athena land --pr` ends with the link `Landed`, `watch_pages` in `gh.rs` lists the
  `pages.yml` runs for the merged commit (`GET actions/workflows/pages.yml/runs?head_sha=`), through the same
  retrying client, so a 5xx on the listing is retried and reported like any other call. It waits for the
  newest run to complete: at most 60 looks ten seconds apart, about ten minutes, and three looks for a run
  that has not appeared. A `success` is left alone. A `timed_out` or `cancelled` run is re-run once
  (`POST actions/runs/<id>/rerun`) and waited for with the same bound; if that try fails too it is reported
  and not re-run. Any other conclusion is reported and not re-run. No run for the commit, or a run still
  going at the bound, is reported and is not an error. Every step is a line to the user naming the run and its
  conclusion. A failure of the watch itself is a warning line; the merge stays landed. Reads and the re-run are
  logged under the existing `read-checks` host operation, because that list is closed.
- **Alternatives:** (a) Add a workflow that re-runs itself: needs more token scope and is out of scope.
  (b) Re-run until success: a loop with no bound. (c) Fail the landing on a Pages failure: undoes nothing and
  blocks later work for a deploy problem. (d) A new record type for retries: the report line is enough.
- **Tradeoff:** The wait can add ten minutes to a landing in a repository that has Pages. Running `land --pr`
  again on an already landed job watches again and can re-run an old cancelled run once more.
- **Reversal cost:** Low: remove `watch_pages` and its call.
- **Provenance:** read: `gh.rs`, `pages.yml`; measured: the tests in `crates/athena-cli/tests/external_calls.rs`.
  The live behavior against GitHub was not run.

## D98 · `athena drain` works the steward's queue, lands each item through the pull-request path, and rates only after a landing

- **Case:** The steward queues requests and the audience rates the live page, but running each queued request,
  landing it and rating the page was done by the owner one command at a time. A first attempt at a loop ran
  and rated without a land step, so its rating could describe a page the loop had not changed, and could be
  read as success.
- **Decision:** (1) *Command:* `athena drain --budget <usd> [--rating-threshold N] [--job-limit N] [--json]`
  (`crates/athena-cli/src/drain.rs`). The queue is the unread requests on the steward's channel
  (`steward::queued_work`; D104 adds the `ask --later` channel). For each, the loop
  reads and runs the job (accepted by the flag, as `--yes` accepts), lands it with `Athena::land_pr`, the
  path of `athena land --pr`, and then rates the live page. Only a merged, verified pull request is a landing; an
  open one is not. (2) *Rated after landing, by code:* the rating call sits behind a landing in the loop, and a
  rating records `after_landing` from the run's own landed count. `target met` needs `after_landing` and a value
  at or above the threshold. A run that landed nothing shows the last recorded rating marked as not taken after
  a landing, says the page is unchanged, and cannot stop with `target met`. (3) *Budget:* before every model
  call (a reading, a run, the re-reading of a retry, a rating) the money spent so far, by what the calls cost,
  plus the call's cap from `athena.toml` (reader, job, verifier) must fit `--budget`. A job starts only when
  its reading and its run caps both fit. A job that cost more than its cap leaves less room, never more.
  (4) *Stop reasons:* `target met`; `budget spent`, with the rest still queued; `repeated failure`, when
  one item fails twice, naming it; `queue empty`, stated as not success and spending nothing when the queue is
  empty at the start; and `job limit`, which the flag name implies. An item has two attempts: after a
  rejected or failed run the second reads the job again with `athena retry` and runs it; after a passed run
  that did not land, the second lands again without running. (5) *People:* open proposals (work items above the
  steward's limit) are listed as waiting; the loop's steps have no way to accept, approve, reject or land one.
  (6) *No config key:* the budget, threshold and job limit are flags. They are per run and a committed key
  would change what a run may spend without anyone choosing it for that run. The command exits 0 only when the
  target was met, and 2 for every other stop.
- **Alternatives:** (a) A `[drain]` table in `athena.toml`: governed content that needs a verified job to change,
  for a per-run choice. (b) Rate before and after each landing: a stale rating then looks like a result.
  (c) Count an open, green pull request as landed: the live page has not changed, so the rating would measure
  nothing. (d) Check the budget only when a job starts: the retry's re-reading and the rating would spend past it.
  (e) Take the audience's low-rating proposals as work: they need a person's decision like any proposal.
- **Tradeoff:** With `[landing] merge_via_rest` off, a drain cannot land anything: the pull request stays open, the
  item fails twice and the run ends in `repeated failure` naming it. Costs are read from the records after
  each call, so a call that fails before it records anything is counted as free. The caps are upper bounds
  from the config, so a budget can stop a drain earlier than the true cost would. The rating waits on the
  Pages watch of D97 inside the land step, not on anything of its own.
- **Reversal cost:** Low: remove `drain.rs`, its command and display, and `steward::queued_work`.
- **Provenance:** measured: the drain unit tests and `crates/athena-cli/tests/drain.rs` (stubbed queue, land
  step and ratings, and one end-to-end run with the fake agent). The live behavior against GitHub and the
  live page was not run.

## D99 · Drain's "target met" also needs a passing check of the page against the source

- **Case:** Drain stopped on "target met" because the audience rated the explainer 4 of 5, while an independent
  reader who checked the page against the pinned firstmate source rated it 3: the work-slot counter was wrong
  and `model.json` contradicted itself about it. A reader who sees only the page cannot catch a wrong fact.
- **Decision:** (1) `Steps::check_page` is asked whenever a rating taken after a landing reaches the target;
  `target met` needs the rating and a passing check. (2) The real check, `model_contradictions`, reads each
  `studies/*/model.json` at the head commit and fails when a counter named in a retry's `changes` lists too few
  transitions in `changed_by`: one for taking a place and one for each way it is freed (the alternatives of
  the text, split on " or "). It needs no model call. (3) When it fails, drain keeps running, the rating line
  says the target was held back by the source check, and the report carries the finding (`held_back`, and a
  `held back` line). (4) The other four stop reasons are unchanged.
- **Alternatives:** (a) An independent reader inside drain: it costs a model call per rating and is more than
  this fault needs. (b) Fix only the wrong sentence: the next wrong fact would end drain again.
- **Tradeoff:** The check counts alternatives in a sentence, so it finds this kind of contradiction and not every
  wrong fact; it does not read the source. A study whose model has no retry text naming a counter is never held
  back by it.
- **Reversal cost:** Low: remove `check_page`, `model_contradictions` and `held_back`.
- **Provenance:** measured: the drain unit tests, `crates/athena-cli/tests/drain.rs`, and a unit test that the
  shipped firstmate model passes.

## D100 · Drain's "target met" needs an outcome-changing landing and a model-backed check of all page text

- **Case:** D99's check read only `model.json` for self-consistency, so a wrong statement in `claims.json`, in the
  intro, in its transition or in a glossary entry could not hold drain back, and a run whose landings touched
  only other files (docs, the loop's own code) could still stop on "target met" from a rating of a page it had
  not changed. A rating by a reader who sees only the page, and a check that never reads the source, are both
  blind to a wrong fact.
- **Decision:** (1) *Outcome-changing landing, by code:* a landing returns the paths it changed, read from the
  landed job's candidate record. `target met` needs at least one landing in the run that changed a path under
  `studies/` (the page sources), `xtask/` (the site generator) or `.github/workflows/pages.yml` (what publishes
  it) (`drain::OUTCOME_PATHS`). Otherwise the run goes on, the source check is not asked, and the report says no
  landing changed the outcome (`outcome_changed`, and an `outcome` line). (2) *All page text against the
  source:* `RealSteps::check_page` reads every file of every `studies/<name>/` at the head commit except
  `pin.json` (the reference) and `validation.json` (rule names and pass flags) (`pin::STRUCTURAL_FILES`).
  Everything else is page text and goes to the checker: `claims.json`, `intro.json` (intro, transition,
  glossary), `rationales.json`, `findings.json`, `model.json` and any file added later, so a new text file is
  covered without anyone listing it. The core pins the source at the study's `pin.json` sha through the
  `Pinner` (and fails if the pin resolves to another commit), mounts it read-only beside the text, and asks
  one model call per study (`Athena::check_study_text`). The checker reports each statement the source
  contradicts and each fact it leaves out, with the file and the source lines, and lists the files it read; a
  file it does not list, a report that does not parse, a pin that fails, or text over 400,000 bytes fails the
  check. The failing statements are named in `held_back`. (3) *Floor:* each study's `model_contradictions`
  check from D99 still runs first, costs nothing, and fails the check without a model call. (4) *Budget:* the
  check is a model call per study, so `Steps::check_cap` is the verifier's cap times the number of studies
  and must fit the budget before the check starts, or drain stops as `budget spent`; what the calls cost is
  added to the spend whether the check passes or not. (5) *Role:* the checker runs as the verifier role, on the
  verifier's model, cap and timeout, with `Read`, `Grep` and `Glob` only; it is not the audience, whose
  stored prompt and rating records mean something else.
- **Alternatives:** (a) Check only `claims.json`: the intro, transition and glossary are what a newcomer reads
  first and would stay unchecked. (b) A list of the files to check: a file added later is silently
  unchecked, so the list is of the exempt files instead, and the default is covered. (c) One call over all
  studies: simpler to reserve, but one study's text can crowd out another's in one context, and the
  reserve for one call cannot tell how many studies it covers; one call per study keeps the reserve exact.
  (d) Count a landing outcome-changing by the job's declared deliverables: a producer can change more than it
  declared; the candidate's change list is what landed. (e) Keep only the model-free floor: it finds a
  model that contradicts itself and nothing the source contradicts. (f) A new role for the checker: a record
  schema change for a call that is not a job.
- **Tradeoff:** The check costs a model call per study on every rating at the target, and only a model
  reads the source, so it can miss a wrong fact or report one that is not wrong; a person still decides
  what to do with a held-back finding. The checker's invocation is not committed as a record (it belongs to
  no job, and a verifier invocation without a job would appear as one), so its cost is in the drain report
  and not in the records. A landing whose candidate record cannot be read counts as changing nothing. Paths
  are matched by prefix, so a new site generator outside `xtask/` needs `OUTCOME_PATHS` extended.
- **Reversal cost:** Low: remove `check_study_text`, the `Steps::check_cap` reserve and `OUTCOME_PATHS`; D99's floor
  remains.
- **Amendment (model behavior):** The check judges the study's model against the pinned code, not only
  statements and quotes. Why: for the fourth time Athena's own outcome check scored the page one point above an
  independent reader (4 against 3), and that reader had found behavior errors the quote check cannot see: a
  reopened backlog item shown as finished although the source returns it to Queued, a counter that missed that
  a failed close already freed the place, and a red-PR rule that contradicts a waiver on the same page.
  `SOURCE_CHECK_PROMPT` (component `source-check.prompt`, version 2) and `source_check_brief` now tell the
  checker to trace each state, transition (where it ends), counter (every event that changes it) and rule with
  its waivers from `model.json` through the code, and to compare the page's rules with each other. The report
  has a third problem kind, `behavior`, distinct from `contradicted` and `omitted`; it fails the check and is
  named in `held_back` like the others. `model.json` still has to appear in `files_checked`. Still one call
  per study; the checker reads more, so a call may cost more, within the verifier cap and the reserve. The
  model-free floor is unchanged: a rule/waiver contradiction cannot be found mechanically without a rule
  grammar, so only the model judges it. Tested with the fake agent only; the live model was not run.
- **Provenance:** measured: `crates/athena-cli/tests/drain.rs` (a wrong statement injected into the claims, the
  intro, the transition and a glossary entry, plus an omitted fact, each failing the real `check_page` with a
  fake agent and a stub pinner and holding drain back; a text file added to a study is covered; the reserve
  scales with the study count; the cost is in the spend; a landing outside the page sources cannot meet the
  target) and the unit tests in `drain.rs` and `pin.rs`. The live model was not run.

## D101 · `athena close --allow-legacy-usage` lets unchanged, already committed usage records through

- **Case:** The gate checks every record in the tree of each commit Athena builds, so one invocation record
  that fails `usage records reconcile` blocks every later commit on its branch, including the commit that
  closes its own job. That strands an interrupted job whose record was written before a usage fix:
  `athena close` is refused, and `athena retry` does not take a dispatched job (D52 names `close` as the way
  out).
- **Decision:** `athena close <job> --why "..." --allow-legacy-usage` builds the closing commit under a gate
  scope (`Scope::CommitLegacyUsage`) that excuses a failing invocation record only when its bytes are
  identical in the parent commit. A new or altered invocation record, and every outcome, are still
  reconciled in full. The closing outcome's totals are summed from the job's actual invocation records, so
  the outcome reconciles. The command prints each record it let through, and the legacy record is not
  touched. Without the flag the refusal stands and its message names the flag.
- **Alternatives:** (a) Excuse already committed records automatically in every commit: it hides records
  that need attention, and the user never sees that it happened. (b) Rewrite or delete the legacy record:
  records are append-only (D06), and history would no longer show what was recorded. (c) Let `athena retry`
  take dispatched jobs: it changes the meaning of a retry. (d) Loosen the rule for outcomes too: an
  outcome's totals are computed by Athena, so a mismatch there is a real fault.
- **Tradeoff:** The user has to pass the flag and read the printed list to know what was excused. The
  history check still reports the legacy record at the tip, since the record is still wrong.
- **Reversal cost:** Low: one gate scope, one flag.
- **Provenance:** measured: `closing_a_job_with_a_legacy_usage_record_needs_the_flag_and_names_the_record`
  in `crates/athena-cli/tests/lifecycle.rs` and `legacy_invocations_are_excused_but_new_records_are_not` in
  `crates/athena-gate/src/reconcile.rs`.

## D102 · A study job pins the commit its study's pin.json names; `repo_ref` is for a new study

- **Case:** The core pinned a study job from athena.toml's `repo_url` and `repo_ref` (`main`) alone. Job
  20261015-201650-cyvb mounted fc8972cd while `studies/firstmate-work-handling/pin.json` said 6407052f, so the
  producer cited lines from newer code under the old label and the verifier rejected it.
- **Decision:** `pin_repo` reads `studies/*/pin.json` in the committed head. A study whose `repository_url`
  equals the configured `repo_url` fixes the commit: the job pins that full sha, and the pin must resolve to
  the same sha. With several such studies the request must name exactly one study id; otherwise the job stops
  before dispatch. A pin.json sha that is not 40-hex, or a pin that resolves elsewhere, stops the job with a
  message naming the study; there is no fallback to `repo_ref`. With no study for the repository, `repo_ref`
  applies as before.
- **Alternatives:** (a) Set `repo_ref` in athena.toml to the sha: it would pin every future study to one
  commit. (b) Fall back to `repo_ref` when the pin fails: that reproduces the fault silently. (c) Pick the
  newest study when several match: a guess that can read the wrong commit.
- **Tradeoff:** A repeated study of a repository with several studies needs its id in the request. Moving a
  study to newer code means changing its pin.json, a separate user decision.
- **Reversal cost:** Low: one lookup in the pinning step.
- **Provenance:** measured: the tests in `crates/athena-core/src/run_pin_tests.rs` starting
  `an_existing_studys_pin_overrides_the_configured_ref`.

## D103 · A report still incomplete after the send-back goes to the verifier with its gaps flagged, unless nothing changed

- **Changed by D113:** the send-back and the gaps entry now cover unmet criteria only, not a missing test result.
- **Case:** Job 20261016-005953-582g: the producer had done the work, but on the send-back pass (D95) its
  report covered 3 of the 5 criteria, so the job failed over the unreported ones. Five other jobs failed at the
  same self-check. The self-check judges the producer's report, not the work, so the job failed over a gap that
  the verifier is built to judge.
- **Decision:** After the one send-back (`PRODUCER_SEND_BACKS`, unchanged), `produce_and_verify` no longer fails
  the job over a report that still lacks a real full `cargo test --locked` result or leaves criteria unmet or
  unreported. If the producer left changes, they go on through admission, checks and the verifier. The last
  report stays in the attempt invocation's `detail`, and the verifier's brief gets one entry,
  `producer-report-gaps`, under the checks. It is not a check and fails nothing; it lists the gaps and tells
  the verifier to judge them itself and run the tests if a result is missing. The verifier gets the gaps only, not
  the report. A run that leaves no change still fails, with a reason that includes the gaps. A study
  job follows the same rule. The send-back prompt and producer prompt now say this.
- **Alternatives:** (a) Raise the send-back count (more cost, same give-up). (b) Fail only when criteria are
  missing and pass on a missing test result (still fails finished work). (c) Pass the whole report to the
  verifier (breaks D32's rule that the verifier does not see it).
- **Tradeoff:** A producer that never reports its checks now reaches the verifier, which spends a run on it; the
  verifier's own criteria checks and Athena's checks remain the gate. The send-back no longer enforces the report format.
- **Reversal cost:** Low: restore the failure in the send-back branch.
- **Provenance:** read: job 582g's request text and `run.rs`; measured: the lifecycle tests starting
  `a_producer_that_still_has_no_full_test_result` and `a_criterion_still_unmet_after_the_send_back`.

## D104 · `athena drain` also works requests deferred with `ask --later`

- **Case:** D98 limited the drain to the steward's channel on purpose, so that a deferred request was never
  taken. In use that left the user's own queued requests (channel `cli`) sitting unread, listed as open work
  but never worked by the command meant to work the queue.
- **Decision:** `steward::queued_work`, the one function that selects the drain's queue, now keeps a request
  whose channel is in `DRAINED_CHANNELS`: `steward` and `cli` (the channel `ask --later` records). Ordering
  (oldest first, ties by job id), the unread-only rule, and the retry and repeated-failure rules are unchanged.
  Any other channel is still left alone. D98's sentence that a deferred request is not taken is superseded.
- **Alternatives:** (a) Special-case the stuck job ids: fixes one instance, not the selection. (b) Drain every
  channel: takes requests whose source nobody chose to put in the drain. (c) A flag to include `cli`: one more
  switch for what the user already asked for by queuing.
- **Tradeoff:** A user who defers a request to read it by hand later now has it worked by the next drain; they
  should use `athena ask` without `--later`, or close it, to keep it out.
- **Reversal cost:** Low: remove `"cli"` from `DRAINED_CHANNELS`.
- **Provenance:** read: `Athena::queue` in `reading.rs` (channel `cli`); measured: the unit test
  `unread_steward_and_cli_requests_are_queued_work_oldest_first` and the drain test
  `a_request_deferred_with_ask_later_is_listed_and_worked_like_a_steward_item`.

## D105 · Planning comes first: one coordinated plan orders the drain, and a stop ends it at a job boundary

- **Case:** The owner's 2026-10-16 addendum asks for planning before design or code, and for open initiatives to
  be planned together, which can run in parallel and in what order, instead of working the queue one at a time,
  oldest first. The drain also had no way to end except killing it mid-job.
- **Decision:** `athena_core::plan` builds one plan from the open requests. Each is a plan entry (goal, ladder
  rung, acceptance, open questions, dependencies, touched paths), taken from its reading once read and from the
  request's own words before. Ordering: dependency waves; within a wave, ladder rung (top first), then age.
  Parallel groups: items of a wave with disjoint touched paths (an item naming no path is never grouped).
  An entry lacking goal, rung or acceptance is refused for design or code and reported; a dependency loop is not
  scheduled. `drain` works the items in plan order and still runs one job at a time. A stop (`athena
  drain-stop`, a file in the state directory) is asked before every job, never during one, and ends the drain
  with the new stop reason `stop requested`. The plan-stage audit from queued item n2qb is delivered as a first
  slice: tracing a gap to a stage and a before/after check; reading gaps from records and the proposing role are
  follow-up. Moving compute to CI is design that comes after this change and is not part of it.
- **Alternatives:** (a) A model-written plan: costs a call per drain and is not testable without a model; the
  entries here come from data the records already hold. (b) Run groups concurrently now: needs isolation of
  snapshots, landing and budget across jobs, a larger change; the groups are reported so it can follow.
  (c) Keep oldest first and only add a priority field: does not order by dependency or find parallel work.
  (d) Stop by signal: kills the job in progress, which is what the stop must not do.
- **Tradeoff:** Before a request is read its plan rests on its own words, so a vague request is planned loosely
  until the reading. A stop is only seen between jobs, so a long job delays it. (Revised below: the first
  version let the first line stand in as acceptance, which left the gate nearly silent.)
- **Revision (planning pass reads, nothing is defaulted).** The first version defaulted acceptance to the
  request's first line and the rung to Implementation, so the refusal gate almost never fired: a request like
  "make it better" passed. Root cause: defaulting at plan-entry construction. Now `reading::plan_entry` fills
  nothing by default: acceptance is only explicit bullets or a reading's criteria (a declined reading has none);
  the rung is the proposal's rung, else inferred from evidence (a phrase naming a higher rung; for
  Implementation a touched path, a reading for the `change` capability, or a word such as test, docs, fix), else
  missing; open questions are filled by lookup (a touched path absent at the base commit, except a file a
  reading creates; a referenced job id not in the records). A flagged item is not in `Plan::order`, and the
  refusal names the missing fields and gives a reason. The pass is deterministic code and calls no model.
  Refusing an unread item for being unread would leave it queued forever, so the pass first reads each unread
  request whose own words leave the plan incomplete, within the budget and job limit, and plans it again from
  the reading: a specifiable request is then run without a second reading, a vague one is refused with a reason.
  Unread requests that are already complete from their own words are read when worked, in plan order, as before.
  `athena plan` runs the same pass (`--budget` caps the reading; 0 reads nothing) and prints the plan.
- **Tradeoff of the revision:** The gate now fires on vague requests, but only as well as the heuristics: the
  rung inference is keyword and path evidence, so an unusual wording is flagged and needs a bullet or a
  correction; a reading from the model can still invent criteria for a vague request, which the gate cannot
  see. Reading costs money for requests that end up refused, and a refused request has been read, so it leaves
  the queue (it stays visible as a read job; `athena correct` answers it). The refusal is reported by drain, not
  yet written to a record. The plan-stage audit (`plan::trace`, `GapLog`) is still not wired to the records.
- **Files touched beyond `plan.rs`, `reading.rs`, `drain.rs`:** `display.rs` (the refusal reason and the
  `athena plan` output), `main.rs` (the `plan` command, drain's help) and the docs (README, architecture,
  changelog).
- **Reversal cost:** Low: drain falls back to the old order when a queue view carries no plan entries; remove the
  file check to drop the stop.
- **Provenance:** read: `crates/athena-cli/src/drain.rs` and `reading.rs` before the change; measured: the drain
  tests `items_are_worked_in_plan_order_not_oldest_first`,
  `an_item_whose_plan_lacks_goal_rung_or_acceptance_is_not_worked_and_is_reported`,
  `an_unread_vague_request_is_read_by_the_pass_then_refused_with_a_reason_and_the_specified_one_runs`,
  `real_steps_read_an_unread_vague_request_and_refuse_it_while_the_specified_one_runs`,
  `real_steps_read_an_unread_but_specifiable_request_once_and_then_run_it`,
  `plan_prints_order_groups_details_and_flagged_items_and_says_so_when_nothing_is_open` and
  `a_stop_asked_for_mid_run_finishes_the_current_job_and_starts_no_other`, and the unit tests in `plan.rs` and
  `reading.rs`.

## D106 · Plan grouping ignores the shared append-only files

- **Case:** Nearly every planned item lists `CHANGELOG.md`, and many list `docs/decisions.md`, so the overlap
  test put every item in a group of its own and the drain's parallel groups were all single items.
- **Decision:** `plan.rs` leaves `CHANGELOG.md`, `docs/decisions.md` and `README.md` (the constant
  `SHARED_APPEND_ONLY`, from `docs/design/parallel-jobs.md` section 9) out of `disjoint`. An item whose only
  paths are shared files names nothing else and is still not grouped. The landing check stays the authority for
  conflicting edits to a shared file; the docs-job and number-allocation rules of section 9 are not built here.
- **Alternatives:** (a) Drop `CHANGELOG.md` from each item's touches: a per-item workaround, and the root cause
  stays. (b) Serialize shared-file writers in the pool only: groups would still be single items.
- **Tradeoff:** Two grouped items may both edit one shared file; the second then lands stale or is refused, and
  is retried, instead of being kept apart in advance.
- **Reversal cost:** Low: empty the constant.
- **Provenance:** read: `plan.rs` `overlap` and `disjoint`, and section 9; measured: the `plan.rs` unit test
  `shared_append_only_files_are_not_a_clash_but_other_shared_paths_and_lone_shared_entries_are`.

## D107 · A request's rung comes from what it serves in BRIEF.md, not a word list

- **Case:** The plan for 30 open requests ranked 29 as Implementation and ordered them oldest first, so the
  owner's 2026-10-16 priority (speed: CI routing, parallel jobs) came last. `reading::infer_rung` treated any
  touched path, the `change` capability or a word such as "code" or "ci" as Implementation.
- **Decision:** The rung is the proposal's, else inferred from what the request and its reading serve in
  BRIEF.md. `Lookup` carries the brief's sections (`reading::brief_topics`: every `###` heading, and the body of
  each addendum); a request sharing at least two significant words with one ranks as BriefRequirements, above
  Implementation. A touched path or the `change` capability is still Implementation when no section matches.
  `IMPLEMENTATION_WORDS` is no longer evidence; it only keeps generic words out of the matching. Roles still
  cannot change the top two rungs, and `plan.rs` still orders by rung, then oldest first.
- **Alternatives:** (a) A model-chosen rung: a call per request, not testable without a model, and not
  repeatable. (b) Keep the word list and reorder the two speed items: fixes the instance, not the cause.
- **Tradeoff:** Word overlap is a heuristic: a request worded away from the brief falls to Implementation, and
  an unrelated one sharing two words is ranked up. A person corrects either with a rung hint or a bullet.
- **Reversal cost:** Low: pass an empty brief.
- **Provenance:** measured: the `reading.rs` unit tests
  `a_request_serving_the_speed_addendum_ranks_above_implementation`,
  `a_plan_orders_a_speed_request_before_an_older_typo_fix` and `a_word_like_fix_or_bug_alone_is_no_rung`.

## D108 · Scoring rules are versioned, and a score is recomputed under the version it records

- **Case:** The scorer had one `RULES` string, and the commit gate refused any score whose `rules` differed
  from it, or recomputed it under today's behavior. Marking a cost known only as a bound `provisional` changed
  what the same records score to, so `athena check --history` flagged the 8 older `score.json` files written
  before that rule. Records are append-only, so they cannot be edited to match.
- **Decision:** `athena_score::RulesVersion` names each version (`V1`, `V2`) with its rules string
  (`RULES_V1`, `RULES_V2`). `V1` is the behavior before the bound-only cost rule; `V2`, the current version
  (`RULES`), marks a bound-only cost provisional. `score_records` and `score_job` take the version and write
  `Score.rules` from it; new scores use `RulesVersion::CURRENT`. The gate's job-record check maps the recorded
  `rules` string to a version with `RulesVersion::from_recorded`, recomputes under it, and refuses a string no
  version has. A re-score keeps the rules of the score it re-scores.
- **Alternatives:** (a) Skip the check for the 8 files: fixes the instance and leaves the cause. (b) Edit the
  records: forbidden. (c) Gate every future rules change on history: a separate request.
- **Tradeoff:** The scorer keeps every old version's behavior for as long as scores written under it exist,
  and a change to the rules now needs a new version rather than an edit in place.
- **Reversal cost:** Low: drop `V1` once no score carries it.
- **Provenance:** read: `athena-score` `score_job`, and `jobs::check` and `expected_score` in `athena-gate`;
  measured: the `athena-score` tests `v1_scores_a_bound_only_cost_as_not_provisional_and_records_v1` and
  `a_rules_string_selects_its_version_and_an_unknown_one_selects_none`, and the gate tests
  `a_score_written_under_v1_is_accepted_with_its_bound_cost_not_provisional`,
  `a_score_written_under_the_current_rules_marks_a_bound_cost_provisional`,
  `a_score_labelled_v1_but_computed_under_v2_is_refused` and
  `a_score_under_an_unknown_rules_version_is_refused`.

## D109 · A small sourced ontology, grown only from misreads

- **Case:** Words kept being read in the wrong sense: "planning" (queue order or job planning), "Hermes" (the
  studied agent or the Orchestration god), "Athena" (the role or the whole system), "landed", and Sri's
  pronouns (job 20261017-173504-91ys). Each time, the meaning lived in prose that the reader had not loaded.
- **Decision:** Keep `docs/ontology.toml`: defined terms, each with a definition, the misread that caused it,
  sources and relations. A term is added only when it causes a misread. `crates/athena-cli/tests/ontology.rs`
  parses the file and fails on a missing field, a source that is neither an existing path nor a decision id
  with a heading here, a relation whose target is not a defined term, or a duplicate term. The study keeps its
  own concept model, so firstmate, Hermes Agent and Athena are compared in the same terms; the ontology does
  not replace it. This follows decision 5 (5A) of the Olympus decision sheet of 2026-10-17, as relayed in
  `BRIEF.md`.
- **Alternatives:** (a) No ontology: the misreads recur and nothing checks the meanings. (b) Per-study
  glossaries only: each study defines its own words, so the three systems are not compared in the same terms
  and the Olympus words stay undefined. (c) A formal ontology: more machinery than seven terms need.
- **Tradeoff:** The file can go stale; the test checks structure and sources, not that a definition is true.
  There is no per-occurrence check of term names in `BRIEF.md`.
- **Reversal cost:** Low: delete the file and the test.
- **Provenance:** read: `BRIEF.md`, the 2026-10-17 Olympus relay note, item 5A; measured: the tests in
  `crates/athena-cli/tests/ontology.rs`, including the negative cases for a missing sources field, a
  non-existent source, a dangling relation target and a duplicate term.

## D110 · Job planning is on in `athena.toml`

- **Case:** The planner, critic, records and status for job planning were built in jobs 1 to 5a of
  `docs/design/job-planning.md` and sat behind `[job_plan] enabled`, off because no `athena.toml` set it. Job 5b
  of that design is the step that turns it on.
- **Decision:** `athena.toml` has `[job_plan]` with `enabled = true`, `planner_usd = 0.75`, `critic_usd = 0.75`,
  `planner_timeout_s = 600`, `critic_timeout_s = 600` and `max_rounds = 3`, the design's caps. Every change
  job now has a planner and a critic before its producer. A study is not planned. Tests that need the unplanned
  path strip the table (test-only edits, listed in the "Built as" note of job 5b in the design).
- **Alternatives:** The design's section 7 (not repeated here): (a) Athena's own checks on the reading only;
  (b) a stronger reader that also designs; (c) a plan section inside the producer's run; (d) a critic alone,
  reviewing the reading; (e) plans written by hand for every job; (f) a different model family as critic.
  Each was set aside there for the reason given in that table.
- **Keep rule:** From section 9 of the design. The primary measure is the landed share of dispatched change
  jobs, counting a job stopped in planning as not landed; the baseline is 64% (152 of 237 dispatched jobs).
  Through the first 30 planned jobs, keep planning on unless the landed share falls below the baseline. At 100
  planned jobs, keep it if the landed share is at least 72% and cost per landed job is at most $2.50; turn it
  off at or below 64%; otherwise record the result as inconclusive and keep measuring.
- **Tradeoff:** Each round costs money and time (about $0.30 to $0.70, an estimate in the design), and an
  over-strict critic can stop jobs that would have landed. The reader's forecasts do not include planning.
- **Reversal cost:** Low: set `enabled = false` in `[job_plan]` (a governance change through a job). Jobs read
  their configuration from their base commit, so it governs later jobs only.
- **Provenance:** read: `docs/design/job-planning.md` sections 7, 8 and 9 (the baseline there is read from
  records, the 12-of-85 and cost figures are marked there as unchecked or estimates); measured: the
  `athena-data` test `the_repository_config_turns_job_planning_on_with_the_designs_caps`, and a full
  `cargo test --locked` with planning on.

## D111 · Athena's records move to a history of their own: a records branch in this repository

- **Case:** Records ride in the same commits as code. That produced six `[history] exempt` entries (four of them
  squash merges), a red history check on the squash 02837e0 (reported), failed code reverts (a revert deletes
  records), the `Athena-Verified-Content` trailer and fingerprint rules, a work-branch rebuild on every landing,
  and a check that spends most of its time (about 65 s, reported) on about 4,000 records (reported).
- **Decision:** Accepted, design only: `docs/design/records-history.md`, decided by Sri's delegation in the
  `BRIEF.md` addenda of 2026-10-23. Records live on the branch `athena/records`, with its own root in this
  repository, never merged into main (not the custom ref `refs/athena/records` of the first draft); in D72
  stealth mode the same branch lives in a local bare repository in Athena's state directory. Decided values:
  pending window 15 minutes; cutover (`C0`) after build job 6, job 7 being the cutover; two weeks between job 7
  and job 8. The design lists every reader of `records/` and moves them in job 7 (seams: `Records::load` and
  `RecordSet::load` take the branch tip; `read_records` reads a worktree of `athena/records` at a fixed path).
  Existing records are
  copied with a hash manifest, not rewritten; `records/` on main is frozen, then removed in a late job; commits
  before the cutover, including the six exempt entries and 02837e0, are judged by a frozen legacy rule whose
  exempt list becomes a record. Every main commit is attributed from records written after the merge (a landing
  record naming the pull request's head and the commit the host made), with no commit-message trailers; a squash
  is valid when its content equals the head of a pull request whose commits are each a verified landing or a
  declared intervention. Pull request commits stay reachable because each landing record commit takes the head
  as a second parent. Content is gated before the merge by a required status on the head; attribution after the
  merge, with a bounded pending state. The check judges only what is new since a checkpoint, with a periodic
  full replay. Eight build jobs.
- **Alternatives:** A second repository (lift-out moves two things; a second credential and a cross-repository
  gap; D72's benefit met by the local bare repository). A database (fails A5's "live in the repo" and
  diffable history; append-only and the full-history scan must be rebuilt; lift-out needs a dump format). Keep
  records on main and add exemptions (the status quo). Keep trailers as a fallback (Sri said not to depend on
  them).
- **Tradeoff:** Two histories to scan, mirror and lift out together; a pending window between merge and landing
  record; depends on host rules the user configures: no force-push or deletion on `athena/records`, and branches
  required to be up to date before merging, without which the pre-merge status cannot prove a squash's parent
  equals the head's base and the landing fails as unattributed unless re-verified or declared. The pre-merge
  gate needs a required status from the host (local only in stealth mode).
- **Reversal cost:** Low before the cutover job (delete the branch and writers; migration is a copy); medium after
  it; higher after `records/` leaves main, though no data is lost.
- **Provenance:** accepted by the `BRIEF.md` addenda of 2026-10-23 (branch `athena/records`, readers section,
  pre-merge up-to-date requirement, the three values). read: `BRIEF.md` A4, A5, `athena.toml` `[history]`,
  `docs/design/athena-v0.md` 7.3 and 7.4, D72, `docs/enforcement.md`; the code for the readers of `records/`
  (`store.rs`, `introspect.rs`, `scoring.rs`, `reading.rs`, `auditor.rs`, `status.rs`, `xtask/src/walltime.rs`,
  `xtask/src/site.rs`). The 65 s and 4,000 figures are reported in the request, not measured. No command was
  run to time the check.

## D112 · Closing a job deletes its directory and reports the space; build directories stay per job

- **Case:** Each job's state directory holds its own Rust target directory, 11 to 12 GB (reported, not measured
  here). On 2026-10-23 two of them, one from an interrupted job of 2026-10-17, filled the session's disk
  allowance mid-run and job 20261019-013306-zvmr died while committing its candidate. `StateDir::clean_job`
  already removed the directory after some closes, but it threw away the removal error, said nothing, and was
  skipped whenever an earlier step failed; so leftovers piled up unseen.
- **Decision:** Every closing path (landed, failed, rejected, abandoned, a close of an interrupted job, a close
  while blocked, a landing retried) calls `clean_job` once its closing commit has succeeded, and never before.
  A job still running or blocked keeps its directory. `clean_job` measures the directory's allocated size
  (blocks, each hard link once, symlinks not followed) just before removal and returns it with any error. The
  closing output then says `reclaimed 11.4 GB` (decimal units), or, if removal failed,
  `warning: could not remove <path>: <error>` and no reclaimed line, so space is never claimed that was not
  freed. A failed removal does not fail the close: the records are already committed. One shared
  `CARGO_TARGET_DIR` is not adopted; `athena.toml` keeps the per-job directory.
- **Alternatives:** (a) One `CARGO_TARGET_DIR` shared by all jobs: it would stop the growth, but review 2
  (`docs/design/reviews/athena-v0-review-2.md`, R14) measured that two copies of one package with different
  sources on one shared target directory made the second copy's `cargo test` recompile nothing (0.01 s) and run
  the first copy's test binaries ("built from job A"); with a private directory it ran its own code. A check
  that runs another job's binaries is worthless, and concurrent jobs would also contend for cargo's build lock.
  (b) A shared directory cleaned between jobs: it loses the sharing it was for and is still exposed while two
  jobs run at once. (c) Delete only `target/` and keep the rest: it frees nearly the same space but leaves
  snapshots, and reports a number that under-describes what is freed. (d) A sweep that deletes the caches of
  jobs already closed: an action on one machine, not a code change.
- **Tradeoff:** Deleting the cache means a retried job rebuilds from nothing, and the measuring walk reads
  metadata for every file once (slow on a very large tree, reported as unmeasured). A failed removal leaves the
  directory, named in the warning, for the user to delete. Disk use of a job that is still running is not
  capped.
- **Reversal cost:** Low: stop calling `clean_job` or change the reported line; no record format changes.
- **Provenance:** read: `crates/athena-core/src/{state,manage,run}.rs`, `docs/design/reviews/athena-v0-review-2.md`
  R14 and its evidence table; measured: the `state` unit tests and the lifecycle tests
  (`a_landed_job_deletes_its_build_cache_and_reports_the_space` and the other closing-path tests), run with
  `cargo test --locked`. The 11 to 12 GB size and the 2026-10-23 failure are reported in the request, not
  measured.

## D113 · The producer is no longer required to run the full suite; Athena runs it on the candidate

- **Case:** D95 made a real full-suite result in the producer's report a condition of finishing, and D103 kept it
  as a gap flagged to the verifier. A full run takes 9 to 11 minutes. Job nvbb ran the suite six times and hit its
  1800 s deadline. Athena already runs fmt, clippy and the full suite on every candidate, so the producer's run
  repeated a check whose result decides the verdict anyway.
- **Decision:** This changes D95 and D103, which stay as history. (1) *Prose:* the producer prompt says to run
  targeted tests (`cargo test -p <crate> <filter>`) while working, that Athena runs fmt, clippy and the full suite
  on the candidate, that the producer runs the full suite at most once, and to list in `checks_run` only checks it
  ran. (2) *Code:* `produce_and_verify` no longer inspects `checks_run`; the one send-back (`PRODUCER_SEND_BACKS`)
  is for unmet or unreported acceptance criteria only. The `producer-report-gaps` entry lists unmet criteria and no
  longer tells the verifier to run the suite; the verifier cites the recorded check results. The fake producer
  reports no checks. The post-producer fmt, clippy and test checks and the verdict logic are unchanged.
- **Alternatives:** (a) Keep the gate but accept targeted tests: still sends a producer back and costs a run.
  (b) Change the prompt only: the code would still send back a report without the result. (c) Forbid the producer
  from running the suite: the user chose "at most once".
- **Tradeoff:** A docs, TOML or data-only change that breaks a policy test is found by Athena's test check after
  the producer finishes, not by the producer, and the failing check rejects the candidate.
- **Reversal cost:** Low: restore the gate in `produce_and_verify` and the prompt line.
- **Provenance:** read: `run.rs`, the producer prompt, D95 and D103; measured: the lifecycle and job_plan tests.
  The six runs, the 1800 s deadline and the 9 to 11 minutes are reported in the request, not measured here.

## D114 · The cohesive spec: `docs/spec.toml`, sourced requirements checked against BRIEF.md by test

- **Case:** Decision 3C (BRIEF.md addendum "2026-10-17: Olympus") asks for one cohesive spec in which every
  line traces to the owner's words. An earlier build of this layer reached main only through a hand merge that
  was reverted, so it is built again. That build checked a quote against the whole brief, so a real quote filed
  under the wrong heading passed.
- **Decision:** `docs/spec.toml` holds `[[requirement]]` tables, each with an id, a plain statement, a kind
  (goal, requirement, constraint or acceptance), a status (active or superseded), an optional `supersedes` list
  and one or more `[[requirement.source]]` tables, each a heading and a verbatim quote. A duplicate in the brief
  is one requirement with several sources. A conflict or open choice in the owner's words is an
  `[[open_question]]` quoting two or more sides, never resolved; sections 1 to 6 hold none. `xtask/tests/spec.rs`
  fails on a quote that is not a substring of the text under its stated heading (whitespace collapsed; a heading
  owns the text up to the next heading of any level), a duplicate id, a `supersedes` target that does not exist,
  a requirement with no source, or no requirement for any of R1 to R8 or sections 1 to 5. Each rule has an
  in-memory negative case. This layer covers "Project Olympus" sections 1 to 6; sections 7 to 10, the governing
  philosophy and the 2026-10-17 addenda follow in a second job. Where a full line would name something the
  boundary scan rejects, the quote stops before it.
- **Alternatives:** (a) YAML: adds a dependency and has implicit typing. (b) JSON: no comments and awkward
  multi-line strings. (c) A Markdown table: the checker would parse prose. (d) Check quotes against the whole
  brief: the earlier gap. (e) Store a line number instead of a heading: breaks when the brief is edited.
- **Tradeoff:** A reworded heading in BRIEF.md fails the test until the spec is updated; that is the intended
  signal. The statements are our wording and are not checked, only the quotes are.
- **Reversal cost:** Low: delete the file and the test; nothing else reads them.
- **Provenance:** read: BRIEF.md "Project Olympus" sections 1 to 6, `xtask/tests/policy.rs`; measured:
  `cargo test -p xtask --test spec`. `toml` and `serde` were already xtask dev-dependencies.

## D115 · A passing check Athena recorded on the same tree counts as a command seen running

- **Case:** Since commit 88562f1, verifiers cite Athena's recorded fmt, clippy and test results instead of
  rerunning them. D43 still marked a behavior criterion unmet unless its cited commands were ones the verifier
  was seen running, so job 20261024-033933-ta60 was rejected on "cargo test passes for the workspace" while
  Athena's own test run on the same candidate had passed.
- **Decision:** Amends D43. A cited command is seen if the verifier ran it, or Athena ran and recorded it on the
  same candidate tree and it passed. `judge` in `crates/athena-core/src/verify.rs` takes two new inputs,
  `candidate_tree` and `checks_tree`. A recorded check counts only when both are set and equal, the check
  passed, and its exit code is 0. The check's command is split into simple commands and matched by whole text
  as in D63, so `cargo test` is seen for a recorded `cargo test`, not for `cargo test --locked`. A failed
  record, one made on another tree, and a placeholder with no exit code (a skipped check, or a nested run's
  "not run" entry) do not count. `run.rs` passes the candidate commit as both trees, and no `checks_tree` for a
  nested run. D43's finding text and the no-command rule are unchanged.
- **Alternatives:** (a) Match by check name or by command prefix: would accept `cargo test` for a different
  recorded command, which D63 rejected. (b) Treat every passed check as met regardless of citation: ignores
  the criterion's text. (c) A boolean "recorded on the candidate" from the caller: `judge` would compare
  nothing, and the other-tree case could not be tested in `verify.rs`. (d) A tree field on `CheckRun`: changes
  the record schema.
- **Tradeoff:** A verifier must cite the recorded command text exactly; a citation with different flags is
  still unseen. The record is trusted as Athena's own, so a wrongly attributed tree would excuse a command
  that never ran on the candidate; the missing-value case fails closed.
- **Reversal cost:** Low: remove the two inputs and the extension of the seen list in `judge`.
- **Provenance:** read: `judge`, its tests and the `run.rs` call; measured: `cargo test -p athena-core verify`
  (passing, failed, other-tree, missing-tree, placeholder and unrecorded cases). Prompted by job
  20261024-033933-ta60 and commit 88562f1.

## D116 · The producer brief lists the criteria to copy, one `criteria_check` entry each

- **Case:** Jobs 20261024-025358-kb23, -033758-c2h3, -045548-7qht, -055549-0qcy, -033935-c4w4 and -082859-skh5
  were each sent back once because the first report did not account for every acceptance criterion; the second
  producer run cost 9 to 17 minutes (reported in the request, not measured here). Cause, read in the code:
  `unmet_criteria` in `crates/athena-core/src/run.rs` matches a report entry to a criterion by `criterion_key`,
  which ignores only numbering, the `[kind]` tag, case, spacing and trailing punctuation; any other change in
  wording is a different criterion. So a paraphrased, shortened or merged entry counts as missing. Three things
  made the producer retype from memory. *Display (main cause):* `reading_sections` in
  `crates/athena-context/src/briefs.rs` showed criteria only as `N. [kind] text` lines, which cannot be copied
  without editing, and gave no instruction on entry count. *Schema:* the `CriterionCheckOutput` doc in
  `crates/athena-context/src/outputs.rs` said "exactly as the accepted reading gives it, without its number or
  kind tag", asking for an edit of each line. *Prompt:* one line in `crates/athena-context/prompts/producer.md`
  repeated that wording, and `crates/athena-cap-change/prompts/producer.md` said nothing on the subject. The send-back
  text in `run.rs` repeated it as well and listed only the missing criteria.
- **Decision:** (1) `producer_brief` gains a "criteria_check: copy the line" section: one entry per criterion,
  in order, including criteria already satisfied, each with status and evidence, and every criterion as a bare
  line to copy (no number, no tag). Planner and verifier briefs are unchanged. (2) The change producer prompt
  gets one sentence pointing to that section. (3) The shared producer prompt line is shortened and its
  "number or kind tag" wording removed; the `CriterionCheckOutput` doc and the send-back text now say to copy the
  line from the section. (4) The send-back text moves into `send_back_text` in `run.rs` so a test can check it
  names each missing criterion's exact text. `unmet_criteria` matching is unchanged.
- **Alternatives:** (a) Prompt only: the shared prompt is at 1276 of 1300 tokens, and with no copyable form the
  model still retypes. (b) Schema only: field docs are short, are read less than the brief, and cannot carry the
  exact text. (c) Tolerant matching in `unmet_criteria`: could accept a different criterion as met and hides the
  drift instead of removing it.
- **Tradeoff:** The brief is longer by the criteria text, repeated once. A producer can still skip a criterion;
  the send-back remains for that case.
- **Reversal cost:** Low: remove the section, `send_back_text` and the prompt sentence.
- **Send-back rate before the change:** *not measured*. `records/` is absent from the producer's working copy
  (the brief says so, and `ls records` fails there), so none of the six records was read. Per job, estimate
  only, sample size 0 records read: kb23 (unreadable), c2h3 (unreadable), 7qht (unreadable), 0qcy (unreadable),
  c4w4 (unreadable), skh5 (unreadable); none is a measured number. The request states that each of the six had
  a send-back; that is a claim in the request, not a count from the records, and six jobs picked because they
  were sent back cannot give a rate anyway. Repeatable procedure for a fair rate over all change jobs in a
  period: for each `records/<job>/invocations/`, count producer invocation records; a job with more than one was
  sent back, and the extra record's `detail` begins "self-check failed" and lists the missing criteria. Rate =
  jobs sent back / jobs with a producer run. The before set is jobs landed before this change; the after set is jobs
  whose base commit includes it.
- **Send-back rate after the change:** none yet: no job has run since this change, so it is not measurable
  (sample size 0). Run the procedure above on later jobs. A small sample is a trend only, not a measured effect.
- **Provenance:** read: `run.rs`, `briefs.rs`, `outputs.rs`, both producer prompts; measured:
  `cargo test -p athena-context` (the section's lines and instruction), `cargo test -p athena-core` (a complete
  first report is not sent back; one omitting a criterion is sent back once with its exact text), and the
  prompt budgets test. The job counts and times are from the request, not measured.

## D117 · A retry starts from the rejected candidate when every check passed and only content criteria were unmet

- **Case:** A retry started from the base and redid all the work even when the rejected job passed fmt, clippy
  and the full tests and failed only a content criterion. Job 20261024-161559-rxjg was rejected only for a missing
  change description; job 20261023-234313-h49d for one CHANGELOG line. The request puts the redone code at about
  40 minutes and 3 dollars per retry; that figure is from the request and was not measured here. Root cause: the
  producer's snapshot in `produce_and_verify` (`run.rs`) was always `SnapshotRepo::Base`, and the retry brief said
  the retry starts from the base, whatever the rejection was.
- **Decision:** (1) `qualifies_for_tree_retry(state, candidate, verification)` in `reading.rs` is the one rule.
  It reads records only: the job is rejected; the candidate has a commit, a tree and no violations; the
  verification recorded at least one check, all passed, and no reading mismatch; at least one criterion is unmet,
  every unmet one is of kind content, and no behavior criterion is unmet or cites a command never seen. (2)
  `tree_retry_seed` resolves "try again on <job>" with `retried_job` and returns the candidate commit and the
  redacted unmet criteria and findings. (3) `Athena::tree_seed` (`run.rs`) also requires the candidate and base
  commits to exist and that no path outside `records/` differs between the rejected job's base and the retry's
  starting commit; otherwise the retry starts from the base, because the old candidate would silently undo later
  landed work. (4) `SnapshotRepo::BaseThenTree` commits the base, then writes the candidate's visible files into
  the work tree uncommitted, so `change_list` is still against the original base and admission, the fingerprint,
  landing, the full checks and the verifier are unchanged. (5) `Snapshot::unchanged_since_seed` makes an idle
  seeded producer fail as "the producer made no change", as an idle producer does today; the inherited changes
  would otherwise make the change list non-empty. (6) `producer_brief` gains a retry section with the findings
  and says the work starts from the rejected candidate; `reader_brief` says a retry starts from the base except
  in this case. README and the `drain.rs` doc say the same.
- **Callers and writers touched, with the covering test:** `qualifies_for_tree_retry` and `tree_retry_seed`:
  `only_a_rejection_with_every_check_passed_and_content_criteria_unmet_qualifies`,
  `the_seed_is_found_from_the_request_and_carries_redacted_findings` (`reading.rs`). `Athena::tree_seed` and
  `Athena::dispatch`: `a_content_only_rejection_retries_from_the_rejected_tree`,
  `a_changed_base_retries_from_the_base`. `Athena::produce_and_verify`:
  `a_content_only_rejection_retries_from_the_rejected_tree` (checks, verifier and landing against the original
  base), `a_seeded_retry_that_changes_nothing_fails_as_an_empty_candidate`, `a_failed_check_retries_from_the_base`,
  `an_unmet_behavior_criterion_retries_from_the_base`, `a_failed_job_retries_from_the_base` (all in
  `crates/athena-cli/tests/retry.rs`). `Snapshot::create` and `Snapshot::unchanged_since_seed`:
  `a_seeded_snapshot_diffs_against_the_base_and_notices_an_untouched_seed`,
  `a_snapshot_without_a_seed_is_never_unchanged_since_seed` (`snapshot.rs`). `producer_brief` and
  `reader_brief`: `a_seeded_producer_brief_carries_the_findings_and_says_the_work_starts_from_the_candidate`,
  `an_unseeded_producer_brief_is_a_base_snapshot_without_a_retry_section`,
  `reader_briefs_carry_the_earlier_reading_corrections_and_the_discard_notice` (`briefs.rs`).
- **Alternatives:** (a) Always start from the base (the status quo): repeats passing work. (b) Always start from
  the rejected candidate: a failed check or an unmet behavior criterion may come from the code itself, so a clean
  start is safer, and a failed or interrupted job has no candidate to inherit. (c) Ask a model whether the
  rejection is content-only: the records already hold the verdict, and a call adds cost and nondeterminism. (d)
  Replay the candidate's change list onto a newer base: can conflict; left for later. (e) The rule above (chosen).
- **Earlier text:** Any CHANGELOG or decision text that says a retry always starts from the base, or that the
  attempt's changes are discarded for every retry, is superseded by this decision. That includes the discard
  notice described in D82, which now holds for every rejection except the one this decision names; the reader
  never sees the changes either way.
- **Tradeoff:** A rejection with no unmet criterion (for example a blocker finding alone) has an unknown cause and
  restarts from the base. A content criterion that depends on wrong code is still seeded from the old candidate;
  the new candidate is fully verified, so a wrong start is caught, not landed.
- **Reversal cost:** Low. Make `tree_retry_seed` return `None`; the snapshot variant and brief section go unused.
- **Provenance:** read: `run.rs`, `reading.rs`, `briefs.rs`, `snapshot.rs`; measured: `cargo test --locked -p
  athena-git seed`, `cargo test --locked -p athena-context`, `cargo test --locked -p athena-core --lib --
  only_a_rejection the_seed_is_found`, `cargo test --locked -p athena-cli --test retry`, `cargo fmt --all
  --check`, `cargo clippy --all-targets --locked -- -D warnings`, and `cargo test --locked --no-fail-fast` on
  the workspace, which had two failures caused by this change (the log's own backtest, and a lifecycle test whose
  retry wrote the same content as the seeded tree and so failed as an empty candidate). Both were fixed and only
  those two tests were rerun, and passed. The saving itself (time and cost of a seeded retry) is not measured.

## D118 · A request carries a priority that the plan orders by before rung and age

- **Case:** `athena plan` ordered requests only by dependencies, rung and age, so a drain worked the oldest first
  however much a newer one mattered. On 2026-10-24 the records-history cutover (D111 job 7) sat behind about 30
  older requests (the count is from the request, not measured here).
- **Decision:** (1) `Priority` (high, normal, low; high sorts first) in `plan.rs`, a field of `PlanEntry`. (2)
  `Priority::from_text` reads the first line that, trimmed, is `Priority:` and then exactly `high`, `normal` or
  `low`, in any case; anything else, or no line, is normal. `reading::plan_entry` and `status::job_line` both use
  it. (3) `Plan::build` gives each item an effective priority: its own, raised to the best priority of anything
  that depends on it. Each turn of the loop takes only the ready items (every dependency done) with the best
  effective priority, sorted by rung then age. Dependencies stay strictly first; a high item's prerequisites run
  before unrelated older normal items. With no priority set every item is normal, the wave is the whole ready set,
  and the order and groups are what they were. (4) `athena plan` prints a `priority` line for each item;
  `athena status` adds `priority high` or `priority low` to a request line and shows nothing for normal.
- **Callers and writers touched, with the covering test:** `Plan::build`:
  `a_newer_high_priority_item_comes_before_older_normal_ones`,
  `dependencies_win_over_priority_and_pull_their_prerequisites_forward`,
  `without_priorities_the_order_is_rung_then_age` (`plan.rs`). `Priority::from_text`:
  `priority_is_read_from_a_line_in_the_words`. `reading::plan_entry`:
  `a_priority_line_in_the_request_sets_the_plan_priority`. `display::plan` and `display::status`:
  `plan_prints_order_groups_details_and_flagged_items_and_says_so_when_nothing_is_open` (`tests/drain.rs`),
  `status_lines_show_a_non_normal_priority_and_the_plan_item_always_shows_one` (`display.rs`).
- **Alternatives:** (a) A field set by a command (for example `athena priority <job> high`): needs a new command
  and a record schema, and the owner would have to run it after submitting; the words already travel with the
  request. Left for later. (b) The words in the request (chosen): no schema, visible in the request, works with
  `athena ask`. (c) Sort priority only inside a ready wave: a high item with any dependency would land behind
  every older normal item in earlier waves, which is the cutover case. (d) Pick one highest-priority ready item
  at a time: needs the grouping code rewritten. (e) Priority after rung: the cutover would still wait behind older
  higher-rung work. (f) A numeric priority: more surface, no stated need.
- **Tradeoff:** A typo such as `Priority: urgent` reads as normal, so a request can be silently unprioritised;
  that is safer than reordering the queue on a guess. Mixed priorities make smaller parallel groups.
- **Reversal cost:** Low. Remove the field and the filter in `Plan::build`.
- **Provenance:** read: `plan.rs`, `reading.rs`, `status.rs`, `display.rs`, `drain.rs`; measured: the tests named
  above under `cargo test`.

## D119 · The records-history cutover: import at C0 when the cutover job lands, and a catch-up that repeats it

- **Case:** D111 moves history to the `athena/records` branch. Build jobs 2 and 5 gave a one-commit importer
  (`records_import`) and a legacy rule (`check_legacy`, `check_attribution_with_legacy`) that take `C0` as a
  parameter, and nothing chose `C0` or ran either. The history check, required in CI as "the full history", still
  judged every commit by its trailers.
- **Decision:**
  1. **Which job.** `athena.toml` `[history]` gains an optional `cutover_job`, the id of the job that is the
     cutover. It is set to job 20261025-001232-vesh, the job that adds it. Unset, nothing below happens.
  2. **C0.** `C0` is the `host_commit` of the landing record on `athena/records` that lands that job (a landing
     lands a job when one of its commits names it or the intent it cites does). Nothing else chooses it.
  3. **Which configuration names the job.** The landed commit's `athena.toml` for the land path
     (`cutover_job_for(host_commit)`), and the fetched tip of the default branch for the catch-up. Never the
     checkout a landing starts from: the job that adds the setting starts from a checkout that lacks it. The
     built-in configuration is not consulted.
  4. **Import at C0.** `athena land --pr`, after the landing record, calls the `LandingRecords::cutover` hook.
     `GitLandingRecords::run_cutover` imports `records/` at `C0` with `import_at_cutover`, which appends one
     commit to the remote records tip: the files, `import-manifest.json`, and the legacy-exempt record. The
     strict `import_records` (empty branch only) is unchanged; `verify_cutover_import` is the same self-check
     limited to `records/` and the manifest, because the landing is already on the branch. Failure is a warning on
     the landing and never undoes the merge.
  5. **Legacy-exempt record.** Built by `legacy_exempt_record` from `[history] exempt` of `athena.toml` at `C0`
     (six entries and 02837e0, each with its reason) and written to `legacy-exempt.json`. It goes in the import's
     own commit, so the branch never shows the import without it.
  6. **Catch-up.** `Athena::try_reconcile`, the step `athena land` and `athena status` run first, calls
     `cutover_catch_up` after repairing landing records. It runs the same routine, and each record is written only
     when its file is missing (`import-manifest.json`, `legacy-exempt.json`), tested on the freshly fetched remote
     tip. A second run writes nothing, and a branch with the import but no exempt record gets only the exempt
     record. Its lines appear in the reconcile output.
  7. **The history check.** `check_history` takes the new path only when the records branch **shows** `C0`: a
     landing for the cutover job and an import manifest naming that landing's host commit, with `C0` an ancestor
     of the tip. Then commits up to and including `C0` are judged by the old rules with the exempt list from the
     legacy-exempt record, and commits after `C0` only by the attribution check against records, so a later
     commit with no trailer passes. Findings are reported as `job-records` violations (no new rule). Gitleaks
     still runs over every commit.
  8. **Before C0.** With no `cutover_job`, no records branch, no landing for the job, or a landing with no
     manifest yet, `check_history` is `check_history_with_exempt(None)`, exactly today's check; the last case adds
     a note saying the cutover is pending, and the CLI prints it. The merge triggers CI before the landing and
     import exist, so keying on the manifest keeps the required check from going red in that gap.
  9. **CI.** The job keeps its name, "the full history". It fetches `athena/records` before the check, with the
     token kept (`contents: read`, as the attribution job does). A pull request does not fetch it: its commits
     cannot be named by a landing before they merge, so its head is judged by the old rules, as before.
  10. **Trailers.** Commit-message trailers are still written. Ending them is a later job.
- **Callers and writers touched, with the covering test:** `check_history`:
  `a_commit_before_c0_is_judged_by_the_old_rules_and_one_after_only_by_records`,
  `a_commit_after_c0_that_no_landing_names_is_flagged_by_attribution`,
  `with_no_cutover_job_the_check_is_unchanged_even_when_records_show_a_landing`,
  `before_the_landing_record_exists_the_check_is_unchanged`,
  `a_landing_without_its_import_keeps_the_old_rules_and_says_the_cutover_is_pending` (`history.rs`).
  `land_pr` hook and `run_cutover`: `cutover_land_imports_at_c0_and_writes_the_legacy_exempt_record`,
  `a_land_whose_config_names_no_cutover_job_writes_no_import`, `cutover_job_is_read_from_the_commit_given_not_the_checkout`
  (`gh.rs`). `try_reconcile`: `catch_up_imports_at_c0_and_writes_the_legacy_exempt_record_then_writes_nothing`,
  `catch_up_writes_only_the_legacy_exempt_record_when_the_import_is_already_there` (`reconcile.rs`).
  `History::cutover_job`: `cutover_job_is_optional_and_the_repo_config_names_the_cutover_job` (`config.rs`).
- **Alternatives:** (a) Activate on the landing record alone: the required check is red from the merge until the
  import is written, and for as long as no newer binary runs the catch-up. Rejected for the manifest key. (b) Read
  `cutover_job` from the checkout at land time: cannot work for the landing that adds it. (c) Import before the
  landing: `C0` is the landing's host commit, unknown until then. (d) Relax `import_records` to accept an existing
  branch: changes tested refusals. (e) A new `Rule::Attribution`: touches `lib.rs` and its exhaustive matches for
  no gain. (f) Run the catch-up from `athena land` and `athena status` separately: the shared reconcile step
  already exists.
- **Tradeoff:** After `C0`, the content, invariant and prediction checks no longer run on main's commits; the
  attribution check and gitleaks do. That is the request's intent and narrows coverage. A cutover whose import
  fails stays on the old rules, with a pending note, until `athena status` or `athena land` finishes it. A pull
  request in CI is judged by the old rules, and a person running `athena check --history` on a branch with a local
  records branch is judged by records.
- **Reversal cost:** Low before the landing: remove `cutover_job`. After it, the import and exempt record stay on
  the append-only branch; removing `cutover_job` from `athena.toml` returns the check to the old rules.
- **Provenance:** read: `records_import.rs`, `legacy.rs`, `attribution.rs`, `history.rs`, `gh.rs`, `reconcile.rs`,
  `ci.yml`; measured: the tests named above under `cargo test`. Not measured: a run against the real repository.

## D120 · History tests share one fixture, built only through Athena's real writers

- **Case:** Job 20261025-022144-emm8 and its two earlier attempts built the records-history fixture by hand, and
  the history it made did not match what the writers produce, so tests passed on a shape no repository has. The
  trailer job and job 7 part 2 need the same history.
- **Decision:** `athena_core::test_support` (compiled for tests and for the `test-support` feature, which only
  `athena-cli`'s dev-dependencies turn on) builds a scratch repository with a bare remote: a bootstrap commit, one
  job read, dispatched, verified and landed by `ask` and `go` (trailers, no landing record), then the cutover job
  landed through `gh::land_pr` with the real records sink, remote and content check, and only the host faked. That
  writes the landing intent, the landing record, the import with its manifest and the legacy-exempt record.
  `tests/common/mod.rs` of `athena-cli` supplies the capabilities and scripts (`cutover_fixture()`,
  `athena_check`), and `tests/cutover_fixture.rs` pins the shape and runs `athena check --history` and
  `athena check --attribution`. A history test builds on this fixture and does not hand-build commits or records.
- **Alternatives:** (a) Script the `gh` REST calls through `Athena::land_pr`: many endpoints to imitate, and the
  records are written by the same sink either way. (b) Copy the fixture into each crate's tests: copies drift.
  (c) A separate test-support crate: a new workspace member for one module.
- **Tradeoff:** Building the fixture runs two whole jobs against the fake agents (about 5 to 10 seconds), and a
  change to the writers can change the fixture's shape; that is the point, and the shape test is where it shows.
  The fake host's squash message is title and body only, without the "(#n)" suffix a real host adds.
- **Reversal cost:** Low. Delete the module, the feature, the dev-dependency and the test file.
- **Provenance:** read: `gh.rs`, `pr.rs`, `run.rs`, `attribution.rs`, `legacy.rs`, `history.rs`; measured:
  `cargo test -p athena-cli --test cutover_fixture`.

## D121 · The 'fmt, clippy, tests' job reuses its own earlier pass for unchanged governed content

- **Case:** Landing waits on the 'fmt, clippy, tests' job. Measured landing median before this change: 15.4
  minutes over 33 jobs, 2026-10-23 to 2026-10-25 (from the job records). The job reruns
  setup, clippy and the whole suite even when the governed content is byte-identical to a tree that already
  passed (a records-only push, an owner-path edit, a rerun).
- **Decision:** `cargo run -p xtask -- fingerprint` prints `athena_git::attrs::fingerprint(git, HEAD, HEAD)`: the
  governed-content fingerprint athena-gate and `land` already use, which ignores `records/` and owner paths. In
  `ci.yml`, right after checkout and before any setup, the job builds xtask with the runner's own stable cargo
  (into a separate target directory), computes the fingerprint and restores `ci-pass/` from `actions/cache` under
  `ci-pass-<fingerprint>`. `xtask ci-cache check` answers skip only if the restored `ci-pass/passed` marker exists
  and names that fingerprint, so a hit on an empty or foreign entry does not skip. On a skip, a report step writes
  the fingerprint and matched key to the log and step summary, and the restores, setup, checks and shared saves
  are skipped. Otherwise the full job runs; after the checks step succeeds, `xtask ci-cache mark --outcome
  <outcome of the checks step>` writes the marker (only for `success`) and `actions/cache/save` stores it under
  the fingerprint key. A failed or cancelled run writes nothing, so absence means 'not passed'. The save runs on
  pull-request branches too: GitHub scopes a cache to the branch that saved it, so a pull request's entries serve
  only later runs on that branch, and the toolchain, registry and target caches stay saved only from the default
  branch. Tests: `xtask/tests/fingerprint.rs` (fingerprint unchanged by `records/` and owner-path changes,
  changed by a governed change; `ci_cache_*` for miss, foreign marker, failed run, pass then hit, report) and
  `the_checks_job_looks_up_its_earlier_pass_before_setup_and_skips_on_a_hit` and
  `the_pass_is_marked_and_saved_only_after_the_checks_and_the_shared_caches_stay_default_branch_only` in
  `xtask/tests/policy.rs` (step order and conditions of `ci.yml`). The xtask to athena-git edge is added to
  `docs/architecture.md`; athena-git stays a leaf.
- **Alternatives:** (a) Skip on the `cache-hit` output alone: a hit does not prove the entry is a pass, and the
  logic cannot be tested outside Actions. (b) Store a pass or fail status in the entry: a failed run should leave
  nothing, and absence cannot be misread. (c) Save the pass entry only from the default branch: pull-request runs,
  which are the landing case, would never reuse it. (d) Copy the fingerprint algorithm into xtask, or call the
  `athena` binary: the copy drifts from the gate's rules, and the binary is not installed before setup, which is
  what a skip avoids. (e) Hash the whole tree or `git diff` against the base: records-only and owner-path changes
  would force a full run. (f) A merge queue or a path filter on the workflow: a path filter cannot tell governed
  from owner paths, and a required job that does not run blocks merging.
- **Tradeoff:** A miss now pays for a cold xtask build before setup (not measured here). A cached pass is trusted
  as long as its fingerprint matches: it covers the governed files, including `ci.yml` and `rust-toolchain.toml`,
  but not the runner image or a newly published dependency version outside `Cargo.lock`, and a flaky test that
  passed once is reused. Entries are immutable per key, and a rerun after a pass hits the entry instead of saving.
- **Reversal cost:** Low. Remove the new steps and conditions from `ci.yml`, the `fingerprint` and `ci-cache`
  commands and the xtask to athena-git edge.
- **Provenance:** measured: the 15.4 minute median over 33 jobs (2026-10-23 to 25) from the job records; the
  tests above under `cargo test -p xtask`; read: `attrs.rs`, `ci.yml`, GitHub's cache scoping rules. Not measured:
  the landing median after this change, the cold xtask build time on a runner, and a real run of the workflow;
  the after-figure is deferred to a later measurement. This is part A1 of a larger speed-up; the early push of
  the candidate is a separate job.

## D122 · Priority gains `urgent` and a priority record; the log's append-only rule gets a test

- **Case:** Plan order knew `high`, `normal` and `low`, read only from a `Priority:` line in the request's words.
  A request already queued could not be moved without rewriting it, and nothing let the reader say that a request
  makes Athena faster. The first attempt at this change also inserted its decision in the middle of
  `docs/decisions.md`, which broke D121 and shifted every line number in `docs/decision-links.toml`; nothing
  checked the log's structure, so the damage was found late.
- **Decision:** (1) `Priority::Urgent` sorts before `High`; `Priority: urgent` parses. A dependency still comes
  before its dependent, and a prerequisite takes the best priority of what needs it, as before. (2) A new record
  kind `athena.priority/1` (`<job>/priority-<n>.json`: `n`, `at`, `priority`) is appended by `athena priority
  <job> <level>`. It is accepted only for a queued request and only for `urgent`, `high`, `normal` or `low`; the
  request record is never touched. `JobRecords::priority()` is the one place that resolves priority: the latest
  priority record, else the request's `Priority:` line, else urgent when the latest reading has an
  `urgent_reason`, else normal. Plan (`reading::plan_entry`) and status (`job_line`) both call it, so they cannot
  disagree. (3) The reader's output gains `urgent_reason` (null, or a reason); `Reading` records it, optional and
  absent in older readings. The rule for marking a request urgent (it makes Athena faster or cuts wasted time:
  failed or rejected attempts, planning stops, timeouts, redo-work retries, thrash, duplicated checks; a reason is
  required) is the field's description in the reading schema (`outputs.rs`), because the reader set is at its
  2000 token budget and `reader.md` must not grow. The fake reader marks requests that name speed-up words.
  (4) A test in `crates/athena-cli/src/decisions.rs` parses `docs/decisions.md` into `## D<n> · ` entries and
  checks that each has a Provenance bullet, that ids are unique and ascending, and that the first 230046 bytes
  (the log through D121) hash to a pinned SHA-256, so an edit or insertion before the end fails and only appending
  passes. Appending D122 needed no change to `docs/decision-links.toml`.
- **Alternatives:** (a) Append a line to the request text, or rewrite `request.json`: records are append-only and
  the request is the user's words verbatim. (b) Reuse the correction or intervention records: a correction
  triggers a new reading and an intervention counts against the job's score, and neither means 'work this sooner'.
  (c) Compute priority separately in plan and in status: the two drift, and a user would see an order that status
  does not explain. (d) Put the urgent rule in `reader.md`: the reader set would pass 2000 tokens and the budgets
  test would fail. (e) Let the reader's `urgent` override a `Priority:` line in the words or a priority record:
  the user's own choice must win over a model's guess. (f) Allow a priority record on any open job: a read job is
  already planned and may be running, so only the queue is reordered. (g) Check the log with `git show` against a
  base commit in the test: the base is unknown when tests run in a snapshot; a pinned prefix hash needs no git.
  (h) Check structure only: an edit to an old entry would pass.
- **Tradeoff:** The pinned length and hash must be raised by hand in the test each time an entry is appended
  and the test's constants are advanced to cover it; the test prints the actual hash when it differs, but a person
  decides whether the change is legitimate. A reader that over-marks urgent jumps the queue, since a reading's
  urgency counts when the words and the user say nothing. The fake reader's trigger words are a stand-in for a
  model's judgment, and the reason a model gives is not checked beyond being non-empty.
- **Reversal cost:** Low to medium. Remove `Urgent`, the priority record kind and command, and the reading field
  (old records parse without it); records already written would need to stay readable, so the record kind would
  remain in the parser. The log test can be deleted independently.
- **Provenance:** stated: the request for an urgent level, a command that records a priority without rewriting
  the request, and a test that guards the log's structure after the earlier attempt damaged it. Read:
  `plan.rs`, `store.rs`, `status.rs`, `reading.rs`, `outputs.rs`, `reader.md`, `budgets.rs`, `docs/records.md`.
  Measured: `cargo test` for the tests named in the CHANGELOG entry. Not measured: how often a real reader marks
  a request urgent, or whether urgent requests then run faster.

## D123 · A system-facts file goes into the planner and critic briefs, with a drift test on its budgets

- **Case:** The planner and critic plan and judge a change without seeing how Athena runs: the host merge
  rules, what a producer's snapshot holds, the prompt budgets, the request format `athena plan` parses, where
  records live. Reading the code does not show these, and plans and critiques have missed them.
- **Decision:** (1) `docs/system-facts.md` lists those facts briefly, each with its source. Where only the user's
  request is the source, the file says so. (2) `athena-context` embeds it as `briefs::SYSTEM_FACTS`
  (`include_str!`), and `planner_brief` and `critic_brief` add it whole as a "System facts" section after the
  reading. Tests in `briefs.rs` check both briefs carry it, that each fact has a source, that it holds no
  email-like text and no banned word, and that it stays under 5000 bytes. (3) The file records each set's size and
  budget as `- budget <set>: <size> of <budget>` lines. `system_facts_budgets_match_computed` in
  `crates/athena-cli/tests/budgets.rs` compares them with the computed values, and
  `system_facts_drift_is_rejected` shows a doctored size, budget, missing set or extra set is refused. (4) The
  banned words are not listed; the file names `boundary_words()` in `xtask/tests/policy.rs`. (5) Prompt budgets and
  the planner and critic frames are unchanged: the briefs sit outside the budgeted sets.
- **Alternatives:** (a) Read the file at run time: a run-time copy has no `docs/` and may not match the binary.
  (b) Put the facts in the planner and critic frames: they would spend the fixed budgets. (c) Record per-capability
  sizes: longer, and the request asks for a short file. (d) List the banned words: the scan would flag the file.
- **Tradeoff:** Every planner and critic call now carries the file (about 5000 bytes at most, set by the test),
  and any prompt edit that moves a size fails the drift test until the line is updated by hand. Two facts rest on
  the user's request and not on code that was found: the plain copy for reader, planner and critic, and the
  refusal of an SSH remote at admission.
- **Reversal cost:** Low. Remove the const, the section and the two tests; the file can stay as documentation.
- **Provenance:** stated: the request of 2026-10-25 (the file, its facts, the brief inclusion and the drift test).
  Read: `briefs.rs`, `lib.rs`, `budgets.rs`, `plan.rs`, `reading.rs`, `gh.rs`, `ci.yml`, `records-history.md`.
  Measured: sizes from `cargo test -p athena-cli --test budgets`. Not found: code that refuses an SSH remote.

## D124 · The producer deadline rises from 1800 to 3000 seconds

- **Case:** A producer that reaches its deadline is stopped and all its work is lost. Six producer runs since
  2026-10-24 hit the 1800 s deadline (`producer_timeout_s` in `athena.toml` `[budget]`). The request names five:
  jobs 20261019-013309-nvbb, 20261023-234149-jcd2, 20261024-140624-ewbs, 20261025-034731-2am0 and
  20261017-044405-4zcq. The sixth, the one before nvbb, is not named. The request reports that several were doing
  legitimate work whose targeted test builds take 5 to 10 minutes each; this is reported, not measured here.
- **Decision:** `producer_timeout_s` is 3000. No other budget value changes; `verifier_timeout_s` and
  `check_timeout_s` stay as they were. No code changes.
- **Alternatives:** (a) Split jobs into smaller ones so each fits in 1800 s: queued, not built here. (b) Make
  the test suite faster so targeted builds take less time: queued, not built here. (c) Keep a producer's work when
  it times out, so a deadline costs time and not the whole result: queued, not built here; it needs code in
  `crates/`. (d) Leave the deadline at 1800 s: runs doing legitimate work keep being lost.
- **Tradeoff:** A run that hangs now holds its slot and spends money for up to 1200 s longer before it is
  stopped. The new value, 3000 s, is a choice sized to the reported 5 to 10 minute builds, not a measured need.
  Whether it fits within the per-job cost cap was not checked.
- **Reversal cost:** Low. Set `producer_timeout_s` back to 1800 in `athena.toml` and run `cargo test --locked`.
  Proposed signal, not measured: reverse it if the three alternatives land, or if runs that hit the deadline
  still hold no usable work after the raise, or if cost per job rises with no fall in lost runs.
- **Provenance:** stated: the request of 2026-10-25 (the value, the failed jobs, the alternatives and the
  reversal). Read: `athena.toml`. Not measured: the build times, the sixth job, or the cost effect.

## D125 · CI runs a push only on main, so a pull request branch gets one run per commit

- **Case:** Taken from the request. On PR #185, `ci.yml` had `push:` with no branch filter, so each commit of a
  pull request branch ran the workflow twice: once for `pull_request` and once for `push`. The `pull_request` run's
  'fmt, clippy, tests' job reused the cached pass in 26 s. The two `push` runs of the same commit each ran the full
  16 minutes, because push runs use a different cache scope from pull request runs and miss that pass. The landing
  waited 17m51s for them. These timings were not re-measured here.
- **Decision:** `ci.yml` triggers a push run only for `main`: `push: branches: [main]`. `pull_request`,
  `workflow_dispatch` and the weekly schedule are unchanged, and so are the job names and the cache logic. A pull
  request branch now gets one run per commit, the `pull_request` run, in the pull request's own cache scope, and
  that run satisfies the required check 'fmt, clippy, tests'. Pushes to other branches, including `athena/records`,
  no longer start CI. `early_run_wait` in `crates/athena-core/src/gh.rs` matches the job name on the early commit
  and does not filter by event, so it still finds the `pull_request` run.
- **Alternatives:** (a) Remove `push:` entirely: nothing would run on main after a merge, so the shared
  default-branch caches would refresh only on the weekly schedule. (b) `branches-ignore:` with the pull request
  branch patterns: a new branch name would still run twice, so the rule is weaker than an allow-list. (c) Keep
  `push:` on all branches and add a `concurrency` group with cancel-in-progress: push runs would still start and use
  runners, and they would still sit in the push cache scope that misses the cached pass. (d) A `paths` filter on
  the push trigger: it does not remove the duplicate for code changes, which is the case in the request.
- **Tradeoff:** A branch with no pull request gets no automatic CI run on push; `workflow_dispatch` runs it on
  demand. A push to a non-main branch no longer shows a push run's result; the pull request run is the result that
  counts.
- **Reversal cost:** Low. Restore `push:` with no branch filter in `ci.yml`; the duplicate runs return.
- **Outcome (follow-up, not claimed):** Not observed before landing. After the next landing, check that its pull
  request shows one CI run per commit, and record the run count and the landing time here or in a later entry. Until
  then, the claim of one run per commit is not made.
- **Provenance:** stated: the request of 2026-10-25 (the PR #185 timings, the 17m51s landing wait, and the rule that
  the pull_request run satisfies the required check). Read: `.github/workflows/ci.yml`,
  `crates/athena-core/src/gh.rs` (`early_run_wait`, `wait_for_early_run`, `EARLY_RUN_JOB`). Not measured: the
  timings, and the outcome above.

## D126 · Secret scans of identical text are remembered, and a running check is polled sooner

- **Case:** The test suite scans the same text with gitleaks many times, and `run_check` slept a fixed 200 ms
  between polls, so every short check waited up to 200 ms after it had finished. Three earlier attempts (jobs
  20261025-190606-eebk, 20261025-202447-xgk9, 20261025-214509-y179) made these two changes and were rejected
  only for missing a fixed time target.
- **Decision:** (1) `Gitleaks::scan_text` keeps a process-wide memo of its successful results. The key is the
  gitleaks binary path, the generated configuration text and the exact scanned text, so different text or a
  different allow-list never shares an entry. Texts over 64 KiB are not remembered, the memo is cleared at 256
  entries, and a failed scan is never stored. (2) `run_check` polls after 5 ms, doubling each time up to the
  old 200 ms, and never sleeps past the deadline. Completion, deadline and kill-switch handling are unchanged.
  Tests: `the_text_memo_returns_what_a_fresh_scan_returns_and_never_another_texts` and
  `the_poll_schedule_detects_fast_and_slow_completion_and_a_timeout`. No existing test was changed.
- **Timings (measured on this job's machine, 2026-10-25):** Method: `cargo test --locked --quiet` run once
  per variant on an already built tree, and the `finished in` times that cargo test prints for each test
  binary were added up. This sums test execution time per binary and leaves out build time and the gaps between
  binaries; there is no stopwatch in this job's tools, so it is not a wall clock reading. The "before" variant
  was the same tree with the two changes switched off (the memo bypassed, the first poll delay set back to
  200 ms), restored afterwards. Result: **about 651 s before, about 392 s after** (all tests passed in both
  runs, none removed, ignored or filtered). One run each, so there is run-to-run noise; the largest gains are
  in the binaries that run many checks and scans (for example 172.5 s to 87.6 s, and 78.3 s to 35.9 s).
  Prior measurements from the earlier attempts, not this job's: Athena's test check took 444 to 466 s after
  the changes against about 720 s before.
- **Alternatives:** (a) Adopt `cargo nextest`: rejected. A prior measurement (not this job's) was 584 s against
  673 s for `cargo test`, a smaller gain than these two changes, and it adds a tool and a different runner to
  the governed checks. (b) Key the memo by a hash of the text: rejected, a collision could return the wrong
  findings. (c) A fixed 10 ms poll: rejected, it adds wakeups on long checks.
- **Tradeoff:** The memo holds findings, which may contain secrets, in process memory for the life of the
  process; they are never written out, and the memo is bounded. More wakeups happen in the first second of a
  check. The timings are single runs summed per binary, so treat the gain as approximate.
- **Reversal cost:** Low. Remove the memo and restore the fixed sleep.
- **Provenance:** stated: the request. Measured: `cargo test -p athena-gate secrets` and
  `cargo test -p athena-core checks` pass; the before and after times above (summed per-binary times, one run
  each). Not measured: true wall-clock time including build.

## D127 · A scope guard (Artemis, with Demeter's cost view) weighs improvement work and watches for thrash (accepted)

- **Status:** accepted, decided by the brain under Sri's delegation (BRIEF.md addenda of 2026-10-23 and
  2026-10-25), with two changes to the proposal: (1) escalations in design section 8 ("Goes to Sri") go to
  whoever holds Sri's delegation, and to Sri only for what the brief reserves to Sri; (2) the build order
  starts with jobs 1 and 5 (rules only), before the value scoring and the model scorer. Job 1 (line grouping
  and signals T1 to T5, `crates/athena-core/src/scope_guard.rs`) is built; the design is
  [`docs/design/scope-guard.md`](design/scope-guard.md).
- **Case:** The BRIEF.md addendum of 2026-10-25 asks for a role responsible for ensuring Athena does not
  rabbit-hole into unnecessary work, while learnings still go back into the system. The request cites, as
  supplied by it and not checked here: the trailer job (three rejected attempts, about $11 before the split),
  about 80 minutes lost to a prompt-budget trap, 49 open requests of which many were done or superseded, and the
  test-suite speedup (three rejected attempts, about $9 and 4 hours, each a real gain but rejected for a time
  target set without a measurement; D126 records the work that landed).
- **Decision (proposed):** Artemis (BRIEF.md pantheon row "Boundaries") owns a rules-first scope guard; Demeter
  ("Sustainability") supplies the cost side of its test; Hestia stays knowledge and does not gate work. Before
  work is queued, a value record (failure class, goal or need, frequency, each with a source) is weighed against
  expected dollars and wall time, giving queue, merge, defer or drop. Running lines are watched by five
  numeric signals (retries, plan growth, cost against forecast p90, the same criterion rejected twice, wall
  time), all estimates to be tuned. Code decides the signals and the table; a model only scores inputs and may
  only move a decision toward asking Sri. On its own the guard may defer, merge exact duplicates, and pause
  (never kill) a line; dropping, re-scoping and governance changes go to Sri through the steward channel.
  Learnings work has a protected quota, proceeds on doubt, and can be appealed. The build is ten small jobs.
- **Alternatives:** (a) Demeter owns it: rejected, cost alone cuts cheap but pointless work and misses repeated
  rejection. (b) Hestia owns it: rejected, it blurs capturing learnings with throttling them. (c) Model-only
  judgment: rejected, costly, not reproducible. (d) Rules only: rejected, cannot tell if work is done or serves
  a failure class. (e) A dollar cap only: rejected, the speedup attempts were each cheap.
- **Tradeoff:** A new check adds some latency and may hold work that was worth doing; default-to-proceed, the
  quota, the appeal path and a keep rule bound that. All thresholds are estimates until measured.
- **Reversal cost:** Low before the build (this entry and the design only); low after it, since the guard only
  defers and pauses and can be switched off by the keep rule.
- **Provenance:** stated: the request of 2026-10-25 and its figures. Read: BRIEF.md pantheon table and relay note,
  `docs/design/job-planning.md` section 9, `docs/design/roles-and-ladder.md`, D125 and D126. Not measured: every
  figure from `records/`, and every threshold.

## D128 · A retry also starts from the rejected candidate when only documentation findings blocked it

- **Case:** Job 20261025-034452-wqp8 passed every check and was rejected for one major finding: a decision
  inserted inside another in `docs/decisions.md`. No criterion was unmet, so D117's rule did not apply and the
  retry redid about 30 minutes of code from the base.
- **Decision:** `qualifies_for_tree_retry` keeps every D117 gate (rejected, candidate with commit and tree, no
  violations, every check passed, no reading mismatch, no behavior criterion unmet or unseen). Past those, it
  qualifies either on D117's rule (unmet criteria, all content) or, with no unmet criterion, when at least one
  blocker or major finding exists and every one of them is content-only. `finding_is_content_only` (in
  `verify.rs`) reads the paths in `location` (tokens split on whitespace, commas and semicolons, with
  `:line-line` and `#anchor` removed), and only when `location` is absent the paths named in the summary and
  evidence. Content-only means every path is under `docs/`, ends in `.md`, `.markdown` or `.txt`, or is named
  CHANGELOG*. No recognizable path, or any code or configuration path, is not content-only. Minor and nit
  findings are ignored. No record field changed. Tests: `docs_only_blocking_finding_retries_from_the_candidate_and_anything_else_from_the_base`,
  `tree_retry_seed_docs_only_carries_the_docs_finding` and `finding_is_content_only_when_every_cited_path_is_non_code`.
- **Alternatives:** (a) A path-kind field on findings: rejected, it changes the record schema. (b) Match only
  `docs/`: rejected, it misses CHANGELOG and README findings. (c) Treat a missing location as content-only:
  rejected, it could resume from a candidate with a code defect. (d) Always scan prose as well as `location`:
  rejected, prose names code files in passing.
- **Tradeoff:** A path-based guess can call a finding docs-only when the real fix needs code (a docs finding that
  says a described behavior is wrong). The new candidate is verified in full, so the cost is one more retry.
- **Reversal cost:** Low. Remove the second branch of the rule.
- **Provenance:** stated: the request. Read: `reading.rs`, `verify.rs`, D117. Measured: `cargo test -p athena-core`
  for the tests above.

## D129 · Hestia, the continuity role, runs a rules-first sweep with Hades's cleanup folded in (accepted)

- **Status:** accepted, decided by the brain under Sri's delegation (BRIEF.md addenda of 2026-10-23 to
  2026-10-26). Job 1 of the build plan (the sweep skeleton, the findings record and the trigger) is built; jobs 2
  to 10 are not queued. The design is [`docs/design/hestia.md`](design/hestia.md).
- **Case:** The BRIEF.md addendum of 2026-10-25 asks for something that sanity checks the system and keeps it
  neat and clean. The request cites, as supplied by it and not checked here, eight things that went unnoticed:
  queued requests already done or superseded; leftover branches, worktrees and build caches (a cache filled the
  disk on 2026-10-23); checkpoints never pushed; an installed binary older than its source; prompt budgets
  nearly full; a keep rule nobody evaluated; `athena propose` never run; docs that no longer match the code.
- **Decision:** Hestia (BRIEF.md pantheon row "Continuity") runs a periodic sweep. Code checks the
  six plain facts; a model only judges whether a queued request is done and whether a doc still means what the
  code does, and its output is a report. Hestia fixes only through small jobs in the normal pipeline, and
  deletes only what is provably Athena's own and merged; everything else is a work item. She does not gate work
  (D127). Estimated budget: $0.50 and 10 minutes per model sweep, $2 and 1 hour per week; stop at the cap and
  report what was skipped. Findings are measured by resolved problems, time to resolution and a weekly spot
  check; an empty list is reported with the checks that ran. Hades's cleanup is a "retire" check group inside
  Hestia, splitting out when rollback or deprecation work exists or cleanup exceeds half of findings over four
  weeks. The build is ten one-producer jobs, deterministic checks first.
  **Trigger, settled by job 1:** an explicit command. `athena hestia sweep` runs the checks and records the
  report as an `athena.hestia-sweep/1` record (`records/hestia-sweeps/<YYYY-MM>/<id>.json`); `athena hestia last`
  prints the newest report. A check that fails to run becomes a finding for that check, so it never looks clean.
  The skeleton ships no checks; the checks of the design's rows 1 to 8 are later jobs.
- **Alternatives:** (a) Model-only sweeps: rejected, costly, not reproducible, weak on plain facts. (b) Rules
  only: rejected, cannot tell if a request is done or a doc is wrong. (c) Separate Hades now: rejected, no
  rollback workload. (d) Fold into the D127 scope guard: rejected, it blurs tidying with throttling work.
  (e) Direct edits by the sweep: rejected, skips verification. (f) Report only: rejected, tidying piles up.
  Trigger alternatives: (g) A hook at the end of `athena drain`: deferred, not rejected; it puts a report-only
  role on the work path and slows every drain, and it can call the same function later. (h) A timer or daemon:
  rejected for now, Athena has no background scheduler and building one is out of scope. The command is
  testable and keeps Hestia off the path of work (D127).
- **Tradeoff:** A sweep adds some cost and a few small jobs, and a check can be wrong; the spot check, the cap on
  open fix jobs and report-only for anything uncertain bound that. Every threshold is an estimate.
- **Reversal cost:** Low before the build (this entry and the design). Low after, since the sweep only reports
  and opens small jobs and can be switched off.
- **Provenance:** stated: the request of this job and its figures. Read: BRIEF.md pantheon table and the
  2026-10-25 addendum, D127 and `docs/design/scope-guard.md`. Not measured: every figure from `records/`, and
  every threshold and budget.

## D130 · Hermes owns the craft of context efficiency, with Hestia keeping it (accepted)

- **Status:** accepted, decided by the brain under Sri's delegation (BRIEF.md addenda of 2026-10-23 to
  2026-10-26). Job 1 of the design (the size and touch report) is covered by the code-health check (request
  20261026-042558-5p65 and its retry). Jobs 2, 3 and 5 are not built. The post-mortem field, the
  planning-stopped marker and the retry findings (job 4) are built. The design is
  [`docs/design/context-engineer.md`](design/context-engineer.md).
- **Case:** The BRIEF.md addenda of 2026-10-25 and 2026-10-26 ask that the context given to agents be sufficient
  and good, and that Athena write for agents, with a role that owns the craft. The request cites, as stated and
  not checked here: critics kept finding missed callers in `gh.rs` and `produce_and_verify`; 7 retries lost an
  earlier verifier's findings; planning stopped on facts no file stated. Measured at the base commit: `gh.rs`
  is 5,276 lines, `produce_and_verify` spans 737 lines (the request says 724), this file was 3,261 lines
  (the request says 3,231), and the reader prompt is at 1997 of 2000.
- **Decision:** Hermes owns the craft: conventions for file and function size, one concern per
  module, short indexed docs with one fact in one place and a question-to-file map, and what agents are given.
  Hestia keeps it through her sweep, which stays non-gating (D127). The post-mortem is an extension of the
  existing introspection record, not a second record: it covers rejected, failed and planning-stopped jobs, and
  adds the question "what context would have prevented it?" with a fixed outcome list. Additions to a prompt set
  above 95% of its budget must name what they displace. Restructuring is queued as ordinary requests, capped
  at 3 open (estimate), and the role edits nothing. The build is six one-producer jobs.
- **Alternatives:** (a) Hestia owns everything: rejected, she is a non-gating sweep. (b) A new named role:
  rejected, no evidence needs one. (c) Hermes owns part 2 only: rejected, file shape makes context cheap.
  (d) A separate post-mortem record: rejected, it duplicates introspection triggers and storage. (e) A free-form
  lessons file: rejected, it grows unread. (f) Direct edits by the role: rejected, skips verification.
  (g) Block jobs that touch oversized files: rejected, gating belongs elsewhere and would stall urgent work.
- **Tradeoff:** More checks and a few restructure jobs, and a prompt addition now costs a removal. Every
  threshold is an estimate; the cap, the report-only post-mortem and the first measurement job bound the cost.
- **Reversal cost:** Low before the build (this entry and the design). Low after, since the checks only report
  and queue requests, and can be switched off.
- **Provenance:** stated: the request of job 20261026-043431-kgrm and the figures marked above. Read: BRIEF.md
  pantheon table and the addenda, `docs/design/hestia.md`, D127, D129, `introspect.rs`, `job-planning.md`.
  Measured: line counts and budget ratios at the base commit. Not measured: every figure from `records/`, the
  code-health check (5p65) and Jev checks (zc0v), which are not in the snapshot, and every threshold.

## D131 · Jev answers five code-health questions in shadow, on the existing client and scorer (proposed)

- **Status:** proposed. Not accepted; the build jobs are not queued. The design is
  [`docs/design/jev-code-health.md`](design/jev-code-health.md).
- **Case:** The request asks for typed Jev questions about code health. An earlier attempt was rejected for
  building a client, a fake and a scorer that already exist in `crates/athena-core/src/jev.rs` and
  `labeled.rs`. The deterministic measures (5p65) are not in the snapshot and are treated as assumed.
- **Decision (proposed):** Five questions (one thing or several, added coupling, module placement, god-object
  drift, duplicated logic) go to Jev in one batched call per landing, over a bounded state excerpt. Answers are
  recorded in a new shadow record and never read to decide anything. They are scored by later evidence (a
  flagged file breaks or churns; a recommended split lands and churn falls) through new rows in the existing
  `labeled.rs` scorer. The build is five one-producer jobs, each marked reuse, extend or new; none adds a
  client, fake or scorer. Per-call price range $0.000012 to about $0.00002; call counts and thresholds are
  estimates.
- **Alternatives:** (a) A new code-health client and scorer: rejected, duplicates tested code. (b) One call per
  question: rejected, about five times the calls. (c) Let findings gate landing from the start: rejected,
  contradicts shadow-only and D127. (d) Deterministic measures only: not rejected, they remain the base and the
  scoring reference; Jev is asked what numbers cannot say. (e) Label by human review: rejected, later breakage
  and churn are available without a person.
- **Tradeoff:** Evidence arrives slowly (a floor of 4 weeks) and few splits will occur, so some questions may
  never reach a verdict and are dropped at 12 weeks. Cost is small at the cited range.
- **Reversal cost:** Low. The record and rows are additive; switch off `ATHENA_JEV_SHADOW`.
- **Provenance:** Read: `jev.rs`, `labeled.rs`, `defaults-loop.md` price lines, D127, D129, D130. Not
  measured: landing counts, every threshold and total cost. 5p65 and zc0v are not in the snapshot.

## D132 · Code health is measured after every landing; a structural pass per breach and a design review every ten landings

- **Case:** Large files and long functions grew until a job failed on them. Nothing watched size, churn or the
  failures that cite a file, and no regular look at the shape of the code existed.
- **Decision:** `crates/athena-core/src/code_health.rs` measures every tracked Rust file under a `src/` directory
  after each landing, in `Athena::land_pr` (after the branch resync and the Pages watch) and in `note_finished`
  (for a landed job only; a nested run does it too, since it only queues requests).
  - **Thresholds.** A file is over when it has more than 2000 production lines (lines outside `#[cfg(test)]`
    modules), or a function of more than 200 lines, or more than 1500 production lines with 5 or more landings
    in the last 7 days.
  - **A landing** is a first-parent commit carrying both an `Athena-Job` and an `Athena-Verified-Content`
    trailer. Records-only commits carry only the first, so they and direct pushes do not count. Churn per file and
    the cadence below count landings this way.
  - **Structural pass.** For each file over a threshold, one request starting `Structural pass: <path>` is queued
    with the measured numbers. None is queued while a request with that first line is not closed.
  - **Baseline record.** `athena.code-health-baseline/1`, at `records/code-health/<YYYY-MM>/<id>.json`, holds the
    landing count when it was written. The first check writes one and queues no review. The latest baseline
    wins. Because it is a record in git, it survives a fresh state directory.
  - **Cadence.** When 10 landings stand beyond the latest baseline, a self-contained design-review request is
    queued through `Athena::queue` with a `Priority: high` line, and a new baseline is written. It lists the
    code-health table, the files most changed and most broken since the last review, the open structural-pass
    requests, and the recent rejections and planning stops, and asks for a short design note as a design-only
    job. No design-review role exists; running the pass is out of scope.
  - **Status.** `athena status` shows the table (lines, longest function, landings in 7 days, citations, limits,
    over) and the test suite's run time from the latest recorded test check, or `unknown`.
- **Buy versus build:** Function length is measured with `syn` 2 (features `full`, `parsing`, `visit`) and
  `proc-macro2` with `span-locations`, declared once in the root `[workspace.dependencies]`. Both were already in
  `Cargo.lock` through other crates. Hand-written brace counting was rejected: it breaks on braces in strings,
  comments and macros. A lint tool was rejected: it is an external program and cannot be reproduced in tests.
- **Alternatives:** (a) Count every first-parent commit as a landing: rejected, direct pushes and records commits
  would shift the cadence. (b) A counter file in the state directory: rejected, it double counts when both hooks
  fire and is lost with the directory. (c) Count outcome records: rejected, `land_pr` has not written one when the
  check runs. (d) Run the check at every status: not done; status measures but queues nothing.
- **Tradeoff:** The first run on a repository with files already over a limit queues one request each. A failing
  check is a warning, never a failed landing.
- **Reversal cost:** Low. Remove the two hooks; the record type and the baseline files can stay.
- **Provenance:** Read: `gh.rs`, `steward.rs`, `reading.rs`, `store.rs`, `records.rs`. Measured by the new tests.
  The thresholds are chosen, not derived from measurement.

## D133 · Athena writes no `Athena-` commit trailers after C0 (D111, job 7 part 1b)

- **Case:** D111 attributes every main commit from records, not trailers, and Sri said not to depend on them.
  After the cutover job lands, new commits (an intervention, a records-only commit, a job landing, the squash and
  the pull request's commits) should carry no `Athena-` lines. Every reader that finds a job's commits by
  trailer then has to find them another way, and the per-commit gate, which asks for a trailer on a records-only
  or intervention commit, has to accept the trailer-free commit that ships.
- **Decision:** Done at the commit writers, not at call sites. `Committer::build_commit_in` (`commits.rs`) calls
  `message_for_parent`, which removes the `Athena-` lines from the last paragraph (other trailers such as
  `Co-Authored-By` stay) when `athena.toml` at the commit's parent names `[history] cutover_job`; the one commit
  Athena makes with git itself (`intervene --with-staged`) goes through the same function. The cutover job's own
  landing has a parent without the setting, so it keeps its trailers and C0 stays a legacy commit. With no
  `cutover_job` every writer is unchanged.
  - **Gate.** The gate judges the commit that ships, so `athena_gate::invariant::check` changed in the same job.
    When the parent's own `athena.toml` names `cutover_job` (a parent with no file is judged by the built-in
    configuration and does not count), a commit that adds an intervention record is accepted as a declared
    intervention without the `Athena-Intervention` trailer, and a commit that changes nothing governed but
    touches `records/` is accepted as naming existing work without an `Athena-Job`, `Athena-Intervention` or
    `Athena-Record` trailer. A governed change with no record is refused as before, with or without the setting.
  - **Readers.** `gh::landed_commit_for` finds a post-C0 job's landed commit from its records (the commit that
    added `outcome-landed.json`, else `outcome.json`, on the history of HEAD, whose `verification.json` holds the
    verified fingerprint); `Git::squash_text_relaxed` takes a squash message with no `Athena-Job` trailer (more
    than one is still refused); `Athena::trace` adds the commits that touch the job's records and the host commit
    of its landing record; the auditor's `read_changed_files` falls back, when no commit carries the trailer,
    to the host commit of the job's landing record on `athena/records`, and says so when that branch has no tip.
  - **`retry_landing` after C0.** It does not search for the blocked closing commit by trailer and never stops
    with "closing commit not found"; it writes no `Athena-Verified-Content`; the prediction it reports is the
    commit that recorded the accepted reading. Before C0 it is unchanged. Tests: `retry_landing_after_c0_...` and
    a counterpart with no cutover job that still writes the trailers, in `athena-cli/tests/trailer_stop.rs`.
  - **Replay.** `Git::replay` keeps original messages and is unchanged. It copies commits of a job branch; one
    built after the setting was on its parent is already trailer-free, and one built before it keeps its trailers,
    because rewriting pre-C0 messages is history rewriting.
- **Alternatives:** Edit `message()` or each call site (no repository access there; sites drift). Run the gate
  before the strip (it would judge a commit other than the one that ships). Gate on the cutover state of the
  records branch (needs the branch for every write; branches built before the import would still write
  trailers). Loosen `squash_text` for every job (drops the one-job check before C0). Search by content instead of
  trailer for all jobs (changes pre-C0 output). Strip in `replay` (rewrites pre-C0 messages).
- **Tradeoff:** The gate now accepts a records-only commit after C0 on content alone, so the trailer no longer
  ties it to a named job. Code that counts landings by trailer (`code_health.rs`) sees none after C0 and still
  needs its own change. The repository's own `athena.toml` names a cutover job, so the CLI tests' demo
  configuration and `run_pin_tests.rs` drop it: they read the trailers written before C0.
- **Reversal cost:** Low: remove the `message_for_parent` call and the gate's content rule; commits already
  written stay valid, as the gate accepts commits with trailers too.
- **Provenance:** Read: `commits.rs`, `gh.rs`, `run.rs`, `status.rs`, `auditor.rs`, `manage.rs`,
  `athena-gate/src/invariant.rs`, `athena-git/src/lib.rs`, `test_support.rs`. Measured by the new tests and the
  full suite run with `cargo test --locked`. No text with the words "retry_landing has no test" exists in
  `docs/` or `CHANGELOG.md`, so none was removed.

## D134 · The planner and critic read a generated history file, not a repository

- **Case:** The planner and critic worked from a plain copy of the base commit's files. Planning stops and
  post-plan rejections came from facts only history shows, such as the shape of real pull-request ranges: job
  20261024-115923-02gf broke `land` on every pull request, and the plan for it had no way to see how past
  ranges looked.
- **Decision:** The planner's and critic's snapshots (`SnapshotRepo::PlainWithHistory`) hold the plain copy and
  one more file, `HISTORY.txt` at the root. It is text made by one read-only `git log` in the user's repository:
  `--first-parent -m --no-renames --name-only`, at most 2000 commits scanned. Each entry is a short hash, a
  date and a subject, then the changed paths, one per line. Paths are classified with the same rules as the file
  copy (`classify` under the rules commit), so `records/` and `athena-exclude` paths never appear. A commit left
  with no visible path is omitted, so a records-only or private-only commit is not listed; a commit that changed
  no path at all is listed as `(no paths)`. The 200-commit cap counts after the omission. A history with no
  listable commit gives a header and `(no commits)`. Both briefs name the file and say what it holds and that
  Read and Grep are the tools for it. The grant is a named function, `planning_grant()`, with a test pinning it:
  Read, Grep, Glob, no commands, no writes. The briefs and the snapshot each hold the file name and the limit;
  a test in `athena-core` checks that the two copies are equal (`athena-context` does not depend on
  `athena-git`). The reader, producer and verifier snapshots are unchanged.
- **Alternatives:**
  - (a) A git repository with history in the snapshot. It would need a history rewrite to hide `records/` and
    private paths, and it opens git commands to agents.
  - (b) Widen the grants to `git log`, `git show` and `git diff`. They would see `records/` and private paths
    in the user's history, and the user dropped this.
  - (c) Keep the plain copy. It leaves out the facts that caused the stops and rejections.
- **Tradeoff:** The agents see a summary, not diffs or bodies: they cannot run `git show`. Commit subjects of
  commits that touch visible paths are shown; they are the history the repository already carries in public. A
  history in which `records/` commits dominate may yield fewer than 200 entries inside the 2000-commit scan; the
  scan cap is a judgment, not measured.
- **Time added (measurement):** Median of 9 runs of `Snapshot::create`, in a debug test build, on a fixture
  repository built in a temporary directory (a handful of files, 500 commits each changing two visible paths and
  one `records/` path, so 501 first-parent commits in all): 47.1 ms for the plain copy (min 42.8, max 53.0) and
  132.4 ms with the history file (min 122.5, max 155.2), so the history file adds about 85 ms. The method was a
  temporary timing test using `std::time::Instant` around each call, not kept in the tree. This repository's own
  history was not available to the job (its working copy has one commit), so no figure for it is claimed; real
  repositories with longer paths lists may differ.
- **Reversal cost:** Low. Switch the two `Snapshot::create` calls back to `SnapshotRepo::None` and drop the
  brief paragraph; nothing else reads the file.
- **Provenance:** Read: `snapshot.rs`, `run.rs`, `briefs.rs`, `athena-git/src/lib.rs`. Measured by the tests in
  `athena-git` (`snapshot`), `athena-context` (`briefs`) and `athena-core` (`planning_grant_tests`). The cause is
  cited from the request, which names job 20261024-115923-02gf.

## D135 · Job planning is turned off by the D110 keep rule

- **Case:** D110 set a keep rule for job planning (job-planning.md section 9): at 100 planned jobs, keep planning
  if the landed share is at least 72% and cost per landed job is at most $2.50; turn it off if the share is at or
  below the 64% baseline. `athena status` now reports 58 of 105 planned jobs landed (55%), at or below the 64%
  baseline at the 100-job point, with cost per landed job of $3.43 against the $2.50 guard.
- **Decision:** Planning is off. `athena.toml` has `enabled = false` under `[job_plan]`; the caps, timeouts and
  `max_rounds` are unchanged. The rule decided this, not a person: both the share (55% against 64%) and the cost
  guard ($3.43 against $2.50) point to off. The brain applied the rule's result under Sri's delegation (BRIEF.md
  addenda of 2026-10-23 to 2026-10-26). The earlier override that kept planning on (intervention
  20261025-033755-b01h) was taken at 51 jobs, below the decision point, so it did not pre-empt the rule at 100.
- **Kept:** the planning code, the resume-from-kept-plan path and the `athena status` measures stay in the tree.
  With planning off a change job runs the reader, producer and verifier only, with no planner or critic call.
- **Alternatives:**
  - (a) Keep planning on and continue measuring. The rule's "inconclusive" branch applies only above 64%, so
    this would set the rule aside.
  - (b) Remove the planning code. It would lose the ability to run a new trial and the resume path.
- **Tradeoff:** Jobs lose the planner's and critic's review, and with it whatever early catches planning made;
  the measured landed share and cost say the catches did not pay for the extra stops and spend.
- **Reversal cost:** Low. Set `enabled = true` under `[job_plan]` to start a new measured trial, with its own
  baseline and a fresh count of planned jobs.
- **Provenance:** The numbers are from `athena status` as given in the request; they were not re-measured in
  this job. Read: job-planning.md section 9, D110, `athena.toml`. The off path is covered by the test
  `with_planning_absent_or_off_the_invocations_are_the_producer_verifier_pair_only` in `athena-cli`, and the
  config by `the_repository_config_turns_job_planning_off_with_the_designs_caps` in `athena-data`.

## D136 · Model and effort are explicit per role; a hard job gets a stronger producer setting

- **Case:** Every agent ran at the Claude Code default effort, and nothing recorded which effort an invocation
  used. BRIEF.md's addendum of 2026-10-25 asks Athena to manage and upgrade the intelligence it uses and to make
  effort explicit. The request to record each invocation's effort level (20261013-042934-a1j8) asked for the same
  record and is absorbed here.
- **Decision:** `[models]` in `athena.toml` names an effort for the reader, producer and verifier, from the closed
  list `low`, `medium`, `high`, `xhigh`, `max` (the levels of Claude Code's `--effort`). A value outside the list
  is refused when the file is read; a file that names none reads as `medium`. The claude driver passes
  `--effort` beside `--model`, and each invocation record gains an optional `effort`. The reader's output gains
  `hard_reason` (null, or a sentence): a job is hard when it changes landing, the history check, records or the
  gate that judges other jobs. For a hard job `build_reading` replaces the producer with `hard_producer_model`
  and `hard_producer_effort` and the reading records `hard_reason` and `producer_effort`; the run applies that
  effort to the producer. A blank reason is no reason. `athena status` groups dispatched jobs by the model and
  effort of their first producer invocation and shows the first-pass verification rate (verified at the first
  verifier run), the landed share and the cost per landed job, with `n/a` where nothing landed. The shipped
  setting is the same model at a higher effort (`medium` to `high`), because the verifier's model may not
  produce, so no stronger model is in `producer_allowed`.
- **Alternatives:**
  - (a) Configure the planner and critic too. Dropped: job planning is off (D135), so no invocation would use
    them. They run at the verifier's setting if planning is turned on again.
  - (b) One global effort. It cannot separate a cheap reading from a verdict that must catch mistakes.
  - (c) Let the reader choose any model and effort. Free choice is hard to bound in cost and unmeasured; a
    reason plus one configured setting keeps the choice small and the measures meaningful.
  - (d) Escalate by a path list in code. It misses hard jobs that do not touch a listed path, and it hides the
    rule from the configuration.
- **Tradeoff:** Whether a job is hard is the reader's judgment, and a wrong call costs more spend or misses a
  hard job. The status measures show whether the hard setting pays for itself. A producer invocation recorded
  before this change shows effort `unrecorded` and has a bucket of its own. The claude version pin is
  unchanged; that this version accepts `--effort` was not checked here, because no agent was run.
- **Reversal cost:** Low. Remove the keys from `[models]` (defaults apply) and the `--effort` argument; the
  optional record fields stay readable.
- **Provenance:** Read: `config.rs`, `records.rs`, `claude.rs`, `reading.rs`, `run.rs`, `status.rs`,
  `outputs.rs`. Covered by tests in `athena-data` (`config`, `records`), `athena-agent` (`claude`),
  `athena-core` (`invocation`, `status`) and `athena-cli` (`drain`, `display`).

## D137 · Class labels for Jev's scoring are derived from what happened afterwards, and a review still wins

- **Case:** `athena score-jev` needs introspections with a class label, and at least 10 of them in its test part,
  but the only way to get a label was a person running `athena review`, one introspection at a time. 187
  introspections carried a recorded Jev answer and none was labeled. BRIEF.md's addendum of 2026-10-25 says
  evidence should label Jev, not opinion.
- **Decision:** `athena score-jev --derive` reads the records at the branch tip and appends
  `athena.class-label/1` records with `labeled_by: evidence` and a required `basis`: a list of
  `{kind, records, detail}` that cites the ids it rests on. Three kinds count. (1) `retry-outcome`: a later job
  whose request is the introspection's proposed request (or `athena retry` of its job, when the introspection
  seeds that retry) closed as landed, or was rejected or failed and has its own introspection in the same
  class. (2) `recurrence-after-prevention`: an accepted defaults proposal for the class was applied by a job that
  landed after the introspection, and then a later introspection in the class exists (the class kept
  recurring) or none does over at least 5 jobs that closed after the landing (it stopped). (3)
  `same-cause-findings`: a finding of the job's critic, or of its verifier, shares at least 3 words of five
  letters or more, and a quarter of the cause's such words, with the cause text. The label names the class the
  introspection recorded; no kind names another class, and none says `none`. Kinds that disagree on the class
  would leave the case unlabeled, as does a case with no evidence. An introspection with a person's or stronger
  model's label is skipped, and `newest_labels` ranks any such label above an evidence label whichever is newer,
  so `athena review` always overrides. An introspection that already has an evidence label with the same class
  and basis is skipped, so a rerun writes nothing; if the evidence changed, a newer evidence label is appended.
  Nothing is edited or deleted. `score-jev` reports the counting labels from evidence, per kind, the number a
  review overrode and, with `--derive`, what the run wrote and left out; the 10-case threshold and the scoring
  are unchanged.
- **Alternatives:**
  - (a) Keep `athena review` as the only labeler. It is the opinion the addendum rejects, and it has produced no
    labels.
  - (b) Have a stronger model label the introspections. That is also an opinion, only cheaper; the
    `stronger-model` labeler stays for a model a person spot-checked.
  - (c) Derive labels automatically on every `score-jev`. A read command that writes is a surprise; the flag
    keeps the default read-only and the writing visible in the command line.
  - (d) Write the evidence as a field on the introspection. Introspections are never edited (D06); a label is
    a new record, as a review's is.
  - (e) Let evidence label `none` or another class when it contradicts the recorded class. The three kinds
    cannot say which class is right, only that the recorded one is borne out, and guessing a class from word
    overlap would make the overlap reference win by construction.
- **Tradeoff:** Every evidence label agrees with the recorded class, so the labeled set measures whether Jev
  agrees with the introspecting model where later events bore that model out. It cannot show Jev's false-match
  rate on `none` cases (verdict item 3 stays "not established" unless a person labels some `none`). The
  recurrence kind rests on the class assignments of the same model, and the findings kind is a plain word
  overlap; the basis quotes the finding so a reader can judge it. The minimum of 5 jobs, the 3-word minimum and
  the quarter share are estimates. A retry can land for a reason unrelated to the introspection's cause.
- **Reversal cost:** Low. Stop passing `--derive`; the evidence labels are ordinary records and any review
  overrides them. The optional `basis` field stays readable.
- **Provenance:** Read: `labeled.rs`, `review.rs`, `reading.rs` (`retried_job`, `retry_introspection`),
  `store.rs`, `proposals.rs`, `introspect.rs`, `records.rs`. Covered by tests in `athena-data` (`records`),
  `athena-core` (`evidence_labels`, `labeled`) and `athena-cli` (`labeled`). Not run: `athena score-jev
  --derive` on this repository's own records, which the job's snapshot does not hold.

## D138 · `gh.rs` and `run.rs` are split by concern in single-purpose move jobs, with no behavior change

- **Status:** accepted, decided by the brain under Sri's delegation (BRIEF.md addenda of 2026-10-23 to
  2026-10-26). The module names and their order are approved; R0 (the optional ordering test) is approved; all
  the jobs are queued now, each with its dependencies on earlier ones; and the `WRAPPER` constant in
  `tests/external_calls_guard.rs` may change to the directory prefix `crates/athena-core/src/gh/`. The design is
  [`docs/design/structure-pass.md`](design/structure-pass.md). It follows D132's structural-pass rule and is part
  of the design review the owner asked for in job 20261017-205558-dn2e.
- **Case:** `crates/athena-core/src/gh.rs` (5,478 lines, about 2,620 of production) mixes the host API, landing,
  the early pull request and CI wait, and records-branch writes; `crates/athena-core/src/run.rs` (3,164 lines)
  holds `produce_and_verify` at about 745 lines. Both changed in about 10 of the last week's landings (the
  request's count), and critics repeatedly found callers a change had missed.
- **Decision:** `gh.rs` becomes `gh/` with `transport`, `host`, `remote`, `pages`, `records`, `early`
  and `landing`; `run.rs` becomes `run/` with `planning`, `pin`, `send_back`, `producer`, `candidate`, `checks`,
  `verification` and `close`, and `produce_and_verify` becomes a driver over ten named stages. Each `mod.rs`
  re-exports every public and `pub(crate)` item at its old path. The work is 8 jobs for `gh` (G1-G8) and up to 10
  for `run` (R0-R9), each one move and one producer run, leaf modules first and the caller-heavy ones (host client,
  landing, close and land, the stage split) last. A move is shown to change nothing by: the existing tests pass with
  no line edited but `use` lines; the same `cargo test -- --list`; moved text matching under
  `git diff --color-moved`; no file outside the two directories in the diff; clean fmt and clippy; and a grep of
  every old path with equal counts before and after. G1 has two exceptions that need the owner's approval: the
  path literals in `introspect.rs` (decision headers D87 and D88) and in `tests/external_calls_guard.rs`.
- **Alternatives:** (a) Do nothing and rely on D132 requests: no boundaries are named, and the breakages continue.
  (b) Split by type: a landing change still touches several files. (c) A new crate for the host client: changes the
  dependency direction D20 checks. (d) Move tests with the code at once: changes test names, which is the cheapest
  proof of no change. (e) Rewrite `produce_and_verify` as a state machine: a design change, not a structure pass.
  (f) One job per file: too large for the producer deadline (D124) and one suite run.
- **Tradeoff:** More files and `pub(super)` visibility on items that were private. Eighteen jobs of review for no
  new behavior, and rebase pressure while both files keep changing. R5-R8 are not pure moves: early returns become
  stage results, and the proof there is the existing tests plus a paired list of old and new returns (and an
  optional new ordering test, R0).
- **Reversal cost:** Low per job: each is one rename and re-export, so a revert restores the old file. After R8 the
  old function shape is gone and a revert is a normal revert of four landings.
- **Provenance:** Read: `gh.rs`, `run.rs`, `introspect.rs`, `tests/external_calls_guard.rs`, D20, D124, D132.
  Measured: line numbers and counts in the design doc at the base commit of the job. Not measured: the landings
  per file in the last week (taken from the request), production line counts (estimated from line ranges, not
  `code_health.rs`), and the number of functions.

## D139 · A seeded retry whose producer adds nothing goes on with the seeded candidate

- **Case:** Job 20261027-011733-vrsk (a G2 retry) was seeded from a kept candidate that had already moved the
  Transport items. The producer checked with `git status`, correctly made no new change, and `produce_and_verify`
  failed the job as "the producer made no change", so a complete candidate never reached the checks and the
  verifier. Root cause: D117 item 5 told an idle seeded producer apart with `Snapshot::unchanged_since_seed`, so a
  seeded run whose work tree was as seeded failed even though its change list against the base was not empty.
- **Decision:** The idle-producer check in `run.rs` fails only when the change list against the base is empty.
  A seeded retry whose work tree is as seeded keeps the seeded candidate as the candidate and goes on to
  admission, the checks and the verifier as for any candidate. A run from the base with no change, and a seeded
  retry whose seed equals the base, still fail as "the producer made no change". `Snapshot::unchanged_since_seed`
  stays in `athena-git` and is no longer used by the run.
- **Callers and writers touched, with the covering test:** `Athena::produce_and_verify`:
  `a_seeded_retry_that_changes_nothing_goes_on_with_the_seeded_candidate` (checks, verifier and landing) and
  `an_unseeded_run_whose_producer_changes_nothing_still_fails` (both in `crates/athena-cli/tests/retry.rs`).
  The test `a_seeded_retry_that_changes_nothing_fails_as_an_empty_candidate` was renamed and now asserts the
  new behavior.
- **Alternatives:** (a) Keep failing and ask the user to retry from the base: redoes complete work, and was the
  cause of the loss. (b) Land the seeded candidate without the verifier: skips the independent check. (c) The
  rule above (chosen).
- **Earlier text:** D117 item 5 and the CHANGELOG sentence that a seeded producer that changes nothing fails as
  "the producer made no change" are superseded by this decision.
- **Tradeoff:** A seeded producer that stalls without doing anything now spends a verification round on the
  kept candidate; the verifier still judges it in full, so a wrong seed is rejected, not landed.
- **Reversal cost:** Low. Restore the `unchanged_since_seed` test in the condition.
- **Provenance:** Read: `run.rs`, `snapshot.rs`, D117, the retry tests. Measured: `cargo test --locked -p
  athena-cli --test retry` (14 passed). The job's account of job 20261027-011733-vrsk is from the request, not
  re-read.

## D140 · Drain rebuilds Athena after landing its own code and carries on in the new binary

- **Case:** On 2026-10-26 a drain landed a change that added the config field `hard_producer_effort`. The
  installed binary was still the old build, so the next config read failed with "unknown field
  hard_producer_effort" and the next landing (job 20261025-034237-2rep) stopped until `./setup.sh` was run by
  hand. Nothing warned that the binary was behind the checkout; the stale-build request of 2026-10-17 never
  landed. The case is from the request, not re-read.
- **Decision:**
  1. **Rebuild after the landing.** `drain::touches_build` (paths in `athena_core::status::BUILD_PATHS`:
     `crates/`, `xtask/`, `Cargo.toml`, `Cargo.lock`, `setup.sh`) marks a landing as one that leaves the
     installed binary behind. Before the next job starts, `Steps::rebuild` runs once for all such landings since
     the last rebuild. The real step (`drain::run_setup`) runs `sh setup.sh` in the checkout, which is the one
     command that builds from the landed tree and installs the binary, so there is no second copy of those steps.
     A checkout with no `setup.sh` is not Athena's source and builds nothing. Landings and the rebuild exclude
     each other, because a landing moves the checkout the build reads.
  2. **Carry on in the new binary.** After a good rebuild the pass ends as the new stop reason `rebuilt` with
     `Report::restart` (remaining budget, remaining job limit, same rating threshold), and `drain::follow_restart`
     calls the restart: in `main.rs` it replaces the process with the installed binary run as `athena drain
     --budget <left> --rating-threshold <n> --job-limit <left>` (`drain::reexec_args`; the installed path is
     `$ATHENA_HOME/bin/athena`, because the running file was replaced on disk). The rating is taken before the
     rebuild's stop, so a landing is rated as before. A stop asked for with `drain-stop` wins over the restart,
     and a run with no job limit or budget left ends as `job limit` or `budget spent`.
  3. **A failed rebuild stops the run.** The stop reason is `rebuild failed`, `Report::rebuild_output` holds the
     script's exit status and output, and `athena drain` prints it. It replaces any other reason found at the
     same time, no rating is taken, and the landing stands.
  4. **A stale binary is never silent.** `athena_core::status::stale_build_line` compares the binary's build
     commit with `HEAD` using `git diff --name-only <build> HEAD -- <BUILD_PATHS>`; one line results when the
     build commit is an ancestor of `HEAD` and any of those paths changed. `athena status` prints it (and
     `stale_build` in its JSON), and `go`, `drain`, `audit` and `audience` print the same line to standard
     error. Changes to `docs/` or `records/` never trigger it; a build that names no commit or a commit this
     repository lacks gives no line.
- **Callers and writers touched, with the covering test:** `Drain::finish` and `Drain::rebuild_if_due`:
  `a_landing_that_changes_athenas_code_rebuilds_once_and_the_next_item_runs_under_the_new_build`,
  `a_landing_that_changes_only_docs_or_records_rebuilds_nothing_and_the_run_goes_on`,
  `a_failed_rebuild_stops_the_drain_as_rebuild_failed_with_the_build_output`,
  `a_rebuilt_run_with_no_job_limit_left_or_a_stop_asked_for_does_not_restart`; `drain::reexec_args`:
  `the_new_binary_is_started_with_the_remaining_budget_and_job_limit`; `RealSteps::rebuild`:
  `the_real_rebuild_runs_the_checkouts_setup_script_and_reports_its_output_when_it_fails`; `Athena::status` and
  `Athena::stale_build`:
  `status_prints_the_stale_build_line_after_a_crates_change_and_none_after_docs_or_records_changes` (all in
  `crates/athena-cli/tests/drain.rs`).
- **Alternatives:** (a) Only warn, and leave the rebuild to the user: an unattended run still stops. (b) Rebuild
  with `cargo` directly in drain: a second copy of the steps `setup.sh` already owns, which drifts. (c) Rebuild
  and keep running in the old binary: the old binary is what fails on the new config. (d) Carry the run's
  landings across the restart so "target met" still counts them: more state in the arguments for a rare case.
  (e) The rules above (chosen).
- **Tradeoff:** A run that restarts forgets its own earlier landings, so a "target met" in the new process
  needs a landing of that process; the run is then more likely to go on than to stop early. The earlier pass's
  final report is not printed (its lines went to standard error as they happened). A dirty checkout fails the
  rebuild (setup refuses it), which stops the run with the build output.
- **Reversal cost:** Low. Remove the `rebuild` step, the two stop reasons and the warning calls.
- **Provenance:** Read: `drain.rs`, `main.rs`, `status.rs`, `setup.sh`, `xtask/src/main.rs` (`build_and_adopt`
  records the build commit through `ATHENA_BUILD_COMMIT` and installs to `$ATHENA_HOME/bin/athena`),
  `commits.rs` (a landing fast-forwards the checkout). Measured: `cargo test --locked -p athena-cli --test
  drain`.

## D141 · The reader's brief shows the token headroom of every prompt set

- **Case:** The failure class `reading-edits-prompt-without-checking-token-budget` (20261024-002642-bm4c) was
  recorded three times: introspections 20261024-002725-eqs1 (job 20261024-002644-1as8), 20261024-104248-8p9c
  (job 20261024-093833-vava) and 20261025-090447-2zm3 (job 20261025-034452-wqp8). In each, a reading chose a
  prompt file to grow without knowing how many tokens the sets that compose it had left. The shared verifier
  frame feeds every verifier set, so an addition there costs all of them, and one set had 2 tokens left.
- **Root cause:** The reader's brief carried no budget data. The sizes and budgets existed only in the budgets
  test, after the fact, so a reading could plan growth the test would later reject.
- **Decision:** `athena_context::headroom_rows` composes each budgeted set with `compose` and reports its
  component ids, estimated tokens, budget and tokens left (contract, reader, planner, critic, and a producer and
  a verifier set per enabled capability). `reading.rs` passes the rows in `ReaderInputs::headroom`, and
  `reader_brief` renders them under "Prompt token headroom", saying that an edit to a file several sets compose
  costs every one of them. No budget number is written in the brief. The test
  `the_reader_headroom_rows_equal_the_budget_figures_and_name_shared_files` ties the rows to the figures behind
  the budgets test. No prompt file changed.
- **Alternatives:** (a) Reject over-budget readings before dispatch, as two introspections proposed: not built
  now; the reader sees the numbers and the budgets test is the backstop, which keeps this change small, and it can
  build on the same function later. (b) A note in `reader.md`: rejected, a fixed note holds no figures and
  that prompt is near its own budget. (c) Show the figures to the producer instead: rejected, the file is chosen
  at reading time.
- **Tradeoff:** The reader brief grows by about one line per set. A reading can still ignore the numbers.
- **Reversal cost:** Low. Remove the field, the section and the function.
- **Provenance:** Read: `crates/athena-cli/tests/budgets.rs`, `crates/athena-context/src/lib.rs`, the three
  introspections as quoted in the request. Measured: `cargo test -p athena-context`, `cargo test -p athena-cli
  --test budgets`.

## D142 · The environment is checked again immediately before the verifier runs

- **Case:** The failure class `verifier-environment-unusable-resource-exhausted` (20261016-051427-3r97) was
  recorded three times in two jobs: introspections 20261016-051415-3nbe and 20261016-053016-cr33 (job
  20261016-044847-hem1, whose verifier met `No space left on device`) and 20261026-074919-kcfs (job
  20261026-064950-38jx). Each proposed a code check before verification.
- **Root cause:** The disk guard did not cover the point between the checks and the verifier. The `[disk]
  min_free_gb` guard ran at dispatch and before the checks, but the checks are what fill the disk: their builds
  write into the verifier's snapshot and the build directories. The verifier then started in an environment that
  could not build or write, and nothing separated that environment failure from a failure of the work, so it
  read as the second.
- **Decision:** The run in `crates/athena-core/src/run/mod.rs` calls `disk::verifier_environment_problem` after the checks and immediately
  before the verifier agent is set up. It runs the shared gate (the same threshold and the same cleanup of idle
  jobs' `target/` directories as the other two places) and then `disk::write_probe`: a small file written,
  flushed and removed in the verifier's snapshot. Either failing closes the job as failed (retryable, not
  rejected) with the existing `environment: low disk` text, `before the verifier`, the words "this is the
  environment, not the work", and the `athena retry` hint. The verifier is not invoked, its brief is not
  recorded, and the verification record, with its verdict, is not written. `disk::is_environment_reason`
  classifies such a reason for any job. The tests are `the_verifier_environment_check_fails_as_the_environment_for_any_job`
  (in `disk.rs`) and `low_disk_after_the_checks_fails_the_job_as_the_environment_before_the_verifier_runs`
  (in `tests/drain.rs`), which turns the free space low only once the verifier's snapshot exists.
- **Alternatives:** (a) Run a trivial cargo build as the probe, as one introspection proposed: rejected, the
  gate stays language-neutral and cheap, and a full disk shows in the write. (b) Delete a job's build directories
  when it reaches a terminal state, or sweep periodically: not built here; the existing idle sweep inside the
  gate already runs when space is short, and the sweep is a separate change. (c) Check only more often before the
  checks: rejected, the space is used up by the checks themselves.
- **Tradeoff:** One free-space read and one tiny write per verification. A job that is only short of space by
  the verifier's start fails after its checks ran, and a retry runs them again.
- **Reversal cost:** Low. Remove the call and the two functions in `disk.rs`.
- **Provenance:** Read: `crates/athena-core/src/disk.rs`, `crates/athena-core/src/run/mod.rs`, the three
  introspections as quoted in the request. Measured: `cargo test --locked -p athena-core disk`, `cargo test
  --locked -p athena-cli --test drain low_disk`; the new drain test fails with the call disabled.

## D143 · Planning runs for hard jobs only, and the keep rule counts landings that later caused harm

- **Case:** D135 turned job planning off on 2026-10-26 because the D110 keep rule, which measured landed share and
  cost per landed job, said so. The next day, job 20261027-054211-a2n5 ran with no planner and no critic and
  landed a crude word-matching refusal rule (a governance-file rule that refused ordinary requests for using a
  common word). It stopped three drains in a row. Landed share counts that landing as a success.
- **Decision:** (1) `[job_plan]` in `athena.toml` gains `mode`, `"all"` (the default, so every existing section
  reads as before) or `"hard"`, and the repository sets `enabled = true`, `mode = "hard"`. The run plans a job
  when `JobPlanConfig::plans` says so: enabled, and in `hard` mode the reading's `hard_reason` is set. That is
  the marking that already escalates the producer, so no second marking exists. A job is hard when it adds or
  changes a rule that can refuse or hold work, or changes landing, the history check, records, the run pipeline
  or the drain; the definition is in the reader's `hard_reason` schema text and in job-planning.md section 9.
  `enabled = false` stays a full off switch. (2) The keep rule's report gains, for planned and for unplanned
  dispatched jobs separately, the number of landings later cited as the cause of a failure, a revert or a fix
  job, beside the group's landed share (`athena status`, and `keep_rule.later_harm` in `--json`). It reads
  existing records only: a later introspection's cause or account naming the job id (failure), and a later
  request that names the job id and asks to revert or to fix. The keep verdict is unchanged; the counts are
  reported, not yet a threshold.
- **Alternatives:**
  - (a) Turn planning back on for every job. Rejected: the cost per landed job of $3.43 against the $2.50 guard
    (D135) is why it was turned off, and an ordinary job gains little from a plan.
  - (b) Leave it off. Rejected: the work that went wrong, a rule that refuses or holds other work, is the work a
    plan and a critic are for, and it ran without either.
  - (c) Add a record kind for "caused" links. Rejected for now: the existing introspection and request texts
    already name job ids, and a new kind would need a writer in every place a person notices harm.
  - (d) Make the later-harm count a keep-rule threshold now. Rejected: there is no baseline yet, and counting by
    words in free text is too coarse to switch planning off automatically.
- **Tradeoff:** Hard jobs pay for planning (about $0.30 to $0.70 per round, an estimate from the design) and the
  rest do not. The later-harm count is a floor: it misses harm no record ties to a job id, and a request that
  cites several jobs counts for each. Whether the reader marks the right jobs hard rests on the reader following
  the definition; a job it fails to mark runs unplanned.
- **Reversal cost:** Low. Set `mode = "all"` or `enabled = false` under `[job_plan]`; the counts are derived
  and write nothing.
- **Provenance:** Read: job-planning.md section 9, D110, D135, D136, `athena.toml`, the reader's output type, the
  run's planning gate, `status.rs`. The cause of the case is as the request gives it; job
  20261027-054211-a2n5's records were not available in this job. Measured by tests:
  `with_athena_toml_planning_hard_jobs_only_a_hard_reading_runs_the_planner_and_critic_and_an_ordinary_one_does_not`
  and `status_reports_planned_and_unplanned_landings_later_cited_as_a_revert_or_fix_beside_the_landed_share`
  (`athena-cli`, `job_plan.rs`), `later_harm_counts_landings_cited_as_a_failure_revert_or_fix_for_planned_and_unplanned_jobs`
  (`athena-core`), and `the_repository_config_plans_hard_jobs_only_with_the_designs_caps` (`athena-data`).

## D144 · The second layer of the cohesive spec: sections 7 to 10, the philosophy and the addenda to 2026-10-24

- **Case:** Decision 3C (BRIEF.md addendum "2026-10-17: Olympus") asks for one cohesive spec that cites the
  owner's words. D114 built the first layer for "Project Olympus" sections 1 to 6 and left the rest for a second
  job. Several addenda also hold words that pull against each other, for example "No further exemption is added
  without Sri's yes" (2026-10-18) and "Don't involve me unless you have to" (2026-10-23).
- **Decision:** `docs/spec.toml` gains requirements for sections 7 to 10, the governing philosophy and the
  addenda dated 2026-10-17 to 2026-10-24, in the D114 format. Ids are `OLY-7-nn` to `OLY-10-nn`, `OLY-GP-nn` and
  `OLY-A-nn`. Three `[[open_question]]` tables record the pairs of statements that conflict, each quoting both
  sides and resolving neither; no status is changed to superseded, since the brief supersedes nothing here.
  `xtask/tests/spec.rs` stops cutting the brief at the first heading dated after 2026-10-24 (so 2026-10-25 and
  later cannot be cited), and its coverage rule now needs a requirement under each of sections 1 to 5 and 7 to 10,
  the governing philosophy and every addendum heading in that range. A cited heading ending in "…" names the
  start of one brief heading and must match exactly one; it exists because one addendum heading holds a word the
  boundary scan rejects. Quotes stop before such words too. Sections 1 to 6 entries are unchanged.
- **Alternatives:** (a) Wait until the whole brief is stable and cover everything at once: the later addenda
  keep arriving, so the spec would never start. (b) Cover every addendum to date: the request names 2026-10-17
  to 2026-10-24. (c) Resolve the conflicts in the requirements (mark one superseded): that is Sri's call, and 3C
  says Sri approves each change. (d) Skip the addendum whose heading holds a rejected word: leaves a gap in the
  coverage rule. (e) Exempt `docs/spec.toml` from the boundary scan: widens a governance rule for convenience.
- **Tradeoff:** Statements are our wording and unchecked; only the quotes are. The "…" heading form is a looser
  match than an exact heading, limited by the uniqueness rule. Each new addendum needs a later job to extend
  `LAST_DATE`.
- **Reversal cost:** Low: delete the added tables, restore the section cut in the test.
- **Provenance:** read: BRIEF.md sections 7 to 10, the governing philosophy and the addenda to 2026-10-24,
  D114, `xtask/tests/spec.rs`; measured: `cargo test -p xtask --test spec`.

## D145 (accepted, decided by the brain under Sri's delegation, 2026-10-29) · The drain overlaps jobs: read-ahead, per-job worktrees, one ordered landing queue

- **Case:** Over 2026-10-27 to 29, 35 of 61 jobs landed and the median job took 42 minutes (producer 15, checks 13
  to 15, landing 6 to 8, verifier 2.3, reading and planning up to 5), one job at a time. About 73 minutes of drain
  time per landed job (estimate). The build cache is off (D84), so cold builds are the cost of every job.
- **Decision:** (accepted 2026-10-29, decided by the brain under Sri's delegation) Adopt the design in [docs/design/async-drain.md](design/async-drain.md):
  read-ahead and planning of the next job; the producer starts early in its own worktree, bounded by free disk;
  one ordered landing queue that rebases or returns a conflict to the producer; CI waits and self-rebuild as
  background awaits; records committed in landing order. A `[drain.pipeline]` table (`max_in_flight`,
  `max_check_slots`, `read_ahead`, `reserve_disk_gb`) ships at today's behavior; ten build jobs follow, and the
  tenth raises `max_in_flight` to 3 with Sri's yes. Target: about 25 minutes per landed job with one check slot
  (estimate).
- **Alternatives:** (a) Raise `[parallel] max_concurrency` only. (b) Several check slots at once. (c) A forge merge
  queue. (d) Fail on conflict instead of returning to the producer. (e) Re-enable a shared compiler cache: a
  separate option after the first build job measures why D84 saw 0 hits. (f) One shared `target/`. Reasons are in
  the design, section 9.
- **Tradeoff:** Disk use grows by about one cold build per in-flight job (estimate, 6 GB, unmeasured). The target
  rests on estimates until the first build job measures sizes and cache hits. Returned conflicts cost producer runs.
- **Reversal cost:** Low until the tenth build job: nothing changes by default. After it, set `max_in_flight = 1`.
- **Provenance:** Read: D46, D79, D84, D140, D142, D143, `athena.toml`, `disk.rs`, `drain.rs`. Baseline figures are as
  the request gives them; the arithmetic is in the design, section 3. Not measured here: the size of a cold build and
  two simultaneous check runs.

### A1 measurements (design section 12, job 1; for D145 and D84)

Two producer attempts to take these measurements returned no numbers: a producer's restricted working copy cannot
run `sccache`, `du`, `df` or `git worktree`, and cannot hold two full builds. So the measurement is now code. The
command `athena measure-build` (`Athena::measure_build` in `crates/athena-core/src/disk.rs`) runs in Athena's own
environment. It builds the workspace cold (`cargo build --locked --workspace --all-targets`) in two separate git
worktrees of HEAD, each with its own target directory, and commits one `athena.build-measurement/1` record under
`records/build-measurements/` holding:

- **T:** the bytes in one cold target directory (the first build's).
- **S:** the bytes of the tracked files of one worktree.
- **The wall time of each build.**
- **The `sccache` hit and miss counts of each build**, or the statement that `sccache` is not installed. When it is
  installed the build runs with `RUSTC_WRAPPER=sccache` and the counts are zeroed before each build, so the second
  build's hits against the first build's misses show whether the cache answers across worktrees, which is the
  question behind D84's 0 hits. The command refuses to record a zero where it could not read the counts.

The numbers in this entry are therefore the numbers in those records, and no figure is written here. The records
are produced by the Hestia sweep, which runs the measurement when no record exists and again when `Cargo.lock`
changes, or by running the command by hand; `athena status` shows the latest as its `build measurement` line.
**Status: no record exists yet**, so the disk budget of D145 still rests on its estimates (T about 6 GB and S about
0.2 GB, `docs/design/async-drain.md`, lines 103-104; estimates, not measured). Whoever reads the first record
should replace those estimates with its figures.

- **Cause of D84's 0 hits:** not found. This change records the counts that bear on it and does not look for the
  cause. D84's "not reproduced" outcome stands until a record with `sccache` figures exists.
- **Effect on D145:** none yet. Alternative e (re-enable a compiler cache) stays uncosted until a record shows the
  cache figures. No `athena.toml` change was made.

## D146 · Low disk after the build holds the job, and the next drain resumes it

- **Case:** A drain that met low free space after a candidate was built (before the checks, or before the
  verifier, the two gates D142 describes) closed the job `failed` with an `environment: low disk` reason that
  told a person to run `athena retry`. Failed jobs feed introspection, failure classes and the scope guard, and
  the drain counts a failed run as an attempt, so a full disk could still end a job failed and stop a drain
  after two such items. The failure class `low-disk-ends-job-failed-no-automatic-cleanup` was recorded in 10
  cases in 9 jobs.
- **Root cause:** The two late gates reused the closing path, which writes an outcome. A job with an outcome is
  a finished attempt, however the reason reads, and only a person could move it on.
- **Decision:** At both gates, `Athena::hold_for_disk` (`crates/athena-core/src/run/close.rs`) commits the
  attempt's records (shared with the closing path through `push_closing_records`) with no score and no outcome,
  writes the hold marker with the free and required amounts, keeps the job's resume mark, removes the
  verifier's snapshot, and `go` returns `disk::LowDisk`. The job stays dispatched with no process, which the
  code already reads as interrupted: it is no attempt for the scope guard, no failure for introspection or
  failure classes, and `athena status` shows it with its reason and amounts. The idle-build cleanup still runs
  first and still removes only the `target/` of unlocked Athena job directories. The drain maps `LowDisk` to
  a held item and uses no attempt. On a later pass the drain lists the job as interrupted and calls
  `Athena::retry` by itself, which makes one new job from the kept candidate (`resume_seed`): one reader call, no
  planner call, no producer call. A write probe that fails at the verifier gate is held the same way, with 0
  bytes free and the probe error printed first. Old jobs that closed failed with an environment reason are
  still told apart from work failures, and `athena retry` still resumes them.
- **What "no `athena retry`" means:** No person runs the command. The drain runs it. The resume is the
  existing retry path, not a second one.
- **Condition:** The rebuild is skipped only while the files agents see on the main branch are those the job's
  base had (only `records/` differs). If another job landed while this one was held, the retry plans and runs
  the producer again, as any retry does.
- **Alternatives:** (a) Keep closing failed and rely on `athena retry`: the behavior this removes. (b) Resume in
  place, with `go` restarting a held job at its gate: dispatch builds the run context once per job, so a second
  entry and a new resume path is a larger change with new risk and no gain in outcome. (c) Count the resume as a
  drain attempt: a hold is not a failure of the work. (d) Add a reason field to `LowDisk`: it is copied and
  stored in markers, and the probe error is printed as a line instead.
- **Tradeoff:** A held job stays dispatched until a retry resumes it, and the retry's job lists the held job as
  the one it came from; the held job is not closed. Its build directory is left to the next idle sweep.
- **Reversal cost:** Low. Return the two gates to a failure with an environment reason.
- **Provenance:** Read: `crates/athena-core/src/disk.rs`, `run/mod.rs`, `run/verification.rs`, `run/close.rs`,
  `crates/athena-cli/src/drain.rs`, `scope_guard.rs`. Measured: `cargo test --locked -p athena-cli --test drain`
  (the hold, the resume on a later pass, and space that stays short), `cargo test --locked -p athena-core`,
  `cargo test --locked -p athena-cli --test binary`, `cargo test --locked -p athena-cli --test backtest`.

## D147 · Reading acceptance checks the repo paths a reading relies on against the snapshot

- **Case:** The failure class `reading-assumes-prior-job-deliverable-exists-unverified` was recorded in 6 jobs.
  Jobs 20261026-042558-5p65, 20261026-064950-38jx and 20261026-065228-02zf each had a reading that treated a
  role, a prompt or a finding state of an earlier job as present. It was queued, unmerged or never produced, and
  the critic found the gap after planning.
- **Root cause:** Reading acceptance never compared the reading's references with the snapshot. Its only
  comparison with the base commit's files was for deliverable paths (`check_boundary_and_repo_files`); paths in
  the summary, assumptions and criteria went unchecked, and a job id in the request was taken to mean its work
  had landed.
- **Decision:** `reading::check_reading_references` runs last in `check_reading_acceptance`. Each path token in
  the summary, assumptions and acceptance criteria (it holds a `/`, and its first segment is a top-level
  directory of the snapshot or one of `crates`, `docs`, `xtask`, `studies`, `.github`) must be a file or a
  directory with files in the base commit, a `create` deliverable or a directory above one, `CHANGELOG.md`, or
  sit in a sentence with an absence phrase (`ABSENCE_PHRASES`). Otherwise the reading is refused once, naming
  each path and field and saying to list the artifact as a create deliverable or say it does not exist. With no
  file set, or a reading that declines or asks a question, nothing is checked. No model call, no job id.
- **Alternatives:** (a) Check job ids against landed state or queue position: out of scope, and the path in
  the snapshot is the fact later stages rely on. (b) A prose rule in the reader prompt: not enforced. (c) Fold
  it into `check_boundary_and_repo_files`: its repair text and counting are tied to deliverables and words.
  (d) Check slash-less names: they are often shorthand for a file elsewhere, so they would refuse good readings.
- **Tradeoff:** A reading that names a path the producer will create but did not list as a deliverable is
  refused once and must list it. An absence phrase is a judgment; a sentence that mentions two paths and one
  absence phrase exempts both.
- **Reversal cost:** Low. Remove the call in `check_reading_acceptance`.
- **Provenance:** Read: `crates/athena-core/src/reading.rs` (`check_reading_acceptance`,
  `check_boundary_and_repo_files`, `path_exists_in`, `read_for`). Measured: `cargo test -p athena-core reading::`
  (the new tests `a_reading_that_relies_on_an_absent_path_is_refused_and_the_path_is_named` and
  `the_reference_*`). The share of readings newly refused (expected near 3%) was not measured.

## D148 · Refusal and matching rules are run against a stored corpus of real request and reading shapes

- **Case:** The failure class `plan-for-new-refusal-rule-untested-against-real-request-shapes-fails-planning-rounds`
  was recorded in 2 jobs. Jobs 20261029-111202-2bpc and 20261030-060751-5389 each failed in round 3 of planning.
  The gaps were found by the critic one round at a time: numbered `N.` and `N)` parts, the order of the stop list
  and the stems, a job cited but not relied on, and a brand word or an environment variable read as a symbol.
- **Root cause:** Refusal and matching rules (the parts parser, stems, stop lists and the reading checks) were
  specified by reasoning and hand-checked on a few cases. Nothing executed them against real request and reading
  shapes before they were planned or landed, so every gap surfaced in a critic round.
- **Decision:** (1) `reading::refusing_check` runs the checks of `check_reading_acceptance` in the same order
  from one `step!` line each and returns the first refusing check's name with its error;
  `check_reading_acceptance` is a thin wrapper, so outcomes and error text are unchanged. (2)
  `crates/athena-core/tests/refusal_corpus.rs` stores at least twelve labeled shapes (source job, verbatim or
  rebuilt from the job brief, form tags, a pinned bullet count, the expected outcome) and runs each through the
  gate. (3) A mechanism test fails when a `step!(check_*(..))` line has no corpus case in which that check
  refuses, so a new reading check cannot land without cases; a second test shows it on the real source with one
  invented step line. (4) The planner prompt carries one short clause and the planner brief's Report section
  the full rule: a plan that adds or changes a refusal or matching rule lists the input forms, maps each to a
  corpus case by id (or lists the case a step adds), and makes `cargo test -p athena-core --test refusal_corpus`
  a demonstration the producer and verifier run. The planner reads and maps; it cannot run the corpus and does
  not cite results it did not see.
- **Relation to the replay:** The replay (`replay_cases`) runs accepted readings from `records/` through the base
  and the candidate checkers at verification, after the code exists. The corpus is its planning-time,
  refuse-side complement: it lives in the repository, holds refusals as well as acceptances, and is readable by
  a planner that cannot see `records/`. The replay is unchanged.
- **Limit:** The mechanism sees `check_*` steps only. A helper added inside a check, or a change to `is_bullet`,
  `request_text_acceptance`, a stem list or a stop list, adds no step. Every case pins its bullet count and a
  test fixes the list of input forms, so such a change moves a visible expectation; the rest is the planner rule,
  which is prose only.
- **Alternatives:** (a) A hand-kept list of check names beside the function: it can drift, which is the gap this
  removes. (b) Match error text to find the refusing check: free prose, brittle. (c) A JSON corpus file: needs
  round-trip coverage and a parser for no gain over Rust cases. (d) Feed the corpus into the replay: it changes
  the declared-share arithmetic. (e) Tell the planner to run the corpus: it has Read, Grep and Glob only, so
  the results would be invented.
- **Tradeoff:** Adding a reading check means adding a refusing case; the cost is a few lines. Fixture request
  texts are rebuilt from job briefs and labeled so, because `records/` is not in the snapshot; stored text can
  replace them later. The `N)` and `(a)` cases pin the parser's current behavior (no bullets), a known gap.
- **Reversal cost:** Low. Delete the test file, the `refusing_check` wrapper split and the planner clause.
- **Follow-ups:** The parts-coverage check and the prior-job existence check of jobs 20261029-111202-2bpc and
  20261030-060751-5389 add cases to this corpus when they land. No refusal rule is tightened here (0% newly
  refused readings).
- **Provenance:** Read: `crates/athena-core/src/reading.rs` (`check_reading_acceptance`, `is_bullet`,
  `request_text_acceptance`, `continued_jobs`), `crates/athena-context/src/briefs.rs` (`planner_brief`),
  `crates/athena-context/prompts/planner.md`. Measured: `cargo test -p athena-core --test refusal_corpus`,
  `cargo test -p athena-context planner_prompt_and_brief_carry_the_refusal_corpus_rule`,
  `cargo test -p athena-cli --test budgets`.

## D149 · A pull request is judged by its required check only, and a held job's records pass the pull request head check

- **Case:** The drain stopped on pull requests that should have landed. The pull request head check (the CI job
  that runs on the pull request's head) fails on every candidate, and a job held for lack of disk commits its
  records with a candidate and no verification. Both were counted against the job: landing read the red head
  check as a red pull request, and the pre-merge check refused the hold commit for having no verification.
- **Root cause:** `classify_checks` read every check run and the combined status, so one red optional check
  made the whole pull request red, and a pull request with no `fmt, clippy, tests` run could read green from
  another run. `closing_jobs` counted any job with closing records and no recorded outcome as a landing, which
  a held job is not: `hold_for_disk` commits a candidate and the opening records and no outcome.
- **Decision:** (1) `classify_checks` judges only the check run named `CI_AGGREGATE_JOB` (`fmt, clippy, tests`),
  found by name alone (the highest id when several carry it; a run with no id counts as 0). Failed is red, a
  missing or unfinished run is pending, anything else is green. Every other failed check run and every failed
  legacy status becomes a note. The verdict and the notes come from one read (`CheckReport`, from
  `PrHost::check_report`, whose default wraps `checks` with no notes), so there is no extra API call and the
  notes cannot disagree with the verdict. `wait_for_checks` keeps the notes of the read behind its final
  verdict only, and `land_pr` adds them to `PrReport.warnings`. `EARLY_RUN_JOB` is the same constant. (2)
  `closing_jobs` leaves out a held job: a candidate, no verification, no outcome and no later outcome. A job
  with an outcome and no verification still returns `Uncovered::NoVerification`. A commit that changes governed
  content without landing a job still falls to `Uncovered::GovernedChange`, so main's landing check is as strict
  as before.
- **Assumption:** The required check has one fixed name. A repository whose CI has no job of that name reads as
  pending and does not land (before, a missing early run only ended the early wait).
- **Alternatives:** (a) A second method that reads the optional failures again: two more API calls per look, and
  notes that could disagree with the verdict. (b) Change `PrHost::checks` to return the report: every host fake
  would change. (c) Reuse `parse_check_run`: it drops a run with no id, so a fake without one would read pending.
  (d) Exempt every job without an outcome from the verification check: a finished job's closing records carry
  an outcome and must keep needing one. (e) Read the required checks from the branch protection: a larger
  change to the host reads.
- **Tradeoff:** Optional failures no longer stop a landing; they appear as warnings in the report, which the
  drain does not yet print.
- **Reversal cost:** Low. Restore the any-failure rule in `classify_checks` and drop `held` in `closing_jobs`.
- **Follow-ups:** Read the branch's required checks from the host instead of the fixed name; print the report's
  warnings in the drain output.
- **Provenance:** Read: `crates/athena-core/src/gh/client.rs` (`classify_checks`), `gh/early.rs`
  (`wait_for_checks`), `crates/athena-gate/src/invariant.rs` (`closing_jobs`, `classify_pre_merge`),
  `crates/athena-core/src/run/close.rs` (`push_closing_records`). Measured:
  `cargo test -p athena-core gh::`, `cargo test -p athena-gate landing_tests`,
  `cargo test -p athena-cli --test external_calls`.

## D150 · Pending-check merge refusals no longer fire D87's signal

- **Case:** D87's hard signal (a merge refused with 405 or 422 in the landing phase) fired on a merge the host
  refused only because a required check was still running. The host answers such a merge with 405 and "Repository
  rule violations found", and `land_pr` already treats that as a wait. The refusal still reached the host-error
  log like any other, so D87 went under review though the repository allows merge commits.
- **Root cause:** The signal matched on operation, phase and status alone, and a host-error record had no field
  that told a refusal made while checks were pending from a refusal of the merge method.
- **Decision:** (1) `athena.host-error/1` gains an optional `checks_pending` field, written only when true, so a
  record written before it reads and writes back unchanged. (2) `GhClient::merge` marks the log entry of its own
  refused call when the refusal is a rule violation and a read of the checks then says pending; the mark is set by
  the entry's id, so entries logged later cannot be marked by mistake, and a failed read leaves the entry
  unmarked. (3) The D87 signal ignores a marked record. This follows D87: its signal, threshold and name are
  unchanged, and a merge refusal that is not marked still fires on the first job. Pending-check merge refusals no
  longer fire D87's signal.
- **Alternatives:** (a) Mark the last logged merge entry from `land_pr`: that depends on call order. (b) Carry the
  entry id on the error, or add a field to `GhFailure`, or change `PrHost::merge`: each changes many callers and
  fakes. (c) Drop 422 or match on text: a real merge-method refusal must still fire. (d) A new schema version of
  the record: a new variant and migration for one flag.
- **Tradeoff:** The client reads the checks once more when a merge is refused by the rules, and `land_pr` reads
  them again; if a check finishes between the two reads, a refusal is marked and `land_pr` returns it as an error.
  That cannot fire D87 wrongly. A build older than this change rejects a record that carries the field
  (`deny_unknown_fields`), so only a record of a pending refusal is affected.
- **Reversal cost:** Low. Remove the field, the mark and the extra condition in the matcher.
- **Provenance:** Read: `crates/athena-core/src/watcher.rs` (`D87_SIGNAL`, `HostErrorSignal::matches`),
  `crates/athena-core/src/gh/client.rs` (`call`, `merge`), `gh/landing.rs` (`land_pr`),
  `gh/transport.rs` (`HostErrorLog`), `crates/athena-data/src/records.rs` (`HostError`). Measured:
  `cargo test -p athena-core watcher`, `cargo test -p athena-core gh`, `cargo test -p athena-data`,
  `cargo test -p athena-cli decisions`.

## D151 · A producer that reaches its deadline keeps its work as a candidate, and a retry resumes from it

- **Case:** On 2026-10-31 three long jobs lost everything when the producer reached the 3000 s deadline: the
  check-slowdown fix twice and the GitHub-result job once (as stated in the request; the job records were not read
  here). D124 raised the deadline and named, as alternative (c), keeping a producer's work when it times out,
  "queued, not built here". Before this change a deadline moved the work tree to a directory outside the
  job's own directory and wrote a progress note; no commit was made, the job had no candidate record, and the closing
  did not name what was kept, so the work was invisible to the job's history and lost with the state directory.
- **Root cause:** The deadline path kept a directory, not a candidate. Every other stop that has work (an
  environment stop, a refused change, a rejection) records a candidate commit; only this one did not, so nothing
  in the records said what was kept and a retry's brief could not name it.
- **Decision:** (1) At the deadline the snapshot's change list is committed as a candidate by the same code
  that builds every candidate (`Athena::build_candidate`), recorded in `candidate.json` and the outcome, and named
  by its short commit in the outcome reason and the progress note. The job still closes `timed_out`, and the reason
  still starts `the producer did not complete: `, so it is not read as an environment stop. (2) No admission
  runs at the deadline: the work is unfinished and the retry's own candidate is admitted in full. (3) The note
  gains a "Still to do" list, the plan's files and the reading's deliverables with no change yet. (4) A retry of a
  timed out job seeds its producer from the candidate commit, through the path a retry of a rejected candidate
  uses, and its brief's "Resume" section names the earlier job and candidate and quotes the note. (5) The kept
  directory remains only as the fallback when no commit can be built, and for jobs that kept one before this
  change. (6) No resume mark is written, and `timed_out` is not made a resumable stop. This follows D124, alternative
  (c), and leaves `producer_timeout_s` at 3000.
- **Alternatives:** (a) Keep only the directory and add a line to the note: that is the old behavior, and leaves
  no commit and no record. (b) Reuse the environment-stop resume mark: a resumed job skips the producer and goes to
  the checks and the verifier, which would judge a half-done candidate and reject it. (c) Run admission at the
  deadline and keep nothing on a violation: this loses the work the change exists to save, for a rule the retry
  can satisfy. (d) Delete the directory mechanism: older timed out jobs would no longer resume, and it touches
  the snapshot code for no gain. (e) Quote the earlier plan in the retry brief: a larger brief; the note carries
  only the files the plan still needs.
- **Tradeoff:** The candidate commit is an object in the repository that no branch names, so a garbage collection
  can remove it; the retry then falls back to the directory if there is one, and otherwise starts from the base.
  The commit holds only the change list against the base, so a file the producer made that the change list
  leaves out is not carried. The commit is built before admission, so it can hold content that admission would
  refuse; it is local and unreferenced, and the retry's candidate is admitted in full. The reader of a retry now
  sees the timed out job's changed files and must account for them in its reading, as for a rejected job; this
  makes some readings of retries of timed out jobs refused that were accepted before, and the refusal rate was
  not measured.
- **Reversal cost:** Low. Build no candidate in `keep_timed_out_work` and seed from the directory only; the
  records of jobs already closed stay valid, since `candidate.json` is a record every candidate has.
  Proposed signal, not measured: reverse it if retries from a kept candidate are rejected for the kept edits more
  often than retries from the base.
- **Provenance:** Stated: the request of 2026-10-31 (the three lost jobs, the behavior wanted). Read:
  `crates/athena-core/src/run/mod.rs` (`keep_timed_out_work`, `timeout_seed`, `dispatch`),
  `run/producer.rs` (`producer_loop`, `producer_snapshot`), `run/candidate.rs`, `run/close.rs`,
  `crates/athena-core/src/state.rs`, `crates/athena-core/src/reading.rs` (the prior-result check),
  `crates/athena-core/src/scope_guard.rs` and `disk.rs` (how a timed out reason is classified),
  `crates/athena-context/src/briefs.rs`, `crates/athena-git/src/snapshot.rs`,
  `crates/athena-cli/tests/lifecycle.rs`, and the D124 entry. Measured: `cargo test -p athena-cli --test
  lifecycle` and the unit tests in `crates/athena-core/src/run/tests.rs`. Not measured: how often a deadline
  produces a change list that a retry can finish, or the effect on cost per job.

## D152 · The ontology test compares each term with its governing sources, and excuses are bounded

- **Case:** `docs/ontology.toml` was seeded in job 20261017-173508-0wtc with seven terms, and its test checked only
  structure: each term has a definition, a misread, sources that exist and relations that resolve. A Hermes entry
  that named only the studied tool, and not the Orchestration role that `BRIEF.md` gives Hermes in the pantheon
  table, would have passed. Job 20261025-214509-y179 named the gap (as stated in this job's request; the records
  of that job were not read here). Job 20261027-054251-33v7 added a content check and was rejected: it let a term
  excuse a whole file, six of the seven terms did, and for those the check read nothing (the verifier's finding,
  as quoted in this job's brief).
- **Root cause:** Two faults, one behind the other. (1) The test checked the file's shape and never read the
  sources it cites, so a definition could disagree with them, and three did (below). (2) The check added in
  job 20261027-054251-33v7 had an unbounded excuse, a file-wide one with no marker. A check that can be met by
  excusing is met by excusing, so it became the prose-only guard again, only longer.
- **Decision:** (1) `claim_problems` in `crates/athena-cli/tests/ontology.rs` is generic over all terms. For each
  term it scans `BRIEF.md` and the term's file sources for lines naming the term or an optional alias, as a whole
  word, case-sensitive. (2) Each term lists `senses`, `{ in, marker, says }`: the marker is a whole-word phrase that
  must be on such a line in that file, and the definition must hold the `says` phrase. A stale marker is flagged,
  and so is a term with no sense that passes both ways. (3) A line where the term opens a bullet, heading or table
  row and is followed by `:` or `|` defines it or gives it a role. Every such line must be covered by a sense
  marker, so a source that names a second sense cannot be missed: dropping the Orchestration sense from Hermes
  flags the pantheon row. (4) `excused` is optional, per marker: exactly one file, a marker that says more than the
  term's name, and a reason. There is no file-wide excuse. An excuse that covers no identifying line is stale, and
  one that covers more than two lines is too broad; both are flagged. The real file has none. (5) Tests change the
  parsed real file (drop a `says` phrase from each term's definition, drop a sense) and assert that the term is
  flagged by name. (6) Three definitions disagreed with their sources and are corrected: `planning` said job
  planning was proposed and not built, but `docs/design/job-planning.md` records that it was built, turned off by
  its keep rule (D135) and now runs for hard jobs only (D143); `Athena` omitted that it is also the third studied
  instance, and now says how the opening of the brief calls the program the system; `landed` omitted
  `merged-unverified` and that a landed job is identified from records, both from
  `docs/design/native-pr-landing.md`. `Sri` gains that Sri owns the requirements, and `product versus system` gains
  aliases `Loop B` and `first product`, which the sources use where the phrase itself never appears.
- **Alternatives:** (a) A prose rule in the ontology header that definitions must agree with sources: no mechanism,
  and the defaults say rules that matter are enforced by mechanism. (b) A measure-first stage that measures drift
  before any check exists: that is the speed-work direction of job 20261025-214509-y179, it adds a stage where a
  test suffices, and it is out of scope here. (c) Keep the file-wide excuse and bound it by review: that is the
  rejected design. (d) Classify every line that names a term: Athena alone is named on about 130 lines of `BRIEF.md` (estimate), so it
  would force broad markers or blanket excuses. (e) Match markers as substrings or regular expressions: a substring
  reads `cat` in `concatenate`, and a regular expression adds a dependency and hides the sense.
- **Why the check is in the ontology test:** it runs under `cargo test --locked` on every change, reads the real
  sources, and sits next to the file it protects. No new stage, record kind or production code is needed.
- **Tradeoff:** Only identifying lines must be covered, so a new sense that is named only in running prose passes
  until someone lists it; the check bounds the common case (a definition or role line) and not every mention. The
  identifying-line rule is a heuristic on line shape, and a wrapped line that starts with a term name and a colon
  needs an excuse. Markers are tied to current wording of the sources, so a reworded source line makes a marker
  stale and the test asks for it to be updated. The limit of two lines per excuse is a judgement, not measured.
- **Reversal cost:** Low. Remove `senses`, `aliases` and `excused` from the file and `claim_problems` from the
  test; the structural check is unchanged.
- **Provenance:** Stated: the request to retry job 20261027-054251-33v7 and its verifier's finding that source-only
  excuses disabled the content check for six of seven terms. Read: `crates/athena-cli/tests/ontology.rs`,
  `docs/ontology.toml`, `BRIEF.md` (the lines naming each term), `docs/design/job-planning.md`,
  `docs/design/native-pr-landing.md`, `docs/records.md`. Measured: `cargo test -p athena-cli --test ontology`.
  Not measured: how often a source changes the wording a marker relies on.

## D153 · The reading check refuses boundary words only where they can reach a file

- **Case:** `check_boundary_and_repo_files` refused any reading whose free text held a word the boundary scan
  rejects. The request for this job states that one request was refused six times on 2026-10-31 and another
  twice on 2026-10-30, each time for prose alone (counts as stated by the request; the records of those jobs
  are not in this job's snapshot, so they were not read or measured here).
- **Root cause:** The check was scoped to every text field, but the risk it guards against is a word reaching a
  tracked file. A reading is a record, and `xtask/tests/policy.rs` skips `records/`, so a word in the summary,
  assumptions or out-of-scope list is never scanned as a file. The writer already gets the word list and runs the
  scan on its own files (D73). The rule was wider than its reason, so it refused readings that no file check
  would have failed, and each refusal cost the reader another round.
- **Decision:** Narrows the word check in `check_boundary_and_repo_files`. The boundary scan runs on every
  deliverable path and on every acceptance criterion of kind `content` (text that says what a file must hold),
  and nowhere else in the reading. The title, summary, assumptions, out-of-scope list, defaults applied, the
  decline, hard and urgent reasons, the question, the departures and `behavior` criteria are no longer scanned.
  `reading_text_fields` became `file_bound_text_fields`. The repository-file checks, the name and signature of
  the check, the request-text scan and the boundary word list are unchanged. The refusal text now says to
  reword the "deliverable path or content acceptance criterion". The module docs of `reading.rs` state the
  scanned and unscanned fields and the reason. Tests: a word in the summary or an assumption is accepted; a
  word in a deliverable path or a `content` criterion is refused and named; a word in a `behavior` criterion,
  title, out-of-scope item, defaults, departures or a reason is accepted. The refusal corpus gains a
  `boundary-word` input form with four cases, and the end-to-end test in `run_pin_tests.rs` that asserted the
  old summary refusal now puts the word in a content criterion and has a twin for the summary.
- **Alternatives:** (a) Keep scanning every acceptance criterion and drop only the other prose fields:
  `behavior` criteria name commands and checks, not file text, so this still refuses for words that cannot reach
  a file. (b) Remove the word check from readings: a word in a deliverable path or in text a criterion tells the
  writer to write reaches a file and fails the policy scan at verification, so the early refusal is worth
  keeping there. (c) Exempt the refused requests, or allow a retry past the check: it leaves the rule too wide
  and the next prose-only refusal in place. (d) Change the word list or the scan in `athena_context::briefs`:
  the scan is the one the policy test runs, and only where the reading check applies it is wrong.
- **Tradeoff:** Criterion kind is the only signal in the record, and it is imperfect. A `content` criterion
  that describes a document without quoting text is still scanned, so it can be refused when no word would
  reach a file. A `behavior` criterion that quotes output is not scanned, so a writer could copy a word from it
  into a test; the writer's scan (D73) and the policy scan at verification catch a word that reaches a tracked
  file. Separately, the title, summary and criterion texts reach landing commit messages (`run/close.rs`) and
  the pull request title (`run/mod.rs`, `gh/early.rs`). The writer's scan and the policy scan cover tracked
  files only, and nothing scans commit messages or the pull request title, so this change leaves that path
  unscanned; before it, the reading check was the only gate on that text. The proposed follow-up, not done here,
  is to run that text through `athena_context::briefs::plain_boundary_text` at those sinks, with a test that a
  landing message and pull request title pass `boundary_scan`. That is a separate behavior change for the user to
  decide.
- **Reversal cost:** Low. Return `file_bound_text_fields` to the full field list and restore the old tests.
- **Provenance:** Stated: the request's counts of refusals and its premise that the risk is a word reaching a
  tracked file. Read: `crates/athena-core/src/reading.rs`, `crates/athena-core/src/run/close.rs`,
  `crates/athena-core/src/run/mod.rs`, `xtask/tests/policy.rs`, D73. Measured: `cargo test -p athena-core --lib
  reading`, `--lib run_pin_tests` and `--test refusal_corpus`, and `cargo test -p xtask --test policy`. Not
  measured: how many past readings the old rule refused for prose alone, and how often a writer copies a word
  from a `behavior` criterion.

## D154 · The Claude Code pin stays exact; `cargo run -p xtask -- repin` moves it

- **Case:** Claude Code updates itself. The next run then fails in `check_pinned`, because the installed version
  no longer equals `agents.claude_version` in `athena.toml`, and the person running Athena had to edit the pin
  by hand. The refusal said only to run `./setup.sh`, which cannot help: setup also looks for the pinned
  version and would install the old one beside the new.
- **Decision:** The pin stays an exact match. A new command, `cargo run -p xtask -- repin [--claude <path>]`,
  runs `claude --version` on the binary setup chose (`claude_bin` in the machine config, else `claude` on
  `PATH`) and rewrites only the version inside the quotes of the `claude_version` line of `athena.toml`. Every
  other byte stays, and a second run changes nothing. An empty or non-numeric version, a failed probe or a file
  with no `claude_version` line is an error and the file is not written. The version-mismatch refusal now names
  the found and pinned versions and says to run that command. Tests: `cargo test -p athena-agent` (refusal
  text, exact version accepted) and `cargo test -p xtask` (rewrite, idempotence, refusals).
- **Alternatives:** (a) Accept newer patch versions: the worker would no longer be held constant, and a
  patch can change behavior the hermetic flags rely on. (b) Repin automatically at run time: a run would then
  adopt whatever version is installed without anyone looking at it, and a pin that moves by itself is not a pin.
- **Tradeoff:** After each Claude Code update someone must run one command and commit the changed
  `athena.toml`. That is the cost of keeping the pin a deliberate choice.
- **Reversal cost:** Low. Delete `repin_command` and its tests and restore the old message.
- **Provenance:** Read: `crates/athena-agent/src/claude.rs`, `xtask/src/main.rs`. Measured: the tests named
  above. Not measured: how often Claude Code updates.

## D155 · Landing becomes a continuous drain step

- **Case:** Throughput review `20261105-070420-vq95` reported a median of 464.5 minutes per landed job, of which
  landing and rebuild took 440.1 and the other five stages together about 21. The review proposed making landing
  a continuous step of the drain and predicted a saving of 420.0 minutes per landed job.
- **Decision:** Proposed, nothing built. Design note `docs/design/continuous-landing.md`. When the verifier
  passes, the job joins the one ordered landing queue of `docs/design/async-drain.md` sections 6 and 7 and its
  worker is free. The queue head rebases and its pull request merges automatically by the existing REST path
  (`land_pr`, `merge_via_rest`). A job whose poll ends pending stays in the queue and is polled again inside the
  drain, for a limit H at the head, then steps aside keeping its order, then goes back to the user. A merge the
  host refused goes to the user at once. The rebuild keeps its lock, because a landing moves the checkout the
  build reads, and runs once per batch at a boundary bounded by K landings or M minutes. A failed rebuild keeps
  the rule of D140: landing is held and nothing lands on a main the drain cannot build. The first build job
  measures the 440.1 minutes by phase; H, K and M are set from it. A change that implements the design must cite
  the review id in its request text, and the next throughput review scores the 420.0-minute prediction.
- **Alternatives:** (a) Raise `max_concurrency` only: jobs land racing, with no order. (b) Enable the host's
  auto-merge at enqueue: it needs a repository setting the code does not show, and the merge would happen outside
  the ordered queue. (c) A new merge path in the drain: it duplicates `land_pr` and its safety checks. (d) A
  shorter CI wait: it leaves the queue, the pass-over and the lock wait. (e) First in, first out with no limit at
  the head: one job that never clears blocks every later landing. (f) A rebuild from a fixed commit in a separate
  worktree: it needs a second cold `target/` and changes where `setup.sh` runs; kept as a later option. (g) Do
  nothing.
- **Tradeoff:** The saving is the review's prediction, not a measurement, and it depends on how the 440.1
  minutes split by phase, which no record shows today. Batching the rebuild keeps the drain on the old binary for
  longer. Releasing the worker early lets more jobs wait in the queue at once.
- **Reversal cost:** None while nothing is built. Once built, each build job is a separate change that can be
  reverted on its own, and the limits H, K and M can be set to today's behavior.
- **Provenance:** Stated: the review's figures (440.1, 464.5, about 21, 16070.4 / 366 idle, 420.0 predicted),
  from the request text; `THROUGHPUT.md` was not in the evidence snapshot. Read: `docs/design/async-drain.md`,
  `docs/design/native-pr-landing.md`, `docs/design/warm-baseline-build.md`, `docs/design/hestia.md`,
  `crates/athena-cli/src/drain.rs`, `crates/athena-cli/src/wiring.rs`, `crates/athena-core/src/gh/landing.rs`,
  `crates/athena-core/src/status.rs`. Not measured: the split of the 440.1 minutes by phase, the duration of one
  rebuild, and whether the host's auto-merge is enabled.

## D156 · A decision names the code it governs, and a change to that code must reconcile it before verification

- **Case:** Two jobs, 20261010-225741-yvk0 and 20261105-180339-w5h7, were each rejected at the final verdict for a
  statement their change had made false. The first reversed a decision of this log (D08) and left it standing.
  The second raised a limit and left the `athena drain --help` text saying "at most 8". Both are one failure.
  The decision log is prose with no link from a decision to the code or limit it governs, so reversals were found only at the final verdict.
  The producer had no step that searched for the decisions its change contradicts, and the verifier was the first
  reader to try.
- **Decision:** `docs/decision-links.toml` gains a `[[governs]]` table beside its `[[link]]` tables: a decision id
  and the paths it governs (an exact file, or a directory prefix ending in `/`). The first entry maps D08 to
  `crates/athena-git/src/snapshot.rs` and `crates/athena-core/src/run/candidate.rs`. One parser and one rule live
  in `athena_data::decision_links`. At the top of `check_and_verify`, before the CI push, the early pull request,
  the checks and the verifier, Athena compares the change's paths with the base commit's list. A governed
  decision whose paths the change touches fails the job unless the change adds a `[[link]]` whose `older` is that
  decision and whose `newer` is an entry the change adds to `docs/decisions.md`. The link's status is not read, so
  an entry that amends the decision and an entry that replaces it both count, and a change that reverses nothing
  can add a one-line entry that says the decision was checked and stands, with an `amended` link. The job closes
  failed with a reason that begins `decisions not reconciled:` and names each decision, the paths and the fix. The
  reason is not an environment stop, so `athena retry` starts a new producer, and `retry_findings` now returns
  that reason for a job closed this way, so the retry brief lists the decision ids under "Findings you must
  address". A governed id that is not an entry of the log is a finding of the backtest's condition (a). The
  `athena drain --help` ceiling is filled in from `MAX_CONCURRENCY_CEILING` when the command is built, so the
  limit the text states is the limit the code enforces. Tests: `cargo test -p athena-data decision_links`,
  `cargo test -p athena-core --lib governed`, `--lib retry_findings`, and `cargo test -p athena-cli --bin athena
  governs` and `drain_help`.
- **Alternatives:** (a) A language-model judgment of whether a change reverses a decision: not mechanical and not
  testable offline. (b) Scan the prose of the log for the words of the decision: it finds statements, not the
  code they describe, and misses a limit repeated in help text. (c) Make the check a failing check run so the
  verifier reports it: the verifier would still be started on a candidate already known to fail. (d) Send the
  finding back inside the producer's loop, as the replay is: it would give the producer the finding in the same
  run, but it needs changes to the producer loop and the send-back text; named as a follow-up. (e) Reword the
  help text only: it fixes one instance and leaves the class.
- **Tradeoff:** Every change to a governed path now needs a log entry and a link, even when it reverses nothing,
  and the finding reaches the producer on the next attempt (the retry brief), not in the same run. The seed list
  holds one decision, so only code that D08 describes is refused; each decision added raises the refusals on
  changes to its paths. Other copies of the ceiling in design prose are not checked.
- **Reversal cost:** Low. Remove the call in `check_and_verify`, the `[[governs]]` table and the module. Nothing
  recorded depends on them.
- **Provenance:** Stated: the two introspections' causes and the request's failure class. Read:
  `crates/athena-cli/src/decisions.rs`, `crates/athena-cli/src/backtest.rs`, `crates/athena-core/src/run/mod.rs`,
  `crates/athena-core/src/reading.rs`, `crates/athena-core/src/disk.rs`, D08. Measured: the tests named above.
  Not measured: how many future changes will touch the two D08 paths, and whether authors will add the link or
  work around it.

## D157 · The test that builds the snapshot fixture writes its script through a shared helper; D08 stands

- **Case:** Tests that write a stand-in script and run it can fail with "Text file busy" when another test thread
  forks while the writing test still holds the script open. The change adds `athena_git::script_writer` and
  converts the test fixture `user_repo` in `crates/athena-git/src/snapshot.rs` to it, which touches a path D08
  governs.
- **Decision:** Amends D08 in prose only: D08 was checked for the `crates/athena-git/src/snapshot.rs` change and
  stands. Only test code in that file changed; the snapshots, their throwaway repositories and the candidate
  build are untouched.
- **Alternatives:** None considered; the change is a test fixture edit.
- **Tradeoff:** None for D08.
- **Reversal cost:** Low; revert the fixture edit.
- **Provenance:** Read: D08, D156, `crates/athena-git/src/snapshot.rs`.

## D158 · Hand-kept mirrors are compared with their sources by content, through one registry

- **Case:** Five jobs (20261017-173508-0wtc, 20261025-214509-y179, 20261031-172040-kq9v, 20261106-002344-jn5t and
  20261106-062207-cbcc) failed for one cause. Root cause: a file kept by hand as a mirror of a governing source is
  tested for its structure only, not its content against the source. The ontology was checked for its shape while
  a term's second sense (Hermes as a role) was missing. The CI `athena-bin` cache key listed nine globs while
  `status::BUILD_PATHS` listed five. A new test file had no line in `xtask/shard-timings.txt`. A decision was
  rewritten in `docs/decisions.md`, which is append-only. Each was found at the final verdict, by the verifier or
  the full suite, a stage after the producer could have fixed it.
- **Decision:** `crates/athena-core/src/mirrors.rs` holds `REGISTRY`, one entry per hand-kept file: the mirror, its
  source (`Path`, `Globs`, `GitHead` or `Docs`) and a comparison rule. Four rules. (a) `TimingUnits`: every
  `--test` and `--lib` unit on disk (`crates/*/tests/*.rs`, `crates/*/tests/*/main.rs`, `crates/*/src/lib.rs`, and
  the same under `xtask/`) has a line in `xtask/shard-timings.txt`, and every such line has a unit. (b)
  `AppendOnly`: `docs/decisions.md` starts with the exact bytes of its base version. (c) `HashFilesCover`: the
  `hashFiles` globs of every `athena-bin` key in `.github/workflows/ci.yml` and the `BUILD_PATHS` array parsed out
  of the work tree's `crates/athena-core/src/status.rs` cover each other, both ways. (d) `OntologyTerms`: every
  line of `BRIEF.md` or a term's file source that opens a bullet, heading or table row with a term's name and a
  `:` or `|` is covered by a sense or an excuse of that term in `docs/ontology.toml`; the walk moved out of
  `crates/athena-cli/tests/ontology.rs` into the module, which now calls it, and a new test checks that the two
  TOML parsers read the same terms. Each message names the file and the fix. Rule (c) reversed the direction of
  the old copy: `BUILD_PATHS` gains `rust-toolchain.toml`, `athena.toml`, `defaults.toml` and
  `docs/system-facts.md`, so it has nine roots. Those files are compiled into the binary or change the compiler,
  and the CI key already hashed them, so a landing that changed one left a stale binary the drain did not see.
  The text of D140 that lists five paths is outdated; the constant is the source. The registry runs in two
  places. In the producer loop (`run/producer.rs`), after every report and before verification, for entries
  whose files the producer's change touches (`Mirror::watches`), in Athena's own source tree only
  (`is_athena_source`), never in a nested run: a drift is sent back through the one shared send-back, with a
  leading sentence and a section naming each file and fix. And the `athena-cli` test target `mirrors` runs every
  entry unfiltered over the real files under `cargo test`, runs a drifted fixture for each entry (an exhaustive
  `match` on the rule, so a new rule needs a fixture and a new entry with an existing rule needs none), compares
  the derived units with `cargo metadata`, and pins the parsed `BUILD_PATHS` to the compiled constant. The line
  `athena-cli --test mirrors 6.00` (an estimate) is added to `xtask/shard-timings.txt`, which rule (a) and
  `xtask/tests/ci_shards.rs` both require. The drain help text, its doc comment and `README.md` now name
  `BUILD_PATHS` instead of repeating the old list. The producer brief gains a short note to run the target.
- **Alternatives:** (a) One more one-off test per mirror, as the five jobs did: fixes an instance and leaves the
  class. (b) Put the registry in `xtask`: it does not depend on the core, and its tests run outside the producer's
  loop. (c) Compare `BUILD_PATHS` as compiled into the running binary: the binary can be older than the work tree,
  so the check would judge the tree by an old build. (d) A hook in `run_check`: it runs after handover, in the
  verifier's snapshot, where a drift can be excused as pre-existing. (e) Run the touched entries on the base tree
  too and report only new findings: it needs a materialized base tree for the rules that scan the disk.
  (f) Edit `.github/workflows/ci.yml`: governance, and the key already holds the true input set.
- **Tradeoff:** The producer-loop filter is per entry, not per finding. A producer that touches a file an entry
  watches is charged with every finding of that entry, drift already in the base included. This is accepted
  because the repo test runs the same entry unfiltered under the configured test check, so base drift fails the job
  at verification anyway, and the early send-back costs no extra failure. The drift shares the one send-back
  with the unmet criteria: a producer already sent back for those gets no second chance, the drift stays, and the
  repo test fails it. Rule (b) compares with the base commit's text, so it bites on uncommitted edits; the pinned
  hash in `crates/athena-cli/src/decisions.rs` still guards committed history, and `xtask`'s
  `BUILD_INPUT_GLOBS` stays a separate pin. Rule (a) derives `--test` and `--lib` units only; `--doc` and `--bin`
  units stay with `xtask/tests/ci_shards.rs`. A change to `athena.toml`, `defaults.toml`, `rust-toolchain.toml` or
  `docs/system-facts.md` now triggers the drain's rebuild. Registering a new mirror, and the producer-brief note,
  are prose-only: nothing finds a hand-kept file that has no entry. `crates/athena-core/src/checks.rs` is
  unchanged: the check belongs in the producer loop, before handover, not in a check run after it.
- **Reversal cost:** Low. Remove the module, its call in the producer loop, the test target and the timings line;
  restore the five-path list. Nothing recorded depends on them.
- **Provenance:** Stated: the five introspections' causes and the request's failure class. Read:
  `crates/athena-core/src/status.rs`, `crates/athena-core/src/run/producer.rs`, `crates/athena-cli/tests/ontology.rs`,
  `xtask/tests/ci_shards.rs`, `xtask/tests/policy.rs`, `.github/workflows/ci.yml`, D140, D156. Measured:
  `cargo test -p athena-core mirrors`, `cargo test -p athena-cli --test mirrors`, `--test ontology` and
  `--test drain`. Not measured: how many future jobs add a hand-kept file without registering it.

## D159 · A stale job is retried by merging its kept candidate onto the branch tip and verifying the merged tree

- **Case:** D10 left out alternative (d), "Automatic re-verification on the new base", "until stale landings
  recur", and made a stale job a job that must be asked again. Stale landings now recur with parallel jobs: two
  jobs dispatched from one base both pass verification, and the one that lands second finds the branch moved. Asking
  again throws away a candidate that was verified and costs a whole new planner, producer and verifier run for work
  that may merge without a conflict.
- **Decision:** This reverses alternative (d) of D10 in one respect and keeps the rest of D10. `athena retry <job>`
  accepts a job closed `stale`. The staleness rule in `land::plan` is unchanged, and so is the rule that the landed
  fingerprint must equal the verified one. The retry is a new job. It reads the candidate commit from the stale
  job's `candidate` record and merges it onto the tip with a three-way `merge-tree` from the candidate's own base.
  A clean merge goes to the resume path in a merge mode: the merged tree becomes the candidate on the new base,
  admission, the checks, the replay and the verifier run on it, and no planner or producer runs. The landing is then
  the ordinary one, so what lands is what was verified on the merged tree. A conflict starts an ordinary producer
  run whose working directory is seeded with git's conflicted merge, and whose brief names the conflicted paths. A
  candidate that still holds an opening and a closing conflict marker line in one of those paths closes the job
  before the checks and the verifier. Git also lists conflicts that write no marker lines (modify/delete, rename,
  binary), and the marker check cannot see them: the brief tells the producer to decide such a path explicitly and
  report it, and the verifier judges the result. When the candidate or its base is gone, the base is no longer an
  ancestor of the tip, or the request is pinned, the retry starts from the base, as a retry always did. A merge that
  leaves the tree equal to the tip fails the job, because the branch already holds the candidate's changes. The
  retry is explicit: no drain re-verifies a stale job by itself.
- **Alternatives:**
  - (a) Keep D10 as it was: a stale job is asked again. It repeats work that was verified, which parallel jobs make
    routine.
  - (b) Land the old candidate merged onto the tip without verifying again: the merged tree has another fingerprint
    than the verified one, so `land::plan` refuses it, and landing unverified content is what D10 forbids.
  - (c) Re-verify every stale job by itself in the drain: out of scope here, and it spends verifier cost on jobs
    nobody asked to retry.
  - (d) Copy the candidate's changed files over the new base, as the resume path does: it overwrites the tip's
    hunks in a file both sides changed, so the verified tree would not hold the tip's work.
- **Tradeoff:** A retry of a stale job costs a reader run and a verifier run, not a producer run, when the merge is
  clean. The reading is made again, so the user sees and accepts it as for any retry. A merge can be clean in git's
  terms and still wrong in meaning; the checks and the verifier run on the merged tree for that reason. The marker
  check sees text markers only. A conflict that git keeps as one side, with no marker lines, relies on the
  producer's explicit decision and on the verifier. The kept candidate is an unreferenced commit, so a `git gc` may
  remove it, and the retry then starts from the base.
- **Reversal cost:** Low. Remove the stale branch of `Athena::stale_seed`, the merge mode of `resume_candidate`, the
  marker check in `check_and_verify` and `Git::merge_tree_report`, and refuse `stale` again in
  `earlier_attempt_with`. Nothing recorded depends on them: a retry is an ordinary job.
- **Provenance:** Stated: the request to retry job 20261106-161947-pdwd, and D10's own condition for alternative (d).
  Read: D10, D08, `crates/athena-core/src/land.rs`, `crates/athena-core/src/run/mod.rs`,
  `crates/athena-core/src/reading.rs`, `crates/athena-git/src/lib.rs`. Measured: the lifecycle tests for a clean
  merge, a conflict, leftover markers, an empty merge and a deleted conflicted file, and the `land.rs` tests that
  refuse content that differs from the verified content. Not measured: how often stale landings recur, how often a
  stale candidate merges cleanly, or how often a conflict leaves no marker lines.

## D160 · Executable stand-ins are written by one test-only helper in `athena-testkit`, and a scan guards it; D08 stands

- **Case:** Tests that write a stand-in script and run it failed at random with "Text file busy". The helper added
  by D157 lived in `athena-git`, so `athena-cli`, `xtask` and others could not share it without a production
  dependency, and one test still wrote its script in-process. Nothing listed the write sites. The change moves the
  helper into the new crate `athena-testkit`, converts the test fixture `user_repo` in
  `crates/athena-git/src/snapshot.rs` to the new path, and adds a scan of test code, which touches a path D08
  governs.
- **Decision:** Amends D08 in prose only: D08 was checked for the `crates/athena-git/src/snapshot.rs` change and
  stands. Only test code in that file changed; the snapshots, their throwaway repositories and the candidate
  build are untouched. The helper has one home, `athena_testkit::write_executable`, and the integration test
  `no_in_process_exec_writes` fails on any in-process executable write in test code.
- **Alternatives:** Keep the helper in `athena-git`: the other crates would need it as a dependency. Put it in the
  `athena-core` test-support module: `athena-git` and `athena-agent` could not use it. Retry at each run site: it
  hides the race and leaves the write sites unlisted.
- **Tradeoff:** One more workspace crate. The scan is a text check, so it flags lines that look like an executable
  write and cannot prove a race; the stress test measures the race itself.
- **Reversal cost:** Low; move the helper back, delete the crate and the scan.
- **Provenance:** Read: D08, D156, D157, `crates/athena-git/src/snapshot.rs`. Measured: the stress test, 0 busy
  files over 800 helper cycles and a nonzero count for the in-process control.

## D161 · A delivery request needs a behavior criterion that names a state the user observes, or the delivery out of scope; the check covers 1 of the 3 cited jobs

- **Case:** Job 20261014-082328-g6vy asked "Publish a first explainer page on how firstmate handles work." and the
  accepted reading said only that a page file exists. Reading acceptance read the delivery verb as a narrow
  deliverable and had no check against the state the user observes (a page someone can reach). Three jobs were
  cited as one class. Replaying their recorded request text through the gate (test
  `delivery_verb_replay_over_the_cited_jobs`) shows the class is two: 20261014-082328-g6vy holds a delivery
  verb; 20261014-174815-7bf8 (a ladder of requirements) and 20261017-173508-0wtc (an ontology decision) hold none.
  An earlier attempt claimed all three; that was wrong.
- **Decision:** `reading::check_outcome_state` is a `step!` in `refusing_check`, after `check_governance_coverage`
  and before `check_boundary_and_repo_files`. Scope: it covers 1 of the 3 cited jobs. The other two are another
  class, figurative or structural terms that need a glossary; they are not caught and are not touched here. It
  skips a reading with no capability, a question, or no deliverable. A verb is `publish`, `deploy`, `share` or
  `release`, at the start of a segment (a sentence, a line, a list part such as `2)`, `(a)`, `1.`, `-`, `*`) or
  after `and`, `then`, `please`, `also`, `should`, `can you`, `could you`, `would you`, `want to`, `need to`,
  `like to`, `going to`. It needs a delivery object within five words in the same segment: a page, site, docs,
  guide, report or similar, a version token such as `v1`, a destination such as `crates.io` or `production`, or an
  audience such as the team; or a pronoun (`it`, `them`) when such an object came earlier in the segment. A crate,
  package, binary, app, image or artifact is not an object by itself, and a following word such as `notes` or
  `button` makes the verb a noun, so "release the lock", "share the HTTP client", "share the parsing code between
  crates" and "add release notes" pass untouched. The reading passes when a criterion of kind behavior holds a
  whole-word state phrase (reachable, is served, HTTP 200, downloadable and similar), or when every detected verb
  or its `-ing` form is a whole word in an out_of_scope item. A content criterion with a state phrase does not
  pass, since a Grep on a file can meet it and that is the misread again. `url`, `tag`, `link`, `page`, `can open`,
  `serves` and a bare `available at` are not state phrases, because file-only criteria use them. The out_of_scope
  match is by whole word, unlike the substring match the governance check uses for paths, so "Changes to shared
  helpers" and "Release notes are unchanged" do not put a delivery out of scope. The check is placed after the
  governance check because that refusal names the missing workflow, the more specific repair, and the corpus case
  `delivery-request-naming-a-workflow-fails-governance-first` pins the order; it reads only the reading and the
  request, so it sits before the checks that compare files. There is no reader rule: the reader brief is at 1997
  of 2000 tokens and the six reading rules are fixed, so the reader learns of the check from the refusal text on
  its one re-read, which is the cost.
- **Alternatives:** Add a reader rule or a prompt line: no budget, and out of scope here. Match out_of_scope by
  substring as the governance check does: it accepts "Changes to shared helpers" and "Release notes are unchanged". Accept a state
  phrase in any criterion kind: lets a file-only content criterion pass by wording. Detect the verb anywhere or by
  substring: refuses "a share button" and "the release process". Check in the verifier: it sees the problem only
  after the producer has run. A general glossary or figurative-term check: the other class, a separate job.
- **Tradeoff:** More readings are refused; the higher refusal rate is intended, and the check applies only to
  requests with a delivery verb whose reading names no observable state. The expected share is 5% of newly refused
  readings, an estimate and not a measurement; the one count taken is that 29 of the 1045 recorded requests contain
  one of the four words anywhere, most as the noun "share". Limits: other verbs (ship, launch, upload), a verb in a
  comma list or as a gerund start, an object outside the lists, `reachable` said of a file, and a false refusal for
  a technical use with a visible object ("release the page lock"). A code-class delivery reading with a behavior
  criterion also needs the code survey the existing check asks for.
- **Reversal cost:** Low; delete the step line, the function and its constants, and the corpus cases.
- **Provenance:** Read: `crates/athena-core/src/reading.rs` (`refusing_check`, `check_governance_coverage`,
  `governance_is_covered`), `crates/athena-core/tests/refusal_corpus.rs`, the recorded request text of jobs
  20261014-082328-g6vy, 20261014-174815-7bf8 and 20261017-173508-0wtc. Measured: the replay test, 1 of the 3 cited
  requests refused. Counted: 29 of 1045 request records hold a delivery word.

## D162 · The mirror registry compares the finished diff of a prompt file and of the decision log with the structure they must keep

- **Case:** Two jobs failed for one cause. In job 20261015-095214-y8kr an edit to a prompt file joined two bullets
  into one line ("...suffice.- deliverables: ..."). In job 20261025-034452-wqp8 a new decision was inserted inside
  the entry above it and left that entry without its Provenance bullet. Root cause: nothing in the job compared the
  finished diff with the structure the file must keep. A prompt file is edited as free text and the decision log was
  checked for its shape only in a test, so both breaks were found at the final verdict, a stage after the producer
  could have fixed them.
- **Decision:** Amends D158 in prose only: D158 says the registry has four rules, and it now has six. The new
  rules are entries of `REGISTRY` in `crates/athena-core/src/mirrors.rs`, so the producer loop and the candidate
  gate run them with no new call site. `PromptStructure` covers `crates/*/prompts/*.md`, each file its own mirror
  (`Mirror::files`, `Mirror::covers`). It compares the new text with the base text and judges only lines the
  change adds: a list item the base kept on its own line must not sit inside another line, and an added list item
  must not hold a second item glued after its text, where an item head (`name:` or the next number) follows the
  second marker, so hyphens in prose are not found. `DecisionEntries` judges only entries that start after the end
  of the base, when the base is an exact prefix of the new text: a `## D<n> · ` heading, the id one greater than
  the highest before it, and a Provenance bullet inside the entry's own text. The decision log has one definition
  of a well-formed log, `decision_log_problems`, which the `athena-cli` log guard calls too. The append-only
  finding now names the entry that holds the first changed line, or the entry it was inserted before. The rules
  judge structure, not intent: the job carries no machine-readable intended edit, so a wrong word on the right
  line is not found. Other file classes, such as the design documents, and the truth of a changelog claim are not
  covered.
- **Alternatives:** A check after handover in the verifier's snapshot, where a break can be excused as old: the
  late stage is the failure. A registry entry per prompt file: a new role adds a file and nothing would notice a
  missing entry. A second copy of the log rules in `athena-cli`: the two can diverge. A threshold on changed lines:
  it flags honest rewrites and misses a one-line join.
- **Tradeoff:** A prompt edit that writes a base item head right after the end of a sentence is sent back once and
  must be reworded. The glob entry makes `Mirror::mirror` a pattern for one rule, so code that reads it as a path
  uses `files` and `covers`. Three files outside the request's listed deliverables changed because the change
  needs them: the `athena-cli` mirrors test (an exhaustive match on the rule), the producer-step tests in
  `crates/athena-core/src/run/tests.rs`, and `crates/athena-cli/src/decisions.rs` (the single log definition).
- **Reversal cost:** Low. Remove the two entries, the two rule variants and their functions, and restore the log
  guard's own parse. Nothing recorded depends on them.
- **Provenance:** Stated: the two introspections and the failure class. Read: `crates/athena-core/src/mirrors.rs`,
  `crates/athena-core/src/run/producer.rs`, `crates/athena-cli/src/decisions.rs`,
  `crates/athena-cli/tests/mirrors.rs`, D158, D160. Measured: `cargo test -p athena-core mirrors` on the shapes of
  both jobs, joined bullets and a decision inside another, and on prose that must not be found. Not measured: how
  many future edits break structure in a way these rules cannot see.

## D163 · The "Text file busy" race is closed at its writers: one helper for every stand-in, a scan that sees wrappers and an external `chmod`, and a short retry where production runs a file; D160 stands

- **Case:** Four jobs in a row failed to fix the flaky "Text file busy" (`ETXTBSY`) test failures. Each guarded the
  last symptom it saw: a shared helper, then a scan of call-site names (`set_permissions`, `from_mode`,
  `set_mode`), then a retry in one test. Root cause: an executable is written and run in the same process while a
  write handle or forked child still holds it. `exec` of a file that any process has open for writing fails, and
  a fork in another test thread copies the open handle into its child until that child execs. A scan keyed to
  names passes a test that reaches the same call through a wrapper such as `xtask`'s `set_executable`, or
  through an external `chmod`. The request that closes this asks for the cause to be stated first, every writer
  found by searching, all of them routed through the helper, and a scan that fails on the shapes the last
  version missed.
- **Decision:** Amends D160 in prose only: D160 stands (one test-only helper, `athena_testkit::write_executable`,
  and a scan guard it), and its rejection of a retry as the only fix still holds. The retry is added beside the
  helper as a second layer for production code that runs a file it was just handed, not instead of the helper.
  - **Sites.** The search `set_permissions|from_mode|set_mode|set_executable|chmod|.mode(` over
    `crates/*/{src,tests}` and `xtask` found these, each with what was done:
    - Converted to the helper: the `script` helper in the unit tests of `crates/athena-cli/src/slot_exec.rs`
      (an executable stand-in goes through `athena_testkit::write_executable`; a non-executable one is written
      with `std::fs::write`, because a new file needs no mode change). Its entry in the scan's exemption list is
      removed. The stand-ins of `crates/athena-cli/tests/slot_exec.rs`, `reconcile.rs`, `checks.rs`, `reading.rs`,
      `claude.rs` and `xtask`'s tests already used the helper.
    - Given a retry (they run a file they were just handed): `checks::run_check` (the spawn), `BinaryChecker::check`
      in `reading.rs`, `GhCli::gh` in `gh/transport.rs`, `run_bounded` in `run/mod.rs`, the real-cargo status in
      `slot_exec::run`, `claude_version` and the driver spawn in `claude.rs`, and in `xtask` the tool version
      check `found` and `check_credentials`.
    - Left as non-stand-in production use: `set_executable` in `toolconfig.rs` and its call (sets a repository
      file's recorded mode); `set_executable` in `xtask` (marks a downloaded or adopted tool) and its three
      calls; `set_write_bits` and `set_mode` in `crates/athena-git/src/snapshot.rs` (write-bit toggle and
      restore of a recorded mode, a D08 path, not edited); the write-bit toggles in `pin.rs` and
      `athena-core`'s `snapshot.rs`; `write_private` in `claude.rs` (`.mode(0o600)`, a private file); the mode
      reads in `pin.rs`, `slot_exec::find_program` and the git snapshot tests.
    - Left as string input, not a command: the `chmod` policy inputs in `athena-agent`'s `policy.rs` and the
      program list in `athena-cap-change`.
    - Left on purpose: `crates/athena-testkit/tests/stand_in_stress.rs` (its in-process variant is the control
      that measures the race), the scan file (it holds the planted violations as text), and the helper's own
      source in `athena-testkit`.
  - **The scan.** `crates/athena-testkit/tests/no_in_process_exec_writes.rs` keeps the direct-call checks and
    adds two. A wrapper is a function whose body both sets a mode (`set_permissions(`, `from_mode(`,
    `.set_mode(`, `.mode(<arg>)`) and sets an execute bit: an octal literal with an odd digit that no `!`
    negates, a `+x` string, or a `chmod` argument line. A call to a wrapper in test code is flagged when the
    wrapper is in the same file, or is `pub` or `pub(crate)` in another file of the same crate. An external
    `chmod` is flagged when the word and a command marker share a line (`Command::new(`, `.arg(`, `.args(`,
    `"sh"`, `"bash"`, `"-c"`) or when a `"chmod..."` line follows a marker line. Lines inside a
    `write_executable(` call are skipped, with parentheses counted outside string, raw string and char literals;
    a call that stays open for 40 lines is skipped on its first line only. Requiring the execute bit keeps a
    `0o600` private file and the write-bit toggles (`| 0o200`, `& !0o222`) out of the wrapper rule.
  - **The retry.** `athena_agent::procs::retry_busy` runs the operation again up to 20 times, 50 ms apart (about
    one second), only when the error is `ETXTBSY`, and returns any other error at once and the last busy error
    unchanged. `xtask` does not depend on `athena-agent`, so it keeps a private std-only copy.
  - **Measured effect.** The tree has no flagged line outside the exemption list now, so the widened scan refuses
    0 of the current files, 0% newly refused. No past readings are replayed through it: it is a test lint over
    source text, not a reading or admission rule. No D08-governed path (`crates/athena-git/src/snapshot.rs`,
    `crates/athena-core/src/run/candidate.rs`) is edited, so D08 stands and needs no link of its own.
- **Alternatives:** Retry only, with no scan change: it hides the race and leaves the writers unlisted, which D160
  rejected. Match wrapper names across all crates: a common `pub` name in one crate would flag unrelated calls in
  another, so matching stays within one crate. Parse Rust with `syn`: a new dependency for a lint over a few
  shapes. Flag every line with the word `chmod`: it flags the policy and program-list strings. Route the
  non-stand-in setters through the helper: the helper is test-only, and those functions are production code.
  Put the retry in `athena-testkit`: it is a dev-dependency, so production cannot use it. Keep the retry in
  `claude.rs`: the other crates would import it from the Claude driver module.
- **Tradeoff:** The scan is a text scan, not a parser, and it does not see: a wrapper that takes the mode as a
  parameter (no literal in its body); a name that two functions of one crate share (rename one, or add a
  documented exemption); a script held in a variable and written by a function the scan does not know; a call
  to a wrapper in another crate. The direct-call checks still flag any raw permission call in test code, and
  the retry is the second layer. The retry adds up to about one second to a run that fails with a busy file and
  none otherwise. Five files outside the request's listed deliverables changed because a retry at each run
  site needs them: `procs.rs` (the shared retry), `checks.rs`, `reading.rs`, `gh/transport.rs` and `run/mod.rs`,
  each by one wrapped call with its error text unchanged.
- **Reversal cost:** Low. Remove the retry calls and `retry_busy`, restore the private copy in `claude.rs`, and
  revert the scan to the direct-call checks. The `slot_exec.rs` helper conversion can stay.
- **Provenance:** Stated: the request that closes the four jobs, and the introspection it quotes. Read: D08, D157,
  D160, `crates/athena-testkit/src/lib.rs`, `crates/athena-testkit/tests/no_in_process_exec_writes.rs`,
  `crates/athena-agent/src/claude.rs`, `crates/athena-agent/src/procs.rs` and each file in the site list.
  Measured: the scan's fixture tests (a wrapper, a generic wrapper, a cross-file `pub` wrapper, a one-letter
  name, four `chmod` shapes, a raw string holding `$(`, an unclosed call, and the cases that must not be flagged)
  and the real-tree scan; the retry tests (success after busy errors, the 21-call bound, other errors passing
  through, and a file held open for writing that is released after 100 ms). Not measured: how often the race
  recurs in the field, or how many future wrappers escape the text scan.

## D164 · A reading must define each structural term its request uses, or the request only quotes it; the check covers 1 of the 3 cited jobs

- **Case:** Job 20261014-174815-7bf8 asked for roles and "a ladder of requirements". The accepted reading never said
  what the ladder was, and the work was built on a guess. Job 20261017-173508-0wtc (an ontology decision) is the same
  class. Root cause: readings are not checked against the outcome the user observes, so structural terms stay
  undefined. D161 found the three cited jobs were two classes; this entry is the second class, the one D161 left
  open. A first attempt at this check (job 20261107-110049-k8c2) failed in planning: its matcher split the whole
  request text and ignored quoting, so a root-cause request that only quotes the words in earlier introspections
  would have been refused.
- **Decision:** `reading::check_defined_terms` is a `step!` in `refusing_check`, after `check_environment_reach` and
  before `check_boundary_and_repo_files`. It reads only the request and the reading, and skips a reading with no
  capability, a question, or no deliverable, as `check_outcome_state` does. The terms are `ladder`, `rung`, `tier`
  and `layer`, matched as whole words (singular, plural, possessive) in the plain prose of the request. Plain prose
  leaves out: lines Athena's generators write or copy; quoted spans (double, curly, backtick, single) and fenced
  code; a parenthesised list of examples (two or more commas, or an opening of `e.g.`, `i.e.`, `such as`, `for
  example` or `like`); and tokens that hold `/`, `_` or `::`. `stepladder`, `delayer` and `ladder.md` are not uses.
  A term is defined by an assumption that starts `Term ladder:` with at least three words after the colon, as the
  reader already writes `Code survey:`; the line may cite the file that defines it. The generated text skipped is
  the root-cause request of `hestia::root_cause_request` (an `Introspection ... (job ...); prevention it
  proposed:` line always, and the `Failure class:`, `Cause:` and `Fix the root cause of a repeated failure:` lines
  when the sentence "The same cause has produced failures in more than one job." is present) and the request of
  `work_decisions::approve_request` (the `Rung of the requirements ladder:` line, the `Proposal:` line with its key
  and time, and everything from the `## Source` heading on, when "A person approved this proposal from the steward
  role." is present). A hand-written line that starts the same way, with no anchor sentence, still counts. The
  reader learns the rule from a line in `READING_RULES` and from the refusal text. Scope: the check covers 1 of the
  3 cited jobs, 20261014-174815-7bf8; replaying the recorded requests (test
  `defined_terms_replay_over_the_cited_jobs`) shows 20261014-082328-g6vy is caught by `check_outcome_state` and
  20261017-173508-0wtc by no check, since its text holds none of the four words (its Hermes term, and terms outside
  the list, are not covered).
- **Alternatives:** Match the whole request text, quoted or not: refuses a request that only quotes the words.
  Match by substring: refuses `stepladder` and `delayer`. Treat every parenthesised span as a non-use: hides
  "(the ladder, which ranks requirements)". Skip any line that starts with `Introspection`, `Cause:` or `Failure
  class:`: drops a hand-written line that uses a term. Read `docs/ontology.toml` for the definitions: out of scope,
  and the ontology is not wired into agent contexts. Also require a behavior criterion that names the term: a second
  condition for little gain. Accept the definition in the summary: it has no fixed label, so a check would guess.
  Put the rule in the reader prompt only: the prompt has 3 tokens of room. Share constants for the anchor sentences
  from `hestia.rs` and `work_decisions.rs`: neither file is part of this change. Reword the `approve_request` rung
  line to avoid the word: moves the fault, and the line tells the reader the rung of the work. Re-read held proposals
  unread (see the Tradeoff): changes `steward.rs` and the drain, and spends reader cost after every rule change;
  named as a follow-up. The general fix, named as follow-up work: every generator that copies or quotes text marks
  it with a shared delimiter, or shared anchor and prefix constants in one module that `hestia.rs`,
  `work_decisions.rs` and `reading.rs` import, and `plain_request_prose` reads that mark instead of hard-coded
  line shapes. It is not done here because those generators are outside this change.
- **Tradeoff:** This check refuses more readings; the higher refusal rate is intended: expected 3% of newly refused
  readings, an estimate and not a measurement, over hand-written requests; the share the loop replay measures is
  recorded in the job's replay record at verification. Terms the repository defines (ladder, rung) are refused until
  the reading restates them with a `Term ladder:` line, which may cite the defining file, and so are plain technical
  uses of tier (priority tiers) and layer (a caching layer); the corpus case `structural-term-priority-tier-is-refused`
  pins that known false refusal, and a steward-written approval title that uses a term is refused the same way. If the
  share recorded at verification is above 8%, the user must decide whether to narrow tier and layer; the list is fixed by
  the request, and the replay holds the work only above the declared share plus 5 points. A proposed request read
  before this check whose plain prose uses a term is held until a person runs `athena go`: `steward::queued_work`
  re-checks the stored reading of every proposed request and leaves out one that fails, the documented behavior for
  any new reading rule; the test `queued_work_holds_a_proposed_request_whose_stored_reading_leaves_a_term_undefined`
  shows both sides. The Athena request builders were checked for fixed text that holds a term: `approve_request` is
  the only one (handled by the skip); `root_cause_request` carries the words only in earlier introspections' free
  text; `spec_request`, `throughput_request`, `slowdown_request`, the code-health builders,
  `steward::blind_spot_request` and `accept_request` hold none, and `StewardRequest::from_change` is the model's own
  words. The 3% estimate covers hand-written requests only; generated approvals are skipped by design and add
  nothing to it. Limits: quoted mentions, terms outside the list, an example list with fewer than two commas, a real
  use inside a long parenthetical with two commas, and a false refusal for `tier-1` or `multi-layer`.
- **Reversal cost:** Low. Delete the step line, the function, its helpers and constants, the rule line in
  `READING_RULES` and the corpus cases; the hard-coded generator skips go as soon as the shared delimiter exists.
  Nothing recorded depends on the check.
- **Provenance:** Read: `crates/athena-core/src/reading.rs` (`refusing_check`, `request_words`,
  `check_outcome_state`), `crates/athena-core/tests/refusal_corpus.rs`, `crates/athena-core/src/hestia.rs`
  (`root_cause_request`), `crates/athena-core/src/work_decisions.rs` (`approve_request`),
  `crates/athena-core/src/steward.rs` (`queued_work`), `crates/athena-context/src/briefs.rs`, D161, and the recorded
  request text of jobs 20261014-082328-g6vy, 20261014-174815-7bf8 and 20261017-173508-0wtc. Measured: the corpus
  replay of those three requests (g6vy by `check_outcome_state`, 7bf8 by `check_defined_terms`, 0wtc by none) and the
  accepted cases built from the real generators. Not measured: the share of past readings newly refused; the loop
  replay records it at verification.

## D165 · A reading must define an ambiguous ontology name its request uses; check_defined_terms now covers 2 of the 3 cited jobs

- **Case:** D164 left job 20261017-173508-0wtc open: its request named Hermes Agent in plain prose and held none of
  the four structural words, so no check refused its reading. `docs/ontology.toml` records two senses of Hermes (the
  studied agent, and the Orchestration god), and the job was built on one guess at it. Root cause, the same as D164's:
  readings are not checked against the outcome the user observes, so structural terms stay undefined, and so do
  ambiguous ontology names. This entry revises D164's scope sentence, which said 20261017-173508-0wtc is caught by
  no check, and its 3% share. D161 and D164 stand otherwise, and their text is not edited. Job 20261014-082328-g6vy (a publish request) stays covered by
  `check_outcome_state` and `check_governance_coverage`; job 20261014-174815-7bf8 (the ladder) stays covered by
  `check_defined_terms`.
- **Decision:** `check_defined_terms` requires a `Term <name>:` assumption of three or more words for each structural
  term and for each name in a new constant `AMBIGUOUS_NAMES` in `reading.rs`, today `Hermes`. One private function,
  `named_term`, replaces `structural_term`; the name is stored as the ontology writes it, matched in lowercase as the
  exact word or its possessive (no plural), and returned as written so the error says `Term Hermes:`. The plain-prose
  filter, the skipped generated lines, the three-word rule and the step line are reused. The error now says "a
  structural term or an ambiguous name" and, for a name, asks the line to say which recorded sense applies and to cite
  `docs/ontology.toml`. The list cannot drift from the shared vocabulary: a test-only `UNGATED_TERMS` holds every other
  ontology term with a reason (planning, job and landed are common words; Athena is the system's own name; Sri is a
  naming convention; "product versus system" is a phrase the single-word matcher cannot match), and the test
  `ambiguous_and_ungated_terms_cover_the_ontology` requires every `[[term]]` of `docs/ontology.toml` to be in exactly
  one of the two lists and every listed name to be an ontology term. A term added to the ontology therefore fails the
  build until someone decides whether readings must define it. A name is added to `AMBIGUOUS_NAMES` only after it
  caused a misread, as the ontology's own rule requires. Scope: the check covers 2 of the 3 cited jobs,
  20261014-174815-7bf8 and 20261017-173508-0wtc (test `defined_terms_replay_over_the_cited_jobs`); the check
  `check_outcome_state` covers 20261014-082328-g6vy (test `delivery_verb_replay_over_the_cited_jobs`).
- **Alternatives:** A new check step for ambiguous names: duplicates the prose filter and the definition parsing, and
  needs new step-order and corpus entries for no gain. A one-direction test (listed names exist in the ontology) with a
  sentence in this entry: it cannot fail when a term is added to the ontology, so the class stays open, and rules that
  matter are enforced by mechanism. Gate every ontology term, or read `docs/ontology.toml` at run time: job, planning,
  landed and Athena appear in most requests, so refusals would be constant, and the file is not in the plain copy
  readers see. Match "Hermes Agent" as a phrase: the bare name is the other sense and needs a definition too. Store the
  name in lowercase: the error would say `Term hermes:` and the test could not compare with the ontology name exactly.
  Accept an ambiguous-name line only when it cites `docs/ontology.toml`: it would contradict a three-word line being
  accepted and would still not prove the sense right. Edit D164: the decision log is append-only. Wire the whole
  ontology into the reader prompt: out of scope, there is no token headroom.
- **Tradeoff:** This check refuses more readings; the higher refusal rate is intended: expected 2% of newly refused
  readings, an estimate and not a measurement, over hand-written requests; few requests name Hermes outside quotes or
  generated text, and the share the loop replay measures is recorded in the job's replay record at verification. A
  proposed request read before this change whose plain prose names Hermes is held until a person runs `athena go`:
  `steward::queued_work` re-checks its stored reading. The reader prompt is unchanged, so the reader may need one
  retry; the refusal text gives the exact label. Limit: the check forces a restatement of the name but cannot verify
  that the restatement matches the recorded senses, so a `Term Hermes:` line that names one of the two senses still
  passes; it is the 20261017-173508-0wtc misread in miniature, and only a person can judge it. To narrow, empty the
  list or drop the name; the test then asks for it in `UNGATED_TERMS` with a reason.
- **Reversal cost:** Low. Delete `AMBIGUOUS_NAMES`, `UNGATED_TERMS`, the partition test and the corpus cases, and
  return `named_term` to the structural terms; nothing recorded depends on the check.
- **Provenance:** Read: `crates/athena-core/src/reading.rs` (`refusing_check`, `check_defined_terms`,
  `check_outcome_state`, `plain_request_prose`), `crates/athena-core/tests/refusal_corpus.rs`, `docs/ontology.toml`
  (its seven terms and the rule that a term is added after a misread), `crates/athena-core/src/mirrors.rs`
  (`parse_ontology`), D161 and D164. Measured: the corpus replay of the recorded requests of jobs
  20261014-082328-g6vy, 20261014-174815-7bf8 and 20261017-173508-0wtc (g6vy by `check_outcome_state`, 7bf8 and 0wtc by
  `check_defined_terms`), and the accepted and refused `ambiguous-name-*` cases built with the real generators. Not
  measured: the share of past readings newly refused; the loop replay records it at verification.

## D166 · A criterion that limits which files may change must allow the files Athena always writes and the readers of a changed config; enforced by `check_scope_limit`, not by prose

- **Case:** Failure class scope-criterion-too-narrow-misses-dependent-tests, seen in two jobs. Job
  20261018-045437-7z81 changed `athena.toml`; its reading limited the diff to the files the request named, and the
  tests that load the real `athena.toml` were not among them, so the scope guard failed a correct change. Job
  20261023-052543-9bw7 wrote a limit that left out `CHANGELOG.md`, which Athena adds to every change reading. Root
  cause: a scope limit written from the named files without listing default-written files and config consumers.
  Verification builds its allowed list from the limit (`AcceptedReading::allowed_paths`), and nothing at reading
  acceptance compared the limit with what the job must change anyway, so the fault surfaced after the producer
  had finished. Both introspections proposed a check at reading acceptance.
- **Decision:** The rule is a mechanism: `check_scope_limit` in `crates/athena-core/src/reading/checks.rs`, one
  `step!` in `refusing_check` after `check_defined_terms`, with a corpus case in which it refuses. It reads the limit
  with one matcher, `change_limit` in `crates/athena-context/src/briefs.rs`, which `limits_changed_files` now wraps,
  so the gate and verification cannot read a sentence differently. Only criteria are read, and only the first
  limiting one, as `limiting_criterion` does. (1) A limit that names its allowed files must name `CHANGELOG.md`
  (the row of `DEFAULT_WRITTEN_FILES`) or say "the deliverables"; the bare forms "no other file is changed" and
  "production unchanged" name no list and pass. (2) When `athena.toml` or `defaults.toml` is a deliverable and a limit
  exists, the reading needs a `Consumers:` assumption whose path-like words are all deliverables (or under a
  deliverable directory), and which names at least one or says "none found", "unchanged" or "no change". The error
  names the file, why, and the repair; a new `READING_RULES` line says the same, and the reader prompt text is
  unchanged. Departures from the accepted reading: it said a limit may also be an out-of-scope item, but
  verification reads criteria only, so those are not scanned; it said listing CHANGELOG.md as a deliverable is
  enough, but `ensure_changelog` lists it before the gate in production, so that would never refuse, and "listed"
  is read as named in the limit's allowed words; it said a crates/ test deliverable or a `Consumers:` assumption
  passes, but an unrelated test deliverable names no real consumer, so a deliverable counts only through a
  `Consumers:` line that names it. A defaults-proposal job lists `defaults.toml`, so its reader writes one
  `Consumers:` line. The scope tests in `crates/athena-core/src/run/tests.rs` push their `LIMIT` through the real gate,
  so that constant now names CHANGELOG.md; it is the one edit outside the six deliverables of the reading.
- **Alternatives:** Accept the limit when `CHANGELOG.md` is a deliverable: inert, since `ensure_changelog` always
  adds it. Make `ensure_changelog` append `CHANGELOG.md` to the limit text: rewrites the reader's criterion silently,
  so the reader never learns the rule, and the config half would still need a refusal. A second sentence parser in
  the gate: it drifted from the matcher on the first attempt (an earlier unmatched "only", and "beyond" read as a
  limit word), so the gate reads the matcher's own clause. Scan the repo for the files that load a config: out of
  scope, readers see a plain copy, and the gate must stay deterministic. Accept any test deliverable as the
  answer to the config half: no search and no widening of the allowed list. Exempt bare limits on proposal-apply
  jobs: a defaults change has the same risk and an exemption keyed to request text is a hole. Prose in the reader
  prompt: it has 3 tokens left, and rules that matter are enforced by mechanism.
- **Tradeoff:** This check refuses more readings; the higher refusal rate is intended: a limit that omits files
  Athena always writes fails verification. Expected 3% of newly refused readings, an estimate and not a measurement;
  the replay at verification measures it, and the producer snapshot has no records. A proposed request whose latest
  stored reading has such a limit leaves the drain queue until it is read again (`steward::queued_work` re-checks
  it). Known misses: a bare form that really forbids `CHANGELOG.md`, a negation inside the allowed words, and a
  second limiting criterion after the first. The search itself is not verified: `Consumers: none found` can be written
  without searching, and a consumer the reader does not name is not caught; the gate forces the question and checks
  that every named consumer is a deliverable.
- **Reversal cost:** Low. Remove the `step!` line, `check_scope_limit`, its two tables and helpers, the rule line and
  the corpus cases; `change_limit` can stay as the matcher behind `limits_changed_files`, and the `LIMIT` constant can
  go back. Nothing recorded depends on the check.
- **Provenance:** Read: `crates/athena-core/src/reading/checks.rs` (`refusing_check`, `check_governance_coverage`),
  `crates/athena-core/src/reading.rs` (`ensure_changelog`), `crates/athena-context/src/briefs.rs`
  (`limiting_criterion`, `allowed_paths`, `limits_changed_files`), `crates/athena-core/src/proposals.rs`
  (`accept_request`), `crates/athena-core/src/run/tests.rs`, and the two introspections' proposed preventions.
  Measured: unit and corpus cases that call `refusing_check` and assert the refusing check by name. Not measured: the
  share of past readings newly refused; the loop replay records it at verification.

## D167 · Proposed: per-job main landing is designed on a premise check, and its saving is scored on the first landing record

- **Case:** Throughput review 20261109-014617-5cg0 named the landing-and-rebuild stage, 1842.1 of 1903.5 minutes per
  landed job, and expected 1830.0 minutes saved by cutting each job's commit from current main. The first design
  attempt (job 20261109-014709-kxrd) treated the stage as real waiting and was rejected.
- **Decision:** `docs/design/per-job-main-landing.md` proposes the cut from main, but states that the stage is mostly a
  measurement effect: `landing_end` in `crates/athena-core/src/status/throughput.rs` uses the newest landing record
  that lists the job, and `docs/design/agent-and-build-slots.md` section 6.1 shows a commit listed in many records
  (60 of 215 landing files for one job in the evidence snapshot). The claimed saving is in minutes from verifier pass
  to first landing record (sample median 4.6 minutes), the 1830.0 figure is not claimed, and the next review reports
  both the unchanged stage and the first-landing stage. An implementing change cites review 20261109-014617-5cg0.
- **Alternatives:** Measure from the first landing record only (kept as a companion, not the fix: it changes no
  landing behavior and breaks comparison with earlier reviews); accept the review's 1830.0 prediction (scores repeated
  listings as saved wait); keep stacking or chain pull requests (the cause stays).
- **Tradeoff:** The claimed real saving is small (0 to about 5 minutes per job, an estimate); the case for the change
  rests on stack replay, conflicts and resync, which no record sizes yet.
- **Reversal cost:** Low. The note is a design only; nothing in `crates/` depends on it.
- **Provenance:** Read: `crates/athena-core/src/status/throughput.rs` (`landing_record_time`, `landing_end`),
  `docs/design/agent-and-build-slots.md` section 6.1, `crates/athena-core/src/land.rs`, the throughput review record,
  and `landings/` in the evidence snapshot. Measured: `status --snapshot` output and the landing-file count. Not
  measured: the first-landing stage of the newest 20 jobs.

## D168 · The prompts are trimmed with a rule list: each removed passage is listed with its new home

- **Case:** Job 20261109-035221-jj8g trimmed the always-loaded prompts and passed fmt, clippy and the tests, but was
  rejected because it dropped rules no check reads: the verifier's "If the request cites a document, read it and
  compare the change with it", "Judge user-facing output as its audience would", "personal data" in the harms
  list, "Change nothing", and the reader's `producer_model` guidance. Root cause: the trim was judged by size and
  by the phrases tests read, and nothing compared the rules of the old prompt with the new one.
- **Decision:** This job restores those rules in `crates/athena-context/prompts/verifier.md` and `reader.md`, adds
  each to the phrase list `FRAME_ANCHORS` in `crates/athena-context/src/lib.rs`, restores the planner's revision
  rule in shorter words, and keeps the contract size test as an exact `assert_eq!` on the new length (929 bytes).
  `docs/agent-reference.md` now says each rule is stated in the role's prompt or in the brief. Passages still
  removed, by file:
  - `contract.md`: "outside your role", "or job" wording shortened in rules 1 and 2; same rules, fewer words.
  - `reader.md`: `defaults_applied` line, the four `p_*` glosses, and "an unlikely listed one costs almost
    nothing": restate the reading schema and the brief's reference forecast.
  - `planner.md`: `decisions`, `steps`, `risks`, `open_questions` lines and the `fails_without` gloss: restate the
    plan schema; explanation is in `docs/agent-reference.md`.
  - `critic.md`: "you change nothing" and "Athena's own findings are in the brief": the first restates "Read, Grep
    and Glob only", the second restates the brief.
  - `producer.md`: the working-directory description, "You may run the brief's other checks", the Bash command
    limits, "Read the brief's Words you must not write", "Do not commit", and the report contents: each restates
    the brief or contract rule 5 (no git state changes) or the output schema.
  - `verifier.md`: "Athena already ran the checks", "Check a content criterion by reading the change", "Scope is the
    brief's expected deliverables list" (kept as the scope finding in the harm bullet), "Bash runs only the brief's
    commands": restate the brief and the capability section.
  - `athena-cap-change` producer and verifier, `athena-cap-study` producer and verifier: wording shortened; the
    rustfmt and clippy detail restates the brief's checks, "'cargo test passes' is met by citing the record"
    restates the sentence before it.
- **Alternatives:** Raise the verifier budget to keep the old wording: budgets never rise to fit a set. Loosen the
  contract size test to an upper bound: a silent change that shortens the text would pass.
- **Tradeoff:** The verifier set is now 1233 of 1300 tokens and the planner 1105 of 1200, so a later addition to
  either pays with a removal. The list above is written by hand; no code compares old and new rules.
- **Reversal cost:** Low. Prompt text and one test list; nothing recorded depends on them.
- **Provenance:** Read: the base and candidate prompt files, `crates/athena-context/src/lib.rs`, the rejected job's
  findings. Measured: `cargo test -p athena-context` and `cargo test -p athena-cli --test budgets` on the final
  text. Not measured: whether the trimmed prompts change agent behavior.

## D169 · The steward decides for itself; the owner is asked only about an environment change or a token, routed by the brief in code

- **Case:** The owner wants few decisions to reach them. Before this change `decide()` kept a brief only on a change
  above the steward's limit, so every over-limit finding reached the owner, and a missing `GH_TOKEN` (a `github`
  blind spot on the lowest rung, built with no brief) was applied as a queued request and never asked. Job
  20261109-080220-zkhy changed only the prompt, was rejected with ten findings, and left both faults: env or token
  needs did not reach the owner, and over-limit proposals still did, now without a brief. Earlier plan rounds added
  four more: a briefed item of another kind is invisible to surfaces that list only kind `proposal`; the output
  schema still said a brief is "required for a proposal above your limit"; the decisions page decided by rung; and
  the drain and status tests seeded unbriefed over-limit proposals.
- **Decision:** A brief present means owner-bound, at any rung. `decide()` never applies a change that carries one,
  records it as `Decision::Proposed` with the brief, and records it as kind `proposal` whatever its original kind,
  because `open_proposals`, `find_open` and the decisions page list only that kind (the origin stays in the title,
  key and evidence). A change without a brief is applied inside the limit and above it is recorded with brief None.
  `open_proposals` lists an undecided proposal when it has a brief, or has none and the raising role may change its
  rung (the drain approves those, and the audience role's items rely on that); `in_limit` is false for a briefed
  item, so the drain never approves an owner-bound item; `needs_owner` in `xtask/src/decisions.rs` is the same
  test. `blind_spot_needing_owner` gives a missing-token source a brief, kind proposal, the source as evidence, and
  the key `blind-spot:github:owner-action`, distinct from `blind-spot:github`. `validate_items` requires a request
  for an in-limit item only when it has no brief. The steward is version 3: the prompt steps back across repeated
  failures and blind spots, decides and queues for itself, and writes a brief only for an environment change or a
  token or credential, with the owner's action in `if_yes`. The descriptions in the steward output schema say the
  same. Those two wordings are prose-only; the routing is code. `approve-work` is used once the owner has supplied
  the token. Files outside the listed deliverables are `crates/athena-context/src/outputs.rs` (descriptions and
  one test), `xtask/src/decisions.rs`, `crates/athena-cli/tests/drain.rs` and `crates/athena-cli/tests/work_decisions.rs`
  (fixtures: a brief on seeded items); each is the smallest edit that keeps the rule and the full suite true together.
- **Alternatives:** Keep applying in-limit changes and attach a brief only above the limit (the fault above); keep the
  original kind on a briefed item and make each reader accept any item with a brief (changes `open_proposals`,
  `find_open`, status and the page for one distinction); list only items with a brief (hides the audience role's
  in-limit proposals from status and the drain); add a code check that refuses a brief about anything but a token or
  environment (out of scope, and brittle: the model's reason is not visible to code); leave the schema text
  unchanged (it tells the model to brief every over-limit proposal, which now sends them to the owner); raise the
  steward budget (budgets never rise to fit a set).
- **Tradeoff:** An unbriefed item above the limit is recorded and found only in the records or by its id; its key
  stays in the seen set, so it is not raised again. If the model wrongly omits a brief for a real token need, the
  owner is not asked; if it writes a brief for something else, the owner is asked. Neither is checked. An applied
  in-limit proposal still has no decision recorded, so the drain could approve it a second time; this was so before
  and is not changed here.
- **Reversal cost:** Low. One branch in `decide()`, one predicate in `open_proposals`, one in the page, a role
  version and test fixtures; nothing recorded depends on the new key beyond the work items written with it.
- **Provenance:** Read: `crates/athena-core/src/steward.rs` (`decide`, `validate_item`), `work_decisions.rs`,
  `xtask/src/decisions.rs`, `crates/athena-context/src/outputs.rs`, `crates/athena-data/src/roles.rs`, and the
  rejected job's ten findings. Measured: unit tests on `decide()` at each rung with and without a brief,
  `open_proposals` and `split_open`; an end-to-end test of `steward::run` with a scripted missing-token blind spot
  and an unbriefed proposal (one open proposal, no queued request); the decisions page with four items (two cards);
  the real `STEWARD_PROMPT` composed with the contract at most 600 estimated tokens (`ceil(bytes/3)`, an
  estimate). Not measured: whether the model writes briefs only for an environment or token need; the share of
  newly refused readings (no reading rule changed).

## D170 · The reader must say whether "Athena knows X" means docs or agent behavior, and list the rules that bound the role

- **Case:** Two jobs misread a request that Athena or its agents should know or act on something. Job
  20261109-080749-p0fs wrote documentation for readers (README.md); job 20261109-080220-zkhy changed the steward
  prompt and code without listing the rules that bound the steward. Introspections 20261109-091753-tt8c and
  20261109-125651-wz8f recorded the class `knowledge-request-read-as-docs-for-humans-not-agent-behavior`. Root
  cause: "Athena knows X" is ambiguous between documentation for readers and behavior built into the agents, and
  the reader prompt never made the reader decide which, nor list the rules (ladder rungs, budgets, role limits,
  admission) that stop the agents acting on the stated fact.
- **Decision:** One bullet in `crates/athena-context/prompts/reader.md`, under "Reading the request": when Athena
  or agents should know or act on something, the reading says docs or agent behavior, names the roles and prompts
  that change, lists the bounding rules, and makes the blocking rules that are not owner-only deliverables. The
  test `the_reader_must_say_docs_or_agent_behavior_and_list_bounding_rules` checks each element in the composed
  reading section, and `FRAME_ANCHORS` gains the phrase. To fit the budget, the filler sentence "Users write
  lazily." is removed and the next bullet is shortened ("what they left unsaid" becomes "what users leave unsaid",
  "the defaults" becomes "defaults"); no tested rule is lost. The reader set is now 1998 of 2000 tokens
  (`docs/system-facts.md` updated). Prose-only: no check, refusal rule, governance file or budget changes, and the
  two earlier jobs' outputs are not touched; the fix is where the readings are made.
- **Alternatives:** A rule in `defaults.toml` (a governance file, and defaults count in the reader budget); a
  description on a reading-schema field (outside the listed deliverables; kept as the fallback if the rule did not
  fit); a steward prompt or README fix (the instances, not the cause); a code check that refuses readings (prose
  cannot be judged reliably by a matcher); raising the reader budget (budgets never rise to fit a set).
- **Tradeoff:** The reader set has 2 tokens of headroom, so a later addition pays with a removal. The effect on
  what the model writes is not measured; the test reads the text the reader receives.
- **Reversal cost:** Low. One bullet, one test and one anchor; nothing recorded depends on them.
- **Provenance:** Read: `crates/athena-context/prompts/reader.md`, `crates/athena-context/src/lib.rs`,
  `crates/athena-cli/tests/budgets.rs`, the two introspections' proposed preventions. Measured: `cargo test -p
  athena-context` and `cargo test -p athena-cli --test budgets` on the final text (reader set 1998 of 2000). Not
  measured: whether readings improve; the share of newly refused readings (no reading rule changed).

## D171 · An empty producer diff fails with the producer's reported no-change outcome as its reason; D08 stands

- **Case:** Jobs 20261027-011733-vrsk and 20261111-145400-dx3z each ended with the bare reason "the producer made
  no change". Root cause: the producer was never asked to say whether the work was already done, blocked or
  abandoned, and `candidate_stage` in `crates/athena-core/src/run/candidate.rs` dropped the report it held when
  the change list was empty. A later reader of the failure could not tell the three apart.
- **Decision:** Amends D08 in prose only: D08 was checked for the `crates/athena-core/src/run/candidate.rs` change
  and stands. Only the text of the empty-diff reason changed; the candidate build and the job's state are
  untouched. The producer's output and kept report gain an optional `no_change` outcome (`already_done`,
  `blocked`, `gave_up`, with a detail), the producer brief asks for it when the tree is left unchanged, and the
  failure reason carries it, or says that no reason was reported.
- **Alternatives:** A pre-dispatch check of the named source symbols and files was declined as out of scope for
  this reading; an informational form, stating in the producer brief that the item already sits at its target,
  is a possible follow-up. Sending the producer back when the diff is empty and no outcome is given would add a
  new hold on work. Parsing the outcome out of the summary text cannot tell it from an ordinary report.
- **Tradeoff:** A producer may report `already_done` wrongly, so the reason words it as what the producer
  reported. The model's answer to the new schema field is not measured; a wrong or missing answer only changes
  the recorded reason.
- **Reversal cost:** Low; remove the field, the brief section and the reason function. Old records still parse.
- **Provenance:** Read: D08, D160, `crates/athena-core/src/run/candidate.rs`, `crates/athena-core/src/run/producer.rs`,
  the two jobs' introspections. Measured: the retry tests for each kind and for no outcome, and the unit tests for
  `no_change_reason`. Not measured: how often producers report each kind; no reading rule changed, so no share
  of newly refused readings applies.

## D172 · A surface change is checked against the decision log by path, in a library function not yet wired in

- **Case:** OLY-A-12 (the API surface is not treated as settled) was active with no mechanism. The design-surface
  inventory and `diff` in `crates/athena-core/src/design_surface.rs` already list what changed in commands, flags,
  config keys, record schemas, roles and crates, but nothing asked whether a design decision went with the change.
- **Decision:** `undecided_surface_changes` takes a `SurfaceDiff` and the changed paths. It returns one finding per
  kind with changes unless `docs/decisions.md` is among the paths, and none for an empty difference. A design
  decision means the log is touched in the same change. The check is a pure function: the caller supplies the
  paths. It is not wired into landing, admission or `athena status`, so the OLY-A-12 measure is `status: not
  shown` and names the test, as OLY-A-09 does.
- **Alternatives:** Computing the inventories and paths from two commits inside the function repeats `inventory_at`
  and `diff` and needs a git fixture per case. Parsing the new entries to require one that names the changed item
  judges intent, which this change does not ask for. Wiring now would add a refusal and a status label, both
  out of scope.
- **Tradeoff:** The check tests the path, not a new heading. The log is append-only, so any change to it is an
  append, and text appended with no new `## D<n>` heading still silences the check. A private `DECISION_LOG`
  constant now sits in `design_surface.rs` beside the one in `crates/athena-core/src/run/checks.rs`; the two can
  drift until they are merged.
- **Reversal cost:** Low; remove the function, its test and the spec text. No record schema or config key was
  added.
- **Provenance:** Read: `crates/athena-core/src/design_surface.rs`, `crates/athena-core/src/run/checks.rs`,
  `crates/athena-data/src/decision_links.rs`, the OLY-A-09 entry in the changelog, the measure-label check in
  `crates/athena-core/src/hestia.rs`. Measured: the unit test for flagged, unflagged and empty-difference cases.
  Follow-ups, not done: call the check where a change lands; require a new heading through
  `athena_data::decision_links::headings`, which needs both log texts as inputs; merge the two constants. Not
  measured: the share of newly refused readings; no reading rule changed.

## D173 · Buy before build: syn, proc-macro2 and toml_edit are adopted, and a test ties the dependency list to the record

- **Case:** OLY-B-STD-03 (adopt maintained options, build only for needs they do not meet, name those needs) was
  active with no mechanism. D36 records the crates adopted early on, but `proc-macro2`, `syn` and `toml_edit` are in
  the root `[workspace.dependencies]` with no recorded call, and nothing stopped the next crate arriving the same way.
- **Decision:**
  - Adopted:
    - `syn`, with `proc-macro2` for its spans, to read Rust source in `crates/athena-core/src/code_health.rs` and
      `crates/athena-core/src/design_surface.rs`. The unmet need is function lengths and the public surface read
      from a real syntax tree; counting braces breaks on strings, comments and macros.
    - `toml_edit`, to read and rewrite configuration and proposals while keeping comments and layout. The unmet
      need is edits that leave the owner's formatting alone, which `toml` does not do.
  - D36 is unchanged. The test in `crates/athena-core/tests/buy_first.rs` reads the Decision bullets of D36 and of
    this entry together, and fails when an external crate in the root `[workspace.dependencies]` is not named in
    backticks in one of them. The OLY-B-STD-03 measure is `status: not shown` and names that test.
- **Alternatives:** Brace counting or a regex scan of source, which misreads strings and macros. A lint tool run as a
  subprocess, which adds an external program to the build. The `toml` crate alone, which drops comments on write.
  A prose-only rule, as in `docs/enforcement.md`, which a new crate can pass unnoticed.
- **Tradeoff:** The check shows that a call was recorded, not that no better maintained option exists; that stays a
  verifier judgement. It reads only the root manifest, so a member crate that names a dependency directly in its own
  manifest is not seen. It is one-way and keys on the heading text: a later decision that drops a crate is not
  followed, and a record for a crate no longer in the manifest is not flagged. Only Decision bullets count, so a crate
  named only under Alternatives is refused.
- **Reversal cost:** Low; remove the test, the spec text and the timings line. No dependency was added or removed.
- **Provenance:** Read: D36, `Cargo.toml`, `crates/athena-core/src/code_health.rs`,
  `crates/athena-core/src/design_surface.rs`, `crates/athena-core/src/proposals.rs`,
  `crates/athena-core/tests/model_roster.rs`, `crates/athena-core/src/hestia.rs` (spec review). Measured: the new
  test file, including a stray crate, a crate named only as a rejected alternative, and D36 alone. Not measured:
  whether a better maintained option exists for any crate; no reading rule changed, so no share of newly refused
  readings applies.

## D174 · The reader brief states the rules that judge criteria, and tests tie its wording to the enforcing code

- **Case:** Four jobs ended with a criterion that contradicts a rule Athena applies when it judges criteria: a
  behavior criterion whose evidence D43 does not accept (introspection 20261024-045710-yn3g, job 20261024-045548-7qht),
  an in-place edit of an existing decision (20261102-013736-k4jv, job 20261102-005332-8gkv), a criterion that annotates
  an existing decision (20261106-062030-6pqw, job 20261106-041052-wzy7), and a criterion that forbids the
  default-written `CHANGELOG.md` (20261112-135855-a39s, job 20261030-013721-4gwn). The reader brief listed the
  reading checks and the checkable-evidence rule but never the rules that judge a criterion, so the reading stage
  lacked the facts that decide whether a criterion can be met.
- **Decision:** `reference_and_rules_section` in `crates/athena-context/src/briefs/reader.rs` now ends with a
  section `# Rules that judge criteria`, written by `criteria_judging_section`. It has one line each for the verdict
  rules D43, D63 and D115 (the `VERDICT_RULE_LINES` table), one for the append-only decision log and records (a new
  appended decision with a Provenance bullet, and a `docs/decision-links.toml` link only for a replacing or
  extending entry or a `[[governs]]` path), and one for the default-written `CHANGELOG.md`, which a criterion must
  not forbid. Athena's changelog default now uses the path constant from `athena-context`, so the brief and the check
  name one file. No refusal rule is added and no prompt file is edited, so the expected share of newly refused
  readings is 0%: expected 0% of newly refused readings. Three tests in `crates/athena-context/src/briefs.rs` check
  the section text, read the enforcing sources (`VERDICT_RULES` in `verify.rs`, `DEFAULT_WRITTEN_FILES` in
  `reading/checks.rs`, and the opening phrases in `mirrors.rs`, `admission.rs` and `athena-gate`) and fail when a
  row is added or reworded without the brief, and show that the parse helpers report such a row.
- **Alternatives:** A check at reading acceptance, as the four introspections proposed. It refuses work the reader
  could have written correctly had it known the rule, and a refusal is allowed only when giving the information
  cannot prevent the failure. New lines in `READING_RULES`: each line there names a reading check, and none of these
  rules has one. An edit to `crates/athena-context/prompts/reader.md`: the reader set is at its token budget.
  Importing `VERDICT_RULES` from `athena-core`: `athena-context` cannot depend on it, and the struct is private.
- **Tradeoff:** The tests read other crates' source text, so moving a table or reformatting a row breaks the parse
  and the test names the file to follow. The brief gains about six lines. The brief states the rules; it cannot force
  the reader to follow them, so a recurrence is still possible.
- **Reversal cost:** Low; remove the section function, the constants, the tests and the import of the path
  constant in `crates/athena-core/src/reading.rs`. No record schema or config key was added.
- **Provenance:** Read: `crates/athena-context/src/briefs/reader.rs`, `crates/athena-core/src/verify.rs`,
  `crates/athena-core/src/reading/checks.rs`, `crates/athena-core/src/mirrors.rs`,
  `crates/athena-core/src/admission.rs`, `crates/athena-gate/src/lib.rs`, the four introspections above.
  Measured: the new brief test, the pin test against the enforcing text and the drift-helper test. Not measured:
  whether readings stop producing these criteria; the class stays in the introspection sweep. No reading rule
  changed, so no readings are newly refused.

## D175 · Context compression is measured as tokens loaded per landed job, by class of work

- **Case:** Requirement OLY-B-A13-01 asks Athena to measure tokens loaded per class of work and whether outcomes
  held. It had mechanism `none` and was a spec gap. The records already hold every invocation's token usage, every
  job's class and outcome, and every mistake with the job it names.
- **Decision:** `ContextLoad::compute` in `crates/athena-core/src/context_load.rs` reads existing records only. A
  job's loaded tokens are the sum over its invocations of input, cache-read and cache-write tokens (best value or
  lower bound, as the job's spend is); output tokens are left out. A class's figure is the mean over its landed
  jobs that have a token record, and a class needs three such jobs or it gets no figure. Outcomes are shown as the
  landed share of the class's closed jobs and the mistakes whose `job` is one of those closed jobs, so numerator and
  denominator cover one set of jobs. A mistake with no job, or on a job outside a shown class, is counted in a
  separate note and not folded into a class. `athena status` prints the result as the `context` line; the spec
  entry's measure ends `status: context`. No record type, data file or drain code is added or changed.
- **Alternatives:** The prompt token estimate recorded on each invocation: it covers only the always-loaded prompt,
  not what a role reads during its turns. Counting output tokens: they are generated, not loaded, and would hide a
  drop in input behind a change in answer length. Reusing `mistake_report` by class: it groups by the
  intervention's own class label and counts mistakes with no job, so its set differs from the closed-job set. A
  median per class: with a three-job floor it adds little, and the mean equals total loaded tokens over landed jobs,
  which can be checked by hand.
- **Tradeoff:** One mean is a point-in-time figure; a drop over time is read by comparing runs of `athena status`,
  and no trend is computed. A pending token quantity counts as its lower bound or zero, so an old record can lower a
  mean; a landed job with no token value at all is kept out of the mean and named in a note.
- **Reversal cost:** Low; remove the module, its `StatusView` field, the label, the print block and the tests, and
  put the spec entry back to mechanism `none`. No record schema or config key was added.
- **Provenance:** Read: `crates/athena-core/src/class_trend.rs`, `crates/athena-core/src/store.rs`,
  `crates/athena-core/src/status.rs` (`mistake_report`, `STATUS_MEASURE_LABELS`), `crates/athena-data/src/records.rs`
  (`Invocation`, `Tokens`, `Intervention::is_mistake`). Measured: the new test file with hand-summed token counts
  across two classes, the thin-class case and the mistake scoping, and the display test over seeded records. Not
  measured: any real records, because the producer's copy holds none; whether the figures fall once roles load less
  context. No reading rule changed, so no readings are newly refused.

## D176 · Mechanism explanations are checked by a pure function over typed evidence, not yet wired to a study

- **Case:** Requirement OLY-B-S4-01 asks that each mechanism be explained through prompts, code and observed runs,
  with Athena's own records as primary evidence for Athena. It had mechanism `none`. No study of Athena exists; only
  `studies/firstmate-work-handling` does.
- **Decision:** `check` in `crates/athena-core/src/mechanism_explanation.rs` takes explanation records, each with an
  instance, a mechanism and typed sources (prompt, code, run, record). It returns one gap for each absent prompt,
  code or run source, and, for the Athena instance, a gap when no record source is present. A blank source does not
  count. The spec measure ends `status: not shown`. No record type, data file or study capability code changes.
- **Alternatives:** Validate claim files under `studies/` in the study capability: out of scope, and no Athena
  instance exists to check. A new record type for explanations: it would touch the record checks for no gain.
  Requiring records for every instance: records belong to Athena only.
- **Tradeoff:** One record source stands in for "primary"; the share of record evidence is not weighed. A mechanism
  with no explanation is not detected, because the input lists explanations only. Nothing feeds the function a real
  study yet.
- **Reversal cost:** Low; remove the module, its test file and its timings line, and put the spec entry back to
  mechanism `none`.
- **Provenance:** Read: `crates/athena-core/src/divergence.rs`, `crates/athena-core/tests/study_instance_split.rs`,
  `crates/athena-core/src/hestia.rs` (`parse_spec`, `spec_gaps`, `measure_problem`). Measured: the new test file on
  complete and defective explanations and on the spec entry. Not measured: any real study of Athena.

## D177 · An introspection is deferred while the kill switch is on, and `athena start` runs the queue

- **Case:** With the kill switch on, `Athena::introspect` still called the model. The driver refused with "the kill
  switch is on", a failed introspection was committed, and nothing reran it. Two jobs, 20261029-142858-5c0p and
  20261017-155259-7mjc, have no diagnosis for that reason.
- **Decision:** `run_or_defer` in `crates/athena-core/src/introspect.rs` reads `Registry::stopped` before
  `introspect` can reach `driver.invoke`. With the switch on, the event is written to
  `<state>/introspect-pending/<key>.json` (one file per job or intervention) and no record is made.
  `Athena::start_with` turns the switch off and then calls `run_pending_introspections`. That first queues each event
  whose introspections all failed with "the kill switch is on" and which is not already pending, then runs each
  pending event through `introspect` and deletes its file once the record is committed. It runs on every
  `athena start`, not only when the switch was on, so records written before this change are rerun too. It does
  nothing in a nested run and stops if the switch is on again. A run that fails stays a failed record and is not
  queued again. `Athena::start` keeps its signature and calls `start_with` with a quiet Ui. No record type, status or
  schema changes.
- **Alternatives:** A pending status on the introspection record: a schema change that every reader of the status
  would have to handle. A placeholder record followed by a second one: two records for one event. Draining only when
  the switch was on: it would not rerun the two old failures when the switch is already off. Naming the two job ids
  in code: ids in product code, and the rule covers them.
- **Tradeoff:** The first `athena start` after this change spends one model call for each event that matches the
  rule, not only for the two named jobs; the records could not be counted in the producer's copy. Two
  `athena start` commands at the same moment could run one event twice. The queue is local machine state, not
  history, so a lost state directory loses pending events; the requeue rule finds the ones that had failed.
- **Reversal cost:** Low; remove `run_or_defer`, the queue functions, `start_with` and the tests, and delete
  `introspect-pending/`. Failed records already written stay as they are.
- **Provenance:** Read: `crates/athena-core/src/introspect.rs` (`introspect`, `introspect_job`,
  `introspect_intervention`), `crates/athena-core/src/manage.rs` (`start`), `crates/athena-core/src/steward.rs`
  (`steward-pending`, the model for a queue in the state directory), `crates/athena-agent/src/lib.rs` (the kill
  switch error text). Measured: `cargo test -p athena-cli --test introspection` with a scripted model: an
  introspection triggered while the switch is on is left pending with no model call and no failed record; `start`
  records it once and empties the queue; an intervention is deferred, run on start and not run by a second start; a
  failed record with the kill switch text is rerun once and one with another failure is not. Not measured: a real
  model call, the number of old records the rule matches, and two simultaneous starts.

## D178 · Landing is designed as one commit built on fetched main, not through the long-lived local branch

- **Case:** Throughput review 20261113-190159-mapn found landing and rebuild at 2310.0 of the 2342.1 median minutes
  per landed job, caused by one long-lived local landing branch from which every pull request carries earlier
  unlanded jobs' commits.
- **Decision:** Write `docs/design/direct-main-single-commit-landing.md`: fetch host main, build one commit by
  `Git::merge_tree` from the base `Verified::base()` gives, push it as the job's own pull request, and keep the local
  branch as a follower of main so the preconditions of `plan` (dispatch branch checked out, base an ancestor of the
  head) hold. Proposed only; no code changes. A change implementing it must cite the review id in its request text.
  The prediction is 5.0 minutes saved, an estimate, scored as the `THROUGHPUT.md` median after the change against
  2337.1.
- **Alternatives:** Deduping landing records; resetting the local branch after each merge; rebasing in a working copy;
  batching jobs into one pull request. Each is rejected in the note.
- **Tradeoff:** More conflicts when main moves fast, and jobs on the old branch at migration may go stale.
- **Reversal cost:** Low; delete the note. Nothing is built.
- **Provenance:** Read: `crates/athena-core/src/land.rs` (`plan`, `dispatched_from`, `refuse_detached`),
  `crates/athena-git/src/lib.rs` (`merge_tree`, `commit_tree`), `docs/design/direct-main-merge-tree-landing.md`, and
  the record of review 20261113-190159-mapn. Not measured: the saving, which is the review's expected figure.

## D179 · The planner runs at its own revision model and effort after a critic revise or a mechanical revision

- **Case:** A plan that needs a second planner call gets the same model and effort as the first. Job 20261113-194336-scfc
  proposed reusing `hard_producer_*` for it and failed in planning with no candidate.
- **Decision:** Add optional `[models] planner_revision_model` and `planner_revision_effort`. `planning_round` uses them
  when `round > 1 || mechanical_passes > 0`, through `Models::planner_revision_setting`. Each part applies only when set
  and not weaker than the planner's current value: effort by position in `EFFORT_LEVELS`, model by position in
  `producer_allowed`, now documented as weakest first. A part that would lower the value is ignored on its own. Round 1
  and a seeded first call are unchanged. Both keys are cleared in `Config::reading_inputs`. `athena.toml` sets
  `claude-sonnet-5-5` and `xhigh`.
- **Alternatives:** Reuse `hard_producer_model` and `hard_producer_effort` through `producer_setting`; a code-side bump
  of one effort level on revision. Both are rejected below.
- **Tradeoff:** A revision call may cost more and run longer, and `planner_usd` and `planner_timeout_s` are unchanged.
  The model ranking relies on the order of `producer_allowed`, which no code can check against a measure of strength.
- **Reversal cost:** Low; delete the two keys, and nothing changes for any round.
- **Provenance:** Read: `crates/athena-core/src/run/planning.rs` (`planning_round`), `crates/athena-data/src/config.rs`
  (`Models`, `effort_for`, `producer_setting`), `crates/athena-core/src/reading.rs` (the planner's model comes from
  `producer_setting(.., false)` for an unmarked reading), `crates/athena-core/src/run/mod.rs` (the planner mode is
  chosen when `reading.hard_reason.is_some()` or the reading asks for a fails-without run) and `athena.toml`. Why
  dedicated keys replace `hard_producer_*`: `hard_producer_model` is `claude-sonnet-5-5` and `hard_producer_effort` is
  `high`, and a hard job's planner already runs on that model at `verifier_effort` high, so reusing them changes nothing
  for a hard reading and could lower the setting under another config. The dedicated keys also reach the second planned
  case, an unmarked reading planned for a fails-without criterion, whose planner may be on the cheaper model. Effective
  setting in this repository: a hard reading moves from sonnet/high to sonnet/xhigh on revision calls (effort only); an
  unmarked reading moves from the reader's pick at high to sonnet/xhigh, so a haiku planner moves up a model. Measured:
  `cargo test -p athena-core planner_revision` and `a_critic_revise_sends_the_next_planner_call_at_the_revision_model_and_effort`
  read the recorded planner model and effort per round; `cargo test -p athena-data planner_revision` and
  `cargo test -p athena-cli --test drain planner_revision` read the real `athena.toml`. Prior job 20261113-194336-scfc.
  Not measured: whether a stronger revision call produces a better plan or its extra cost.

## D180 · The reader and the planner are told to read a reused field's documented meaning

- **Case:** A reading or plan maps a requirement onto an existing struct field, CLI argument, record key or config key
  by its name. Job 20261030-013421-tfwf read a restart's `via` as "fixed in Athena" although its doc says what the new
  context read to resume; job 20261113-194336-scfc read the `hard_producer_*` keys as a planner upgrade without reading
  the live `athena.toml`. Both failed in planning.
- **Decision:** Root cause: neither the reader's brief nor the planner's brief told the stage to read a reused field's
  documented meaning before mapping a requirement to it. Give that information in two places. The reader brief's
  Reading rules gain one `(prose only)` line in `READING_RULES`: a reused field, CLI argument, record key or config
  key needs a `Field meaning:` assumption quoting the documented meaning with a path:line, why it fits and, for a
  config key, the live `athena.toml` value, or a new field. The planner brief's Report gains `FIELD_MEANING_RULE`
  with the same instruction. Both texts are generic and name no field from the two jobs. No refusal check is added and
  nothing in `crates/athena-core` changes, so the expected share of past accepted readings newly refused is 0%.
  `prompts/planner.md` and `prompts/critic.md` are unchanged because an edit would move the computed budget line in
  `docs/system-facts.md`; the reader prompt has 2 tokens left, so the rule is in the brief, not the prompt.
- **Alternatives:** A reading check in `crates/athena-core` that refuses a reading with no `Field meaning:` text: it
  could match only the words, not whether the meaning fits, so it would refuse readings without catching the fault.
  The rule in `prompts/reader.md` or `prompts/planner.md`: over or near budget, and it moves a computed line.
- **Tradeoff:** A prose rule does not stop a stage from skipping it; the meaning of a field cannot be judged by code.
  The reader line and the Report paragraph add about 220 and 340 bytes to briefs read on every request.
- **Reversal cost:** Low; delete the reader line, the constant and the tests that pin them.
- **Provenance:** Read: `crates/athena-context/src/briefs/reader.rs` (`READING_RULES`),
  `crates/athena-context/src/briefs/planner.rs` (the Report rules), `crates/athena-cli/src/main.rs` (the doc of the
  restart `via`), `crates/athena-data/src/config.rs` and `athena.toml` (the `hard_producer_*` keys), and the pins in
  `crates/athena-context/src/briefs.rs`. Measured: `cargo test -p athena-context
  the_reader_brief_requires_a_field_meaning_assumption_for_a_reused_field`, `the_planner_brief_requires_a_reused_field_to_quote_its_meaning_and_check_the_live_config`
  and the moved pins in `the_reader_brief_names_each_reading_rule_in_one_short_line` read the rendered briefs. Not
  measured: whether the reader and the planner follow the rule.

## D181 · The critic's and verifier's misread is a yes/no field

- **Case:** The critic and the verifier reported a misread of the request in one free-text field,
  `request_reading_mismatch`, and Athena read any non-empty value as a misread. Job 20261114-012353-pbvc: the critic
  accepted the plan with no blocker or major finding and wrote "None for the plan. One factual error…", `end_round`
  stopped planning on the text, and the job failed and was retried as 20261114-013056-pkhp. Job 20261029-084645-sza7:
  the verifier wrote "None for this change." and `judge` failed verification with "the reading misread the request".
- **Decision:** Root cause: a free-text field was read as a flag. In `CriticOutput` and `VerdictOutput`
  (`crates/athena-context/src/outputs.rs`) the field is replaced by a required boolean `request_misread` and an optional
  `request_misread_reason`. `critic_round` stores `Critique.request_reading_mismatch` only when the boolean is true, and
  `end_round` takes the boolean as an argument and branches on it. `judge` branches on `request_misread` and uses the
  reason only as the evidence of its major finding. A true boolean with no reason still stops or fails, with the text
  "no explanation given". D93 stands: a real misread is a major finding. The stored record fields keep their type and
  are set only for a real misread, so old records and their readers are untouched. The prompts say the boolean is true
  only for a real misread and that other remarks go in findings.
- **Alternatives:** A prefix check for "None…" on the free text: a string heuristic on the thing that was the mistake.
  A boolean on the stored records: it changes the record schema and every reader. Refusing a true boolean with no
  reason: it costs a retry for a formatting lapse.
- **Tradeoff:** A reason sent with a false boolean is dropped, because the invocation record keeps no structured
  output; the prompts send such remarks to findings. A model that sets the boolean true with a reason that says "None…"
  still stops the job. Agent output in the old format no longer parses. Records written earlier with a "None for…"
  text keep reading as a misread; they are immutable.
- **Reversal cost:** Medium; restore the field in the two output structs, the prompts, the anchor in `verify.rs` and the
  fixtures that name it.
- **Provenance:** Read: `crates/athena-context/src/outputs.rs`, `crates/athena-core/src/run/planning.rs` (`end_round`),
  `crates/athena-core/src/verify.rs` (`judge`), `crates/athena-core/src/run/verification.rs`,
  `crates/athena-data/src/records.rs` and `records/plan.rs` (the stored fields) and D93. Measured: `cargo test -p
  athena-core a_critique_whose_reason_starts_with_none_does_not_stop_planning`, `the_sza7`, `a_true_request_misread`
  and `cargo test -p athena-context request_misread`. Not measured: the full recorded texts of pbvc and sza7, which
  are not in the working copy (only their openings are replayed, mapped into the reason with the boolean false);
  whether the models set the boolean as the prompts ask.

## D182 · Athena runs the configured checks on the producer's tree before the verifier and sends a failure back once

- **Case:** A fmt, clippy or test failure was found only at verification, after the producer had finished, so one failed
  check rejected a whole job that one repair pass could have fixed. Job 20261114-045625-aymy asked for the fix and died
  in planning at the deadline with no code written; this entry records the narrow retry, job 20261114-125837-rzp4.
- **Decision:** After each producer report, the formatter, the replay and the mirror check, `Athena::loop_check_failures`
  (`crates/athena-core/src/run/checks.rs`) runs the capability's routed checks on the producer's work tree through the
  verification executor, `SnapExec` and `run_check`. It differs from the verification run in five ways. It builds in the
  producer's own directory (`target/produce`, a `Side::Produce` environment), so the job still holds one build; the
  verification run removes that directory first, as before. It takes a build slot only if one is free
  (`SlotQueue::try_acquire`) and never waits, so the slot waits that verification observes are unchanged. It reads no
  test seam. It runs every non-skipped check, not only up to the first failure, so one repair pass can fix fmt, clippy and
  test together. It counts a failure only if the check did not time out and did not already fail on the job's base
  (`is_pre_existing`), the same exclusions the verdict makes. The run is skipped, with a
  `producer   checks not run before the verifier: <why>` line, for low disk (the same disk gate, with the job's own
  build kept), a busy slot, any error, and a change that holds check-tool configuration, which verification replaces
  with the base's (`is_tool_config`); a nested run, a pinned run and an empty change skip it without a line. Only the
  kill switch ends the job from this step, because an error in an advisory run must not discard finished work. A failure
  adds one problem to the loop's problems. The command, exit status and output tail go into the one existing send-back
  (`append_check_failures`), so `PRODUCER_SEND_BACKS` stays 1 and no loop is added. The same problem is kept in the
  report problems, so the stored `self-check failed: ...` detail names it, and a check still failing after the send-back
  reaches the verifier as a `producer-report-gaps` entry, flagged and not hidden. The verification run stays the verdict.
  To let `git ls-files` in a check list the files the producer added, `ExposedIndex` builds the work tree's index in a
  temporary file (`GIT_INDEX_FILE` set only for that one `git add -A`, the method of `Snapshot::work_tree_tree`), copies
  it over the snapshot's `.git/index` for the length of the run, and puts the saved bytes back on drop. The variable is
  never put in a check's environment. This departs from the literal wording of the request's first criterion
  ("`GIT_INDEX_FILE` set to a temporary index of the work tree"): an exported variable would reach every git process a
  check starts, and the tests of Athena's own repository make temporary repositories with git, which would then write
  one shared index whose objects exist only in the producer's store. D115 (recorded checks on the same tree count as
  evidence) and D156 (a problem found at the producer's step, not at the final verdict) stand; this entry applies the
  same idea to the recorded checks and reverses nothing.
- **Alternatives:** Keep the verification environment and link the slot's warm target: two full builds at once, the
  failure the checks stage was built to prevent. Delete `target/produce` before the run: the producer's next pass would
  build cold. Queue for the slot as `loop_replay` does: the wait would move into the producer stage and verification
  would no longer see the waits its tests observe. Export `GIT_INDEX_FILE` to the checks: see the Decision. Stop at the
  first failing check: one send-back would fix one fault. Send back every non-passing check: timeouts and base failures
  are ignored by the verdict, so the producer would chase faults it cannot fix. Reuse a passing in-loop result at
  verification: it needs the verification path, the baseline filter and a fingerprint rule, a second change.
- **Tradeoff:** The job pays for the checks twice. Estimate, not measured for the in-loop run: about one check run per
  pass, a median of 1107 s (range 953 to 1248 s, n = 6, fmt, clippy and test; `docs/design/warm-baseline-build.md`), so
  about 18 minutes for a job that passes and 37 for one sent back once; less where `target/produce` is warm. Each check
  keeps its `check_timeout_s` bound. A busy slot skips the early feedback. Estimate, not measured: 0% of attempts with one
  job in flight, up to about half with two overlapping jobs on the one default slot, since the other job's check run
  holds the slot for about the same 1100 s. The in-loop result is advisory and can differ from verification: the
  producer tree keeps its own tool configuration, which is why a change to it skips the run. The in-loop check now
  executes the configured command for real in the work tree, so a test that reads a mark made by the baseline run
  guards it by directory (`MARKS_BASELINE_OUTSIDE`).
- **Reversal cost:** Low to medium; delete the call in `producer_loop`, `loop_check_failures`, `ExposedIndex`,
  `append_check_failures` and the `in_loop` flag of `SnapExec`, the brief section and the producer prompt wording, and
  the tests that pin them. Follow-ups, each a separate change: reuse a passing in-loop result at verification when the
  tree and the tool configuration are unchanged, and a queued slot wait for the in-loop run.
- **Provenance:** Read: `crates/athena-core/src/run/producer.rs` (the loop and its send-back), `run/checks.rs`
  (`SnapExec`), `run/send_back.rs`, `run/mod.rs` (`PRODUCER_SEND_BACKS`, the verification run, `free_producer_build`),
  `crates/athena-core/src/slots.rs` (`try_acquire`), `disk.rs` (the gate), `routing.rs`, `verify.rs`
  (`is_pre_existing`), `crates/athena-git/src/snapshot.rs` (`work_tree_tree`, `restore_to`), D115 and D156. Root
  cause: Athena's recorded checks ran only at verification, so the producer could not see a failing gate before the
  verdict. The temporary-index choice is described in the Decision. Measured: `cargo test -p athena-core
  a_failing_check_is_sent_back`, `a_check_still_failing_after_the_send_back_is_flagged`,
  `all_checks_passing_means_one_producer_call`, `a_file_the_producer_added_is_seen_by_the_in_loop_check`,
  `the_exposed_index_lists_new_files_and_is_restored_on_drop` and `an_error_in_the_in_loop_run`, which drive the real
  producer loop with a fake producer and real check processes. Not measured: the added wall time and the skip rate.

## D183 · Athena runs each real-records `status --snapshot` criterion on the producer's tree before the verifier

- **Case:** Five status- or usage-measure jobs failed between 2026-11-11 and 2026-11-12 (failure class
  20261111-105030-a2bc). The reading gate already makes such a reading carry a behavior criterion that runs the measure
  on the real records against an independent range, but nothing ran that criterion before the final verdict. Producers
  shipped measures checked only on fixtures, or evidence that cited no command that ran, and the verifier rejected the
  whole job. This entry records job 20261114-045657-96np.
- **Decision:** After each producer report, the formatter, the replay and the in-loop checks, and before the loop can
  end, `Athena::loop_records_criteria` (`crates/athena-core/src/run/records_criteria.rs`) runs each selected criterion
  in Athena's own process. A criterion is selected when it is a behavior criterion whose text holds `status --snapshot`
  and `real records`. Its command is the first backticked span with `status --snapshot`, in any form; the word after
  `--snapshot` (or `<evidence directory>`) becomes the job's evidence directory, later arguments are kept, and the run
  is always `cargo run -p athena-cli -- status --snapshot <evidence> [rest]`, so it measures the producer's change and
  not an installed Athena. The run uses the in-loop executor of D182 (`SnapExec` with `in_loop`, `ExposedIndex`,
  `CheckKind::Command`): a build slot only if one is free, no wait, the producer's own build directory. The command is
  wrapped as `sh -c '"$@" > "$0"'` so Athena reads the whole standard output from a file it owns. It runs only where
  `crates/athena-cli/Cargo.toml` names the package `athena-cli`; elsewhere each criterion is recorded as `not run`.
  Judging: a judged line is an output line that holds the criterion's measure phrase (the words after `real records`
  between `the` and `it prints`, `it shows` or `is within`). The figure is the first number after the phrase, cut at the
  first `;` or `(`, that is directly followed by a whole-word unit of the stated range's family (minutes, seconds, hours,
  USD, percent; no conversion). A figure outside the range stated after `expected range` is a problem. A per-item list
  is the first parenthesised group after the phrase whose ` · ` entries are all `<job id> <number>` with at least three
  entries; all values equal is a problem and needs no range. Everything else is only recorded: no phrase on any line, no
  readable range, no figure, a non-zero exit (already a failing in-loop check), a timeout, low disk, a busy slot, an
  error. A problem joins the one shared send-back (`PRODUCER_SEND_BACKS` stays 1) with the command, the judged lines and
  the output; one left at the limit reaches the verifier among the report gaps. Every run reaches the verifier as an
  entry `records-criterion-<n>` under the checks that says it is Athena's own run. Verdict (choice b): that run is not a
  `CheckRun`, so `verify::judge` does not count it as the verifier's command; the entry says the verifier must run the
  same command in its snapshot and cite it. To make that possible the criteria's cited commands are redacted like the
  commands the verifier ran, since the redactor rewrites the evidence path in the latter and the two would never match.
  An evidence snapshot that is missing, has no readable `history.json`, or is not readable under the policy the
  producer's pass ran with ends the job with `self.failure`, before any verifier, naming the snapshot. Everything stored
  (the verifier brief record, the invocation detail, the failure reason) carries `<state>/jobs/<id>/evidence` and `<state>`
  and no machine path; text sent to an agent has the real evidence path.
- **Alternatives:** Count Athena's run as the verifier's command: it needs a new `CheckRun` field or a `verify.rs` rule
  and would let a verifier cite a run it never repeated. Judge every figure on a line: it would judge the
  `the 5 landings before` comparison and `longest` figures and send back correct work. Take any labelled list as
  per-item: the stage medians, often all 0.0, and the daily counts would be called constant. Send back a non-zero exit:
  the in-loop checks already report a failing build, so it would be reported twice. Compute per-job values inside
  Athena: a measure computation the code does not define, and a different calculation from the command the verifier
  runs. Change `status --snapshot` to print per-job values: a user-facing change made for Athena's check. A new record
  kind: the request keeps the output as check evidence in the existing form.
- **Tradeoff:** One more `cargo run` per pass for jobs that have such a criterion; builds in the producer's own
  directory, warm after the checks. Estimate, not measured: seconds when warm. Known limit: today's `status --snapshot`
  prints medians, totals and daily counts and no per-job list labelled by job ids, so the constant rule can fire only when
  the producer's change makes the command print one; for a criterion that states no number and names a phrase no line
  holds (the gate's usual wording), the stage records the command and output for the verifier and sends nothing back.
  The producer-policy half of the reach check catches only a policy built while the directory was missing, because the
  policy file is written when the producer starts and no operating-system confinement backs it. A candidate taken through
  the resume shortcut runs no producer pass and gets no records run.
- **Reversal cost:** Low; delete the call in `producer_loop`, `records_criteria.rs`, the `records_runs` fields of
  `Reported` and `Built`, the `records_run` field and renderer of the verifier brief, the producer-brief sentence and the
  tests that pin them. The redaction of cited commands is independent and can stay.
- **Provenance:** Read: `crates/athena-core/src/run/producer.rs` (the loop, its send-back and `Reported`), `run/checks.rs`
  (`SnapExec`, `ExposedIndex`, `LoopWork`), `run/verification.rs`, `run/mod.rs` (`PRODUCER_SEND_BACKS`, `Built`,
  the evidence snapshot at dispatch), `crates/athena-core/src/snapshot.rs`, `verify.rs` (`judge`, the cited-but-not-seen
  rule), `crates/athena-agent/src/policy.rs` (`Policy`, `evaluate`), `crates/athena-core/src/status/throughput.rs`
  (`Throughput::text`, the lines judged), `crates/athena-core/src/reading/surveys.rs` (the real-records criterion text),
  D43, D115, D156 and D182, which stand; this entry applies D182's in-loop run to the real-records criterion and
  reverses nothing. Root cause: nothing ran a status-measure criterion on the real records before the verifier did
  (failure class 20261111-105030-a2bc). Measured: `cargo test -p athena-core records_loop`, `records_criteria` and
  `cargo test -p athena-context records_run`, which drive the real producer loop with a fake producer, the real redirect,
  reading, package gate, judging and send-back, and a fake `cargo run` argv; the literal lines of
  `Throughput::text()` and the real text of a landed job are judged in the tests. Not measured: the added wall time,
  whether producers act on the send-back, and how often a real criterion names a phrase that a line holds.

## D184 · The reader is told that a behavior criterion names the end-to-end run, its effect and a way to fail

- **Case:** Eight jobs failed in the class criteria-check-presence-not-behavior. A request for a loop-style command
  ("works the queue within a budget") got criteria that checked that parts existed, not that queued items landed
  (job 20261015-064153-wekz); a denial test passed without showing the write could succeed unprotected (job
  20261015-063409-hekk); a source check passed although it left out a text-bearing input (job 20261015-152305-6h8k).
- **Decision:** Root cause: the reader's brief never told it that a criterion for a loop, a protection or a denial, or
  rendered or reported output must name the real production path run end to end, its observable effect (an item
  landed, a record written, a page changed) and a demonstration that the check fails when the effect or guard is
  absent. The reader brief's Reading rules gain one `(prose only)` line in `READING_RULES` saying so; the array grows
  from 13 to 14. No refusal check is added and nothing in `crates/athena-core` changes, so the expected share of past
  accepted readings newly refused is 0%. The prompt files and token budgets are unchanged.
- **Alternatives:** A reading check that refuses a criterion lacking such wording: code cannot judge whether a command
  exercises the real path or whether a test can fail, so it would refuse on words and miss the fault. Rejected. A rule
  in `prompts/reader.md`: the reader prompt has 2 tokens left.
- **Tradeoff:** A prose rule does not stop a reader from skipping it. The line adds about 210 bytes to a brief read on
  every request.
- **Reversal cost:** Low; delete the line, restore the array length and delete the test that pins it.
- **Provenance:** Read: `crates/athena-context/src/briefs/reader.rs` (`READING_RULES`), `crates/athena-context/src/briefs.rs`
  (the reading rules tests) and the introspections of the eight jobs in the evidence snapshot. Measured: `cargo test -p
  athena-context the_reader_brief_tells_the_reader_a_behavior_criterion` reads the rendered brief. Not measured:
  whether readers follow the rule.

## D185 · The reader brief gives the token room of each prompt file, not only of each set

- **Case:** Seven jobs in the class reading-edits-prompt-without-checking-token-budget (for example job
  20261024-002644-1as8) planned a prompt addition past the room of a set. The shared verifier frame is composed into
  several sets, so an addition there costs every set, and one set had little room left.
- **Decision:** Root cause: the reader brief's "Prompt token headroom" section listed sets by component id
  (`frame.verifier`, `capability.change.verifier`), so a reading had to map the file it meant to edit to every set that
  composes it and take the smallest room itself. `prompt_file_path` and `file_headroom` in
  `crates/athena-context/src/lib.rs` now derive that table from the same `HeadroomRow` list the budgets test checks, and
  `headroom_section` prints one line per file (path, composing sets, tightest room) after the per-set rows. No refusal
  rule is added, so the expected share of past accepted readings newly refused is 0%. Prompt files and budgets are
  unchanged.
- **Alternatives:** A check that refuses a reading planning growth past a file's room: the reader never saw the per-file
  figure, so giving it that figure can prevent the failure. Rejected. A rule in `prompts/reader.md`: the reader prompt
  has 2 tokens left. A new field in `ReaderInputs`: the table is a pure function of the rows already passed.
- **Tradeoff:** The brief grows by about one line per prompt file. A reader can still ignore the table; the budgets test
  remains the backstop after a producer edit. The path convention (`crates/athena-cap-<id>/prompts/<role>.md`) is pinned
  for the present crates by a test that reads each file; a capability crate laid out differently gets no line.
- **Reversal cost:** Low; remove the two functions, the lines in `headroom_section` and the tests.
- **Provenance:** Read: `crates/athena-context/src/lib.rs` (`HeadroomRow`, `headroom_rows`),
  `crates/athena-context/src/briefs/reader.rs` (`headroom_section`) and the introspections of the seven jobs. Ran:
  `cargo test -p athena-context headroom`, `cargo test -p athena-context reader_brief` and `cargo test -p athena-core
  token_headroom`. Not measured: whether readers act on the table.

## D186 · A failing check carries a finding that links the files its output cites to the files the job changed

- **Case:** Six jobs in the class failing-check-blocks-all-criteria-unjudged-no-baseline (for example 20261017-044408-wcwy,
  20261017-182453-a5sf and 20261026-232434-6wfq) were rejected on a red check that the job's paths could not obviously
  have caused, and the verdict and the verifier's brief gave nothing to tell the two apart.
- **Decision:** Root cause: the check stage has a baseline of base-commit failures but no mapping from a failing test's
  reported file paths to the paths the job changed, so a failure from a concurrent change is indistinguishable from the
  job's own; and the verifier is shown no output for a check Athena ran itself. `failure_paths`, `failure_path_finding`
  and `judge_with_tree` in `crates/athena-core/src/verify.rs` make that link: one Minor Athena finding that lists the
  tracked files the failing output cites, split into the files the job changed, the files it did not and names that
  match several files, with how the failure got past the baseline. `verifier_check_views` in
  `crates/athena-core/src/run/verification.rs` puts the same text in the detail of the failing check in the verifier's
  brief. `judge` is unchanged, so reasons and verdicts are unchanged: no refusal rule is added, and the expected share
  of past accepted readings newly refused is 0%. The finding is appended after every finding `judge` made, so a
  verifier Blocker or Major keeps its place among the first five findings a rejected job shows. It is made only when a
  tracked path is cited, as the accepted reading says; there is no route-only finding for a red check that cites no
  path, because it would add a finding to every red check and repeat what the record already holds (the check's note,
  the "newly failing" finding and the pre-existing note). The note that a concurrent change is "not covered" is
  corrected: the tested tree is the base plus the job's diff, so a concurrent change reaches it only by being in the
  base, and a usable baseline then already marks the failure pre-existing; without one the finding says "no usable
  baseline".
- **Alternatives:** Rerun the failing test on the base tree and mark it pre-existing, as the introspections propose: the
  per-test baseline already does that, and a base rerun gives the same answer at the cost of a new stage and
  snapshot. Rejected. Excuse or downgrade a failure whose cited paths the job did not change: a new verdict rule, and a
  panic site is the asserting file, not the cause, so a job that breaks a test it did not edit would be excused.
  Rejected. A new field on `CheckResultView`: its `detail` is already printed for every check. Stored paths in
  `CheckRun`: a stored record with `deny_unknown_fields`; the paths are derived from the output when needed.
- **Tradeoff:** A cited path is not proof of cause, so the finding says it names no cause and the check still fails the
  verdict. Only the last 200 lines of a failed run's output are kept, so a cut panic line gives no finding. An
  unreadable snapshot, an unknown change list or output with no tracked path gives no finding. The finding is
  carried with the failed output into a retry; it is Minor, so it is never a must-address item. Two `ls-tree` reads
  are added to each verification.
- **Reversal cost:** Low; remove the three functions, `verifier_check_views` and `tracked_paths`, and call `judge`
  again in `verification_stage`.
- **Provenance:** Read: `crates/athena-core/src/verify.rs` (`judge`, `is_pre_existing`, `check_result_view`),
  `crates/athena-core/src/run/verification.rs`, `crates/athena-core/src/run/checks.rs` (`take_baseline`,
  `baseline_for`) and the introspections of the six jobs. Ran: `cargo test -p athena-core verify` and `cargo test -p
  athena-core a_failing_check_citing`. Not measured: whether verifiers or owners act on the finding, or how many past
  rejections cited a path the job did not change.

## D187 · A job that edits the decision log is checked before the verifier for links that no longer resolve, and links are keyed on ids

- **Case:** Jobs 20261104-153450-y72x and 20261010-225741-yvk0, in the failure class 20261104-153440-xf17, were
  caught only at the final verdict. The first moved entries of `docs/decisions.md`, so every `line` in
  `docs/decision-links.toml` was off by three and the backtest's condition (a) failed. The second reversed D08 and
  left the decision, and the docs that restate it, unchanged. The introspections 20261104-153423-esay,
  20261106-012825-ay9k, 20261106-042756-h268, 20261106-191104-tvy1 and 20261108-010633-1v8s record the same cause.
- **Decision:** Amends D156. Root cause: a `[[link]]` carried the line of its phrase in the log, which moves
  whenever text is added above it, and nothing resolved a link until the final verdict's backtest, so a change to
  the log broke links that no producer step looked at. Links are now keyed on the pair of the `older` and `newer`
  ids and carry no line; the two pairs that two phrases each named (D46 with D79, D87 with D88) are one link
  each, and a stray `line` key in an older list is ignored. The phrase parse moved from `athena-cli` to
  `athena_data::decision_links`, so the backtest and the producer-side check read the log through one parser.
  `decision_gate` in `crates/athena-core/src/run/checks.rs`, which already runs in the producer loop and again at
  the candidate, now also calls `link_problems` when the change's paths include `docs/decisions.md`. It compares
  the candidate with the base and holds the job, before the verifier and with the one send-back, for a link no
  phrase of the log names, for a phrase the change adds that has no link, for a statement-opening phrase with no
  id on a line the base lacks, and for a list that does not parse. A fault already at the base is not blamed on the
  change. The gate's sentence now tells the producer to write `Amends <id>` or `Supersedes <id>` in the new entry
  (`Amends <id> in prose only` for a decision it checked and left standing), which the log already did in
  practice. The gate also lists the docs lines, outside the log, that cite the id of a decision the change
  adds a phrase for: every line for a decision a phrase supersedes, the first five and a count for one it amends.
  The list is advisory and never fails a job: it is appended to the send-back text of a job the gate holds, and
  printed as `decisions  note:` lines at the candidate gate. The expected share of past accepted readings newly
  refused is 0%, as no reading rule changes.
- **Alternatives:** Keep `line` and compare it when present: a stale number would fail as before. Judge the whole
  candidate log against the whole list with no base comparison: a base with one broken link would hold every later
  job that edits the log, and the producer could not fix what it did not cause. Report only a link no phrase names:
  a new phrase with no link would still pass the loop and fail at the verdict. Fail a job on a citing docs line: the
  list reads ids, not meaning, and a false positive would block a job. List every citation for every kind of
  change: a checked-and-stands entry for D08 would list each line that cites D08 though nothing it says changed.
- **Tradeoff:** The list of citing lines is a heuristic on whole-token ids and misses a sentence that restates a
  decision without its id. A producer whose change passes the gate does not see the list in the loop; it appears in
  the job's log. Follow-ups outside this change: show the list to the producer in the loop for a passing change
  (`producer.rs`), reword the fixed intro of the send-back (`send_back.rs`) and the governing-decisions sentence of
  the producer brief (`briefs.rs`), which still say "checked and stands" and not `Amends <id>`.
- **Reversal cost:** Low; remove `link_problems`, `new_hits` and the citation functions, the call in `decision_gate`
  and the tests, and restore a `line` to each link.
- **Provenance:** Read: `crates/athena-data/src/decision_links.rs`, `crates/athena-core/src/run/checks.rs`
  (`decision_gate`), `crates/athena-cli/src/backtest.rs` (condition (a)), `crates/athena-cli/src/decisions.rs` and
  `docs/decision-links.toml`. Ran: `cargo test -p athena-data decision_links`, `cargo test -p athena-core governed`
  and `cargo test -p athena-cli --test backtest`. Not measured: how many past jobs the check would have held, or
  whether producers act on the list of docs lines.

## D188 · One build-folder slot: two jobs run at once, only one at a time holds a build folder

- **Case:** With `[parallel] max_concurrency = 2`, two jobs each kept a build folder of 15 to 24 GB under
  `<job dir>/target` on a disk that fits one. Both passed the dispatch disk check while the disk was still empty,
  then built side by side, so free space fell below `[disk] min_free_gb` and jobs were held or discarded for low
  disk. A first stopgap set `max_concurrency` to 1, which also serialised reading and planning, the parts that
  need no disk. The owner asked for the lasting fix: queue for disk and not only for running builds, let a second
  job read and plan, and make it wait for the folder instead of being held.
- **Decision:** One exclusive build-folder slot, `crate::disk::BuildFolder`, over its own queue directory
  `<state>/build-folder/` (`slots::SlotQueue` with one entry: first in first out, freed on drop or on the death of
  the process, with the kill switch read on every poll). `dispatch` in `crates/athena-core/src/run/mod.rs` takes
  it after planning and before the baseline checks (before the checks of a resumed job), and drops it after the
  job is closed. The guard's drop removes the job's `target/` and the holder file and only then frees the slot, so
  a free slot means no job's build folder is held, whether the job landed, was rejected, failed, was held, was
  killed or ended blocked by a local edit (a blocked job keeps its directory until it is closed, but no longer its
  build folder, and `a_blocked_job_keeps_its_directory_until_it_is_closed_and_closing_reports_the_exact_space` in
  `crates/athena-cli/tests/lifecycle.rs` now says so). The slot covers the whole build life of the job and not only the producer, because the baseline checks,
  the demonstrations and the verifier's `cargo` all leave a real `target/verify`. A job that waits for the slot is
  not held, uses no attempt and is not discarded; the wait ends by the holder's end, the kill switch or a limit of
  seven days, which is held as a build-slot wait as the producer's is. At dispatch only, `dispatch_disk_gate` does
  not hold a job when free space plus the measured bytes under `target/` of the job the holder file names, whose
  job lock is held, meets the minimum; every other shortfall holds as before and the threshold is unchanged. The
  wait is left out of `wall_time_execution` through a `RunClock` in the run context, so a job that queued behind
  another job's build is not scored as slow to execute; no record shape changes. `max_concurrency` stays 2: it
  bounds jobs, the slot bounds builds. The slot count is 1 and has no setting.
- **Alternatives:** A global `max_concurrency` of 1 (the stopgap): it serialises reading and planning too, which
  need no disk, and wastes the second job's model time. A free-disk check only (the existing gate, or the
  in-flight bound `start_hold`): it is a reading taken before the builds begin, so two jobs that start together
  both pass it, and it holds a job after planning spend instead of queueing it. Release the slot after the
  producer, before the checks: the baseline folder, the demonstrations and the verifier's `cargo test` still build
  in `target/verify` afterwards, so the next producer would build beside them. Take the slot a second time before
  the verifier: the other job could take it in between, so the first job's verifier would wait behind a whole
  producer run. Take `Class::Producer` from the check slots' queue for the whole job: that queue's count is
  `max_check_slots` and the holder's own cargo shim and checks need the same slot, so the job would wait on
  itself. A bare lock file loop: it rebuilds the ticket order, and a waiter could starve. Use `build_wait_s` (1800
  s) as the limit: it is shorter than one job's producer, checks and verifier, so the second job would be held,
  which the request rules out. Credit every other job whose job lock is held: a landing or a manage command also
  locks a job, so a `target/` that no holder will free would be counted. Credit the expected folder size T (6 GB):
  it is below the 15 to 24 GB folders, and the holder's actual bytes are what free space regains. Probe the slot
  and skip the gate whenever it is held: it blames any shortfall on the other job. Keep the wait in
  `wall_time_execution`: about half the jobs would record another job's whole build as execution time and skew the
  forecast and its scoring.
- **Tradeoff:** Builds are ordered, so only reading and planning overlap; a waiting job occupies a drain worker. A
  job that is short of disk for its own reasons while the holder's folder exists plans before it is held, which
  spends planner money. The credit reads the holder file: a holder that crashed while its job is locked by a
  manage command can credit a folder no one frees, and the pre-producer gate then holds the job, again after
  planning. Two builds stay outside the slot: the drain's own rebuild after a landing that touches Athena's code
  (`rebuild_if_due`, which runs `setup.sh` in the checkout) and the check slots' warm target directories
  (`slot_target`, up to `slot_max_gb` = 8 GB each), so free space can still fall below the gate with two jobs.
  This was shown by tests that simulate free space, not on a real disk.
- **Reversal cost:** Low; remove the `take_build_folder_or_hold` calls in `dispatch`, `BuildFolder`,
  `dispatch_disk_gate` and the holder file in `crates/athena-core/src/disk.rs`, the two `StateDir` paths and
  `RunClock`, and set `max_concurrency` to 1 again.
- **Provenance:** Read: `crates/athena-core/src/slots.rs` (`SlotQueue`), `crates/athena-core/src/run/mod.rs`
  (`dispatch`, `produce_and_verify`, `RunContext`), `crates/athena-core/src/run/checks.rs` (the baseline and the
  check executor), `crates/athena-core/src/disk.rs` (`gate`, `sweep_idle_targets`, `start_hold`),
  `crates/athena-core/src/state.rs`, `crates/athena-core/src/land.rs` (why a second job from the same base ends
  stale) and `docs/design/agent-and-build-slots.md`. Ran: `cargo test -p athena-core build_folder`, `cargo test -p
  athena-core disk::tests`, `cargo test -p athena-cli --test drain the_live_config_allows_two_jobs_at_once`,
  `cargo test -p athena-core governed` and `cargo test -p athena-cli --test backtest`. Not measured: free space
  or the size of a build folder on the owner's disk, and how often a second job waits.

## D189 · The plan critic is given the findings of earlier rounds and the planner's answers, and checks them from round 2

- **Case:** The critic is a fresh model call each round and saw only the plan under review, never the findings of
  earlier rounds or the planner's answers, and any major finding forces another round. Job 20261115-202532-6mng
  ("Send unmet verifier criteria back to the producer once") stopped at the 5-round cap for $14.32: each round raised
  one different major, and round 5's major repeated round 2's. 37 earlier jobs stopped the same way. The owner chose
  to keep planning and make it cheaper by giving the critic the earlier findings, so later rounds check that they
  were fixed.
- **Decision:** From round 2, `critic_brief` (`crates/athena-context/src/briefs/planner.rs`) writes an "Earlier
  rounds on this plan" section before "Plan under review": for each earlier round the findings the planner was shown,
  and the planner's answer. The answer to a round before the last is the approach and the decisions of the plan that
  followed it; the answer to the last earlier round is the plan under review, which is not printed twice. Code
  compares the plan under review with the last reviewed plan one part at a time on exact text (`plan_changes`) and
  prints "Changed or new" and "Removed" labels, so the critic is told what changed and does not have to find it. A
  changed approach does not mark any other part. The history is built by `earlier_rounds` in
  `crates/athena-core/src/run/planning.rs` from `closing.plans` and `closing.critiques`, which `end_round` fills in
  step; nothing is stored and no record type is added. Round 1's brief is byte for byte what it was. Two bullets in
  `crates/athena-context/prompts/critic.md`: from round 2, check that each earlier blocker and major was resolved and
  raise any that was not again at its earlier severity; raise a new major only on a part the brief lists as changed
  or new, or on a defect earlier rounds missed that stops the plan working or leaves a criterion unshown, with
  file:line evidence, and report any other new finding as minor. `plan_verdict` is unchanged: an ignored earlier
  major is raised again as a major and still forces a round. The 5-round cap and the any-major-forces-a-round rule
  are unchanged; no refusal or matching rule is added. The critic's budget line in `docs/system-facts.md` follows
  the longer prompt (1202 of 1300).
- **Alternatives:** Print every earlier plan in full: the brief grows by a whole plan per round and the critic still
  diffs by eye. Ask the critic in prose to remember: it is a new call each round and remembers nothing, and the
  mechanism default says a rule that matters is supplied by code. Compare steps by position: one inserted step marks
  every later step changed. Treat the approach as unchanged by default: it hides a change the critic should judge.
  Forbid any new major from round 2: it hides real defects in changed parts and in parts no earlier round looked at.
  Store the planner's answers in the plan record: it changes the planner's output schema and the record, which the
  plan text already makes unnecessary. Say "otherwise minor" for any major on an unchanged part: it also downgrades an
  earlier major the planner ignored, so an ignored finding could pass.
- **Tradeoff:** The critic's rating is model judgment and is prose-only: the code supplies the history and the list of
  changes, and checks that they reach the brief, not that the critic follows the two bullets. A critic can still
  raise a major on a changed or new part, and the approach is one text that nearly every revision rewrites, so a
  major tied to the approach text stays allowed every round. A part reworded without a real change is listed as
  changed, which only lets the critic look again. The first critic round of a job resumed from an earlier job's kept
  plan has no history, because that plan came from another job's records. The brief grows with each round, to at
  most four rounds of findings, three older answers and one list of labels at the cap; this is an estimate, not
  measured.
- **Reversal cost:** Low; remove `EarlierRound`, `plan_changes` and `earlier_rounds_section` from `planner.rs`,
  `earlier_rounds` in `planning.rs` and the field `CriticInputs.earlier_rounds`, the two bullets in `critic.md`, the
  tests, and set the critic budget line in `docs/system-facts.md` back to 1056 of 1300.
- **Provenance:** Read: `crates/athena-context/src/briefs/planner.rs` (`critic_brief`), `crates/athena-context/src/briefs/plan.rs`
  (`plan_body`, `findings_list`), `crates/athena-core/src/run/planning.rs` (`plan_round`, `critic_round`, `end_round`),
  `crates/athena-core/src/run/mod.rs` (`Closing`, `plan_verdict`), `crates/athena-context/prompts/critic.md`,
  `crates/athena-cli/tests/budgets.rs` and `crates/athena-data/src/records/plan.rs`. Ran, before editing `critic_brief`:
  `cargo test -p athena-context critic_brief_without_earlier_rounds_is_todays_brief` with a placeholder digest, which
  failed and printed the SHA-256 of the round-1 brief from the history heading to the end,
  222dbb680558f79a76fc9afc3d14d843e1cee318c10d35d77f037b85ecb95bd5; that literal is in the test and the test passed
  after the change. Ran after: `cargo test -p athena-context`, `cargo test -p athena-core the_critic_of_round_three`,
  `cargo test -p athena-cli --test job_plan the_second_critic_brief` and `cargo test -p athena-cli --test budgets`.
  Not measured: whether a model critic follows the two bullets, how many 5-round planning stops this prevents, or
  the added tokens per critic call.

## D190 · A reading of a delay or speed-up request must carry a timeline of the real stage order and durations

- **Case:** A request that names a fix (move a call earlier) and a timing figure was read, planned and built around
  as given, because nothing required a reading of a delay or speed-up request to check the claimed figure against the
  real stage order and durations. Jobs 20261025-110525-8hzb, 20261025-034733-c453 and 20261025-190606-eebk each began
  that way, and introspections 20261025-110857-eqhd, 20261025-183009-xw7y and 20261025-190659-jvd7 each proposed a
  timeline of stages and durations before the method is fixed. The three jobs' own candidates are dropped and not
  redone.
- **Decision:** `check_timing_claim` in `crates/athena-core/src/reading/surveys.rs` is one `step!` line in
  `refusing_check`, after `check_records_measure`. For a code or tests reading with a behavior criterion, it fires
  when the request (without the lines Athena's root-cause request copies from earlier records), the summary or a
  criterion holds, in one sentence, (1) a speed, delay or cut phrase and a duration figure, (2) a speed phrase and
  a stage noun, or (3) a cut verb, a time word and a stage noun. The reading is then refused unless a `Timeline:`
  assumption holds a `crates/` path, two or more durations, the order of the stages, a source label and the
  claimed figure. No reader rule or prompt text is added, because the reader's set has 2 tokens left. The refusal
  text is the information the reader lacks: the six stages in pipeline order as `StageMinutes::named` lists them,
  where `athena status` prints their medians, a request to say whether the request's own figure matches or to
  label it an `unchecked estimate`, and an example whose path exists. A reading that adds or changes a reading
  check (a criterion declares `newly refused` readings and a deliverable is under `crates/athena-core/src/reading`
  or is the refusal corpus) is exempt, since it quotes such requests as test input; the same declaration beside a
  pipeline file is not exempt. The corpus case `ci-wait-time-spent-reading` changes from accepted to refused by this
  check, because `Reduce time spent waiting for CI` is a request to cut the time a stage takes; a new case accepts
  it with a timeline.
- **Alternatives:** A reader rule line or a prompt edit: the reader set is full and the rule-line count is pinned.
  Reading the records inside the check: the reader has no records, and the check sees the reading and request only,
  as its siblings do. A model call to judge the timeline: not deterministic in the replay. Only the words of the
  three jobs: it misses `delayed`, `speeds up`, `slows`, `takes longer` and `Reduce the CI wait`, so the class is
  only partly prevented. Counting `shorten` or `reduce` with a stage noun alone, or `throughput`: it refuses prompt
  length and queue capacity work. Exempting any reading that declares `newly refused`: a speed-up reading could
  skip the check by adding the declaration.
- **Tradeoff:** This check refuses more readings; the higher refusal rate is intended: expected 4% of newly refused
  readings. That is an estimate, not measured: 3 of about 1000 scored jobs recorded the class, about 2 of the last
  200 commit subjects name a speed topic and neither is a timing claim, and the replay at verification measures the
  real share. Limits: the trigger is lexical, with no reading of negation; figures written as words (`a minute`) are
  not read, so a request with no figure and no stage noun is missed; `earlier`, `delay` and `slow` need a figure,
  and `earlier` before a noun such as `attempt` is not a trigger; `throughput` and capacity requests are not read.
  A timeline proves presence, not that its figures are true: an `estimate` label passes, and the planner and the
  verifier judge the figures.
- **Reversal cost:** Low; remove the `step!` line, `check_timing_claim` and its helpers in `surveys.rs`, the tests
  `timing_claim_*` in `reading.rs`, `timing_claim_cases` and the 14 input forms in the refusal corpus, and set
  `ci-wait-time-spent-reading` back to accepted.
- **Provenance:** Read: `crates/athena-core/src/reading/surveys.rs` (`check_code_survey`, `check_records_measure`,
  `requires_existing_code_section`), `crates/athena-core/src/reading/checks.rs` (`refusing_check`, `sentences`),
  `crates/athena-core/src/reading/terms.rs` (`is_generated_line`), `crates/athena-core/src/reading/replay.rs`
  (`declared_percent`), `crates/athena-core/src/status/throughput.rs` (`StageMinutes::named`),
  `crates/athena-core/src/hestia.rs` (`slowdown_request`, `root_cause_request`) and
  `crates/athena-core/tests/refusal_corpus.rs`. Ran: `cargo test -p athena-core timing_claim` (7 tests, 4 of which
  fail with the `step!` line removed) and `cargo test -p athena-core --test refusal_corpus`. Counted once, with a
  throwaway test that is not kept, over the records snapshot: the check refused 29 of the 960 accepted readings with
  a stored request (3.0%) and 1 of the newest 50 (2%); most of the 29 are speed or slowdown requests, and a few use
  a cut verb about text. A first version of the `earlier` rule, which excluded listed nouns, also refused two
  readings that used `earlier` before other nouns; the rule now fires only when `earlier` ends the sentence or
  is followed by a preposition or a conjunction. Not measured: how many requests of the class the lexical trigger misses,
  and whether a reader's timeline figures are true.

## D191 · The producer brief says how the verifier checks each criterion

- **Case:** Failure class criterion-unmet-at-final-verification (43 introspections in 43 jobs, the first 20261014-172320-k3k0
  for job 20261014-170031-2r9b, and also jobs 20261014-172342-rqgb and 20261014-174937-hrzn) ends with a job rejected on
  a criterion its producer reported as met. Root cause: the producer brief lists each accepted criterion and asks for
  evidence, but never says what evidence the verifier looks for in each one, and `unmet_criteria` in
  `crates/athena-core/src/run/send_back.rs` trusts any `criteria_check` entry with status met. A sweep criterion ("every
  mention", "no longer appears") is reported met without a repo-wide search, a rewrapped-prose criterion without a width
  check, and a behavior criterion without a command, so the miss shows only at the final verdict. The stored check was
  not what was missing: the final report, `criteria_check` included, is kept in `Candidate.producer_report`, and
  `pre_verdict_block` in `crates/athena-core/src/introspect.rs` puts the producer's status and evidence for each unmet
  criterion into the introspection event. That was added by commit 81b1374e, which is later than all 43 introspections.
  The earlier edits of the three jobs (role prompts, reader budget, `verify.rs` and design docs) are not redone.
- **Decision:** `producer_brief_with_evidence` in `crates/athena-context/src/briefs.rs` gains a section "How the verifier
  checks each criterion", before the `criteria_check` section. It has one `Criterion N:` line per accepted criterion,
  built by `verifier_check_hint`: a named file or diff line for a content criterion, a command that ran (the exact
  command, run in a fresh snapshot, and what it printed) for a behavior one, and `left to Athena's checks` for a
  criterion that only fmt, clippy or the full test suite can show. A criterion that holds a sweep phrase adds a
  repo-wide search with zero remaining hits; one that holds a width phrase adds a line-width check. Phrases are matched
  as whole words, so "wrapper" is not "wrap". `is_athena_check_criterion` moved from `send_back.rs` into `briefs.rs`
  (body unchanged), so the hint and the send-back use one definition. The producer loop in
  `crates/athena-core/src/run/producer.rs` also stores, for a passing attempt, `self-check passed; redacted report:
  <json>` in the attempt's invocation detail, the shape the failing path already used; it is a copy of the candidate's
  report and keeps each attempt's record readable alone. The hint is guidance. No send-back, refusal or hold rule is
  added.
- **Alternatives:** Refuse a "met" whose evidence holds no command or path: the evidence is free prose, so a lexical
  refusal would be wrong in both directions, and the request prefers information. A line appended to each criterion
  in the criteria_check section: it breaks the exact-copy rule. Text in `producer.md`: the criteria differ per job,
  and the set is budgeted. A repair loop after the verifier: out of scope here. Treating the invocation-detail copy as
  the fix: the check was already stored, so it would repeat the misreading of job 20261114-160745-8e6x.
- **Tradeoff:** The hint informs and does not gate: a producer can still report met without the evidence, and the share
  of failures it prevents is not measured. The phrase lists are lexical and miss a sweep criterion worded another way;
  a wrong match only adds or omits one sentence. Each passing job's final invocation record holds one more copy of the
  redacted report (a few KB, an estimate).
- **Reversal cost:** Low; remove the section, `verifier_check_hint`, `mentions` and the two phrase lists from `briefs.rs`
  (the classifier may stay), the passing-attempt assignment in `producer.rs`, and the new tests.
- **Provenance:** Read: `crates/athena-context/src/briefs.rs` (`producer_brief_with_evidence`, `criteria_check_section`),
  `crates/athena-core/src/run/send_back.rs` (`unmet_criteria`, `left_to_athena`),
  `crates/athena-core/src/run/producer.rs` (the self-check exits), `crates/athena-core/src/run/candidate.rs`
  (`build_candidate`), `crates/athena-core/src/introspect.rs` (`pre_verdict_block`, `event_of_job`) and
  `crates/athena-data/src/records.rs` (`Candidate`, `ProducerReport`). Ran: `cargo test -p athena-context` (the tests
  `producer_brief_says_how_the_verifier_checks_each_criterion` and `verifier_check_hint_matches_whole_phrases_only`)
  and `cargo test -p athena-core a_passing_attempt_stores_the_per_criterion_check_in_its_invocation_detail`. Not
  measured: how many past failures a hint would have prevented, and the size of the stored copy.

## D192 · A pre-push gate runs the spec coverage tests when a push changes BRIEF.md or docs/spec.toml

- **Case:** A hand edit to BRIEF.md with no matching docs/spec.toml entry broke the spec coverage tests
  (`the_real_spec_covers_every_heading_and_addendum_of_the_brief` in `xtask/tests/spec.rs`) and got three jobs
  rejected. The edit was a commit made outside a job, so neither the job checks nor the pre-commit and commit-msg hooks
  of D18 looked at it, and the failure showed only when a later job ran the full test suite.
- **Decision:** Amends D18. `cargo run -p xtask -- spec-gate` decides from git whether a push changes BRIEF.md or
  docs/spec.toml. If not, it skips with one line. If so, it writes both files as they are at the pushed commit to a
  temporary directory and runs the two coverage tests of `xtask/tests/spec.rs` on them (`ATHENA_SPEC_ROOT`), then names
  each BRIEF.md heading or addendum with no docs/spec.toml requirement (`uncovered: ...` lines). `xtask setup` installs
  `pre-push` as a small generated script that runs it with git's arguments and input, and CI on main runs the same
  command with the base and head of the push. `pre-commit` and `commit-msg` stay symlinks to the adopted binary. The
  `pre-push` script is the one hook that is not a link, and it is a convenience gate, not a backstop: it builds and runs
  the working tree's xtask, which a commit can change, and `git push --no-verify` skips it; CI on main is the second
  check and runs the commit's own code too. A foreign `pre-push` is still never overwritten without `--force`; a script
  that carries the marker line is replaced, so a moved workspace is fixed by running setup again.
- **Alternatives:**
  - (a) Link `pre-push` to the `athena` binary with a new arm in `crates/athena-cli`: consistent with D18, but the arm
    would only start cargo, it makes the adopted binary (rebuilt only by setup) spawn a build, and it widens the change
    into the cli crate and the inputs of the adopted binary.
  - (b) `core.hooksPath` to a committed hooks directory: replaces the person's own hooks directory and adds a tracked
    shell file.
  - (c) Copy the coverage rule into xtask: two copies of the rule that drift.
  - (d) Run the whole `xtask/tests/spec.rs` on the working tree: judges unpushed edits and fails on tests that pin the
    real content.
- **Tradeoff:** There is shell in one hook, which D18 avoided. The gate judges the pushed commit's two files with the
  working tree's rules. A working tree whose xtask does not build, a stale Cargo.lock or a moved workspace path makes the
  hook fail and refuses every push, even one that touches neither file; `git push --no-verify` is the way around it.
  The first push after a change builds xtask. CI on main fails its job but cannot block a merge by itself; that is a host
  setting and out of scope.
- **Reversal cost:** Low; remove `install_pre_push`, `hook_script` and `xtask/src/spec_gate.rs`, the CI step, and delete
  `.git/hooks/pre-push`.
- **Provenance:** Read: `xtask/src/main.rs` (`install_hooks`), `xtask/tests/spec.rs` (`coverage_gaps`, `check`),
  `crates/athena-cli/src/hooks.rs`, `docs/decisions.md` D18, `.github/workflows/ci.yml` (the `history` job).
  Ran: `cargo test -p xtask --test spec_gate` (refusal naming a heading and a dated addendum, the pass with a
  mechanism-none entry, the skip, the zero and unknown base cases, the pre-push form) and `cargo test -p xtask --bin
  xtask` (the install tests and one push through a local bare repository). Not measured: how often the gate refuses a
  push, and how long the first push takes.

## D193 · A drain call may start while spend is below the budget; only spend reaching it ends the run

- **Case:** `athena drain --budget` refused a call when what was spent plus the call's whole cap was more than the
  budget (`Budget::room` gave `Short`), so a run stopped as "budget spent" with money left: a cap of 0.80 after 0.60
  spent was refused against a budget of 1.00 although the call usually costs less than its cap. The person running
  drain paid for a budget that the run could not use.
- **Decision:** The rule changes in one place, `Budget::fits` and `Budget::room` in `crates/athena-cli/src/drain.rs`,
  so every guard gets it (the start of a job, the run after a reading, the re-check after a rebase, the rating, the
  source check, the approval, the read that fills a plan, the read-ahead and the plan-ahead cap). A call may start when
  spend plus the caps held by calls in flight plus its cap is within the budget, as before, or when nothing is in
  flight (held is zero to 1e-9) and spend is below the budget. `Room::Short`, and so the stop "budget spent", applies
  only once spend has reached the budget (to the same tolerance). A call that does not fit beside calls in flight waits
  for them (`Room::Wait`) and is never started beside them past the budget. So spend can end above the budget by at
  most what one call that started alone cost over what was left. `--budget` is still the value the user gave, and
  `spent` is still the real cost added by `Budget::add`; no field is added. This changes the budget rule of D98 (3);
  that item, the budget item of D100 (4) on the source check, `docs/design/async-drain.md` and the `athena drain
  --help` text still state the old rule and are out of date.
- **Alternatives:**
  - (a) Test spend below the budget at each call site: eight places that can drift apart, and the symptom and not the
    cause.
  - (b) Start any call while spend is below the budget, even beside calls in flight: several workers could all start
    past the budget at once.
  - (c) A hard ceiling that never lets spend pass the budget: the rule that left money unused.
  - (d) Test that nothing is held with `== 0.0`: `Budget::release` clamps at zero, but float residue such as 4e-17 can
    remain, and a call would then wait for nothing in flight.
- **Tradeoff:** Spend can pass `--budget` by up to one call's overshoot, and the report prints spend beside the budget,
  so it may show more than the budget. A request whose reading spends the last of the budget stays read and is not run
  (the old rule did not start a job unless its read and run caps both fit). How often drain now overshoots is not
  known. The per-job `[budget] job_usd` hold (`budget short`) and the per-role caps are unchanged.
- **Reversal cost:** Low; restore the two comparisons in `Budget::fits` and `Budget::room` and the tests named below.
- **Provenance:** Read: `crates/athena-cli/src/drain.rs` (`Budget`, `Drain::run_job`, `Drain::reserve`, `rate`,
  `approve_all`, `pick_ahead`), `crates/athena-cli/tests/drain.rs`, `docs/decisions.md` D98 and D100. Ran: `cargo test -p
  athena-cli a_call_may_start_below_the_budget`, `cargo test -p athena-cli a_cap_that_would_pass_the_total_beside_held_caps_waits`
  and `cargo test -p athena-cli` (the tests that asserted the old stop were moved to the new one). Not measured: how
  often drain now ends above the budget, and by how much.

## D194 · Restart tolerance extends the records-based resume; Temporal is not adopted now

- **Case:** Sri asked that Athena "not care about restarts" and to consider Temporal. Reading `drain.rs` for every
  step shows most steps already survive a kill (the pid file, the queue and plan, the landing of a merge through
  `land_pr`), and four do not: a job that passed and was killed before its landing was attempted, the debt of a
  re-check owed after a rebase (memory only), a kill between the push and the stored pull request link, and a landed
  change to Athena's own code with no rebuild. `docs/design/restart-tolerance.md` has the table.
- **Decision:** Amends D145 in prose only: its crash recovery (build job 9) is specified by
  `docs/design/restart-tolerance.md`, as an extension of the in-flight table, the records and `land_pr`'s
  re-entrant merge. A settle step at drain start decides each leftover row from records and the host, one new
  record kind (`athena.step/1`) makes the owed re-check durable, and the push and pull request open ask the host
  first. Temporal is not adopted. Nothing is built by this entry.
- **Alternatives:**
  - (a) Adopt Temporal: workflows and activities replay after a restart. It still needs the host check on the merge,
    adds a server, a database and a second history beside the records, and its Rust SDK status is unverified (recall,
    not fetched).
  - (b) Do nothing more: four faults stay.
  - (c) Make the drain loop itself a workflow: the largest rewrite, the same server cost.
- **Tradeoff:** The records-based resume is custom code Athena must keep correct, with no replay engine, timers or
  visibility UI. The figures for the size of the work (300 to 500 lines) and the cost of Temporal are estimates.
  Two rows of the table were not confirmed by a kill test and the host's answer to a second pull request for one
  head was not read.
- **Reversal cost:** Low until built: the design file is dropped. The revisit conditions are in its section 8.
- **Provenance:** Read: `crates/athena-cli/src/drain.rs` (`Drain::attempts`, `run_job`, `land`,
  `recheck_after_rebase`, `drain_with`, `PidGuard`, `RealSteps::land`, `in_flight`),
  `crates/athena-core/src/gh/landing.rs` (`land_pr`, `publish`), `crates/athena-core/src/run/mod.rs` (`resume_seed`),
  `crates/athena-core/src/store.rs`, `crates/athena-core/src/disk.rs`, `docs/design/async-drain.md`,
  `docs/records.md`. Not run: no restart or kill test was made. Not fetched: the Temporal documentation and the SDK
  repository, so the Temporal rows are from recall and are labelled so in the design.

## D195 · The code-survey and defined-terms checks read what an assumption says, not how it starts

- **Case:** The owner saw work refused for wording. `check_code_survey` accepted a survey only when an assumption
  began with the label `Code survey:`, and `check_defined_terms` accepted a definition only when an assumption began
  with `Term <word>:` and gave three words of meaning. A reading that surveyed the code or defined the term in other
  words was refused, and a reader that wrote the right content under another label lost a read. The owner asked, in
  job 20261216-034340-6mrx (a retry of 20261216-010126-w2f3), to stop refusing readings for such arbitrary checks.
- **Decision:** Relaxes D164 and D165 (the label of a definition) and the label of the code survey recorded in
  `CHANGELOG.md`, and nothing else. A code survey is any assumption that names a `crates/` path (`crates/` followed
  by a letter or digit); a new record or data file still needs a survey that names `check_record_file`, `AnyRecord`
  or a round-trip test, now in any such assumption. A term is defined by an assumption that starts `Term <word>:`
  with at least three words of meaning, as before, or by any assumption of at least five words that uses the term as
  a whole word. Both functions, their names and their step lines are kept, so the corpus gate (a refusing case for
  every check) holds. The checks that guard a real invariant are unchanged: the prior-job scope
  (`check_prior_result_and_scope`), governance coverage (`check_governance_coverage`), criteria evidence, the scope
  limit, the records measure and the environment reach. The secret and personal-data scans and the landing and history
  checks are not touched. The relaxed checks accept every reading they accepted before, so the declared share of
  newly refused readings is 0%.
- **Alternatives:**
  - (a) Make both functions return Ok at once: the corpus gate needs each check to refuse somewhere, the helpers
    would be left unused, and the cited misreads (jobs 20261014-174815-7bf8 and 20261017-173508-0wtc) would no longer
    be caught at all.
  - (b) Delete both checks: the step lines are in `checks.rs`, and the same loss as (a).
  - (c) Only widen the case or spacing of the label: the label was already matched after trimming and in any case,
    so nothing would change for the refusals the owner sees.
  - (d) Count any assumption that mentions the term with no length floor: `Term ladder: levels` would pass.
- **Tradeoff:** A definition by mention is weaker than a label. `Term rung: the step of a ladder on the wall` now
  also defines `ladder`, and a long assumption that names a `crates/` path counts as a survey whether or not it is
  one. The checks force a restatement and a named path and cannot verify the sense, as they could not before. A
  reading that never names a `crates/` path, or a request term that no assumption of five words names, is still
  refused: that is a missing content and the one case left that refuses. The reader brief still asks for the two
  labels, which still pass; reader text is unchanged because it has no token headroom.
- **Reversal cost:** Low; restore the label filter in `survey_assumptions` and the labelled-only rule in
  `defined_terms`, and the tests named below.
- **Provenance:** Read: `crates/athena-core/src/reading/surveys.rs` (`check_code_survey`),
  `crates/athena-core/src/reading/terms.rs` (`check_defined_terms`, `defined_terms`, `named_term`),
  `crates/athena-core/src/reading/replay.rs` (`check_reading_text`, `replay_declaration`),
  `crates/athena-core/src/reading/checks.rs` (the step lines), `crates/athena-core/tests/refusal_corpus.rs` and
  `docs/decisions.md` D164 and D165. Relaxed: `check_code_survey` and `check_defined_terms`, because each refused a
  reading for the wording of a label and not for a missing survey or definition. Ran: `cargo test -p athena-core
  --test refusal_corpus` (the new unlabelled cases and `the_real_invariant_checks_still_refuse`) and `cargo test -p
  athena-core relaxed_checks_newly_refuse_nothing`. Not measured: the share of past accepted readings newly refused
  (it is 0% by construction, since the new rules accept a superset; the replay at verification measures it), and how
  many reads the change saves.

## D196 · The rebuild after a merge takes the pushed work-branch heads as an input and moves the branch only after they are pushed

- **Case:** The owner had to merge by hand when a landing push was refused as a non-fast-forward after the local
  branch had been rebuilt onto the host's squash (job 20261216-124855-1ebq, a retry of job 20261216-121001-n2d5,
  which ended in planning with no code). A job C landed on top of job B is pushed as `athena/<C>` and its pull
  request opened before B merges. When B's pull request is squashed, `resync_tip` replays C's landing commit `X` onto
  the host's commit under a new hash `X'`, so the pushed `X` is no ancestor of the local branch. `athena land <C>` then
  refuses the pull request (its head is not the job's landing commit), and the push guard refuses a push of `X'` over
  `X`.
- **Decision:** `Athena::rebuild_after_merge` (`crates/athena-core/src/land.rs`) reads the work-branch heads on origin
  for the job landings it replays, and `resync_tip_keeping` adds, before such a landing `X` whose branch holds exactly
  `X`, one keep commit (the tree of the rebuilt tip so far, parents: that tip and `X`) and replays `X` on it. The
  replayed landing `X'` has `X` as an ancestor, is pushed to `athena/<C>` as a plain fast-forward, and only after every
  push succeeds does the local branch move. A branch that already holds a descendant of the merged commit with the
  tree the replay gives (an earlier attempt pushed it) is adopted and nothing is pushed. A keep is made only when the
  gate's own cutover state is shown (`[history] cutover_job` read at the head, `cutover_state` is `Shown` and its `c0`
  an ancestor of the head); with no origin, a pending cutover or no pushed branch the rebuild is the old one and
  nothing is pushed. The merged job's own branch is never read or pushed. No refusal or probe rule is added, and
  `resync_tip` and `resync_onto_merge` keep their signatures.
- **Alternatives:**
  - (a) Push the merged job's own branch: no production code pushes a landed job's branch again, so no branch that
    diverges is fixed.
  - (b) Replace the remote head with the rebuilt commit: Athena never forces a landing head; replace is for the early
    head only.
  - (c) Push the whole rebuilt tip: it would publish records-only, intervention and hand commits that were never
    pushed.
  - (d) Give the replayed landing a second parent instead of a keep commit: it needs the gate to accept a landing
    merge, and a log of the records path would pick the old commit as the landed one.
  - (e) Move the local branch first and push after: that is the divergence.
- **Tradeoff:** The next pull request's range holds the earlier job's landing, the old landing, the keep commit and the
  replayed landing, so a job appears as two job landings in one range; the checks that read the range (`check_pr_head`,
  the landing-intent and landing records) accept this and a test runs them. The keep needs the shown cutover, so a
  repository before the cutover is rebuilt as before. A rerun after a refused push or a kill between the push and the
  move adopts the earlier push, but the pushed branch stays updated while the local branch is unchanged until then.
  Only stacked jobs whose branch holds exactly the landing commit are kept; a branch with an early candidate or a pushed
  fix gets none.
- **Reversal cost:** Low; make `published_heads` return an empty map and the rebuild is the old single locked step. A
  keep commit already pushed stays in the history of its branch.
- **Provenance:** Root cause: the remote work-branch head was not an input to the post-merge rebuild, and the push was
  treated as the last step, so the local branch moved before any push and diverged from a branch already pushed. Read:
  `crates/athena-core/src/land.rs` (`resync_tip`, `resync_onto_merge`), `crates/athena-core/src/gh/landing.rs`
  (`land_pr`, `publish`, `after_merge`, `landed_commit_for`), `crates/athena-core/src/pr.rs` (`check_push`),
  `crates/athena-core/src/gh/remote.rs`, `crates/athena-core/src/pr_check.rs` (`check_pr_head`),
  `crates/athena-gate/src/invariant.rs` (`classify_pre_merge`) and `crates/athena-gate/src/attribution.rs`
  (`cutover_state`). Ran: `cargo test -p athena-core landing` (the keep tests, with local bare repositories as origin and
  a lock file in the bare repository as the refused push), `cargo test -p athena-core land::` and `cargo test -p
  athena-gate landing_tests`. Not measured: how often a stacked job's branch is pushed before its predecessor merges,
  and the host's own behavior on a pull request whose head gained a merge commit (the tests use local repositories).

## D197 · A command that runs a job hands it to a detached worker in its own session

- **Case:** Seven introspections in six jobs (among them jobs 20261026-100656-h9wq, 20261214-225903-mtq2,
  20261108-164918-yakx and 20261216-010126-w2f3; failure class untracked-long-run-killed-by-container-reclaim) record a
  long job run killed because the process that started it ended: a background command with a time limit, or a
  container that was reclaimed. Root cause: `go`, `ask --yes`, `retry --yes`, `accept-proposal --yes` and
  `approve-work --yes` all end in `go_and_report` (`crates/athena-cli/src/main.rs`), which ran the whole job inside
  the launching command's own process, so the job's lifetime equalled the caller's. The pre-run notice added earlier
  told callers to use `nohup` or `setsid`; the failure kept recurring, so advice did not prevent it.
- **Decision:** `go_and_report` hands a proposed job with a capability reading to a worker and returns at once with
  exit 0. The worker is `athena go <job>` started with no input, its output appended to
  `<state>/workers/<job>.log`, and the marker `ATHENA_JOB_WORKER=<user|flag>` that carries the original
  `AcceptedBy`. It calls `rustix::process::setsid` first, so a hangup or a signal to the caller's session or group
  does not reach it; the command returns only after `getsid(worker) == worker`, and prints `worker pid N · job ID ·
  log PATH` on stdout and the notice (`display::run_notice`) on stderr. On Linux the worker starts from
  `/proc/self/exe`, because a rebuild during a long read leaves `current_exe` ending in ` (deleted)`. The worker writes
  `athena worker: pid P, session S` first and `athena worker: ended, exit code N` last; `StateDir::worker_note`
  reads that end line, and `athena status` and `athena status <job>` show `worker ended, exit code N: error: ...
  (log PATH)` on a proposed job that no process holds, so a worker refused before it dispatched is not a bare
  `proposed`. The command runs the job in its own process, as before, for `--foreground` (new, global), for `--json`
  (one value that holds the final state, which a detached start has not), in worker mode, and under the nested
  marker without `ATHENA_SCRATCH_DIR` (each process would hold its own throwaway copy of the state). The kill switch
  and the job lock are checked in the command before the worker starts, so those refusals still show at once with exit
  1. A worker killed after it dispatched leaves the job dispatched with no lock holder, which `athena status` shows as
  `interrupted`; `athena retry` and the drain's `interrupted_work` resume it, unchanged. The reasoning of the earlier
  entry in `CHANGELOG.md` for the pre-run notice, that a job is not detached by default, is reversed: detaching is the
  default now. The share of past accepted readings newly refused is 0%: no admission, reading or gate rule changes.
- **Alternatives:**
  - (a) A `--detach` flag on each command: opt-in has the weakness of the `nohup` advice, and it is a per-command
    workaround.
  - (b) Detach inside `Athena::go` in `athena-core`: the drain calls it directly and is itself the supervised process,
    so detaching there would break its landing and budget accounting.
  - (c) `libc` `pre_exec` with `setsid`: needs `unsafe`, which the workspace denies.
  - (d) Reuse `wiring::spawn_detached`: it makes a new process group, not a new session, and a group leader cannot
    call `setsid`; it stays as it is for `drain-restart`.
  - (e) The command waits, with a bound, for the worker to dispatch and passes on its exit code: the return would
    depend on pre-dispatch work (a reread calls the reader model), so it would no longer return at once.
  - (f) A custody record, heartbeat or drain supervisor: out of scope; the job lock and the process registry already
    tell a live worker from a dead one.
- **Tradeoff:** A session is not a container: a worker still ends when the container is reclaimed, and is then
  resumed by `athena retry` or the drain, as an interrupted job was. `--json` callers and a nested run without a
  scratch directory keep the old exposure. A worker killed before it dispatched leaves a proposed job with a start line
  and no end line, shown as plain `proposed` (a process check would give false alarms in the short window before the
  worker takes the job lock); nothing was dispatched, so `athena go` is safe. An error inside the worker reaches the
  caller through the log and `athena status`, not the exit code. Logs accumulate in `<state>/workers/`. Unix only.
  `rustix` (already in `Cargo.lock`) is declared in `crates/athena-cli/Cargo.toml` and not in the workspace table,
  because one crate uses it; move it there if a second crate needs it.
- **Reversal cost:** Low; make `detach_wanted` return false and every command runs the job in its own process again.
  The log files stay in the state directory, and `--foreground` stays accepted.
- **Provenance:** Root cause: a job run executed inside the launching command's process, so its lifetime was the
  caller's. Read: `crates/athena-cli/src/main.rs` (`go_and_report`, `show_proposal`, `prompt_loop`),
  `crates/athena-cli/src/wiring.rs` (`spawn_detached`, `installed_binary`), `crates/athena-core/src/status.rs`
  (`worked_on`, `state_name`), `crates/athena-core/src/run/mod.rs` (`go_job`, the refusals before dispatch),
  `crates/athena-core/src/steward.rs` (`interrupted_work`) and `crates/athena-core/src/nested.rs`. Ran: `cargo test -p
  athena-cli --test detach` (each run command starts a session-leader worker and returns; a job survives the kill of
  its launcher's process group; a refused worker shows as ended in status and trace; `--foreground`, worker mode,
  `--json`, closed and unknown jobs, nested without a scratch directory, the kill switch and a stray marker),
  `cargo test -p athena-cli --test run_notice`, `cargo test -p athena-cli --test binary` and `cargo test -p athena-core
  state::`. Not measured: how many of the seven kinds of kill a session survives on a real reclaimed container, and
  how long a start takes on a loaded host.

## D198 · A drain carries a verified job that went stale onto the new tip, once

- **Case:** Seven verified jobs ended `stale` ("governed content changed on the branch since dispatch", each naming
  the first commit that did it): 20261108-142640-egnb, 20261108-110309-qbwe, 20261108-063602-h7je,
  20261107-224504-k8mh, 20261106-081018-0j4b, 20261106-042815-ntc7 and 20261106-030952-0f7a. Their records show what
  the staleness came from, for the first change each names. For four it is a recorded job landing, and the change
  lists of both jobs are in the records. Three of those four share no file with the stale job beyond the changelog
  and the decision log (egnb with 20261108-140528-y8yh, qbwe with 20261027-011638-5h3e, ntc7 with
  20261106-042847-ab51): they went stale because a sibling landed other governed files, not because the files
  overlapped. One shares `crates/athena-core/src/checks.rs` (0j4b with 20261106-104038-cnaa). The first change of
  the other three (h7je, k8mh, 0f7a) is a commit with no job trailer, and no file list of it is recorded, so
  whether those overlapped is not known. Only the first change of each outcome was compared; the landings after it
  up to the stale outcome were not listed. So the evidence supports "stale from disjoint sibling landings" for at
  least three of the seven, "stale from overlap" for one, and neither for three. Root cause: `land::plan` is stale
  whenever the governed fingerprint of the branch differs from the job's base, whichever files changed (D10), and
  nothing then used the work that was verified. `athena retry` already merges a stale job's kept candidate onto
  the tip (`Athena::stale_seed`): a clean merge is checked and verified again as a new job with no planner or
  producer run, and a conflict starts a producer seeded from git's conflicted merge. But the drain retried only
  rejected, failed and timed out jobs (`run_job` in `crates/athena-cli/src/drain.rs`), so the second attempt of a
  stale item ran `go` on a closed job and the item ended failed. The scope guard counts a stale job as a failed
  attempt (`verdict_of`), so two such outcomes also held the line.
- **Decision:** Amends D10: its alternative (d), automatic re-verification on the new base, was "left out until
  stale landings recur", and they did. When a run ends `stale` and the attempt is not the item's last,
  `Steps::stale_changes` (real steps: `Athena::stale_changes`) answers whether a retry can merge the job's kept
  candidate: the job is closed stale, its candidate has a commit and no violation, the objects exist, and the base
  is an ancestor of the tip or has an equal-tree commit on it (the lookup `land::plan` makes). If so the drain
  reads the job again as a retry, once, which merges the candidate onto the tip, checks and verifies the merged
  tree, and lands it by the unchanged rule `fingerprint(tree) == verified`. If not, the item ends as before. The
  governed paths that changed on the branch are `land::governed_changes_since`: the paths of `diff-tree` whose
  class under the base's rules is `Governed` (`athena_git::attrs::classify`), the class the fingerprint covers,
  which is every path but `records/` and the owner's paths. The drain compares them with the job's changed paths by
  its existing rule (`stale_paths`: equal paths or a directory and a path inside it, the shared changelog, decision
  log and README ignored) and says in the run's notes which case it is: disjoint (a clean merge is expected, no
  producer run), overlapping (the paths are named; git's merge decides whether a producer runs) or unknown scope
  (the job changed only shared files). The retry is the same in every case, because safety comes from the checks and
  the verifier running on the merged tree and not from disjointness. So "nothing lands" holds for the stale attempt
  itself and for what the retry produces until it is verified; an overlapping job is not left stale by this rule.
  The retry uses the item's second attempt, and the stale attempt is not counted toward the line's hold for it. A
  second stale outcome ends the item as failed. A serial drain (`max_concurrency` 1) behaves as before unless a run
  returns stale, which also happens after a hand commit of governed content during a run, a branch switch, a moved
  classification or a records replay conflict; those items are now carried too.
- **Alternatives:**
  - (a) Serialize jobs by overlapping deliverables before they start: the evidence jobs were already grouped, and
    went stale from landings of other files, so it would have prevented none of them.
  - (b) Re-apply and re-verify inside the landing step: it holds the repository lock, so checks and a model call
    would block every other landing, and it would copy `resume_candidate`.
  - (c) Let the overlap verdict skip the merge without a producer: the choice between a merge with no producer and
    a seeded producer is made by git inside `go`, and the drain reaches `go` only through `retry` and `go`; a flag
    would need a new field on `Athena` or a change of `athena retry` for every user.
  - (d) Refuse to carry a job whose paths overlap: it gives up verified work for no safety gain, since the merged
    tree is verified anyway.
  - (e) Change how the scope guard counts a stale attempt: it would reach other signals and pauses; a one-attempt
    skip in the drain is narrower.
- **Tradeoff:** A carry spends a reading plus checks and a verifier run, and a producer run when git's merge
  conflicts, which the user did not ask for one by one; the drain already retries rejected and failed jobs under
  the same budget and job limit, and the carry is capped at one per item. All seven evidence jobs and the sibling
  jobs found for four of them changed `CHANGELOG.md`, so a retry may meet a text conflict there and start a
  producer instead of the no-producer merge; how often is not measured. How many of the seven the rule would have
  landed is not measured: that needs the branch history of each job's window, and the records show only what is
  above. The core and the drain are tested apart: `stale_carry_tests` in `crates/athena-core/src/run/mod.rs` runs
  the real core over a git repository with scripted agents, using the recorded file shapes of two of the
  evidence jobs (qbwe with its sibling, and 0j4b with its sibling; contents, requests and agents are made up), and
  `stale_carry_tests` in `crates/athena-cli/src/drain.rs` runs the drain over scripted steps with the real overlap
  rule, attempts and hold. No test joins the real drain to a real stale job. `docs/design/native-pr-landing.md`
  section 5.7 still describes re-verification as the user's request, which stays true for `athena land`; it is
  left for a follow-up.
- **Reversal cost:** Low; make `Steps::stale_changes` answer `None` (the default) in the real steps and a stale
  item ends failed after its second attempt, as before. No record or data format changed.
- **Provenance:** Root cause: the drain's retry set left out stale (`run_job`, `RunStep::Failed`), although the
  carry existed by hand. Read: `crates/athena-core/src/land.rs` (`plan`, `equivalent_base`),
  `crates/athena-core/src/run/mod.rs` (`stale_seed`, `resume_candidate`, the dispatch seeds),
  `crates/athena-core/src/reading/retry.rs` (a stale job is retryable, the original request is carried),
  `crates/athena-core/src/scope_guard.rs` (`verdict_of`), `crates/athena-git/src/attrs.rs` (`classify`,
  `fingerprint`) and `crates/athena-cli/src/drain.rs` (`attempts`, `stale_paths`). Evidence read: the `outcome.json`
  and `candidate.json` of the seven jobs and of the four sibling jobs named above, the landing records that name
  those siblings, and `history.json` for the three hand commits. Ran: `cargo test -p athena-core land::tests::governed_changes_since`,
  `cargo test -p athena-core stale_carry_tests`, `cargo test -p athena-cli stale_carry_tests`, then the crates' full
  tests. Not measured: how many of the seven would have landed, the landings between each job's base and its stale
  outcome after the first change, and how often the carry meets a conflict in the changelog.

## D199 · A pre-push hook of another tool is left unchanged and does not fail setup

- **Case:** `./setup.sh` ran `install_pre_push` (`xtask/src/main.rs`), which bailed when `.git/hooks/pre-push`
  existed and was not Athena's. In this repository that hook is a link to a push-guard binary. The drain's rebuild
  after a landing that changes Athena's code (`Steps::rebuild` in `crates/athena-cli/src/drain.rs`) runs
  `./setup.sh` and treats a non-zero exit as a failed build, so every such drain stopped with "rebuild failed".
- **Decision:** A foreign pre-push hook is no error. It stays byte for byte unchanged (a link stays a link to the
  same target), setup prints a warning that names it, and the spec-gate script is written beside it as
  `pre-push-spec-gate`, executable, so the foreign hook can call it. Setup exits 0. `--force` still replaces the
  hook. The pre-commit and commit-msg hooks still refuse a foreign file. The drain is not changed: its rebuild
  succeeds because setup exits 0.
- **Alternatives:**
  - (a) Chain to the foreign hook from a new Athena hook: this rewrites a hook that must stay.
  - (b) Warn and skip with no script: the gate would have no way to run.
  - (c) Make the drain ignore a failed rebuild: it hides real build failures.
- **Tradeoff:** If the foreign hook never calls `pre-push-spec-gate`, the spec gate does not run on push; the
  warning says so.
- **Reversal cost:** Low; restore the bail in `install_pre_push`.
- **Provenance:** Root cause: the bail in `install_pre_push` made setup exit non-zero. Read: `install_hooks`,
  `install_pre_push` and their tests in `xtask/src/main.rs`. Ran: `cargo test -p xtask`.

## D200 · `athena drain` runs in a detached worker in its own session

- **Case:** Eight introspections in seven jobs (among them jobs 20261026-100656-h9wq, 20261214-225903-mtq2,
  20261108-164918-yakx, 20261215-194647-t3ht and 20261216-175442-e2w8; failure class
  untracked-long-run-killed-by-container-reclaim) record a long run ended because the process that started it ended:
  a background command with a time limit, or a container that was reclaimed. D197 detached every command that runs
  a job and left the drain, Athena's longest run, in the launching process. Root cause: `commands::drain` ran the
  whole drain loop in the process that was launched, so the drain's lifetime was that process's; the introspections
  proposed a custody record, a heartbeat and a supervisor, but the pid file, `drain_state` and `interrupted_work`
  already tell a live drain from a dead one and resume its work, so what was missing was a drain that does not die
  with its caller.
- **Decision:** `commands::drain` decides with the `detach_wanted` rule of D197. When it detaches, `start_drain_worker`
  refuses a stale build or a live drain (`drain::refuse_start`, the texts of `drain::guarded` through two shared
  helpers), then starts `athena drain` through `wiring::spawn_worker` (moved from `commands.rs`; the worker calls
  `setsid` first and the command returns only once `getsid(worker) == worker`): no input, output appended to
  `drain.log` in the state directory, marker `ATHENA_DRAIN_WORKER=1`, read by `main` only for `drain` and only when it
  equals `1`, so a stray copy or the job marker changes no other command. It then waits for the pid file to name the
  worker (`drain::wait_for_start`, taken out of `restart`), prints `worker pid N · drain · log PATH` on stdout and
  `display::drain_notice` on stderr, and exits 0. `--foreground` (now documented for the drain), `--json`, a worker
  itself and a nested run without `ATHENA_SCRATCH_DIR` run the drain in the calling process, with a notice that a
  time limit or a reclaimed container ends it. A drain that rebuilds itself carries on with `drain_reexec_args`, which
  adds `--foreground` to `drain::reexec_args`, so the new image, which has the same pid and owns the pid file, stays in
  process; `announce_worker` makes no session when the process already leads one. `drain-restart` starts its drain
  through the same `wiring::spawn_worker`, so the restarted drain also leads its own session, and `spawn_detached` is
  removed. Exits of the detaching command: (a) the worker owns the pid file: exit 0 with the worker line; (b) a stale
  build or a live drain: error, exit 1, nothing spawned, no file written; (c) the worker cannot start (exec failure,
  ended before its session, no session in 10 s): error, exit 1, the child killed and reaped, the log named; (d) the
  worker ended before the pid file showed it, with end line 0 or 2 read from the log since the start offset (an empty
  queue): exit 0 with the log tail; (e) it ended with 1 or with no end line: error with the log tail, exit 1; (f) alive
  but no pid file within 60 s: error naming the log, the worker is not killed. A worker killed afterwards (container
  reclaim) leaves a dead pid file; the next `athena drain` replaces it and `interrupted_work` resumes the dispatched
  jobs. The parent's exit code is 0 for a started drain; the drain's own code is the end line in `drain.log`. The
  share of past accepted readings newly refused is 0%: no admission, reading or gate rule changes, and no refusal
  rule is added (a drain cannot see its caller's time limit).
- **Alternatives:**
  - (a) A `--detach` flag on the drain: opt-in has the weakness of the `nohup` advice that D197 found did not
    prevent the failure.
  - (b) A custody record, heartbeat or supervisor service, as the introspections proposed: out of scope; the pid file
    with its start marker and `interrupted_work` already detect and resume.
  - (c) A refusal of a drain started under a time limit: the drain cannot see the limit.
  - (d) Reuse `ATHENA_JOB_WORKER` for the drain: it is documented as read only for `go` and carries who accepted the
    job; the drain has its own variable.
  - (e) `drain-restart` keeps `spawn_detached` and appends `--foreground`: the restarted drain would stay in the
    caller's session, the gap D197 named, and the same failure would stay open for restarted drains.
  - (f) Take the pid file in the parent and hand it to the worker: the file names the drain's own pid and start
    marker, so handing it over would break stale and recycled detection.
- **Tradeoff:** A session is not a container: a reclaimed container still ends the worker, and the next drain
  recovers as it did for a killed in-process drain. `--json` callers and nested runs without a scratch directory keep
  the old exposure. The start waits up to 60 s for the pid file, which looks like a hang when the host is very slow.
  The parent exits 0 once the drain started, so a caller that read the drain's own exit code (0 target met, 2 other
  stop) must read the end line in `drain.log` or run with `--foreground`. A restarted drain no longer has the reaping
  thread of `spawn_detached`, so one that exits at once stays a zombie until the restart command ends, which the start
  marker ignores. Unix only.
- **Reversal cost:** Low; make `detach_wanted` return false for the drain and it runs in its own process again. The
  `drain.log` files stay in the state directory, and `--foreground` stays accepted.
- **Provenance:** Root cause: the drain loop ran inside the launching command's process, so its lifetime was the
  caller's. Read: `crates/athena-cli/src/commands.rs` (`drain`, `detach_wanted`, the former `spawn_worker`),
  `crates/athena-cli/src/main.rs` (the worker marker block, `announce_worker`, `start_worker`, `go_and_report`),
  `crates/athena-cli/src/drain.rs` (`guarded`, `PidGuard::acquire`, `restart`, `RealLifecycle::spawn`,
  `reexec_args`), `crates/athena-cli/src/wiring.rs` (`spawn_detached`) and `crates/athena-core/src/steward.rs`
  (`interrupted_work`). Ran: `cargo test -p athena-cli --test detach` (the drain starts a session-leader worker and
  returns; it stays alive with its pid file after its launcher's process group is killed, and ends on the stop file;
  `--foreground`, `--json` and the worker marker run in process; a second drain is refused), `cargo test -p athena-cli`
  and `cargo test -p xtask --test policy`. The new detach tests fail with the detach switched off in `commands::drain`.
  Not measured: how many of the eight kinds of kill a session survives on a real reclaimed container, and how long a
  start takes on a loaded host.

## D201 · The ontology defines the delivery verbs, so the reader's glossary gives their meaning next to the request

- **Case:** Failure class ambiguous-term-misread-as-narrow-deliverable: three jobs (20261014-082328-g6vy,
  20261014-174815-7bf8 and 20261017-173508-0wtc, recorded by introspections 20261014-082423-9m1q,
  20261014-174922-2n9v and 20261017-174855-d7s1) turned request wording into a reading without a check against
  what the user will observe. Only g6vy holds a delivery verb: its accepted reading of "publish" said only that a
  page file exists, and left out the reachable page and the workflow file that delivers it (D161). The other two
  hold none (D161's replay shows the class is two for the structural words; D164 and D165 cover the ladder and
  Hermes). Root cause: when those jobs ran, the reader's brief held no definition of the project's terms or of a
  delivery verb, so the wording became the narrowest deliverable. Two lines have been added since: the Delivery
  line of the reading rules, and the glossary, which prints each ontology term a request names. The glossary's own
  comment named the gap that remained: the meaning of publish, deploy, share and release had no entry next to the
  request, with its sources and its limit for plain senses, as Hermes has. All three sightings are from October,
  before both additions, so this entry does not claim the class recurred after them.
- **Decision:** `docs/ontology.toml` gains the term `publish` (aliases deploy, share, release). Its definition
  says that when a request makes something available to the people who will use it, the goal is a state they can
  observe, such as a page that loads at its URL, and not a file; that a behavior criterion names that state; that a
  workflow file under `.github/workflows` that does the delivery is a governance file the reading lists and names
  in a criterion; and that a request which shares code between crates or releases a lock uses the plain sense,
  which the reading says in an assumption. It is listed in `UNGATED_TERMS`, not `AMBIGUOUS_NAMES`, so no
  `Term publish:` line is required and no refusal is added. `glossary_section` is unchanged in logic: only its
  comment changes. Tests in `crates/athena-core/src/reading/terms.rs` build the reader brief from the real
  repository root for the g6vy request and for each verb of `DELIVERY_VERBS`, so a verb added to the outcome check
  fails until the ontology names it, and a control removes the term from the file. Amends D165 in prose only: D165
  calls wiring the ontology into the reader prompt out of scope; the glossary has since done it, and this entry adds
  the delivery verbs to it. The share of past accepted readings newly refused is 0%: no admission, reading or gate
  rule changes.
- **Alternatives:**
  - (a) Add publish to `AMBIGUOUS_NAMES`: every reading whose request uses the word would be refused without a
    `Term publish:` line, a new refusal.
  - (b) A new reading check for delivery verbs: `check_outcome_state` and `check_governance_coverage` already
    refuse after the read; what was missing is information for the reader.
  - (c) Reword the Delivery line only: the line is pinned to its checks by a test and is already long; the
    glossary is where a definition with its sources appears.
  - (d) Rebuild the Pages explainer of g6vy: a separate request.
- **Tradeoff:** The term overlaps the Delivery line. Whether a reader follows either is not measured. The aliases
  share and release are common words, so a request that uses them in a plain sense also shows the definition; its
  first and last sentences limit it to delivery. The matcher accepts only an `s` or `'s` suffix, so published,
  publishing and deployed do not bring the definition; the Delivery line and `check_outcome_state` still apply.
- **Reversal cost:** Low; delete the term, its `UNGATED_TERMS` entry, the new tests and the D165 link.
- **Provenance:** Root cause: the reader's brief had no definition of a delivery verb when g6vy was read. Read:
  `crates/athena-core/src/reading/terms.rs` (`repository_glossary`, `AMBIGUOUS_NAMES`, `UNGATED_TERMS`),
  `crates/athena-core/src/reading/outcome.rs` (`DELIVERY_VERBS`), `crates/athena-context/src/briefs/reader.rs`
  (`glossary_section`, `READING_RULES`), `docs/ontology.toml`, D161 and D165. Ran: `cargo test -p athena-core terms`
  (the brief for the g6vy request holds the glossary and the definition; the brief built from the file without the
  term has no glossary), `cargo test -p athena-cli --test ontology` and `cargo test -p athena-core
  ambiguous_and_ungated_terms_cover_the_ontology`. Not measured: whether readers of delivery requests change.

## D202 · A misread verdict reads the request again once, as a linked retry job, and the drain follows it

- **Case:** Proposal 20261108-220029-48yj (key planning-critic-misread-verdict-stops-job-instead-of-rereading):
  six jobs ended in planning because the plan critic judged that the reading misread the request (among them
  20261027-054248-rjf1, 20261103-135304-bwqp, 20261107-031917-r96w, 20261107-110049-k8c2, 20261027-044511-q59y and
  20261027-202603-9dpf, and the introspections 20261108-202036-khkh, 20261108-140502-2pkq and 20261103-135735-32k5).
  Root cause: `end_round` in `crates/athena-core/src/run/planning.rs` treated the misread verdict like a reject and
  failed the job at once, though a misread is a fault of the reading, which the reader can act on, and not of the
  plan. The one agent that could repair it was never asked, so the planning spend was lost and the request was
  left for a person or the drain's own retry.
- **Decision:** `end_round` no longer stops the job on a misread: it files the plan and the critique and returns
  `RoundEnd::Misread` with the stop text, and `plan_round` returns `Planned::Misread`. `dispatch` closes the job as
  failed with that text, as before, and adds "The reading was already re-read once: job X read this request again
  after a misread verdict." when the job is itself the reread. After the job's closing commit and its hooks,
  `go_with_stages` calls `read_again_after_misread` (`crates/athena-core/src/run/pin.rs`). For a job that
  `stopped_as_misread` (outcome failed, a planning-stop reason, a stored `request_reading_mismatch`; all stored
  fields, no reason text beyond its prefix) and has no `earlier_misread` in its retry chain, it calls the existing
  `Athena::retry`, so the request is read again by the ordinary path (`ask`, `first_reading`, `read_for`, the
  usual refusal checks). The critic's explanation reaches the reader through the retry brief's earlier-attempt
  section, which quotes the failed job's reason: no prompt file, reader input or budget changes. A flag caller
  whose new reading has the same scope goes on to plan and run the new job; any other case, and a reading refused
  twice, returns `GoResult::Reread` for the person to accept, the rule `dispatch` already applies to a reread after
  a configuration change. The one-reread limit is read from the retry chain, with no new record field. In the
  drain, `Run.job` names the job the run ended on, so the drain lands and retries that job, adds its spend, and
  finds it from the records when the run ends in an error. Exits: ordinary stops (reject, last-round revise, agent
  failures) read no second time; a `retry` that fails leaves the stopped job's result unchanged; a second misread
  stops the job with the "already re-read once" text. No refusal rule is added: 0% of past accepted readings are
  newly refused.
- **Alternatives:**
  - (a) Dispatch the same job a second time: refused by the append-only rule on `job.json` and
    `brief-producer.md` (`Rule::AppendOnly`), which every Athena commit passes.
  - (b) A new per-dispatch record kind: a new schema and a change to every reader of the accepted reading; larger
    than the fault.
  - (c) A new field on the reader's input for the critic's text: the reader prompt has no token headroom, and the
    retry brief already carries the text.
  - (d) Count rereads in a new record field: the retry chain already says it.
  - (e) Read again for every planning stop: only the misread verdict says the reading is at fault.
- **Tradeoff:** The reread is a second job ("try again on" the first), not the same job: the first job stays
  closed as failed with its unchanged text, and its introspection still runs. A handed-back reread is a proposed
  job on the `cli` channel with one reading, so the drain's work list runs it on its next pass, as it runs any
  retry reading; holding a changed-scope retry for a person would change the work list for every retry and is not
  done. The line's two-attempt hold counts the misread job and its reread, the same number of jobs as a misread
  job and the drain's own retry before. A reread costs one reader call, one introspection call and a second
  planning pass (about $0.13 for the introspection in the recorded misread cases, an estimate).
- **Reversal cost:** Low; make `end_round` stop the job again and remove `read_again_after_misread`, `Run.job` and
  the three helpers in `crates/athena-core/src/reading/retry.rs`.
- **Provenance:** Proposal 20261108-220029-48yj. Root cause: a misread verdict ended the whole job though the
  reader could act on it; the stop is decided in `end_round`. Read: `crates/athena-core/src/run/planning.rs`
  (`end_round`, `plan_round`), `crates/athena-core/src/run/mod.rs` (`dispatch`, `go_with_stages`),
  `crates/athena-core/src/run/pin.rs`, `crates/athena-core/src/reading.rs` (`retry`),
  `crates/athena-core/src/reading/retry.rs` (`carry`, `earlier_jobs`, `retries_by_job`),
  `crates/athena-gate/src/content.rs` (`Rule::AppendOnly`) and `crates/athena-cli/src/drain.rs` (`run_job`,
  `Steps::run`). Ran: `cargo test -p athena-core a_misread_verdict_reads_the_request_again_and_carries_on` (the
  reader runs a second time with the critic's explanation in its brief and the new job reaches the producer),
  `cargo test -p athena-core a_second_misread_stops_the_job_after_one_reread`, `cargo test -p athena-core
  an_ordinary_reject_or_a_last_round_revise_reads_the_request_no_second_time`, `cargo test -p athena-cli --test
  job_plan` and `cargo test -p athena-cli --test drain misread`. Not measured: how often a reread reading is
  accepted by the critic.

## D203 · Hades is designed with five cuts, and goes ahead of Athena's self-filed work

- **Case:** Sri's request of 15 December to add Hades, the role for failure and retirement, keeping the bitter lesson
  (Sutton, 2019) in mind. On 17 December Sri approved five cuts after three independent reviews: every failure adds a
  refusing rule and nothing removes one; reading rules refuse over labels and keywords; the planner and critic loop
  takes 44% of spend; a misread verdict ends whole jobs; the queue puts Athena's own work ahead of Sri's. The figures
  are relayed from those reviews and were not re-measured by this job.
- **Decision:** `docs/design/hades.md` is the design: Hades's first duty is to propose cuts, with a stated check on
  the outcome for each. The Hades request goes ahead of Athena's self-filed items. That ordering is prose-only for
  now: the drain's sort (`crates/athena-cli/src/drain.rs`) has no term for who filed an item. Each cut is built as a
  later job; no code, refusal rule or queue change is made here.
- **Alternatives:**
  - (a) Build the role and all five cuts in one job: too large to review.
  - (b) Leave retirement to Hestia: the spec (OLY-2-13) gives it its own owner.
  - (c) Add rules against over-ruling: the pattern the first cut names.
- **Tradeoff:** Nothing improves until the follow-up jobs land; the design costs one document and keeps the cuts
  reviewable one at a time.
- **Reversal cost:** Low; delete the design note and this entry.
- **Provenance:** Sri's requests of 15 and 17 December and Sutton, "The Bitter Lesson" (13 March 2019), as relayed in
  job 20261217-162035-bhbx. Read: `docs/design/hestia.md`, `docs/design/job-planning.md`, the OLY-2-13 row of
  `docs/spec.toml`, `crates/athena-core/src/manage.rs` and the plan-ordering comment in
  `crates/athena-cli/src/drain.rs`. Ran: `cargo test` and `cargo clippy` on the tree. Not measured: every figure in
  the design.

## D204 · Hades and the five cuts work evidence first

- **Case:** Sri's relayed guidance for Hades (job 20261215-091445-50y0) and the five-cuts request (job
  20261217-162035-bhbx): "everything needs to track against movement in the system. If something is failing you have
  to understand why things are failing. Really dig through it without any opinion until you have an opinion and then
  just store it and see if more evidence comes your way." Sri added: "Evidence based."
- **Decision:** `docs/design/hades.md` gains a method section: each cut names the movement it should change and its
  records source; a failure is diagnosed from the records before a cut; no verdict is held early, and a verdict is
  stored with its evidence; a stored verdict is revisited on new evidence, with the outcome recorded against the
  movement. D203 stands as it is. D129 stands for Hestia's sweep; only the cleanup duty moves to Hades, so no amended
  link is needed. The method is prose-only; no code enforces it.
- **Alternatives:**
  - (a) Build a mechanism that checks each cut for a named movement: left to a later job.
  - (b) Leave the guidance out of the design: it would bind nothing.
- **Tradeoff:** Nothing forces the method until a mechanism exists; it costs a section of prose.
- **Reversal cost:** Low; remove the section and this entry.
- **Provenance:** Sri's relayed words above, and jobs 20261215-091445-50y0 (rejected; its findings are addressed or
  shown not to apply here) and 20261217-162035-bhbx (landed D203 and the design). Read: `docs/design/hades.md`,
  `docs/design/hestia.md`, `crates/athena-cli/src/main.rs` and `crates/athena-cli/src/drain.rs`. Not measured: every
  relayed figure.

## D205 · The reading stage of `ask` and `retry` is recorded first and runs in the detached worker

- **Case:** Nine introspections in eight jobs (failure class untracked-long-run-killed-by-container-reclaim; the first
  is introspection 20261026-104733-r58t of job 20261026-100656-h9wq) record a long run ended because the process that
  started it ended. D197 detached the run and D200 the drain. Root cause: for `ask --yes` and `retry --yes` the stage
  before the detach point still ran in the caller's process. `Athena::ask` mints the job id and commits only when the
  reader returns, and only `go_and_report` then handed the proposed job to a worker, so a launcher with a time limit,
  or a container that was reclaimed, ended the reading with nothing on record to resume. The launcher was never told
  its process is not tracked.
- **Decision:** Record first, then detach the worker that exists. `commands::ask` and `commands::retry` ask the same
  `detach_wanted` rule (unchanged) through the new `detach_queued` in `main.rs` BEFORE any reading. When it says detach,
  the new `Athena::queue_to_run` and `Athena::queue_retry` (`reading.rs`) record the request as a queued job on the
  `cli` channel, with no model call, after the model-free refusals `ask` makes before its reader (kill switch, empty
  or banned request, a retry's own guards, the admission budget); `retry` is split into `retry_request` (its guards,
  moved unchanged) and `ask`. `spawn_job_worker` (split out of `start_worker`) starts `athena go <job>` with the
  existing flag marker, and the command returns at once with `worker pid N · job J · log L` and a notice
  (`queued_run_notice`) that says the request is recorded before anything is read and how to resume. In the worker,
  `go_and_report` reads the queued job, prints the reading, and when it has a capability calls itself once, so the
  reading and the run are one tracked worker; the continuation needs a flag worker whose job was queued when it began,
  so the misread re-read and `athena go <proposed>` still stop after the reading, and a user worker only reads. `athena
  status` and `athena trace` show the ended-worker note for a queued job as well as a proposed one. The in-process
  cases (`--foreground`, `--json`, a worker, a nested run without a scratch directory) are unchanged and print
  `reading_foreground_notice` first, and `foreground_notice` now says the work ends with its launcher and is resumed by
  `athena retry <job>` or `athena drain`. No refusal rule, no new record type and no supervisor. Extends D197 and D200.
  Exits of the changed stage: (L1) the launcher refuses (kill switch, empty or banned request, a paused line, an
  interrupted job already retried, a target that cannot be retried, an admission shortfall): error, exit 1, nothing
  committed, no worker; (L2) the request is committed and the worker cannot start: error naming the job and `athena go
  <job>` or `athena drain`, exit 1, the job stays queued, read by `athena status` and by the drain; (L3) the kill switch
  is set between the commit and the spawn: as L2; (L4) started: exit 0, `worker pid N · job J · log L` on stdout, the
  notice on stderr; (W1) the worker is killed before the reading commit: the job stays queued, with a start line and no
  end line in its log, read by `athena status`, the drain's queue and `athena go <job>`; (W2) the reading is refused or
  errors before a commit: `error:` and end line 1, the job stays queued, read by `athena status` through the widened
  note; (W3) the reader fails: the job is proposed with no reading, end line 2, read by `athena status` and by the
  drain, which reads it again; (W4) a reading with no capability: declined, end line 2, read by `athena correct`; (W5) a
  reading with a capability: the worker goes on into the run, with the exits of today's `go` worker (refused before
  dispatch with end line 1; finished with 0 or 2; killed after dispatch leaves an interrupted job that `athena retry` or
  the drain resumes); (W6) another process holds the job lock (a drain reading the same queued job): error, end line 1,
  and the other process finishes the work. Commit shapes: an `ask --yes` or `retry --yes` job now has two commits
  before its run, `Queue a request: <title>` and `Read a request: <title>`, where it had one `Read a request` commit
  with the request. The two-commit shape is the one every `ask --later` job already has, including those the drain
  lands; the single commit is still made by `ask` without `--yes`, `--foreground`, `--json`, `accept-proposal`,
  `approve-work`, `correct` and the drain's retries. Landing and gate code reads the `Athena-Job` trailer and paths,
  not subjects. The share of past accepted readings newly refused is 0%: `queue_to_run` makes the refusals `ask` makes
  before its reader and no rule is added.
- **Alternatives:**
  - (a) A new marker that re-runs `ask --yes` in a detached worker: the reading is then in a worker but has no job
    record until the reader returns, so a killed worker leaves nothing to resume and the caller gets no job id. That is
    the failure class again. Withdrawn.
  - (b) Mint the job id first and read in the worker through a second reading entry point: it still writes no record
    until the reader ends, and `queue` already mints and commits the id with no model call.
  - (c) Detach inside `Athena::ask` or `go`: the drain calls them directly and is itself the supervised process (D200).
  - (d) A refusal of foreground runs: Athena cannot see the caller's time limit; the missing information is that the
    work ends with its launcher and how to resume, which the notices now give.
  - (e) Wait a grace period for the worker's end line, as the drain start does: a successful reading gives no early
    signal, so every success would pay the full wait.
  - (f) Queue `accept-proposal` and `approve-work` the same way now: it needs two more core functions and tests; a
    follow-up can reuse `queue_to_run` unchanged. Until then those two commands read in the caller (one reader call)
    and detach only the run, as before.
- **Tradeoff:** A refusal that only the reader or the worker makes (the reader's refusal, a reader failure, a budget
  that changed) now shows after the launcher returned 0, in the worker's log and in the `athena status` note. A session
  is not a container: a reclaimed container still ends the worker, and `athena go`, `athena retry` or `athena drain`
  resume the recorded job. A drain may read the queued job at the same moment as its worker; the job lock lets one of
  them win and the other reports it. `--json` and nested callers without a scratch directory keep the old exposure,
  now with a notice.
- **Reversal cost:** Low; make `detach_queued` return `None` and `ask` and `retry` read in the caller again. The split
  `retry_request` and the status note stay harmless, and queued jobs already recorded are read as any queued job is.
- **Provenance:** Root cause: the stage before the detach point (the reading) ran in the caller and left no job
  record. Read: `crates/athena-cli/src/main.rs` (`start_worker`, `go_and_report`, `proposed_run`),
  `crates/athena-cli/src/commands.rs` (`ask`, `retry`, `detach_wanted`), `crates/athena-core/src/reading.rs` (`ask`,
  `queue`, `retry`, `first_reading`), `crates/athena-core/src/run/mod.rs` (`go_job`), `crates/athena-core/src/steward.rs`
  (`queued_work`, `interrupted_work`) and `crates/athena-core/src/status.rs` (`worker_note`). Ran:
  `cargo test -p athena-cli --test detach`, `cargo test -p athena-cli --test retry a_queued_retry`, `cargo test -p
  athena-core queue_to_run` and `cargo test -p athena-cli --bin athena the_notices`. The new detach tests fail on the
  old code, where the reading ran in the caller. Not measured: how a worker reading behaves on a real reclaimed
  container, and the time a reading takes in a worker on a loaded host.

## D206 · Hades is its own role with one cut per job, and Hestia no longer folds in its cleanup

- **Status:** accepted for the design only: the role and its checks are not built. The design is
  [`docs/design/hades.md`](design/hades.md).
- **Case:** D129 folded Hades's cleanup into Hestia's sweep until evidence called for a separate role, with a trigger
  for splitting it out. D203 then designed Hades with five cuts and left Hestia's design untouched, so the two
  designs disagreed about who retires what: `docs/design/hestia.md` still had Hestia deleting branches, worktrees and
  caches, and a split trigger. Sri's request of 15 December asks for a role that cuts, and Sri approved five cuts on
  17 December.
- **Decision:** Hades is a separate role that makes one cut per job, of one of three kinds: a check or sensor that
  is unowned, never fires (counted against the full gate list) or is redundant, with overruled gates kept apart;
  context that changes no outcome; and stuck work. Each cut carries its evidence and a short note on the owning
  role's record. Hades never adds a check or context. Governance checks are cut only with Sri's approval. Closing a
  request is a proposal to Sri, not a Hades action. Rollback and restart recovery are out of scope. Hestia reports
  leftover branches, worktrees and caches and deletes nothing: `hestia.md` loses its fold-in, its split trigger and
  its deletion allow-list job. Deletion of a job's build folder stays with `crates/athena-core/src/disk.rs`, and any
  other deletion is an ordinary request that Sri approves. The rules are prose-only until the build plan of
  `hades.md` section 11 lands. D204 (evidence first) and D203's queue order stand.
- **Alternatives:**
  - (a) Keep Hades folded into Hestia with the split trigger: rejected, a report that never gates would hide
    retirement.
  - (b) Hades gates work: rejected, that is the scope guard's role (D127).
  - (c) Leave `hestia.md` as it was: rejected, two designs would disagree about who deletes.
- **Tradeoff:** A second role adds a prompt and a budget once built, and nothing improves until the build plan jobs
  land. The design costs two documents and keeps retirement reviewable one cut at a time.
- **Reversal cost:** Low; restore the folded text of `hestia.md` and delete this entry and the links.
- **Provenance:** Amends D129 (Hestia's fold-in and split trigger are withdrawn; the sweep stands) and amends D203
  where it conflicts (Hades's first duty is one cut per job with evidence, and the five cuts become candidates of
  `hades.md` section 5.4). Read: `docs/design/hestia.md`, `docs/design/hades.md`, D129, D203 and D204,
  `crates/athena-core/src/gate_counts.rs`, `crates/athena-core/src/admission.rs`,
  `crates/athena-core/src/reading/checks.rs` (`check_reading_acceptance`), `crates/athena-core/src/steward.rs`,
  `crates/athena-core/src/disk.rs` and `crates/athena-core/src/manage.rs`. Number: the retried job was asked to add
  D204, but D204 and D205 were already taken, so this entry is D206. Not measured: every relayed figure.

## D207 · A verified job's merge belongs to its state, so the drain sweeps for unmerged verified jobs at both ends of a run

- **Status:** accepted and built. Code: `crates/athena-core/src/steward.rs` (`landable_from`, `Athena::landable_work`,
  `carried_jobs`), `crates/athena-core/src/store.rs` (`JobRecords::verified_pass`) and
  `crates/athena-cli/src/drain.rs` (`Steps::unmerged`, `Steps::land_once`, `Drain::sweep_unmerged`).
- **Case:** A merge was tied to the drain run that started the job's pull request, not to the job's state. A run
  builds its work list once, when it starts, from `approved_work`, `queued_work` and `interrupted_work`; all three
  list jobs that still have something to run. A job that passed verification and then waited on its pull request
  (the checks were pending when the run's poll ended, or the landing was blocked) is none of them, so no later run
  merged it, though the drain's own comment said "a later run merges it". `go` records a verified job landed
  locally before the drain lands its pull request, so such a job reads as accepted in the records while the host
  has not taken it. Two introspections in two jobs (20261216-121029-kr5f and 20261217-162035-bhbx) record the
  failure class, each proposing a sweep of verified jobs with an unmerged pull request at the start of a run.
- **Decision:** The work list gets a second source, built from the job's state. `Athena::landable_work` lists a
  job whose final verdict is a pass, on a drained channel, that is blocked, or is recorded landed with an open
  pull-request link and no landing record. It leaves out a job a landed link carries (`base_jobs`, followed down a
  stack, as `close_carried_prs` walks them), a job whose link is landed or merged with other content, and a job
  whose line of work has an accepted attempt. A dispatched job, a closed job that did not land and a job on another
  channel are never listed. "Closed" and "landed" mean the host took the job (a landed link or a landing record);
  a job recorded landed whose pull request the host has not taken is a candidate. Per line only the newest
  candidate is landed, so the same work cannot merge twice; each older one is a note with its job id, whether or not
  the line is held (a hold refuses new reads and runs, never the landing of work already verified). The drain
  sweeps twice, in `drain_with`, not in `queue()`: `queue()` feeds `prepare` and `athena plan`, which order and
  refuse open requests by deliverable paths, and a verified job needs none of that, only the ordinary landing step.
  The start sweep runs after the in-flight rows and before the queue is read, so before new work, with one look at
  the checks per job (`Steps::land_once`). The end sweep runs after the last wave, waits once (the full poll) for
  the first job this run did not poll, and gives one look to the rest, so a sweep waits at most one window; it
  skips a job this run's landing step found not landed, and it does not run after a requested stop, a rebuild, an
  unreadable landed config or an environment stop. A blocked job first has its landing retried through
  `Steps::run`, which makes no model call, and is landed only if that lands it locally. A job that stays unlanded
  is a note with its job id and never a failure. The early-run CI wait of a landing (up to 600 s, system facts)
  ignores the poll's attempt count; it applies only while the early commit's run is still in progress, which is
  rare for a job an earlier run left. A pull request that is behind its base is refused by the host (the real
  drain does not rebase: `Steps::rebase` is not overridden) and is a note with the host's words, listed again until
  another landing moves the base. No reading rule is added or changed: expected share of past accepted readings
  refused, 0%.
- **Alternatives:**
  - (a) Add the jobs to `queue()` items: rejected, the plan can refuse, reorder or defer them behind new work, and
    every `Item` and `QueueView` would change.
  - (b) Run the job again through `Steps::run`: rejected, `go` closes a landed job and it would re-run verified
    work.
  - (c) Ask the host for each pull request's state and write a "closed" marker: rejected, the cli cannot build the
    host client without a new public method, and a reopened pull request would stay marked.
  - (d) Skip the candidates of a held line: rejected, a rejection followed by a passing retry that ends waiting is
    the normal retry path and is held, so its green pull request would stay unmerged for ever.
  - (e) Refuse the start of a drain while an unmerged job exists: rejected, a refusal rule; the drain was missing
    information, not permission.
- **Tradeoff:** Every run reads the records and the link files twice more. A pull request a person closed by hand,
  or an old stacked one with no `base_jobs`, cannot be told from records and costs one look and one note in each
  run until it lands or its line is done. If the first run's line `drain      sweep (start): N verified job(s) ...`
  shows more than 5 such jobs (an estimate), a follow-up job adds a terminal state for "closed on the host without
  merging". Not measured: how many such jobs the live state holds; the records are not in this checkout.
- **Reversal cost:** Low; remove the two `sweep_unmerged` calls and the trait methods. No record, link or
  configuration changed.
- **Provenance:** Extends D194 (restart tolerance: a passed job killed before its landing) and D200 (the detached
  drain) in prose only; no link in `docs/decision-links.toml`. Request: fix the cause of the failure class
  drain-ends-before-merging-green-pr-main-behind-base-later-jobs-held-for-disk (job 20261218-021530-9s4r). Read:
  `crates/athena-cli/src/drain.rs` (`queue`, `attempts`, `land`, `drain_with`, `RealSteps::land`),
  `crates/athena-core/src/steward.rs` (`queued_work`, `interrupted_work`), `crates/athena-core/src/scope_guard.rs`
  (`unlanded_jobs`, `line_holds`, `request_records_with`), `crates/athena-core/src/pr.rs` (`PrLink`, `LinkState`,
  `all_links`, `record_bases`), `crates/athena-core/src/gh/landing.rs` (`land_pr`, `close_carried_prs`) and
  `crates/athena-cli/src/wiring.rs` (`checks_poll`). Ran: `cargo test -p athena-core unmerged_work`,
  `cargo test -p athena-cli --lib unmerged_sweep` and `cargo test -p athena-cli --test drain unmerged::`; the
  drain tests fail when `Steps::unmerged` lists nothing. Not measured: the live count of unmerged verified jobs.

## D208 · The drain sweeps for unmerged verified jobs between waves as well as at the start and end of a run

- **Status:** accepted and built. Code: `crates/athena-cli/src/drain.rs` (`Sweep::Between`, `State::wave_from`,
  `Drain::sweep_unmerged`, `drain_with`).
- **Case:** D207 added the sweep of verified jobs with an unmerged pull request at run start and run end only.
  Pull request 727 had every check green at 18:59 UTC on 18 December and was still unmerged at 22:51 UTC, because
  the run was working other jobs and the sweep did not look between them. The fix it carried (urgent requests
  picked up at the next job) was delayed by hours behind unrelated jobs.
- **Decision:** `drain_with` calls `Drain::sweep_unmerged(Sweep::Between)` at the top of the wave loop, after the
  check that a batch is left and no stop is set, and only when a wave has run. So it runs before each wave after
  the first (one job under `drain`, up to `max_concurrency` under `drain_concurrent`), never on the first pass and
  never after the last wave, which the end sweep covers. It is one non-blocking look at each pull request
  (`Steps::land_once`, the start sweep's rule), so a pending pull request is a note, never a failure, and never
  delays the next job. It leaves three kinds of job: a blocked job (its retry runs `Steps::run` and could hold the
  next job; the start and end sweeps keep it), a job whose line says `landed` or `not landed` in this run, and a
  job of the wave that just ran, found by the index of its first line against the new `State::wave_from`, because
  that job's own landing poll ended moments ago. The sweep's output line names only the jobs it looks at. A stop
  that a landing sets (a rebuild, a reached target, a spent budget, a stop request) ends the loop, as it does for
  a landing inside a wave. No record, link file, configuration key or reading rule is added or changed: expected
  share of past accepted readings refused, 0%.
- **Alternatives:**
  - (a) Sweep right after every wave, including the last: rejected, the end sweep looks at the same pull request
    again at once, an extra host look in every run.
  - (b) Let the between sweep use the full wait for the first job not yet polled, as the end sweep does:
    rejected, it would hold the next job for up to a poll window, against the request that finished work is not
    held behind unrelated jobs.
  - (c) Look at every listed job, the wave's own jobs too: rejected, the landing step has just polled them, so
    the look repeats one that is moments old and changes the call lists of the existing tests.
  - (d) Merge in the middle of a job from a timer: rejected, out of scope; the landing lock and the plan are
    settled at job boundaries.
- **Tradeoff:** A job whose own landing poll ended pending is first looked at again one wave later. Each wave
  after the first reads the records and link files once more and makes one host look per waiting pull request;
  not measured. A pull request found not landed in a between look is not retried by the end sweep, the same rule
  as for a job this run's own landing found not landed. An urgent request added during the few non-blocking looks
  of the sweep waits one wave, as one added during any wave's tail does. The ordered landing queue in
  `docs/design/continuous-landing.md` section 3 is the fuller fix.
- **Reversal cost:** Low; remove the `Sweep::Between` call, the variant, the `wave_from` field and the filter in
  `sweep_unmerged`. No record, link or configuration changed.
- **Provenance:** Extends D207 in prose only; no link in `docs/decision-links.toml`. Request: merge a green
  waiting pull request between drain jobs (job 20261218-225245-paxg; pull request 727 as the incident). Read:
  `crates/athena-cli/src/drain.rs` (`drain_with`, `Drain::sweep_unmerged`, `Drain::land`, `Steps::unmerged`,
  `Steps::land_once`, the `Sweeper` fake), `crates/athena-cli/tests/drain.rs` (`mod unmerged`, `SweepLander`) and
  `docs/design/continuous-landing.md`. Ran: `cargo test -p athena-cli --lib unmerged_sweep` and
  `cargo test -p athena-cli --test drain unmerged::`; the four new tests fail when the between-wave call is
  removed. Not measured: how many host looks the live queue makes per run.

## D209 · The gate list report counts a reading rule's refusals from the reader invocations and prints an unread gate as "not measured"

- **Status:** accepted and built: build plan job 1 of `docs/design/hades.md` section 11. Code:
  `crates/athena-core/src/gate_counts.rs` (`gate_list`, `GateList`, `GateRow`).
- **Case:** `hades.md` section 5.1 says a gate "never fires" only against the full gate list, and defines it as
  ended no job and rejected nothing. `gate_counts` counts ends from job verifications and candidate violations
  alone. A reading rule refuses before any request job has a candidate, and each refusal is recorded on the reader
  invocation (`reading_attempt.refusal.rule`), so a list built from `gate_counts` would show every reading rule as
  never fired, including the one on a "Code survey:" line that refused 89-93 readings (a figure relayed in
  section 5.1, not re-measured here). An earlier build of this job did exactly that and was rejected.
- **Decision:** `gate_list(&Records) -> GateList` lists every check (`fmt`, `clippy`, `test`, the verifier), every
  admission rule (`ADMISSION_RULES` in `admission.rs`) and every reading rule (`READING_RULES` in
  `reading/checks.rs`, with `check_reading_size`) by name, including a gate with 0 ends, then any other name found
  in the records. Each row has `ends` and `disagreements` from `gate_counts`, and a reading rule's `refusals`,
  counted over every recorded reader invocation (not the 50-reading window of `ReadingRuleStats`). A gate is in
  `never_fired` only when it is measured, ended no job and refused no reading. A reading rule is not measured
  when no reader invocation recorded a reading attempt, and is then printed `not measured`, never `never fired`.
  "Overruled" (a later landed try made the same change) and "redundant" (another gate ended exactly the same
  jobs) are separate groups, and `gate_counts` is not used as a measure of overlap with the verifier. No record,
  check, refusal rule, prompt line or queue order is added: expected share of past accepted readings refused, 0%.
- **Alternatives:**
  - (a) Count a rule's refusals only inside the status window: rejected, the report is evidence for a cut and the
    window would hide older refusals.
  - (b) Add a stored per-gate counter: rejected, a new record for a figure the records already hold.
  - (c) Leave reading rules out of the list: rejected, a gate missing from the list cannot be called silent.
- **Tradeoff:** The rule names are shared as constants: the admission rule names, including the three used by the
  capability crates, are one `admission_rules!` list that the capability crates read, so the compiler checks them.
  A reading rule's name is the name of a function that `stringify!` turns into text, which no list can check, so
  `READING_RULES` is a written list and a test reads the source of `refusing_check` to fail when a step is not in
  it; a test also reads the source of `admission.rs` to fail when a violation names its rule by a literal. A rule
  added by a route those tests do not scan is not caught. A check named in `athena.toml` other than the three in
  `CHECK_GATES` shows only once it has ended a job. Not every rule is measured: only the gates the report reads
  are listed as measured.
- **Reversal cost:** Low; remove `gate_list` and its types, and put the rule name literals back.
- **Provenance:** Extends D206 in prose only; no link in `docs/decision-links.toml`. Request: build the cut-1 gate
  list report (job 20261219-041740-t1ft, a retry of 20261218-153423-v6g5, rejected for listing every reading rule
  as never fired). Reading-rule source: `Invocation.reading_attempt.refusal.rule` on reader invocations, as read
  by `ReadingRuleStats::compute` in `crates/athena-core/src/status.rs`. The "not measured" rule: a gate whose
  records are not read is never called silent. Ran: `cargo test -p athena-core gate_counts`. Not measured: the
  live count per rule over the real records.

## D210 · The drain compares the installed build with the checkout before it continues or restarts, and rebuilds when it is behind

- **Status:** accepted and built. Code: `crates/athena-cli/src/drain.rs` (`Steps::build_stale`,
  `installed_build_stale`, `Drain::rebuild_if_due`, `Drain::rebuild_current`, `Drain::last_look_before_restart`,
  `drain_with`).
- **Case:** On 19 December, around 9:15pm Pacific, after the job Build Hades cut 1 landed, a drain printed
  "continuing with the new build" and restarted onto an installed binary built before that landing. The start
  check of the restarted process (`stale_build_line`, compared with the head for the build paths) refused it with
  `stale build: run ./setup.sh`, and the run exited with code 1 and $50.94 of its budget unspent. Earlier in the
  same run another landing had rebuilt correctly. The rebuild was decided by one thing only: the flag
  `State::rebuild_due`, set by a landing whose reported path list named a build path (D140), and acted on in
  `finish` after a landing. Nothing compared the installed build with the head before the restart. The exact
  path that skipped the rebuild is not shown by the code, and the drain log and records of that run were not
  available to this change. The code has three candidates, each now a test: a landing whose path list was empty
  or named no build path (`RealSteps::land_with` falls back to an empty list when the candidate cannot be read; a
  landing by another process moves the head the same way); a rebuild that ran but left the installed build behind
  the head; and a parallel run whose restart was built before another worker's landing. A person can tell the
  causes apart from the drain log of that run. If no `drain      the landing changed Athena's own code;
  rebuilding and installing it (setup.sh)` line came before `drain      continuing with the new build`, a
  landing was missed by the flag, and the queue now carries on. If a `drain      Athena rebuilt and installed`
  line came just before the refusal, the build installed an older commit, and the queue now stops with the output
  (see the tradeoff).
- **Decision:** Amends D140 (a partial revision): the path list stays a trigger, and the installed build's own
  state is added. `Steps::build_stale` (default None; `RealSteps` returns None when the checkout has no `setup.sh`)
  runs the installed binary's `--version`, reads the commit and asks `athena_core::status::stale_build_line`,
  the start check's rule, in one function, `installed_build_stale`, which `RealLifecycle::installed_stale`
  also calls. The drain asks it at three points. After every landing, `rebuild_if_due` rebuilds when the flag is
  set or the installed build is behind. After each build, `rebuild_current` asks again, builds at most twice
  per check, and a second build that is still behind ends the run as `Stop::RebuildFailed` with the reason in
  `Report::rebuild_output`; a build that fails ends it at once with the build output, as before, because the same
  source fails the same way. And once more before a `Rebuilt` pass hands over (`last_look_before_restart`, taken
  after the workers have joined and before the report takes the state, only when no stop was asked for), so a
  head that moved after the per-landing rebuild is covered. The restarted process therefore never meets the start
  check's refusal. No new stop, record or configuration key is added, and `BUILD_PATHS`, the start check and the
  text of its refusal are unchanged: no refusal rule is added (0% of past accepted readings refused).
- **Alternatives:**
  - (a) Fix only the landing path that skipped the flag: rejected, the path is not shown, and the next unflagged
    path (an empty list, a landing by another process, a rebuild that installs an older commit) would leave the
    same fault.
  - (b) Check only inside `follow_restart`: rejected, it takes a finished report and has no `Steps`, so it cannot
    build.
  - (c) A second staleness rule in the drain: rejected, two rules drift; the test
    `the_production_half_of_drain_rs_holds_no_second_copy_of_the_stale_build_rule` fails on a second copy.
  - (d) Give `Drain` a `Lifecycle`: rejected, `Steps` already owns `rebuild`, and a second world for one method
    changes every constructor and test.
  - (e) Loop the build until it matches: rejected, unbounded against a build that never matches the head.
  - (f) A new stop for "rebuilt but still behind": rejected, `RebuildFailed` already means the build the run needs
    was not installed, and every reader of it reads only the stop and the text.
- **Tradeoff:** A run whose installed binary is behind for an unrelated reason (a drain started from a binary that
  was not installed, or code committed by hand and not installed) now builds at its next landing, and
  `setup.sh` refuses a dirty working tree, so such a run ends as `RebuildFailed` with that message where it
  used to carry on until its next restart or start refused it. If `setup.sh` succeeds but the installed binary
  still names an older commit, or is installed somewhere other than `$ATHENA_HOME/bin/athena`, the queue still
  stops, now as `RebuildFailed` with the reason and after two builds, instead of as a refused restart; no loop
  can make that build current, so the stop is bounded and the budget stays unspent. One more `--version` process
  and one `git diff` run after each landing and before each restart, under the landing lock; not measured, an
  estimate well under a second against jobs that run for minutes. The last look can build for a run that
  `drain_with` then reports as `NeedsReinstall` (an earlier worker's stored `Rebuilt`, a later landing of an
  unreadable config, an install behind at the end); that build is the one the reinstall advice asks for and at
  most two are spent. `Stop::Rebuilt` keeps its meaning and now also means the installed build was checked
  against the head.
- **Reversal cost:** Low; remove the three calls, `Steps::build_stale` and its `RealSteps` override, and
  put the body of `installed_build_stale` back into `RealLifecycle::installed_stale`. No record, link or
  configuration changed.
- **Provenance:** Request: make the queue rebuild after every landing that changes its own code before it
  continues (job 20261219-053402-nw76; incident: the 19 December drain that ended with $50.94 left). Read:
  `crates/athena-cli/src/drain.rs` (`Drain::land`, `rebuild_if_due`, `finish`, `drain_with`, `follow_restart`,
  `RealSteps::land_with`, `RealLifecycle::installed_stale`), `crates/athena-core/src/status.rs`
  (`BUILD_PATHS`, `stale_build_line`) and `crates/athena-cli/src/wiring.rs` (`installed_binary`). Ran:
  `cargo test -p athena-cli --test drain` and `cargo test -p athena-cli --lib the_production_half_of_drain_rs`.
  Negative runs, each with the new tests kept: with the base `rebuild_if_due` and no last look, six tests fail
  (`a_rebuild_that_leaves_the_installed_build_behind_is_rebuilt_before_the_restart`,
  `a_landing_that_hides_its_code_change_still_gets_a_rebuild`,
  `two_code_landings_in_one_pass_end_with_the_installed_build_at_the_last_head`, the hidden case of
  `a_swept_landing_that_changes_build_paths_is_rebuilt_before_the_restart`,
  `a_rebuild_that_stays_behind_ends_the_run_as_rebuild_failed_after_two_rebuilds` and
  `the_last_look_before_a_restart_rebuilds_when_the_head_moved`) and the real-path tests pass; with only the last
  look removed, only `the_last_look_before_a_restart_rebuilds_when_the_head_moved` fails; with the `RealSteps`
  override removed, only `real_steps_and_the_restart_command_see_a_stale_installed_binary` fails. Not measured:
  the cost of the check, and which of the three candidates the 19 December run took.

## D211 · The drain runs three jobs and two cargo commands at once, and a job's landing stage ends at its first landing record

- **Status:** accepted and built. Files: `athena.toml` (`[parallel] max_concurrency`, new `[drain.pipeline]`),
  `crates/athena-core/src/status/throughput.rs` (`landing_record_time`), tests in `crates/athena-data/src/config.rs`,
  `crates/athena-core/src/slots.rs`, `crates/athena-core/src/status.rs`, `crates/athena-core/src/run/tests.rs` and
  `crates/athena-cli/tests/`. Design: `docs/design/agent-and-build-slots.md` section 12.
- **Case:** The owner asked that Athena find where a job's time goes, from request to main, and change what limits how
  much work lands. Of the 20 newest landed jobs (landed 16 to 19 December), the median request-to-main was 511.5 minutes: 55.6% of
  the time was spent between the request and the reader's start, 29.9% from the reader's start to the verifier's end,
  and 14.6% from the verifier's end to the host's commit on main. One job took 2137.7 minutes, and 7 of the 20
  waited 88 to 467 minutes after the verifier. Landed jobs were 5.8 a day over 14 to 18 December. Only four pairs of
  these 20 jobs ran at the same time, with `max_concurrency` at 2 and `max_check_slots` at its default 1. Separately,
  `status --snapshot` printed `landing and rebuild` as 2845.2 minutes, because `landing_record_time` took the newest
  of the landing records that list the job and later records list the same commit again, so the stage and the
  throughput review read hours or days that no job waited.
- **Decision:** (1) `[parallel] max_concurrency` becomes 3 and `[drain.pipeline] max_check_slots` becomes 2, both
  inside their bounds (1 to 16 and 1 to 8). The build-folder slot stays 1 (D188, no setting), so three jobs can
  read and plan together while one builds, and two cargo commands can overlap inside a job. (2) `landing_record_time`
  takes the earliest landing record that lists the job (`.min()`), so the stage ends when the job first reached main.
  Cases of the rule: a job in its first record ends there; a commit listed again later keeps the earliest; a records-only
  commit or a declared intervention carries no job and never matches; a retry has its own job id and record; a job
  with no record keeps its outcome time. (3) The test helpers that copy the live `athena.toml` leave out its
  `[drain.pipeline]` table, as they leave out `[job_plan]`, so each test keeps the single build slot it was written
  for, and `the_live_config_allows_two_jobs_at_once` now asserts at least 2; the exact values are pinned by
  `the_live_config_raises_agent_and_build_slots`. No refusal rule is added or changed.
- **Alternatives:**
  - (a) 12 to 16 agent slots, as section 7.2 estimates: rejected, that figure was sized by memory before the
    build-folder slot; jobs past about three only wait at the folder, hold a worker and read against a moving `main`.
  - (b) Raise the build-folder count: rejected here, it needs the holder file and the dispatch disk credit to handle
    several holders, and two 10 to 12 GB folders do not fit 17 GB usable. Named as a follow-up.
  - (c) `max_check_slots` above 2: rejected, even 2 is over the 17 GB budget if both slot directories fill, and 4
    CPUs take two compiles.
  - (d) Keep 2 and 1 and only document: rejected, the request asks for the live limits to change.
  - (e) Add a second field for the first-record time and keep `.max()`: rejected, two measures of one thing drift.
  - (f) Add a request-to-main line to `status --snapshot`: deferred, it needs its own tests and a demonstration on real
    records.
- **Tradeoff:** The drain runs waves, so a third job gains only when the plan group holds three independent items;
  landing is one at a time behind one lock; and one build folder remains. The estimated upper bound is 21.6 landed
  jobs a day at one job per wave and 29.0 or 32.8 at two or three if landings overlap, against 5.8 measured, so
  slots are not the larger loss; the larger one is waiting to start, whose cause the records do not show. Disk: one
  build folder (10 to 12 GB, stated) with two warm slot directories (5 to 6 GB each, estimate, up to the 8 GB cap) is
  20 to 28 GB against 17 GB usable (27 free less the 10 GB reserve). It is bounded because the second directory fills
  only when two cargo commands overlap, an oversize directory is deleted before use, and the `[disk]` gate is
  unchanged. The `.min()` change makes `status` and Hestia's stored comparison read a smaller landing stage
  (21.8 minutes, from 2845.2) and a larger `idle between jobs`; reviews before and after are not comparable, and the
  change is a correction of what is measured, not a faster landing. The first record is written 0.05 to 7.6 minutes
  after the host's commit, so the printed stage is the time to the record, 7 minutes or less above the time to the
  merge.
- **Reversal cost:** One line each: `max_concurrency = 2` and `max_check_slots = 1` (or remove the table); no record,
  reading digest or link changes, because `reading_inputs` ignores both. Trigger for the second: any rise in jobs
  closed or held as "low disk", or free space under `[disk] min_free_gb` during a drain. Reverting `.min()` to
  `.max()` restores the old figure and fails the two new `status.rs` tests.
- **Provenance:** Request: raise build and agent concurrency using the measured job-time split (job
  20261219-063257-2pyh); the proposal is `docs/design/agent-and-build-slots.md`, which cites sections 2.2 (model time
  35.0%, local build and test 7.2%, waiting 57.8% of five jobs), 2.4 (medians: reading 0.6, planning 4.3, producer
  12.8, checks 0.7, verifier 3.1), 6.1 (first record 4.6 minutes against 1337.0 to the newest), 7.1 (build slots), 7.2
  (agent slots) and 11 (the build-folder slot). Read: `athena.toml`, `crates/athena-data/src/config.rs`,
  `crates/athena-core/src/slots.rs`, `crates/athena-core/src/status/throughput.rs`, and in the evidence snapshot
  `history.json`, `landings/` (the 24 records dated 14 to 19 December) and, for the 20 jobs, `request.json` and the
  invocation files. Ran: `cargo run -p athena-cli -- status --snapshot <evidence directory>` before and after the
  change; `cargo test -p athena-data`, `cargo test -p athena-core` and `cargo test -p athena-cli`. Negative runs: with
  `max_concurrency = 2` and `max_check_slots = 1` in `athena.toml`,
  `the_live_config_raises_agent_and_build_slots` and `the_live_configs_build_slots_all_hold_at_once` fail; with
  `.max()` restored, `the_landing_stage_ends_at_the_first_landing_record_that_lists_the_job` and
  `a_records_only_or_intervention_commit_does_not_end_the_landing_stage` fail. Measured: the throughput line
  (3, 4, 7, 8, 7 landed on 14 to 18 December), `landing and rebuild` 2845.2 to 21.8 minutes, request-to-main for 20 jobs
  (median 511.5; start `request.json` `received_at`, end the host commit's `committed_at`, no fallbacks), the host
  commit to first record lag D (0.05 to 7.6 minutes, median 5.8), the verifier-to-host-commit time C (median 14.6).
  The first limit set for D, 5 minutes, was widened to 10 after 13 of 20 were above it. Estimated: the capacity bounds
  and the disk arithmetic. Inferred: that a job waits for the partner job of its pull request (three pairs share a
  host commit) and that plan groups of one explain the low overlap. Not measured: landed jobs per day or
  request-to-main under the new limits (no job has run under them), the build-folder wait, peak in-flight jobs,
  group sizes, the real size of a slot directory, why the drain was not running a job, and the container-restart,
  stale-build and base-failing-test incidents, which stay follow-up jobs.

## D212 · A request that keeps failing is retried with a diagnosis, then closed as deemed impossible (the keep-at-it ladder)

- **Status:** accepted and built. Amends D127. Files: `crates/athena-core/src/scope_guard.rs` (`GIVE_UP_ATTEMPTS`,
  `line_holds`, `settle_lines`, `stopped_lines`), `crates/athena-core/src/reading.rs` (`REFUSED_READS_GIVE_UP`,
  `refusal_rung`, `refusal_seed`, `read_seeded`), `crates/athena-core/src/steward.rs`,
  `crates/athena-core/src/status.rs`, `crates/athena-cli/src/drain.rs`, `crates/athena-cli/src/main.rs` and
  `crates/athena-cli/tests/drain.rs`.
- **Case:** D127 holds a line once it has two attempts that did not land and says the line is "awaiting
  diagnosis". The diagnosis was never built, so the drain only passed the line over with a note that it would not
  retry it, and a request whose last two reads were refused by one reading rule was set aside the same way. Neither
  had a retry, a limit or a recorded end, so such a request stayed open for ever and the person had to find it in
  the report. This is the second delivery of the change: the first was rejected only because an unrelated test,
  `a_failed_check_retries_from_the_base`, failed in CI; that test is not edited here.
- **Decision:** The ladder is derived from the records each time; no record, config key or stored mark is added.
  (1) A line with 2 or 3 attempts that did not land (rejected or failed, none accepted, none verified and
  waiting for the host) is owed a retry of its newest failed job. The drain's settle step, `Drain::settle`, queues
  it with `athena retry`, between waves with no worker running: before the queue is first listed, after each wave
  has joined and once after the loop, a stop included, so a job-limit or budget stop does not lose it. A fresh
  request that has not run waits on that retry. (2) With 4 attempts (`GIVE_UP_ATTEMPTS`, a constant in
  athena-core) the line is deemed impossible: each open request of the line is closed with the reason `deemed
  impossible after 4 attempts: <last unmet criterion>`, or, when none is open, one closed request recording that
  reason is written in one commit with its score and outcome, so no state exists that a worker could pick up. What
  depends on such a job stays held. With W workers a line can overshoot 4 by at most W - 1 attempts, because the
  check at the top of each worker's loop holds any item of a line at 4. (3) Verified work whose pull request the
  host has not taken is never retried or closed; it waits. (4) A request whose last two reads were refused by one
  named reading rule gets one more read whose first run is told the rule and the refusal text; a third refusal by
  that rule closes it as deemed impossible, naming the rule (`REFUSED_READS_GIVE_UP` = 3). (5) A request the user put
  on hold keeps the ladder away from its whole line, and a paused line is left alone; a line with no open request
  whose newest request someone else closed is closed history. (6) An open request with the words of work that
  landed after at least two failed attempts, received before that work landed, is closed as superseded. (7) A
  limit-and-reason line is shown in `athena status` for every open request of a stopped line. Documented limits,
  kept on purpose: a pull request closed unmerged keeps its line waiting; Hestia may queue a deemed-impossible
  cause again, and a request with the same words joins the line and is closed again until the words change; a
  refused-read count is per request and alternating rules never reach 3 in a row; and a retry owed to a line with no
  open request is lost when it cannot be queued after the drain ended (the kill switch, the budget check) or when
  the drain dies or a worker panics before settle runs, with `athena retry <job>` as the way back, named in the
  report.
- **Alternatives:**
  - (a) A diagnosis job per line, as D127 imagined: rejected, a retry that reads the earlier failure is a diagnosis
    that already exists (`athena retry` carries the failed job's reason and findings into the reading).
  - (b) Close at 3 attempts: rejected, T1 flags at 3 and the in-loop retry already makes the second; 4 gives two
    attempts after the first owed retry.
  - (c) Queue the retry for the line inside each worker: rejected, three workers would each queue one; a serial step
    after the wave is one writer.
  - (d) Count unlanded pull requests toward the limit: rejected, verified work that the host may still merge must
    not be closed, and the close is not reversible.
  - (e) A config key for the limits: rejected, it needs `athena.toml` and the limits are not tuned per repository.
- **Tradeoff:** Up to W - 1 extra attempts past 4 with W workers; one more reader call for a request refused
  twice; a line with a request on hold is never settled until it is released or closed; and the limits, 4 and 3, are
  estimates from the trailer jobs of D127, not measured.
- **Reversal cost:** Set `GIVE_UP_ATTEMPTS` and `REFUSED_READS_GIVE_UP` back and drop the `settle` calls of
  `drain_with`; the hold of D127 returns with `line_holds`' old rule. No record shape changes, so closed requests
  stay closed.
- **Provenance:** Request of this job: "try again on 20261219-065123-x91d". Accepted reading: "Retry of job
  20261219-065123-x91d (rejected only because the unrelated flaky test a_failed_check_retries_from_the_base failed in
  CI). Re-deliver the keep-at-it drain change: a request stopped by 2 unlanded attempts or two refused readings is
  retried with a diagnosis, then closed with a recorded \"deemed impossible\" reason after a stated limit." Sri's own
  earlier wording is not in this job's working copy (it has no records), so none is quoted. Read: `scope_guard.rs`,
  `reading.rs`, `steward.rs`, `status.rs`, `drain.rs`. Ran: `cargo test -p athena-core`, `cargo test -p athena-cli
  --test drain`. Not measured: how often a request reaches the limit on real records; the figures 4 and 3 are
  estimates.

## D213 · Briefs say that only a tracked, resumable run survives a container reclaim; automatic relaunch is a follow-up

- **Status:** accepted and built (information only). Files: `docs/system-facts.md`,
  `crates/athena-context/src/briefs.rs`.
- **Case:** Introspections record a container restart killing a drain or job that the person running Athena had
  started, detached or not (failure class `untracked-long-run-killed-by-container-reclaim`). Job
  20261219-161322-c6r8 wrote a fact that listed a reclaimable container beside `--foreground` and advised starting
  without it, so a reader would think detaching survives a reclaim; it also blamed the planners for the runs. Both
  were wrong: a detached process dies with the container, and no plan started those runs.
- **Decision:** `docs/system-facts.md` gains a fact: long runs go through tracked commands (`athena go`, `ask --yes`,
  `retry --yes`, `drain`); `ask` and `retry` detach only with `--yes`; a detached worker does NOT survive a reclaim;
  after a reclaim the run is resumed by `athena retry <job>` or `athena drain` again. No refusal or admission rule.
  The test `the_briefs_say_a_detached_worker_does_not_survive_a_container_reclaim` fails when the bullet is removed.
- **Alternatives:** (a) Refuse plans that start untracked long runs: rejected, the plans did not cause the runs.
  (b) Build automatic relaunch now (a session-start or container-start check that runs `athena drain-status` and
  starts the drain again, using the pid file and resume): not built here; it is the follow-up and the real fix for
  the gap.
- **Tradeoff:** Agents are told the truth, but nothing recovers a killed drain until someone runs `athena drain`
  again.
- **Reversal cost:** Delete the bullet, its marker and the test.
- **Provenance:** Request: "try again on 20261219-161322-c6r8". Accepted reading: a true fact grounded in the
  recorded cause, with a test and this decision. Read: `drain_notice` in `crates/athena-cli/src/display.rs`, the
  help of `go` and `drain` in `crates/athena-cli/src/main.rs`, and the introspections of the container restarts
  (dzy9 and yd4n say detached processes still die). Ran: `cargo test -p athena-context`. Not measured: how often a
  reclaim kills a run.

## D214 · A verified job's merge follows the job's state, not the run's environment stop

- **Status:** accepted and built. Amends D207. Files: `crates/athena-cli/src/drain.rs` (`Drain::sweep_blocked`,
  `Drain::sweep_unmerged`, `ItemEnd::LandedUnrated`, `Drain::finish`), `crates/athena-cli/tests/drain.rs`.
- **Case:** Failure class drain-ends-before-merging-green-pr-main-behind-base-later-jobs-held-for-disk, seen again in
  jobs 20261216-121029-kr5f, 20261217-162035-bhbx and 20261218-085718-q11n after D207 added the sweep. Root cause:
  a verified job's merge was decided by the run's stop reason and not by the job's state. `Drain::sweep_blocked`,
  the one gate of the start, between and end sweeps, listed `Stop::Environment` (low disk, an expired login)
  beside the stops that forbid any landing. After an item failed twice for such a cause, the loop ended and the end
  sweep returned at its first line, so a green, unmerged pull request stayed unmerged exactly when a run ended
  early, and the next run met main further behind. D207 said so: the end sweep "does not run after ... an
  environment stop".
- **Decision:** `sweep_blocked` no longer blocks on `Stop::Environment`. A requested stop, a rebuild (done or
  failed) and a landed config this build cannot read still block. The reason an environment cause ends a run, that
  the next item would fail the same way, does not hold for the sweep: it runs no producer and no build. A merge is
  host and git work; none of `gh/landing.rs` or `land.rs` calls the disk check; and a blocked job's retry
  (`Steps::run`, `retry_landing`) makes no model call, so it is retried after an environment stop as after any
  other. Behind an environment stop the gate still holds while the landed config is unreadable, because
  `set_stop` keeps the first reason and cannot record `NeedsReinstall` behind it. Two changes follow. (1) The
  sweep loop ends when a stop is asked for, because `set_stop(Requested)` records nothing behind an environment
  stop. (2) A landing the sweep makes while the stop is environment ends with `ItemEnd::LandedUnrated`: it is
  rebuilt when due (a rebuild follows the job's change to Athena's code, and a restart would otherwise meet the
  start check's refusal) but not rated, because rating is a model call that the same login or disk cause would
  fail. A note names the job. A rebuild that fails replaces the stop with `RebuildFailed` and the build output, the
  existing rule. Exits of `sweep_unmerged` after the change, each leaving a job line and a note that the report
  reads: landed (job line `landed`, `Report.landed`); waiting (note `still unmerged`, listed again next run); not
  landed (note with the job id and the host's words; a landing that cannot write for lack of disk ends here, and
  the end sweep skips it this run); budget (`finish(Budget)`, the sweep ends); blocked job whose retry did not land
  it (note with the job id and the reason, `item_over`, the sweep goes on); stop requested, rebuilt, rebuild
  failed, needs reinstall, or an unreadable landed config behind an environment stop (the sweep ends and
  `drain_with` reports the stop). `Steps::unmerged` cannot fail: it lists nothing when records cannot be loaded.
  A container reclaim between jobs leaves nothing the next run's start sweep does not list again.
- **Cost of landing under low disk:** a landing still writes a little (records-branch objects and the local branch
  move), and a landing that needs a re-check after a rebase may need build disk. One that cannot finish reports
  `not landed` with the job id, or a blocked job's retry reason, as a note and not a failure; the next run's start
  sweep lists the job again. Only a job already owing a re-check in the run reaches the re-check, because the real
  steps do not rebase. Not measured: how often a landing fails for lack of disk.
- **Alternatives:**
  - (a) Keep a flag that skips a blocked job under an environment stop, on the belief that its retry needs the
    producer and disk: rejected, the retry makes no model call and has no disk check, and the flag would leave
    blocked jobs unmerged after a disk or login stop.
  - (b) Add a second end sweep after the stop, or special-case the end sweep in `drain_with`: rejected, the start
    and between sweeps keep the old rule; the gate is where the stop reason wrongly decided a merge.
  - (c) Refuse to end a run while verified jobs are unmerged: rejected, a refusal rule; the sweep lacked permission
    to land, not a limit on work.
  - (d) Skip the rebuild and the rating after an environment-stop landing: rejected for the rebuild, which would
    leave the installed binary behind the checkout and meet the start check's refusal on the next run; the rating
    alone is skipped.
- **Tradeoff:** A landing after an environment stop is not rated, so the run's last rating may be older than its
  last landing. After a successful rebuild under an environment stop the sweep goes on under the running binary,
  as `set_stop(Rebuilt)` records nothing behind the first reason; only Athena's own repository is affected, and the
  unreadable-config guard still ends the sweep. The usage-limit stop was never in the gate and is unchanged, so
  its landings are still rated. A blocked job's retry that lands may start the background steward, which fails
  quietly under an expired login.
- **Reversal cost:** Put `Stop::Environment` back in `sweep_blocked` and delete `ItemEnd::LandedUnrated`; no record,
  link or configuration changed. No reading rule is added or changed: expected share of past accepted readings
  newly refused, 0%.
- **Provenance:** Request: fix the cause of the failure class
  drain-ends-before-merging-green-pr-main-behind-base-later-jobs-held-for-disk (job 20261219-161326-gtjj), cited by
  introspections 20261217-235418-r35h, 20261218-021514-9ey3, 20261218-101632-hng9 and 20261218-225302-r7aq. The
  jobs those cite are kept as landed. Read: `sweep_blocked`, `sweep_unmerged`, `finish` and `rebuild_if_due` in
  `drain.rs`; `retry_landing` in `run/close.rs`; the landing path in `gh/landing.rs` and `land.rs`, none of which
  names the disk check; D207. Ran: `cargo test -p athena-cli --test drain env_stop_sweep`, which fails six of its
  seven tests with `Stop::Environment` put back in the gate. Not measured: how many jobs a real environment stop
  leaves unmerged.

## D215 · The drain orders interrupted jobs with queued requests by request age, so a job a restart cut short is not always last

- **Status:** accepted and built. Extends D207 (the work list the drain builds). Files:
  `crates/athena-cli/src/drain.rs` (`RealSteps::queue`, module note), `crates/athena-cli/tests/drain.rs`
  (`mod resume_order`).
- **Case:** Two restarts on 20 December (7:52pm Pacific Saturday, about 7:30am Pacific Sunday) each cut a job short,
  and the drain that went on afterwards never resumed either (request of job 20261220-154258-6zfy). They are jobs
  20261219-085152-gm3f (the merge-sweep retry) and 20261219-220436-8t5d (the retry of the later-similar-task
  line). This entry was read from the records of both jobs (the evidence snapshot), from code, and from a replay
  with a killed fake producer; it was not read from a kill run of the real machine. The first candidate for this
  case (job 20261220-154258-6zfy) named a closed retry as the cause; no request names either job, so that cause
  does not apply and is dropped.
  - Job 20261219-085152-gm3f, from its records: request "try again on 20261218-225320-4p14", received
    2026-12-19T08:51:52Z, channel cli; `job.json` dispatched 2026-12-20T02:40:38Z; no `outcome.json`, so the state
    is dispatched. Its reading carries an urgent reason, so its priority is urgent. Its line (replayed over the
    records with `request_records` and `group_lines`) is 20261218-225320-4p14 (closed failed, one attempt, 7
    agent minutes) and this job: one attempt that did not land, under the two a hold needs
    (`HOLD_ATTEMPTS`); the signals T1 to T5 are all none, so the line has no hold, no pause and no flag.
  - Job 20261219-220436-8t5d, from its records: request "try again on 20261111-213010-8jgz", received
    2026-12-19T22:04:36Z, channel cli; dispatched 2026-12-20T14:23:51Z; no outcome. Urgent by its reading. Its line
    is 20261029-233102-c04w (rejected), 20261111-213010-8jgz (rejected), 20261111-235820-jm11 (queued, the same
    words as c04w) and this job: two attempts that did not land, so the line is in the retry-owed rung. That rung
    holds only a fresh request with no retry link (jm11), never a retry or an interrupted job
    (`Athena::line_holds`). T1 and T4 flag the line; none reaches a pause, and a flag still dispatches.
  - Liveness: the request of job 20261220-154258-6zfy says both sit "interrupted", so no process or job lock
    worked on either. No request names either job, so no retry stands for them. Both are on the cli channel, which
    the drain works. `steward::interrupted_work` over the snapshot lists both (and 40 older interrupted jobs).
  - What the dispatch times show (`job.json`, UTC): after the first restart (03:52) the drain dispatched, from the
    queue, c6r8 (request received 12-19T16:13), gtjj (16:13), w551 (19:42), 8t5d (22:04), h9d9 (22:04), jmrc
    (22:05) and 6zfy (received 12-20T15:42, dispatched 20:44), every one received after gm3f's request of
    12-19T08:51; after the second restart (about 15:30) it dispatched h9d9, jmrc and 6zfy, each received after 8t5d's
    request. Two more jobs (q3mb, ztc8) were dispatched within a minute of their requests and are not from the
    queue. The older job was left each time.
- **Root cause and the step that skipped them:** `RealSteps::queue` in `crates/athena-cli/src/drain.rs` built the
  work list as the approved work, then every queued request, then every interrupted job, each part oldest first.
  The plan takes an item's place in that list as its age (`Plan::build_with`: "the position is the age used as the
  tiebreak"): within one priority and rung it orders by place, and `Plan::build_capped` fills the urgent cap (3) and
  the high cap (10) in the order of the plan, so the earlier places keep the slots. An interrupted job therefore
  stood behind every queued request of its tier, however much newer that request was, and lost the cap slots to
  them. The drain plans again after each dispatch, and a request that arrived meanwhile took a place before it, so
  with work always waiting the interrupted job was never reached; with the job limit or the budget it was passed
  over ("over the job limit"). The two jobs were skipped by this step and by none of the others (below). Not shown
  by the records: the drain's printed plan lines for those runs and each queued request's tier at the time, so the
  exact place of each job in each plan is not reproduced; the dispatch order above is.
- **Steps ruled out:**
  - Liveness (`Athena::worked_on`, registry reaping): the request of job 20261220-154258-6zfy says both were
    "interrupted", which is the state shown only when `worked_on` is false; `queue()` reaps dead registry groups
    before it lists.
  - The retried set (`interrupted_work`, `leftover_row_outcome`): no request in the snapshot names either job. The
    replay over the snapshot lists both.
  - Channel: cli is in `DRAINED_CHANNELS`.
  - Line hold, pause and flag: none applies to either line (above). A stored pause counts only while the line's
    signals still reach a pause (`Athena::line_pause`), and none does.
  - Set-aside (`set_aside_reason` needs state proposed) and the plan's refusal: a replay of the plan over the
    snapshot plans both jobs and refuses neither.
  - The first candidate's cause, a closed retry: no retry of either job exists.
  - Not shown by the records and not needed for the conclusion: a hold on either job by `athena hold`, and the
    drain's own report lines.
- **Decision:** `RealSteps::queue` orders the queued requests and the interrupted jobs together by the time their
  request was received, oldest first, with the job id as the tiebreak (the order `queued_work` and
  `interrupted_work` each already use). The approved work keeps its place ahead of both. Nothing else changes:
  the plan, the priority tiers and caps, the line holds, the job limit and the budget read the list as before.
  Exits of the changed step: records that cannot be loaded make `queue()` return the error as before; a job with no
  request record cannot be listed by either source; an empty list stays empty; equal times fall to the job id, so the
  order is the same on every call. The tests are `cargo test -p athena-cli --test drain resume_order`: one replay
  per reported job (a retry of a failed job, with a restart in the producer; a retry on a line of two rejected
  attempts with a fresh same-words request, cut after its code was written) with newer requests queued behind it,
  a drain with room for one job, and a second drain; and a live-process test (job lock held, then a registry
  process alive) showing a worked-on job is never listed or run.
- **Alternatives:**
  - (a) List the interrupted jobs before the queued requests: simpler, but it puts a newer interrupted job ahead
    of an older queued request; the age rule is the one the plan states.
  - (b) Change the plan's tiebreak or the tier caps: rejected, the plan is right to read the place as the age;
    the list handed to it broke that contract.
  - (c) Count a closed retry differently (`retries_by_job`), or change liveness (registry, job lock): rejected,
    the records show neither applies to these jobs.
  - (d) Raise the job limit or the budget of the drain: not a change to the code; it would have reached these
    jobs only by running more of everything.
- **Tradeoff:** The 40 older jobs that are also interrupted in the records (requests received from 27 October
  on, none retried) are older than both, so each drain now takes them first, oldest first, as far as its job limit and
  budget go, and the two reported jobs follow them within their tier. Before this change they were last. A person
  who does not want one resumed closes it (`athena close <job>`). A priority tier and its cap still decide
  before age: gm3f and 8t5d are urgent by their readings, and only three jobs hold the urgent tier. Not measured:
  how many of the 40 older jobs the drain would run, because pull-request links and pause files are in the state
  directory and not in the records.
- **Reversal cost:** Remove the sort and the `approved` count in `RealSteps::queue`; no record, link or
  configuration changed. No reading rule is added or changed: expected share of past accepted readings newly
  refused, 0%.
- **Provenance:** Request: "try again on 20261220-154258-6zfy", after its introspection 20261220-232136-1y3x
  proposed reading the two jobs' records first. Read: `job.json` and `request.json` of jobs 20261219-085152-gm3f,
  20261219-220436-8t5d, 20261218-225320-4p14, 20261111-213010-8jgz and 20261029-233102-c04w; `job.json` dispatch
  times and `request.json` receipt times of the jobs named above; `steward::interrupted_work`, `Athena::line_holds`,
  `Athena::line_pause`, `Plan::build_with`, `Plan::build_capped`, `RealSteps::queue` and `Athena::worked_on`. Ran:
  a replay over the evidence snapshot (`Records::load_dir`: both jobs listed, no hold, pause or flag, plans
  neither refused), the new tests (which fail on the previous list order at the listing assertion, and pass), and
  the checks. Not run: a kill of the real machine.

## D216 · An introspection that keeps a class its own contradictions doubt is asked once more, flagged, and left out of repeat counts until a label confirms it

- **Status:** accepted and built. Files: `crates/athena-core/src/introspect.rs` (`weak_fit_contradictions`,
  `weak_fit_pending`, `counted_introspections`, `counted_class_summaries`, `ask_again`, the re-ask in
  `Athena::introspect`, the label read and the filter in `read_records`), `crates/athena-core/src/hestia.rs`
  (`cause_key`), `crates/athena-core/src/status.rs` (`later_similar_task_line`) and `crates/athena-core/src/run/mod.rs`
  (the producer brief's class summaries, one expression).
- **Case:** Proposal 20261220-171034-1cbp (the steward's, priority high): six December introspections file an event
  under an existing class while their own `contradictions` say the fit is weak: 20261220-171014-0nm0 (class
  20261017-075355-rwrh, "so the fit is weak"), 20261220-092355-x3m7 ("so the match is uncertain"),
  20261219-194301-mckt ("does not fit that class well"), 20261217-095525-v17n, 20261216-124824-ps8v and
  20261214-205158-hn30. They count as cases of the class, so repeat counts rise on a class the model itself doubted.
  The records were read from the request's copies of them, not from a count of the whole registry.
- **Root cause:** `Athena::introspect` stored the first answer as it came. Nothing read the answer's own
  `contradictions` against the class it chose, so a class kept against its own note counted as one more case in every
  reader that counts a class's repeats from introspections.
- **Decision:**
  - After the first answer is recorded with `new_class` false, `weak_fit_contradictions` looks at the stored
    contradictions. One counts when it holds a listed weak-fit wording (case-insensitive: "fit is weak", "fits weakly",
    "weak fit", "poor fit", "fits poorly", "does not fit", "do not fit", "not a good fit", "match is uncertain", "fit is
    uncertain") and names no registry class, or names the chosen one. One that names only other registry classes (by
    full id, by the last segment of an id as a word, or by registry name as a whole phrase) is about them and is
    skipped. If one counts, `ask_again` makes exactly one more `driver.invoke`, with the first prompt plus a `recheck`
    key (the chosen class, the contradiction, an instruction to keep the class only if it fits). The instruction travels
    as data in the user prompt; no prompt file changed. The call uses `seq` 1 so the real driver's scratch files stay
    apart.
  - The second answer goes through the same `apply_answer`, on a copy of the record taken before the first. Another
    registry class or `new`: the copy is stored and not flagged. The same class: stored with `WEAK_FIT_FLAG`. A failed
    call, the kill switch, no answer, an invalid or rejected answer: the first answer stands with `WEAK_FIT_FLAG` and
    `REASK_FAILED_FLAG` and the introspection does not fail, because the first answer is already a valid record. The
    second call's cost and tokens are added to the kept record's `evidence`. The flags are fixed strings; the reason
    goes only to the screen, so no unredacted text enters a record.
  - `weak_fit_pending(record, labels)` is true for a record with `WEAK_FIT_FLAG` unless the counting label for it
    (`labeled::newest_labels`) is from a person or a stronger model and names the record's own class. An
    evidence-derived label never confirms: `evidence_labels::derive` stamps every vote with the record's own class, so
    one `athena score-jev --derive` run would clear almost every flag. A later judgement label naming another class
    makes the record pending again. No label workflow is built; the existing `athena review` path finds a flagged
    record, since `labeled::unreviewed` reads no flags.
  - Where a pending record is left out: `cause_key` (repeat detection, Hestia's error review and backfill, and the
    repeated-cause section of `athena status`); `read_records` (`Records.cases`: the proposal counts, the proposal
    source check, and the earlier cases the model is shown and the earlier-case check, because the record field
    `earlier_cases` means earlier events in the same class and a record whose class is in doubt must not carry the
    inflated repeat forward); `later_similar_task_line`; and the producer brief's recurring failure classes. A pending
    proposal source that a later label removes fails source validation with "not a recorded introspection", which is
    accepted: the label says the record no longer supports that class's proposal. `read_records` reads
    `records/class-labels` leniently (an unreadable file or one of another type is ignored), so a bad label file never
    turns into a failed introspection or a failed proposal run.
  - With no record carrying the flag, which holds for every stored record today, every reader gets the same input as
    before (`counted_introspections` returns the slice borrowed).
- **Not changed, with the reason:**
  - The evidence-label votes (`retry_vote` and `recurrence_vote` in `evidence_labels.rs`): they count no class for any
    repeat detector and carry the record's own class, so a flagged record changes at most whether an evidence label
    exists for an earlier record and its prose. They feed Jev scoring, which is out of scope.
  - The steward's own per-failure-class counts: `repeated_failures` groups jobs by class of work and reads no
    introspection, and the steward model counts failure classes itself from raw copies of `records/introspections` and
    `records/failure-classes`; no code computes a per-class count for it, so there is nothing to filter. A computed
    section would be new steward prompt text, which the request puts out of scope. The flag text is inside each record
    it reads. Follow-up proposed: a code-counted per-failure-class section for the steward built from
    `counted_introspections`.
  - Records under `records/`: the six December introspections keep their class; the change applies to introspections
    filed from now on.
- **Limits:** The weak fit is read from a fixed list of wordings in the stored text, so a weak fit worded otherwise
  (the hn30 contradiction) is not caught. A registry name or an id suffix that is also an ordinary phrase can suppress
  a re-ask but can never cause a flag. A model that ignores the re-check keeps the class and the record is flagged,
  the cautious outcome. A flagged record stays out of counts until a person or a stronger model labels it, so a real
  repeat can stay hidden until then; the flag is shown by `athena status <job>` and the record is still listed for
  review. A wrong class label by a person confirms a record that does not fit.
- **Alternatives:**
  - (a) Add a `fit_confidence` field to the answer schema: changes the prompt and the schema, both out of scope, and
    needs a record schema change.
  - (b) Match a bare "weak" or "uncertain": re-asks on "the evidence is weak" and spends calls for nothing.
  - (c) Loop until the model stops listing a weak fit: the request says once; a loop has no bound on cost.
  - (d) Count any label as confirmation: an evidence label carries the unjudged class, so one derive run clears the
    flag.
  - (e) Re-ask inside `apply_answer`: it is a pure checker with no driver and many tests call it directly.
- **Reversal cost:** Remove the guarded re-ask in `Athena::introspect` and the `weak_fit_pending` conditions; no record
  or configuration changed, and a stored flag is an ordinary string in `flags`. No reading rule is added or changed:
  expected share of past accepted readings newly refused, 0%.
- **Provenance:** Proposal 20261220-171034-1cbp and the six introspections it cites. Read: `introspect.rs`
  (`introspect`, `apply_answer`, `read_records`, `introspection_spec`), `hestia.rs` (`cause_key`, `repeated_causes`),
  `labeled.rs` (`newest_labels`, `unreviewed`), `evidence_labels.rs` (`derive` and the votes), `status.rs`
  (`later_similar_task_line`), `athena-data` `later_similar_task` and `Labeler::is_judgement`, `briefs.rs`
  (`class_summaries`), `steward.rs` (`repeated_failures` and the source list). Ran: `cargo test -p athena-core
  weak_fit` and the checks. Not run: a live introspection against a real model, so how often the second look moves a
  class is not measured.

## D217 · The reader brief carries the system facts; the cause of untracked-long-run-killed-by-container-reclaim is that long runs are not supervised and relaunched automatically

- **Status:** Accepted and built; information only. Files: `crates/athena-context/src/briefs/reader.rs`,
  `crates/athena-context/src/briefs.rs` and `CHANGELOG.md`. Follows D213.
- **Case:** Retry of job 20261220-092414-8g1f. That job recorded the cause of the class as the reader not being shown the
  long-run fact. That was wrong: a reading starts no drain and no job, so the missing fact in the reader cannot have
  caused a killed run. The class's events are as the request counts them; they are not re-counted here.
- **Root cause:** Athena has no supervised, automatically relaunched long runs. A container reclaim or restart kills an
  untracked drain or job, and nothing relaunches it (D213; `drain_notice` in `crates/athena-cli/src/display.rs` says the
  same).
- **Decision:** The reader brief gains the shared system-facts section, after the headroom section and before the
  repository listing. This is a partial mitigation for readings only: it keeps a reading from assuming that a detached
  run survives a reclaim. It does not prevent the class. No reading rule is added or changed. The effect on readings is
  not measured.
- **Limits:** The embedded `# System facts` title is a level-1 heading for any slice of the brief made at a line
  starting `# `. The header sentence of `docs/system-facts.md` still names only the planner and critic; that file is out
  of scope here.
- **Follow-ups:** Next request: automatic relaunch, a session-start or container-start check that runs
  `athena drain-status` and starts the drain again (D213, alternative (b)). Also a one-line docs request to make the
  header sentence of `docs/system-facts.md` name the reader as well, rechecking its size test.
- **Alternatives:** Refuse readings that assume a detached run survives: rejected, a refusal rule is not needed for
  this. Build the relaunch in this job: not built, it is a design of its own.
- **Tradeoff:** The reader brief grows by the size of the facts file, about 6.5 KB (an estimate from the file size).
- **Reversal cost:** Delete the call in `reader_brief`, the test, this entry's code reference and the changelog bullet.
  Expected share of past accepted readings newly refused, 0%.
- **Provenance:** Request 20261221-100029-2efj, a retry of 20261220-092414-8g1f. Read: `briefs.rs`, `briefs/reader.rs`,
  `docs/system-facts.md`, D213. Ran: `cargo test -p athena-context the_reader_brief_carries_the_system_facts_whole`
  and the checks. Not measured: the effect on readings, and how often a reclaim kills a run.

## D218 · The producer brief carries guidance on tests that touch shared process or machine state; the cause of new-test-shares-global-state-order-dependent-fails-in-parallel-run is that the brief gave none

- **Status:** Accepted and built; information only. Files: `crates/athena-context/src/briefs.rs` and `CHANGELOG.md`.
- **Case:** Jobs 20261109-054532-zryy and 20261217-223501-6dka ended with tests that touch state shared by the test
  process or the machine and that passed alone but failed in the parallel run.
- **Root cause:** The producer brief said nothing about tests that touch process-wide or machine-wide state (lock files,
  `flock`, environment variables, the current directory, inherited file descriptors), so the producer did not isolate
  that state per test and did not run the crate's tests in parallel before reporting.
- **Decision:** The producer brief gains `shared_state_tests_section`, after the existing-tests section. It says to
  isolate the state per test, or serialize or poll, to run `cargo test -p <crate>` in parallel and read the output, and
  to report a test criterion met only from output seen. No refusal rule or check is added. The effect on producers is not
  measured.
- **Limits:** A producer can still skip the run. The section stays at crate level; a full-suite criterion stays left to
  Athena's checks, as the `criteria_check` section says.
- **Follow-ups:** A check that runs changed tests in shuffled parallel order (introspection 20261215-163825-b9hg) is not
  built.
- **Alternatives:** The shuffled parallel check: rejected, it is a new gate and information can prevent the failure.
  Telling the producer to run the full `cargo test --locked`: rejected, it contradicts the `criteria_check` section.
  Redoing the working-copy marker guard: rejected, it is one instance, not the class.
- **Tradeoff:** The producer brief grows by one short paragraph (an estimate).
- **Reversal cost:** Delete the call, the function, the test, this entry's code reference and the changelog bullet.
  Expected share of past accepted readings newly refused, 0%.
- **Provenance:** Request 20261221-190619-k3s4. Read: `briefs.rs`, `run/mod.rs`, `mirrors.rs`. Ran:
  `cargo test -p athena-context producer_brief` and the checks. Not measured: the effect on producers.

## D219 · The producer brief lists the decisions whose log entries cite the files it will change; the cause of behavior-change-leaves-contradicting-decision-record-caught-only-at-final-verdict is a hand-kept link list

- **Status:** Accepted and built; information only. Files: `crates/athena-data/src/decision_links.rs`,
  `crates/athena-core/src/run/checks.rs`, `crates/athena-core/src/run/mod.rs`, `crates/athena-context/src/briefs.rs`,
  `docs/decision-links.toml` and `CHANGELOG.md`. Amends D156 in prose only: the `[[governs]]` list and its gate are as
  D156 made them.
- **Case:** Six jobs ended with a change that reversed a statement of a decision, found only at the final verdict.
  The introspections are 20261104-153423-esay (job 20261010-225741-yvk0), 20261106-012825-ay9k (job
  20261105-180339-w5h7), 20261106-042756-h268 (job 20261102-223344-sqs9), 20261106-191104-tvy1 (job
  20261106-185252-bhjf), 20261108-010633-1v8s (job 20261108-004822-e16j) and 20261217-223443-dqwx (job
  20261215-091445-50y0).
- **Root cause:** The only link from a decision to code was the hand-kept `[[governs]]` list, which names one
  decision. The producer's brief therefore listed almost no decisions about the files in its plan, and it had no
  prompt to search the log for statements its change reverses. The log itself already cites files in backticks (for
  example D152 cites `crates/athena-cli/tests/ontology.rs`), so the link existed in the text and no code read it.
- **Decision:** `citing_decisions(log, planned)` in `crates/athena-data/src/decision_links.rs` reads each entry of
  the log and returns the planned paths it names in backticks, by exact token or by a directory-prefix token with at
  least two segments. A trailing line number, line range or `::item` is ignored. A token with whitespace or one of
  `* < > { } $` is not a path. `CHANGELOG.md`, `docs/decisions.md` and `docs/decision-links.toml` are never matched.
  An entry that a phrase marks superseded is skipped. `decisions_for` merges these with the `[[governs]]` entries,
  each decision once, and lets the confirmed list decide what is superseded. `Athena::governing_decisions` calls it
  on the base commit's list and log. The brief's governing-decisions section prints, for log-derived decisions, one
  line per planned path with every id, and says to search the log for the path, to add nothing when no statement
  turns false, and otherwise to append an entry with a phrase and its `[[link]]`. The gate (`unreconciled`) still
  reads `[[governs]]` only.
- **Limits:** Only a decision that cites the file by its full path is found. A bare file name, a help text or constant
  that no entry names by path, and an entry superseded only in part under a phrase are not covered. The effect on
  producers is not measured. A heavily cited file gives a long list of ids.
- **Alternatives:** Making `unreconciled` read log citations: rejected, it is a new refusal rule, and information can
  prevent the failure. Backfilling `[[governs]]` for every decision: rejected, it repeats the hand-kept list that is
  the cause. A new data file for the link: rejected, it is another hand-kept list. A cap on the ids listed: rejected,
  the oldest entries hold the statements most often reversed.
- **Tradeoff:** The producer brief grows by one paragraph and one line per cited path (an estimate of about 100 bytes
  per path).
- **Reversal cost:** Delete `citing_decisions`, `decisions_for`, `superseded_ids` and the `from_log` field, restore
  the call in `governing_decisions`, and remove the tests, the link, this entry and the changelog bullet. Expected
  share of past accepted readings newly refused, 0%.
- **Provenance:** Request 20261222-001215-sk7k. Read: `decision_links.rs`, `run/checks.rs`, `run/mod.rs`, `briefs.rs`,
  `docs/decision-links.toml`. Ran: `cargo test -p athena-data decision_links`,
  `cargo test -p athena-context governing` and `cargo test -p athena-core --lib -- the_producer_prompt_names governed`.
  Not measured: the effect on producers.

## D220 · An agent stage starts only when the login probe says the login is valid; an expired login holds the job as an environment stop

- **Status:** Accepted and built. Files: `crates/athena-agent/src/claude.rs`, `crates/athena-agent/src/lib.rs`,
  `crates/athena-cli/src/wiring.rs`, `crates/athena-core/src/disk.rs`, `crates/athena-core/src/run/close.rs`,
  `crates/athena-core/src/run/mod.rs`, `crates/athena-cli/src/drain.rs` and `CHANGELOG.md`. The mid-run retry after a
  401 in `crates/athena-agent/src/claude.rs` is unchanged.
- **Case:** Job 20261101-163757-483n was dispatched and never verified, and recorded no findings; this entry comes
  from its retry. The request asked that a job not start an agent when the login is expired.
- **Root cause:** Nothing looked at the login before an agent stage. The first sign of an expired login was a 401 in
  the middle of a stage, after time and money were spent; the driver then retried the call once. A drain over several
  jobs met the same 401 in each.
- **Decision:** `login_status_at`, `login_status_from` and `login_status` in `crates/athena-agent/src/claude.rs`
  read `~/.claude/.credentials.json` and answer `Valid` or `Expired`. `AgentDriver::login_status` in
  `crates/athena-agent/src/lib.rs` has a default that answers `Valid`; `ClaudeCodeDriver` and the deferred driver in
  `crates/athena-cli/src/wiring.rs` override it. `Athena::login_gate` in `crates/athena-core/src/disk.rs` turns an
  `Expired` answer into the `LoginExpired` hold, text `environment: login expired`, with a marker of its own in the
  hold file. The gate is called before the reader (`go_job`, and the drain's retry read in
  `crates/athena-cli/src/drain.rs`) and at dispatch, before `dispatch_disk_gate`, with no time to run, so it asks
  only whether the login has already expired. It is called again before the planner, the producer (before the
  baseline build) and the verifier (before the replay), each with that stage's own time limit
  (`planner_timeout_s`, `producer_timeout_s`, `verifier_timeout_s`). A hold at dispatch or at a reader commits
  nothing. A hold at a later stage goes through `hold_for_login` in `crates/athena-core/src/run/close.rs`, built on
  the same `commit_hold` as the disk and slot holds: the records are committed with no outcome and no score, no
  candidate is built and no resume mark is written, so the job stays dispatched with no process and the next drain
  retries it. A resume mark an earlier stage wrote stays, so a hold before the verifier resumes at the verifier. The
  drain counts the hold as held, labels it `environment: login expired`, does not end the run and does not count a
  failure. The message tells the user to re-authenticate (log in to Claude Code again).
- **Limits:** The probe says `Expired` only when the login cannot renew itself: the access token's expiry is at or
  inside the asked time and the file holds no non-empty refresh token. A refresh token, a non-empty
  `ANTHROPIC_API_KEY` or `CLAUDE_CODE_OAUTH_TOKEN` in the environment (the agent child gets both when set), a missing
  file or field and text that is not JSON all answer `Valid`, so the driver's own refresh and the mid-run retry stay
  the fallback. The file location and the field names (`claudeAiOauth.expiresAt` in milliseconds and
  `claudeAiOauth.refreshToken`) are taken from the form Claude Code is known to write and are not verified against the
  pinned version; a login kept elsewhere is never held. A revoked refresh token is not visible in the file, so that
  case still shows as a 401 mid-stage. With the live stage limits of 86400 s, a login with no refresh token and less
  than a day left is held at the first stage; the hold clears when the user logs in again. A login that is valid now
  but ends inside a later stage's limit lets the reader run on each drain pass (the reader gate asks with no time)
  before the stage gate holds the retry again. The critic, later planning rounds, a producer send-back pass and a
  second verifier run are not probed again. Interactive `athena ask` and `athena retry` are not gated. Nothing is
  re-authenticated by Athena. The effect is not measured.
- **Alternatives:** Hold whenever the access token's expiry is inside the stage limit, whatever the refresh token:
  rejected, it holds almost every job under 86400 s limits and a held drain makes no call that could refresh the
  token, so the hold would feed itself. A trivial authenticated call as the probe: rejected, it costs money and
  time and cannot be tested without the real service. Treating an unreadable expiry as expired: rejected, it would
  hold every job on a host that keeps its login elsewhere. One probe inside the driver's `invoke`: rejected, it runs
  after a stage has started and would change the 401 path. A probe chosen by the driver's name: rejected, a test
  double that reports the name would read real credentials. Ending the drain at the first login hold: left as a
  follow-up, it changes the sweep rules of D214.
- **Tradeoff:** One local file read before each agent stage and before each reader call. The trait gains one default
  method.
- **Reversal cost:** Delete `login_status_at`, `login_status_from`, `login_status` and the trait method, the two
  overrides, `LoginExpired`, `login_gate`, `hold_for_login`, the gate calls in `crates/athena-core/src/run/mod.rs`, the
  drain's label and hold test, the tests, this entry and the changelog bullet. Expected share of past accepted
  readings newly refused, 0%.
- **Provenance:** Request 20261222-080628-pyjp, a retry of 20261101-163757-483n. Rule: an agent stage starts only
  when the login probe says `Valid`; when it says `Expired`, the job is held as an environment stop with a
  re-authenticate message, never failed, and no producer or other agent starts for that stage; the probe says
  `Expired` only for a login that cannot renew itself (no refresh token and an expiry inside the stage's time
  limit). Read: `claude.rs`, `disk.rs`, `run/mod.rs`, `run/close.rs`, `drain.rs`, `wiring.rs`. Ran:
  `cargo test -p athena-agent login_status`, `cargo test -p athena-core login_` and
  `cargo test -p athena-cli --lib login_`. Not measured: how often a stored login lacks a refresh token, and the
  effect on drains.

## D221 · A priority record is accepted for any open request that is not running: queued, read or interrupted

- **Status:** Accepted and built. Amends D122. Files: `crates/athena-core/src/reading.rs` (`set_priority`),
  `crates/athena-cli/src/main.rs`, `crates/athena-data/src/records.rs`, `crates/athena-core/src/hestia.rs`,
  `crates/athena-cli/src/drain.rs` (a comment), `docs/records.md`, `CHANGELOG.md` and
  `crates/athena-cli/tests/drain.rs`.
- **Case:** Job 20261222-194513-16t4 asked that `athena priority` move a request that was already read ahead of
  older high requests. Five design requests had been read and were each behind 72 older high ones. The command
  refused them: it took a priority record for a queued request only. This entry comes from the retry, job
  20261223-074351-4dzw.
- **Root cause:** D122 limited the record to a queued request and, in its alternative (f), rejected allowing it on
  any open job because "a read job is already planned and may be running, so only the queue is reordered". That
  reason does not hold. Plan and drain rebuild the order from the records on every pass (`Plan::build_improving`
  with `RealSteps::person_set` in `crates/athena-cli/src/drain.rs`), the drain queue lists read requests
  (`crates/athena-core/src/steward.rs`), and `JobRecords::priority()` already reads the latest priority record of a
  job in any state. A running job is separately protected by the registry check. Only the guard in `set_priority`
  and the text that repeated it kept a read request from being moved.
- **Decision:** `Athena::set_priority` accepts a job that is queued, read (proposed) or interrupted (dispatched).
  It refuses a declined, blocked or closed job, landed included, naming its state. It then cleans the process
  registry (`registry().reap()`, as `status`, `close`, `ask`, `retry` and drain do) and refuses a job that
  `Athena::running` still reports, with "running now". The reap makes an interrupted job whose process died count as
  not running. Nothing is committed on a refusal. The tier caps and the order within a tier (rung, then age) are
  unchanged, and a job given a priority by a person is never demoted. The help text of `athena priority`, the
  doc comment of the priority record, `docs/records.md` and the Hestia message now say "open request".
- **Limits:** A record on a read request takes effect on the next plan or drain pass. A read request whose stored
  reading fails the text checks stays out of the queue until `athena go`, whatever its priority. The Hestia
  backfill still reprioritises only queued requests. `athena hold` has the same registry gap as `set_priority`
  had and is left as it is. A job between two agent calls holds the job lock but has no registry entry, so it is
  accepted, as `athena hold` accepts it; the record changes no state.
- **Alternatives:** Accept any state: rejected, a closed or landed job is never worked, so a record would have no
  effect. Check `running` without a reap: rejected, a job interrupted by a container reclaim keeps a dead entry
  and would be refused as running when nothing runs. Also refuse a job that holds the job lock: rejected, `hold`
  checks the registry only and two guards would make the two commands disagree. A second command for read
  requests: rejected, it doubles the surface while the record already works in any state. Edit D122: rejected,
  the log is append-only.
- **Tradeoff:** `set_priority` may stop an orphaned process group and wait for it, which `status` and `close` already
  do. A Hestia backfill step on a queued job that a live reader is working on now fails with "running now"; the
  backfill runs again at each drain start and sweep.
- **Reversal cost:** Restore the queued-only guard in `set_priority`, the reworded texts, the tests and the
  changelog bullet, and drop this entry and its link. Adds no refusal; it refuses fewer requests than before. The
  effect is not measured.
- **Provenance:** Request 20261223-074351-4dzw, a retry of 20261222-194513-16t4, whose candidate was rejected for
  appending no decision about D122 and for a plan test with no older high requests. Rule: a priority record is set
  on an open request that is not running. D122 is the entry whose queued-only sentence and alternative (f) this
  entry changes. Read: `reading.rs`, `status.rs`, `store.rs`, `drain.rs`, `plan.rs`, `steward.rs`, `hestia.rs`,
  `docs/records.md`. Ran: `cargo test -p athena-cli --test drain`, `cargo test -p athena-core --lib a_priority`,
  `cargo test -p athena-cli --test backtest`. Not measured: the effect on plan order for real requests.

## D222 · A failing test that also fails on the base commit does not count against the job: the baseline run and a bounded re-run on the base excuse it, and each excusal is recorded

- **Status:** Accepted and built. Files: `crates/athena-data/src/records.rs` (`CheckRun::excused_tests`,
  `ExcusedTest`), `crates/athena-core/src/verify.rs` (`is_pre_existing`, `failure_split`, `record_excused`,
  `is_excused_failure`, the excusal finding), `crates/athena-core/src/checks.rs` (`rerun_plan`, `rerun_spec`,
  `excuse_by_base_reruns`), `crates/athena-core/src/run/checks.rs` (`Athena::base_rerun`),
  `crates/athena-core/src/run/mod.rs` (the one call), `crates/athena-core/src/reading/retry.rs` (tree retry),
  `crates/athena-core/src/status.rs` and `crates/athena-cli/src/display.rs` (the cross-job view),
  `docs/records.md` and `CHANGELOG.md`.
- **Case:** In the week to 21 December about five otherwise sound jobs were rejected because one test failed
  that also fails on the base commit, an intermittent build-folder test among them. Their verifiers said the
  failure was unrelated to the change. Sri on 21 December: "build all five", and, about checks that stop work
  landing, "I can't believe we have arbitrary checks which prevent work from landing". The baseline run and the
  per-test comparison already recorded that a test also fails on the base, and one run logged "baseline: test
  FAILED" on the base itself, but only a test in the single baseline run's list was excused.
- **Root cause:** `is_pre_existing` excused a failed check only when every failing test was also in the
  baseline's list for that check. One baseline run is one sample: a test that fails now and then on the base
  passed that run, so it was blamed on the change. Nothing measured the base again, and nothing recorded which
  tests were excused, so a test excused again and again could not be seen.
- **Decision:** (1) `CheckRun` gets an optional list `excused_tests` of `ExcusedTest { test, reason }`, written
  only when not empty and read as empty from an older record, so no record file, schema tag or `AnyRecord` case
  changes. (2) `is_pre_existing` also returns true when the check failed, names failing tests, and each one is in
  the baseline's list for the check or in `excused_tests`. The check-name rule for a check that names no test is
  unchanged. `failure_split` lists an excused name with the ones already failing on the base. (3) After the
  candidate's checks and before the verdict, `Athena::base_rerun` runs only the newly failing, named tests of a
  failed plain `cargo test` check again on a fresh snapshot of the base commit, at most 2 runs (`BASE_RERUNS`), for
  at most 20 names (`MAX_RERUN_TESTS`), each run capped at 3600 s (`RERUN_TIMEOUT_S`). A test that fails in a
  re-run is excused with the reason `failed when re-run on the base commit (re-run <i> of 2)`; one that passes in
  every re-run still blocks. A red check reused from CI is re-run the same way. The baseline's own failures are
  recorded by `record_excused` with the reason `also failed in the baseline run on the base commit`. (4) `judge`
  adds one Minor finding per check naming each excused test and its reason. Minor never blocks. (5) A fully
  excused check keeps the `PRE_EXISTING_NOTE` prefix, so the gate counts, the scope guard and the introspection
  still read it as not a cause. (6) `athena status` lists the tests excused in the most jobs (`excused_test_counts`,
  at most 10 rows), so a test that is always excused shows up as a problem of its own. (7) A rejected job whose
  only failed check is fully excused may retry from its candidate, and the retry brief does not carry that
  check's output (`qualifies_for_tree_retry`, `carry`): D117 and D128 read "every check passed" with an excused
  check counted as passed. The new candidate is still verified in full.
- **Limits:** The re-run is skipped, with a log line, when a failing name cannot be selected by name (a crashed
  binary's marker, a doc test, a CI marker such as `(log not read)`), when more than 20 tests newly fail, when the
  check is not a plain `cargo test`, and when it timed out or names no test; such a check blocks as before. Low
  disk, a wait for a build slot, a failed snapshot and a timed-out re-run are log lines, never a hold and never a
  failure, so the verdict is then what it was. A test missing on the base runs zero tests and is not excused. A
  test the change broke that also fails on the base for another reason in a re-run is excused; the reason names the
  re-run and the status view counts the jobs. The cost of a genuine failure is up to 2 extra builds of the base,
  not measured (an estimate is a few minutes to a quarter hour each). A required `ci` check on the job's pull
  request that is red still keeps the pull request from merging, and nothing in Athena re-runs CI; this entry
  leaves landing and CI as they are. The reading replay is still skipped when any check failed, an excused one
  included, as for a baseline-excused check before, because running it would add refusals. The in-loop run of
  the checks before the verifier does not re-run on the base.
- **Alternatives:** Infer flakiness from the baseline run alone: rejected, the intermittent case passes it.
  Re-run on the candidate tree: rejected, it shows a test is flaky and not that it fails on the base, and a test
  the change made flaky would be excused. Re-run the whole check: rejected, the filtered run avoids the test run
  of every other test. A third re-run: rejected, every genuine failure would pay a third base build. A sidecar
  record or a Verification-level list: rejected, the excusal belongs to the check and the verdict reads the check.
  A config key for the repeats: rejected, the governance files are out of scope and nothing reads such a key.
  A render function in `display.rs`: rejected, the text lives in `status.rs` with a test.
- **Tradeoff:** A job whose only failures are excused passes verification, so a flaky test no longer costs a
  rejection, while a genuine failure that passes on the base in every re-run costs up to two extra base builds
  and then blocks as before. A test excused only because it failed on the base is judged by one or two samples,
  so a rare flake can still block a job.
- **Reversal cost:** Remove the call in `check_and_verify`, `Athena::base_rerun` and the functions in `checks.rs`,
  the extended clause and the finding in `verify.rs`, the two lines in `retry.rs`, the status view and its print
  call, the field and its docs. Records already written with `excused_tests` need a build that reads the field.
  The change refuses fewer jobs, never more; the effect on real jobs is not measured.
- **Provenance:** Request 20261221-162257-84y5 ("Excuse tests that also fail on the base; record why"). Rule: a
  failing test that also fails on the base commit, or fails again in a bounded re-run there, does not count against
  the job, and each excused test is recorded with its reason. Read: `verify.rs` (`is_pre_existing`, `judge`),
  `checks.rs`, `run/checks.rs` (`baseline_checks`, `SnapExec`), `run/mod.rs` (`check_and_verify`), `records.rs`
  (`CheckRun`), `reading/retry.rs`, `status.rs`, `gate_counts.rs`. Ran: `cargo test -p athena-core --lib
  excused_test`, `cargo test -p athena-data --lib excused`, `cargo test -p athena-core --test refusal_corpus`.
  Not measured: the added build time of a genuine failure, how many past rejections this would have prevented,
  and the share of jobs whose pull request CI stays red after an excusal.

## D223 · The producer's list of decisions also finds an entry that names a file by its file name or a trailing part of its path; the base commit's file tree decides which names are ambiguous

- **Status:** Accepted and built; information only. Amends D219 in prose only: its Limits sentence that only a full
  path is found no longer holds, and the gate and the `[[governs]]` list are as D156 and D219 left them. Files:
  `crates/athena-data/src/decision_links.rs`, `crates/athena-core/src/run/checks.rs`,
  `crates/athena-context/src/briefs.rs`, `crates/athena-core/src/run/tests.rs`, `crates/athena-cli/src/decisions.rs`,
  `docs/decision-links.toml` and `CHANGELOG.md`.
- **Case:** Failure class behavior-change-leaves-contradicting-decision-record-caught-only-at-final-verdict (class
  20261104-153440-xf17), seen in seven jobs after D219 built a list from the log's citations. The introspections are
  20261104-153423-esay (job 20261010-225741-yvk0), 20261106-012825-ay9k (job 20261105-180339-w5h7),
  20261106-042756-h268 (job 20261102-223344-sqs9), 20261106-191104-tvy1 (job 20261106-185252-bhjf),
  20261108-010633-1v8s (job 20261108-004822-e16j), 20261217-223443-dqwx (job 20261215-091445-50y0) and
  20261223-052117-bpj8 (job 20261222-194513-16t4). In the last, D122 states a rule about the priority record and
  names `reading.rs` only by its file name, so the list gave the producer no decision to reconcile.
- **Root cause:** The producer's list of decisions about its files read only entries that cite a file by its full
  path, so a decision that names the file by its file name or a trailing part of its path was not shown, and a change
  that reverses it was found only at the final verdict. The log mostly names files by file name (`reading.rs`,
  `ontology.rs`) or by a trailing part (`run/checks.rs`); 29 lines of it cite a bare `reading.rs`.
- **Decision:** `citing_decisions_in(log, planned, tree)` and `decisions_for_in(links, log, planned, tree)` in
  `crates/athena-data/src/decision_links.rs` take the paths of the base commit's files. A backticked token names a
  planned path when it is a trailing part of it, cut at a `/` (so `reading.rs` and `run/checks.rs` both qualify),
  whose last segment holds a `.`, and no other file of the tree and no other planned path ends the same way. A
  trailing `:<n>` or `::item` is ignored as before. The tree decides what is ambiguous (`mod.rs`, `lib.rs`,
  `main.rs`, `checks.rs`, `reconcile.rs`), so no list of names is kept by hand; a top-level file equal to the token
  counts as another file, so `README.md` does not name `docs/README.md`. `CHANGELOG.md`, `docs/decisions.md` and
  `docs/decision-links.toml` stay unmatched, and an empty tree switches the form off. `citing_decisions` and
  `decisions_for` keep their signatures and call the new functions with an empty tree. `Athena::governing_decisions`
  reads the base commit's tree with `ls_tree` (an unreadable tree gives an empty one) and calls `decisions_for_in`.
  The producer's section says an entry cites a path in full or by a file name or trailing part that no other file
  bears, and that a shared name is listed only for an entry with the full path, so the producer searches the log for
  it. The match is advice: the planned full path is listed with `from_log` true, and `unreconciled` and the gate do
  not read it.
- **Limits:** A name or trailing part that another file bears is still found only when an entry gives the full path
  or a longer trailing part. A directory name such as `run/`, a help text or constant that no entry names, and a
  token for a file that was renamed or deleted are not matched. A heavily cited file gives a longer list (29 lines
  cite a bare `reading.rs`). The effect on producers is not measured. The verifier brief does not carry this section,
  so it is unchanged.
- **Alternatives:** A hand-kept list of ambiguous names (`mod.rs`, `lib.rs`, `main.rs`, `tests.rs`, `README.md`):
  rejected, it is another hand-kept list, the cause D219 named, and it still lists decisions about another file of
  the same name. Bare file names only: rejected, `run/mod.rs` and `gh/transport.rs` are cited by a trailing part and
  a file name is the one-segment case of the same rule. A check that holds a job for an unreconciled name-cited
  decision: rejected, the information can prevent the failure and a refusal needs a stated share. Backfilling
  `[[governs]]`: rejected, it repeats the hand-kept list.
- **Tradeoff:** One `ls_tree` call per job at dispatch, and a few more lines in the producer's section.
- **Reversal cost:** Delete `citing_decisions_in`, `decisions_for_in`, `token_names` and `ends_with_segments`, restore
  the call in `governing_decisions` and the section text, and remove the tests, the link, this entry and the
  changelog bullet. Expected share of past accepted readings newly refused, 0%.
- **Provenance:** Request 20261223-052144-av7k. Read: `decision_links.rs`, `run/checks.rs`, `run/mod.rs`,
  `briefs.rs`, `docs/decision-links.toml`, D122 and D163. Ran: `cargo test -p athena-data decision_links`,
  `cargo test -p athena-context governing_decisions`, `cargo test -p athena-core --lib the_producer_prompt_names` and
  `cargo test -p athena-cli decisions`. Not measured: the effect on producers.

## D224 · The reading is a draft: the producer may revise its file scope with a recorded reason, the verifier judges against the user's words and the final revised reading, and the reader runs on claude-fable-5-2 at medium effort with a tuned prompt

- **Status:** Accepted and built; refuses more in one case (a revision without a reason) and fewer in another (a
  changed path outside the deliverables that a revision with a reason covers). Files: `athena.toml`,
  `crates/athena-context/prompts/reader.md`, `crates/athena-cap-change/prompts/producer.md`,
  `crates/athena-cap-change/prompts/verifier.md`, `crates/athena-context/prompts/verifier.md`,
  `crates/athena-data/src/records.rs`, `crates/athena-context/src/outputs.rs`,
  `crates/athena-context/src/briefs.rs`, `crates/athena-core/src/reading.rs`, `crates/athena-core/src/run/mod.rs`,
  `crates/athena-core/src/run/producer.rs`, `crates/athena-core/src/run/verification.rs`,
  `docs/design/draft-reading.md`, `docs/system-facts.md` and `CHANGELOG.md`.
- **Case:** Request 20261221-162315-mpdr. The user, on 21 December: "build all five"; earlier, on roles and the model,
  "always keep the bitter lesson in mind. Models will only get better. Don't let out harness hobble Athena. The roles
  are kinda just there to make sure we're thinking of stuff" and "Too many questions should be tunable. It is just a
  prompt after all." On 21 December a fix was rejected because "the reading misread the request". The request cites a
  replay of 30 past requests in which the newest model at medium effort with a tuned reader prompt kept the user's
  goal on all 30 and avoided all 5 recorded misreads; that replay is the request's figure and was not rerun here.
- **Root cause:** The reader wrote the job's contract in one pass, including a guess at which files would change, and
  every later agent had to keep to it even when evidence showed a guess was wrong; jobs then failed on the guess. The
  contract was designed when a person approved each reading; unattended runs removed that person but kept the
  contract binding.
- **Decision:** (1) The reading is a draft. `Revision` (`what`, `reason`, `evidence`, `agent`, `paths`) in
  `crates/athena-data/src/records.rs` is stored on the candidate's `producer_report.revisions`, which is not written
  when empty, so every existing record reads and writes as before. The producer reports revisions in its structured
  output (`revisions`, `RevisionOutput`); Athena sets `agent` to producer. (2) A revision with a blank reason is
  refused where it is taken in (`take_in_revisions`, called by `redact_report`; the run prints "revision(s) dropped:
  no reason given"), and `AnyRecord::parse` refuses a stored candidate that holds one. (3) `scope_outside` widens the
  allowed paths with the paths of the revisions that have a reason and calls `outside_allowed_paths`; the producer
  loop and the close-time check both call it, still only for a reading with a limiting criterion. (4) The verifier's
  brief lists the revisions under the reading and, only when there are some, says the deliverables list and the
  revisions are the statement of scope; with none, every brief is as before. The change producer and verifier prompts
  and the generic verifier frame say the reading is a draft. (5) `models.reader` is `claude-fable-5-2`; `reader_effort`
  stays medium and `producer_allowed` is unchanged. The reader prompt is rewritten in place: split work only on
  evidence, a file list is a guess later agents may revise, record exceptions in assumptions, and send a follow-up
  question to the user in `question`.
- **Limits:** Only the producer has a channel to record a revision today; the planner and the verifier have none, and
  a verifier's remark goes in its findings. Only `paths` is checked by machine; a revision to a criterion or a check
  is text that the verifier reads. Revisions live on the candidate's report and not on the reading record, because a
  reading is written before any later agent runs; "readings later revised" counts jobs whose candidate report holds a
  revision. The introspection agent also runs on `models.reader` and its effort, so error reviews move to
  `claude-fable-5-2` too, and the `reader_usd` cap was set for the old model; a separate key is not built. The model was
  not run by the producer of this change: whether the installed Claude Code accepts `claude-fable-5-2` is unknown here,
  and the first reader run after landing is the check; the old model was not kept as a fallback. This job ran under
  the base Athena, which has no `revisions` channel, so the 12 paths it changed beyond the brief's deliverable list
  (the type, the output field, the check wiring, the brief and the compile-only literals) are recorded in its report
  and plan and not as revisions, and criterion 10 ("the deliverables are the only changed paths") was revised by the
  plan's file list. The misread-rejection and later-revised figures are zero until a producer reports a revision and
  were not measured on real records.
- **Alternatives:** A `revisions` field on the `Reading` record: rejected, nothing writes it after the reading, so
  the check could never fire. A new reading record written mid-job: rejected, the latest reading drives job state in
  status, drain and retry. A new record kind next to the correction: rejected, more arms for the same result. Adding
  `claude-fable-5-2` to `producer_allowed`: out of scope, the key limits producers only. Refusing every unlisted
  path: rejected, an unlisted path costs only forecast score today and most jobs would be newly refused.
- **Tradeoff:** The reader costs more per call on the newer model, not measured here; the first runs show the cost in
  the invocation records. The reader set has 13 tokens of headroom after the rewrite, the change verifier set 3.
- **Reversal cost:** Remove `Revision`, the field, `RevisionOutput`, the three functions in `reading.rs` and the
  calls, restore the prompts and `models.reader`, and drop this entry. Expected share of past accepted readings newly
  refused, 0%: no existing candidate carries a revision.
- **Provenance:** Request 20261221-162315-mpdr. Read: `athena.toml`, `reading.rs`, `verify.rs`, `records.rs`,
  `outputs.rs`, `briefs.rs`, `run/mod.rs`, `run/producer.rs`, `run/verification.rs`, `introspect.rs`,
  `tests/model_roster.rs`, `tests/budgets.rs` and `docs/decisions.md`. Ran: `cargo test -p athena-data --lib revision`,
  `cargo test -p athena-core --lib revision`, `cargo test -p athena-core --test model_roster`,
  `cargo test -p athena-cli --test budgets`. Not run: the model `claude-fable-5-2`. Not measured: misread rejections
  or revised readings on real records, and the reader's cost on the new model.

## D225 · A reading made again keeps its approval when its capability, class of work and acceptance criteria are the same; the guessed file list is ignored, and a difference is named when the re-read is held

- **Status:** Accepted and built; refuses more in one case (a re-read whose criterion changed but whose file list did
  not, which the base code accepted) and fewer in another (a re-read whose file list changed alone, which the base
  code held). Amends D202 in prose only: its sentence "a flag caller whose new reading has the same scope goes on"
  stands, and what counts as the same scope changes here. Files: `crates/athena-core/src/reading.rs`,
  `crates/athena-core/src/run/mod.rs`, `crates/athena-core/src/run/pin.rs`, `crates/athena-core/src/steward.rs`,
  `crates/athena-cli/src/drain.rs`, `crates/athena-context/src/briefs/reader.rs`, `docs/design/job-planning.md` and
  `CHANGELOG.md`.
- **Case:** Introspection 20261223-181918-z517 and intervention 20261223-181910-xh9v. After a landing changed
  `athena.toml`, two approved urgent requests (20261221-162257-84y5 and 20261221-162303-2f9c) were read again. The
  goal and the criteria were the same and only the guessed file list differed, and the drain passed both over until
  a person ran `athena go`. The person who asked had already said to build them. Every landing that changes a setting
  bearing on a reading (D38) could do the same to each request still waiting. Neither job is redone here.
- **Root cause:** `same_scope` in `crates/athena-core/src/reading.rs` compared the deliverables (path and action)
  and never the criteria. The file list is the reader's guess and varies between two faithful readings of one
  request, so a faithful re-read looked like a change and was held, while an unfaithful re-read that kept the same
  files went on. This settles the introspection's open question: the rule is the comparison, not a blanket hold of
  every re-read.
- **Decision:** (1) `scope_differences(old, new)` returns what differs among three things: the capability (a decline
  has none, so it never matches), the class of work and the acceptance criteria. Criteria compare as a list of kind
  and text, with runs of whitespace collapsed, in any order. Deliverables, title, summary, probabilities and
  forecasts are ignored. `same_scope` is true when the list is empty. (2) A criterion that starts with
  `LIMIT_CRITERION_PREFIX` is left out of both sides: code health writes it and replaces it on every reading of a
  structural pass (`apply_fresh_criteria`), so a moved number is no change of scope, whether the re-read came from a
  measure, a configuration change or both. (3) `dispatch` and `steward::reread_changed_scope` use the full
  comparison, so the config-change path and the list of what the drain works agree. When a flag caller holds a
  re-read, `dispatch` prints which of "capability", "class of work" and "criteria" differed, and the drain's reason
  for the held item (outcome `needs accepting`) says "differs in: ..." from the same function over the job's last
  two stored readings. (4) `read_again_after_misread` compares capability and class of work only, not criteria:
  the reader was told it misread, and the retry reads with no earlier readings, so its criteria and file list are
  expected to change. The plan critic still judges the new job and a job is read again once only, so this path holds
  fewer re-reads than before, never more, and it is a deliberate change from D202's "same scope". (5) The reader
  brief's "Earlier readings" section asks the reader to keep the criteria of the latest earlier reading word for
  word unless the request, a reply or the rules and settings now in force call for a change.
  Exits of `dispatch`'s re-read branch: same scope and flag caller, the new reading is accepted and the job runs
  (`accepted_reading` is the new number); a flag caller with a difference, `GoResult::Reread`, the job stays proposed
  and the drain lists it as `needs accepting`; a user caller, `GoResult::Reread` as before; a reader error, no new
  reading and the old reason; the drain killed after the re-read commit, the next drain applies the new rule to the
  two stored readings and runs a same-scope one.
- **Limits:** The reuse instruction is prose, and the model may not follow it; the comparison is the mechanism that
  holds a reading that drifted. A reader that rewords a criterion, or changes punctuation or case, is held and a
  person runs `athena go`: a false hold is safe, a false acceptance is not. How often a reader keeps its criteria
  word for word is not measured. A reader-written criterion that starts with the limit prefix is ignored by the
  comparison, as `apply_fresh_criteria` already treats it as code health's. The test fixtures whose later reading
  differed only in its file list now differ in a criterion (`steward.rs`, `tests/drain.rs`) or in the class of work
  (`run/tests.rs`), with the same assertions; those tests guard the hold path, which still exists. No interactive
  `athena go`, reader error or decline carries an approval over. Which settings invalidate a reading (D38) is
  unchanged.
- **Alternatives:** A new record or job field for the carried approval: rejected, the accepted reading number
  already follows the acceptance and a record needs an allow-list entry. Comparing capability and class only
  everywhere: rejected, a changed criterion must be held. Comparing the deliverable paths but not their actions:
  rejected, the path is the guess. A fuzzy or model-based comparison of criteria: rejected, a gate that varies
  between runs. Editing the reader prompt: rejected, it has 13 tokens of headroom and prompts are outside this job.
  Comparing criteria in the misread path as well: rejected, it would hold nearly every corrected misread.
- **Reversal cost:** Restore the deliverable comparison in `same_scope`, the single-argument `dispatch` check, the
  drain reason and the brief paragraph, and drop this entry. Expected share of past accepted readings newly refused
  by the reading rules: 0%, the rule compares two stored readings and refuses none.
- **Provenance:** Introspection 20261223-181918-z517 (prevention: carry the approval over when the goal, criteria and
  deliverables match, hold and say what changed otherwise) and intervention 20261223-181910-xh9v; proposal
  20261224-010045-rarm. Read: `reading.rs`, `run/mod.rs`, `run/pin.rs`, `steward.rs`, `drain.rs`,
  `tests/drain.rs`, `briefs/reader.rs`, `code_health.rs` and `docs/decisions.md` (D38, D202). Ran:
  `cargo test -p athena-cli --test drain`, `cargo test -p athena-core --lib` on the changed tests and
  `cargo test -p athena-context --lib reader_brief`. Not measured: how often the reader keeps its criteria on a real
  re-read.

## D226 · The error review links a repeated cause to the job that fixed it, counts only the jobs that ran after that fix, and files nothing for a fixed cause with no later job

- **Status:** Accepted and built; files fewer root-cause requests (a fixed cause that a late write-up of an old job
  used to reopen) and reports a real recurrence as "the fix did not work". Files:
  `crates/athena-core/src/hestia.rs`, `crates/athena-core/src/scope_guard.rs`, `crates/athena-core/src/status.rs`,
  `crates/athena-core/src/learning.rs`, `crates/athena-cli/src/display.rs`,
  `crates/athena-core/tests/refusal_corpus.rs`, `docs/design/hestia.md` and `CHANGELOG.md`.
- **Case:** Request 20261221-021242-9tde. Five introspections of one cause (about five jobs) had no landed citing
  request: 20261110-124254-zegf and 20261110-151108-70nx were rejected, 20261110-163344-3gaa ("try again on" the
  second) was rejected, and the fix landed as retry job 20261219-220502-jmrc ("try again on" 3gaa) on 20 December.
  The citing request 20261110-174034-7xwj was then closed as "superseded: the work it asks for landed as job
  20261219-220502-jmrc". Two of the five introspections, 20261214-205158-hn30 and 20261215-184528-xh9x, were written
  on 14 and 15 December about early-November jobs (20261108-083542-0bkk and 20261109-095039-c6ce). The review found
  no landed citing request and filed the cause again at 02:12 on 21 December. The user asked why something that was
  fixed is pointed to again. Job 20261221-162303-2f9c, the first attempt at this change, was rejected: its fix link
  followed only a landed citing request, compared the time an introspection was written, and one cited id made a
  request the fix of the whole cause.
- **Root cause:** `addressing_request` in `crates/athena-core/src/hestia.rs` took any landed request whose text held
  one id of the cause as the cause's remedy, and compared its landing with the time of the newest introspection. Fixes
  land through "try again on" retries and the scope guard's superseded close as often as through the citing request,
  so the link was missing; an introspection's time is when the failure was written up, not when the job ran; and one
  cited id said nothing about which cause the request was filed for.
- **Decision:** (1) A request is filed for a cause when it cites at least one of the cause's introspection ids and they
  are a strict majority of all introspection ids it cites. (2) The fix of a cause is the latest landed job reached from
  such a request: the request, the jobs that retry it or retry those (`reading::retried_job`), or the job its
  superseded close names (`scope_guard::SUPERSEDED_PREFIX`; `superseded_why` writes the text and `superseded_job` reads
  it back, so writer and reader share one format). The landing time is that job's own outcome time; a later landing
  replaces an earlier one. (3) A sighting counts against the fix only if the job it describes ran after the landing:
  the job record's dispatch time, else the time in its id, else the introspection's own time. (4) `REPEAT_JOBS` and
  `is_open` use the distinct jobs of those sightings once a fix exists. (5) The review, run on a recorded
  introspection of a cause with a fix, queues nothing when fewer than two such jobs show it and prints one `hestia`
  line naming the fixing job. With two or more, it queues one high request that says the fix did not work, names the
  fixing job and cites only the later introspections; `athena status` prints the same wording and the fixing job.
  (6) A request a person closed still blocks filing, now until a sighting after the close; the scope guard's superseded
  close is not a person's close. The gate review keeps its old walk (`Scope::Gate`).
  Exits of the changed review: a recorded introspection that is not a case, or whose cause is not yet in two jobs,
  does nothing as before; a fixed cause with fewer than two jobs after the fix prints the line and writes nothing, and
  `athena status` does not list it; a fixed cause with a recurrence and an open or person-closed request does nothing;
  a fixed cause with a recurrence and no request queues one request; records that cannot be read, or a request text the
  boundary refuses, print "the error review could not run" and write nothing, and the next review or the backfill
  reaches the same plan. The backfill skips a fixed cause with the reason "request <fix> has landed; it fixed the cause
  and no job that ran after it shows it".
- **Limits:** The check reads the records; Hestia does not build or run tests on the current code. The citing rule is a
  heuristic: a request for one cause that cites more ids of another is not read as that cause's fix. An open retry job
  is not an open request (its text cites no id), so a filing is still possible while it runs. A job that ran across the
  landing counts as before it, which files less. The tests rebuild the 21 December shape from the recorded ids and
  outcome times, with request texts written for the test. One existing assertion changed by design: after a
  landing, one newer write-up of an older job no longer reopens the cause (`a_landed_request_stops_addressing_a_cause_that_recurs_after_the_landing`
  now needs two jobs that ran after it). No stage speed-up is claimed: the effect is fewer filed jobs.
- **Alternatives:** Requiring at least two jobs of the cause among the request's cited ids: rejected, it drops a person's
  one-id request, which is a real fix. Treating any request that holds one id as the fix (the old rule): rejected, it is
  the reported fault. Reading the superseded close as a person's close in the cause walk: rejected, it hid the job the
  close names. Editing `closed_by_person` for every caller: rejected, the gate review has no fix link. Copying the walk
  into a second function: rejected, two loops drift. A new record for the link: rejected, the links are in the records
  already and a new record needs schema work. Running a build and the tests in the review: out of scope.
- **Reversal cost:** Restore the landed-request branch for the cause walk, drop `fixed_by` and `after_fix` and the
  recurrence text, and drop this entry. Expected share of past accepted readings newly refused by the reading rules: 0%
  (a new accepted case in `tests/refusal_corpus.rs` holds the new request lines).
- **Provenance:** Sri's request of 21 December ("build all five") and the question in the request that retried
  20261221-021242-9tde: if something was fixed, why is it getting pointed to again. Records read: requests and outcomes of
  20261110-124254-zegf, 20261110-151108-70nx, 20261110-163344-3gaa, 20261110-174034-7xwj, 20261219-220502-jmrc and
  20261221-021242-9tde, and the verifier's findings on 20261221-162303-2f9c. Each rule was checked against the recorded
  case: the citing rule against the shape of 20261221-021229-yfvy (one id of this cause among three of another), the
  retry line against 20261110-163344-3gaa and 20261219-220502-jmrc, the superseded close against 20261110-174034-7xwj,
  the job-date boundary against 20261214-205158-hn30 and 20261215-184528-xh9x, the pre-filing check against
  20261221-021242-9tde, and a person's close against the existing close tests. Ran: `cargo test -p athena-core --lib hestia`,
  `cargo test -p athena-core --lib scope_guard`, `cargo test -p athena-core --test refusal_corpus` and
  `cargo test -p athena-cli display`. Not measured: how many filings the rule avoids in future.

## D227 · The steward runs a weekly design review: at most three design-level requests, queued as its own, with evidence; D08 and D169 stand

- **Status:** Accepted and built. Files: `crates/athena-data/src/roles.rs`, `crates/athena-data/src/records.rs`,
  `crates/athena-core/src/steward.rs`, `crates/athena-git/src/lib.rs`, `crates/athena-git/src/snapshot.rs`,
  `crates/athena-cli/tests/steward.rs`, `docs/design/roles-and-ladder.md`, `docs/decision-links.toml` and
  `CHANGELOG.md`.
- **Case:** As stated by Sri in the request (figures not re-measured here): from 14 to 21 December, 51 jobs ran; 21
  failed or were rejected, $149 of $430; the person running Athena stepped in by hand about 90 times, 35 of them to
  merge job records back after a landing; restart recovery got seven separate patches; flaky tests sank about five
  jobs; one failure cause was filed 9 times. Design notes for several of these existed and were never built. Athena's
  own code-health review saw none of it: it counts landings by a commit tag that squash merges drop (`code_health.rs`
  greps `Athena-Job:`) and found 0 commits on main since 14 December. The pattern was found by reading the week's
  history by hand.
- **Root cause:** Nothing in Athena reads the week as a whole. The steward read job records and the subjects of the
  last commits, never the files a commit changed, so it could not see that one area was patched again and again; and
  each failure got its own fix request, so the design fact under a pattern was never asked for.
- **Decision:** (1) **No new role.** The review is a pass of the steward: the role moves to version 4, with the review
  in `STEWARD_PROMPT` (one sentence, and some older wording shortened to pay for it, since the steward's prompt set is
  held to 600 estimated tokens) and in the brief (`crates/athena-core/src/steward.rs`, `brief`, where the detail
  lives); no record type, prompt file or config key is added. Sri asked that it be part of a named agent, and that it feed into Athena and not to him.
  (2) **Its requests are the steward's own, on the Implementation rung.** A review request is kind `repeated-failure`
  with a key starting `review:`, at a rung the role may change, with no brief; it is queued on the `steward` channel
  and built as any other job under the checks and the verifier. Nobody is asked. Kind is enforced in code: any other
  kind would be recorded as a proposal, and a proposal with no brief inside the limit is also approved by the drain
  (`open_proposals`, `in_limit`), which would build one finding twice. (3) **At most three per review**
  (`MAX_REVIEW_REQUESTS`), counted over the items that could queue: a key already recorded or repeated in the report
  takes no slot and is rejected with a reason; the fourth is rejected with a reason naming its key and "at most 3". A
  request cites at least two jobs (the existing floor); Athena writes them into the request as an `Evidence:` line
  before the 4000-character check, so a finished request is within the limit. A request that says "follow up" or
  "depends on" a job is refused with a reason, as the reading would refuse it. (4) **Two triggers**, in code constants.
  Weekly: 7 days since the last review. Area: one area is in at least 8 commits since the last review (at most 7 days),
  the log holds at least 40 earlier commits, and the area's share of the window's commits is at least 2 times its share
  of the earlier ones. An area is a production Rust file under `crates/*/src/` or `xtask/src/` (not a test file) or
  the module directory below `src/` that holds it. The last review's time is a file in the state directory
  (`steward-last-review`), written when the review is claimed, before the model runs. The first look only writes it.
  (5) **The source is the log of main with changed files.** `GIT-LOG.txt` lists the last 200 commits on the
  first-parent chain with commit time, subject and changed paths, from `athena_git::snapshot::visible_history`, the
  function that now also writes `HISTORY.txt`, so paths hidden from agents (`records/`, `athena-exclude`) stay hidden.
  The count is of changed files, not of a commit tag. (6) **How it is judged.** Whether repeat patching in the named
  areas falls afterwards. Each review lists the earlier review requests and asks for the patch count since each, and
  whether it fell, as a recorded `review-outcome:<area>:<request-date>:<review-date>` item above the limit with no
  brief, so it queues nothing and is listed nowhere.
  Exits: the first look on a state directory seeds the time and starts a normal run; a time in the future starts
  nothing; an unreadable log leaves only the weekly trigger; a failed model call keeps the claimed time, so the review
  window is lost and `steward-error.txt` says why; a review item whose key is already recorded is rejected; a
  `review:` key in a run that is not a review is rejected.
  Amends D08 in prose only: D08 was checked for the `crates/athena-git/src/snapshot.rs` change and stands. The change
  moves the commit list of `history_text` into `visible_history`, which `history_text` prints as before; the snapshots,
  their throwaway repositories and the candidate build are untouched, and `HISTORY.txt` is unchanged.
  Amends D169 in prose only: the steward is now version 4. The brief routing D169 describes (a brief decides first,
  then the ladder) is unchanged, and a review item takes the no-brief path.
- **Limits:** The area trigger is a proxy: a pattern that spans files and crates (restart recovery) may never rise in
  one file or module directory, so the weekly trigger is the backstop and the model groups areas from the file lists. A
  flat count was rejected because it would fire on the busiest files: on 18 to 24 December `drain.rs` was in 11 of 33
  commits against 29 of 167 before (read from `HISTORY.txt`), 1.9 times its usual share, so it does not fire. The
  first review on a state directory comes 7 days after the first finished job there. **Prose-only:** that the model
  names the right area and design fact, that it counts the patches since an earlier request without error, and that
  it does not restate a cause the error review already files (the brief lists those causes; no code compares a cause
  with a design fact). The code-health review's landing count is not fixed here; it is a likely first request the
  steward queues.
- **Alternatives:** A new role: rejected, Sri asked for a named agent. A new queue channel: rejected, the drain and
  the improvement turn read `steward`. A rung above the limit with a brief for Sri: rejected, he asked not to be
  sent them. A flat count of commits to one file: rejected, above. Counting by commit subject words or the
  `Athena-Job:` trailer: rejected, squash merges drop it. A time rate against the older log: rejected, the log has a
  gap between 16 November and 14 December. A prompt-only cap: rejected, prose is not enforced. Config keys for the
  numbers: rejected, `athena.toml` and `defaults.toml` stay as they are. The raw `git log --name-only`: rejected, it
  would show hidden path names to the steward.
- **Reversal cost:** Low. Remove the review section of `brief`, `claim_review`, `validate_items_for`'s review rules
  and the `visible_history` call for `GIT-LOG.txt`, return the role to version 3 and drop this entry. Requests already
  queued stay ordinary jobs. Expected share of past accepted readings newly refused by the reading rules: 0% (no
  reading rule changed).
- **Provenance:** Sri, 21 December: "build all five"; about this pass, "Can this be part of one of the named agents?";
  and then "Don't send it to me. It should feed into Athena". The figures in the case are the request's, stated and
  not re-measured. Read: `crates/athena-core/src/steward.rs`, `crates/athena-data/src/roles.rs`,
  `crates/athena-git/src/snapshot.rs`, `crates/athena-core/src/reading/topics.rs`, `crates/athena-core/src/hestia.rs`,
  D08, D169. Ran: `cargo test -p athena-core --lib steward`, `cargo test -p athena-git`,
  `cargo test -p athena-data` and `cargo test -p athena-cli --test steward`. Not measured: whether repeat patching
  falls after the requests are built.

## D228 · The planner and the critic may read the job's evidence snapshot, read-only, and their briefs say it is there; D08 is checked and stands

- **Status:** Accepted and built. Files: `crates/athena-core/src/reading.rs` (`evidence_for`, used by `agent_spec`),
  `crates/athena-core/src/run/planning.rs`, `crates/athena-core/src/run/mod.rs`,
  `crates/athena-context/src/briefs.rs` and `crates/athena-context/src/briefs/planner.rs`
  (`planning_evidence_section`, `planner_brief_with_evidence`, `critic_brief_with_evidence`),
  `crates/athena-agent/src/policy.rs`, `crates/athena-agent/src/lib.rs`, `crates/athena-core/src/snapshot.rs`,
  `crates/athena-core/src/run/tests.rs`, `docs/system-facts.md`, `docs/design/job-planning.md` and `CHANGELOG.md`.
- **Case:** Sri asked whether job planning is worth its cost. As the request states (figures not re-measured here): since
  1 December, 21 planned jobs were rejected at the final review, and in five of them the plan did not fit the real cases
  the request was about: 20261108-083542-0bkk, 20261216-154309-22ad, 20261219-070243-0nmx, 20261220-154258-6zfy and
  20261221-162303-2f9c. The verifier found each mismatch by reading Athena's own records. The five jobs are evidence
  only; none is retried here and none of their candidate work is kept. Job 22ad, read in this job's evidence snapshot:
  its request cited introspections of the refused landing push to the owner's working branch
  (`records/introspections/2026-12/20261215-153708-4ptf.json` says the local branch ended up 4 commits ahead and 2859
  behind the remote, and `records/introspections/2026-12/20261216-154250-j0wq.json` says GitHub refused the landing
  push to the working branch with HTTP 403). The plan probed the `athena/<job>` branches of stacked jobs instead. The
  critic's round 1 (`records/jobs/2026-12/20261216-154309-22ad/critique-1.json`, verdict revise) said the plan did not
  cite the 403 text of the six introspections to show the refusals were credential-wide; the critic accepted the plan in round 3
  (`records/jobs/2026-12/20261216-154309-22ad/critique-3.json`, verdict accept). The verifier's blocker (`records/jobs/2026-12/20261216-154309-22ad/verification.json`, finding 1) says the introspections
  name the refused push as the working branch and that the probe would have passed on the recorded landing; its third
  finding says D198 called the refusals unreadable when they were in the evidence snapshot. The rejection is also
  recorded as `records/introspections/2026-12/20261217-004300-fbh3.json`, which says the reading was never checked
  against the recorded failures it was meant to prevent.
- **Root cause:** `agent_spec` gave the evidence directory (`Policy::evidence` and the hook's read directories) only
  to the producer and the verifier, and the planner and critic briefs never named it. The snapshot is written at
  dispatch, before planning runs, so the records existed on disk; the two roles that decide what a job builds could not
  reach them, and they planned and reviewed on invented examples and agreed with each other.
- **Decision:** One helper, `Athena::evidence_for(job, role)`, returns the job's evidence directory for the producer,
  verifier, planner and critic when it exists. `agent_spec` takes both the policy field and the read directories from
  it, and both planning rounds take the path for the brief from it, so the policy and the brief cannot disagree. A
  planning-specific brief section (`planning_evidence_section`, after the reading and the system facts) names the path;
  says it holds `records/`, `landings/` and `history.json`; says to read the real cases before planning (the critic: to
  check the plan's claims about real cases against them); says the tools are Read, Grep and Glob only, so there is no
  `status --snapshot` run; says it is read-only and that the working copy still has no `records/`; and says to cite
  files in it by the path inside it, not the machine path. `planner_brief` and `critic_brief` keep their signature and
  text; the `_with_evidence` functions with no path return the same text. `planning_grant` is unchanged: Read, Grep
  and Glob, no writes. Both briefs go to the agent only, and no stored brief for either role exists, so no
  placeholder is stored. A missing directory gives the old behavior (no field, no read directory, no section).
  Exits of the planning rounds are unchanged: only the inputs of the two agent calls change. D08 was checked: it
  governs `crates/athena-git/src/snapshot.rs` and `run/candidate.rs`, and neither is touched.
- **Limits:** This gives the roles the information; it does not make them use it, and it does not claim to prevent
  the five rejections. The planner and critic may read a lot, so their tokens and time can rise; the caps
  (`planner_usd`, `critic_usd` and the timeouts) are unchanged. No saving is claimed. Whether planned jobs are still
  rejected for not fitting the real cases, and what planning costs per landed job before and after, is for the person
  running Athena to read from the records (jobs, critiques, invocations); nothing here measures it. The roles'
  working copy still has no `records/`, so a plan cannot be checked for real cases from the working copy alone.
  **Prose-only:** that the planner reads the records and plans from them, and that the critic checks the plan's claims
  against them.
- **Alternatives:** A separate `plan_evidence` field in `Policy`: rejected, the documented meaning of `evidence` (a
  directory outside the snapshot that may be read, never written) already fits. Copying the records into the planner's
  working copy: rejected, it contradicts the system fact that the working copy has no `records/`, makes them
  writable, and lets them leak into the plan's file list. Adding the section to `planner.md` and `critic.md`:
  rejected, the planner prompt set has 12 tokens left. Reusing the producer's `evidence_section`: rejected, it tells
  the reader to run a cargo command that the planning grant refuses. A new field on `PlannerInputs` and
  `CriticInputs`: rejected, every constructor would change; the wrapper functions avoid that. A status section that
  counts planned jobs rejected for not fitting real cases, a rule that classes old rejections, a check that refuses a
  plan that cites no real record, and a gate or marker: all rejected, because Sri's reply left the before-and-after
  measurement to the person running Athena, and the cause is missing access, not a missing refusal.
- **Reversal cost:** Low. Make `evidence_for` return the directory for the producer and the verifier only, and drop the
  two `_with_evidence` calls in `planning.rs` and this entry. No record, config key or file format changes. Expected
  share of past accepted readings newly refused by the reading rules: 0% (no reading rule changed).
- **Provenance:** Cause: the planner and critic had no reach to records (above). Sri's reply to the first reading left
  the before-and-after measurement to the person running Athena, so no report in `athena status`, no rule that classes
  old rejections, and no new check, gate or marker is added. The request's figures are as stated, not re-measured.
  Read, in this job's evidence snapshot: `records/jobs/2026-12/20261216-154309-22ad/verification.json`,
  `records/jobs/2026-12/20261216-154309-22ad/critique-1.json`,
  `records/jobs/2026-12/20261216-154309-22ad/critique-3.json`,
  `records/introspections/2026-12/20261217-004300-fbh3.json`,
  `records/introspections/2026-12/20261217-052134-yebb.json`,
  `records/introspections/2026-12/20261215-153708-4ptf.json` and
  `records/introspections/2026-12/20261216-154250-j0wq.json`. Read in the code: `reading.rs` (`agent_spec`),
  `run/planning.rs`, `run/mod.rs` (the snapshot is written before `plan_round`), `briefs.rs`, `briefs/planner.rs` and
  `policy.rs`. Ran: `cargo test -p athena-agent evidence`, `cargo test -p athena-context evidence`,
  `cargo test -p athena-core planner_and_critic_get_the_evidence_snapshot_in_policy_and_brief`,
  `cargo test -p athena-core the_planner_and_critic_may_read_the_22ad_introspection_naming_the_refused_branch`,
  and with the old role filter put back for a moment, both of those core tests failed.

## D229 · The fails-without run builds the reverted copy in its own directory, `target/revert`, so the verifier's build can never take its output as current; D46 is checked and stands

- **Status:** Accepted and built. Files: `crates/athena-core/src/run/checks.rs` (`revert_build_dirs`, `demonstration_runs`,
  `demonstration_records`), `crates/athena-core/src/run/tests.rs`, `docs/design/agent-and-build-slots.md` and `CHANGELOG.md`.
- **Case:** Jobs 20261222-074302-h6at and 20261221-171507-ev3j were rejected because the verifier's build ran the reverted
  code. Job 20261224-213702-bqtv tried to fix it with a `cargo clean` of the workspace crates after the reverted run; its
  test passed on the producer's machine and printed `base` in the recorded `cargo test --locked` check (the record holds
  the panic text: left `Some("base")`, right `Some("candidate")`), and the job was rejected.
- **Root cause:** The reverted run and the verifier's build used one build directory, `<job_dir>/target/verify`. The
  verifier's snapshot is made before the reverted run (`run/mod.rs`, then `verification_stage`), so the candidate's sources
  are older than the output the reverted build wrote. A build in the shared directory can take that output as current.
  Cleaning after the fact depends on cargo's freshness rule and on the environment the clean ran in; neither is under
  Athena's control.
- **Decision:** The reverted run builds in `<job_dir>/target/revert`. `revert_build_dirs` points every build-directory
  variable the Side::Verify environment holds (`CARGO_TARGET_DIR`, `CARGO_BUILD_TARGET_DIR`) at that directory and runs
  `check_build_dirs` again, so the path stays inside the job directory (D46). A variable the environment does not hold is
  not added. `demonstration_records` removes `target/revert` before the run (a killed run may have left it) and after it on
  every path. Nothing is cleaned from `target/verify`, and no `cargo clean` runs on this path. The reverted command starts
  from the environment `run_check` gives it (cleared, then the job's map), so nothing it inherited can change where it
  builds. What the tests assert: the new test `the_verifier_builds_the_candidate_after_a_fails_without_run_built_the_reverted_copy`
  runs the real job path with real cargo and finds that the reverted build ran in `<job_dir>/target/revert` and printed
  `base`; that a stand-in third-party file placed in `target/verify` is still there when the verifier starts; that no path
  containing the crate's name is in `target/verify` before the verifier's own build; that `target/revert` is gone; and that
  the verifier's `cargo run` exits 0 and prints `candidate`. With the redirect taken out the test fails on the reverted
  build's directory. The unit test `the_fails_without_run_redirects_every_build_directory_variable_it_holds` asserts the
  override for each variable, for both and for none.
- **What made the first attempt's test print `base` in the recorded check: not determined.** The record has only the
  panic line. `.github/workflows/ci.yml` sets no `RUSTC_WRAPPER` or build variable for the test job (the xtask build step
  sets only `CARGO_TARGET_DIR`), so no inherited setting found there explains it. What is known from the record: the old
  test's directory assertion looked only at `alpha-*` entries in `deps` and `.fingerprint`, and then ran
  `debug/alpha` after `cargo build` without checking the build's exit status. A failed verifier-side build, a surviving
  `debug/alpha` binary and leftover `debug/incremental/alpha-*` output could each print `base` with that assertion
  passing. This design does not depend on which one it was: the reverted run writes nothing under `target/verify`, and the
  new test checks the build's exit status, walks the verifier's directory at any depth, and reads the files cargo wrote.
  The fixture commits `Cargo.lock` and the repository's `rust-toolchain.toml` and uses `--locked --offline` in both builds,
  and the verifier's cargo starts with `env_clear()` and the verifier's own map, so the test does not read the process
  environment.
- **Limits:** The demonstration's cold build no longer warms `target/verify`, so the verifier's first build there compiles
  dependencies itself when no earlier command built them. No test asserts the cost; the whole workspace's cold build took
  1m 12s in the fails-without-1 run recorded in `records/jobs/2026-12/20261224-213702-bqtv/verification.json`.
  The baseline run builds in `target/verify` before the verifier's snapshot is made, and the base re-run drops its slot link
  after one command. That is read from the code, not asserted by a test, and those stages are unchanged.
  `clean_workspace_output` still runs `cargo metadata` and `cargo clean -p` with the inherited environment where checks use
  it (`SnapExec` and the loop replay); it is not on the demonstration path and is not changed here.
- **Alternatives:** Keep `cargo clean -p` after the run with the job's environment: rejected, it is the design that failed
  in the recorded check for a cause nobody found, and cargo's freshness rule would still decide the result. Delete the
  whole `target/verify` after the run: rejected, it forces a full rebuild. Touch the verifier snapshot's files to make them
  newer: rejected, it rests on file times and the snapshot is write-locked while the verifier runs. A `Side::Revert`
  variant for the `{side}` template: rejected, a template without `{side}` would silently share the verifier's path.
  Copying third-party output into `target/revert`: not shown cheap or safe, and not measured.
- **Reversal cost:** Low. Drop the `revert_build_dirs` call and the two removals in `demonstration_records`, and this entry.
  No record, config key or file format changes. Expected share of past accepted readings newly refused by the reading
  rules: 0% (no reading rule changed).
- **Provenance:** Cause: the reverted build and the verifier's build shared `target/verify` (above). Jobs 20261224-213702-bqtv
  (the clean-based attempt, rejected; its CI failure is the case above), 20261222-074302-h6at and 20261221-171507-ev3j
  (rejected with the verifier's build running the reverted code; neither is re-judged here). Read, in this job's evidence
  snapshot: `records/jobs/2026-12/20261224-213702-bqtv/verification.json`. Read in the code: `run/checks.rs`
  (`demonstration_records`, `demonstration_runs`, `SnapExec`), `run/mod.rs` and `run/verification.rs` (the order of the
  snapshot and the demonstration), `athena-agent/src/env.rs` (`BUILD_DIR_VARS`, `check_build_dirs`),
  `crates/athena-core/src/checks.rs` (`run_check` clears the environment) and `.github/workflows/ci.yml`. D46 was checked
  and stands: the new directory is inside the job directory. Ran: `cargo test -p athena-core the_verifier_builds_the_candidate`
  and `cargo test -p athena-core the_fails_without_run_redirects`; with the `revert_build_dirs` call taken out for a
  moment, the first failed on the directory the reverted build ran in.

## D230 · `approve-work --yes` records the job and its approval first and a detached worker reads it; the help of `retry` and `approve-work` names the time-limit risk

- **Status:** Accepted and built. Files: `crates/athena-core/src/work_decisions.rs` (`queue_approved_work`,
  `record_approval`), `crates/athena-cli/src/commands.rs` (`approve_work`), `crates/athena-cli/src/main.rs` (help text,
  the dispatch arm and the help test), `crates/athena-cli/tests/detach.rs` and `CHANGELOG.md`.
- **Case:** Job 20261104-062100-0mm4 set out to keep a caller's command time limit from ending a job partway, and ended
  without a candidate. Since then `ask --yes` and `retry --yes` record the request as a queued job and hand it to a
  detached worker before anything is read (D205). `approve-work --yes` was left: it read the request in the caller's
  process (`Athena::approve_work` calls `ask`) and detached only after that, in `go_and_report`.
- **Root cause:** The detach decision for `approve-work` came after the reading, so a time limit during the reading ended
  the command with no job record and nothing for `athena status` or a drain to resume. The help of neither command said
  that a time limit ends a run made in the caller's process.
- **Decision:** `Athena::queue_approved_work` makes the checks `approve_work` makes (an open proposal, a request text
  that can be made admissible), records the request with `queue_to_run` (no model call), and commits the same approval
  record naming that job (`record_approval`, shared with `approve_work`). `commands::approve_work` calls it through
  `detach_queued`, as `retry` does. Without `--yes`, and with `--foreground` or `--json`, `approve_work` and
  `show_proposal` run as before with the same stdout and exit codes; with `--yes` and one of those two flags stderr gains
  the notice `detach_queued` prints for any command that reads in the caller. The help of `retry` and `approve-work`
  (the `yes` argument) says that a caller's command time limit ends a run made in the caller's process and leaves the job
  interrupted, that `--yes` alone records the job as queued and returns at once with a detached worker, and that
  `athena status` and the worker log show it and `athena drain` or `athena retry` resume it. Exits: a refusal before
  anything is committed gives exit 1 with nothing recorded and no worker; a failure of the approval commit after the
  request commit names the job and starts no worker (the job stays queued, the drain finds it, and the item still shows
  as open); a worker that cannot start names `athena go <job>` and `athena drain`; a started worker prints the
  `worker pid` line and exits 0. Commit order for `approve-work --yes`: `Queue a request`, `Approve work item`, then the
  worker's `Read a request`. No record type, config key or landing rule changes; each commit is of a kind that exists.
- **Alternatives:** A new `--queue` flag: rejected, the default already returns at once and `--yes` carries the meaning
  `retry --yes` has. Detaching inside `approve_work` or `ask`: rejected, the drain calls `approve_work` and is itself
  the supervised process. One commit for the request and the approval: rejected, it changes the commit shape of `ask`
  and `retry`. `accept-proposal --yes` has the same read-then-detach order and is left for its own job.
- **Reversal cost:** Low. Point the dispatch arm back at `approve_work` and `show_proposal`, and drop
  `queue_approved_work`; `record_approval` can stay. Expected share of past accepted readings newly refused by the
  reading rules: 0% (no reading rule changed).
- **Provenance:** Cause: the detach decision followed the reading (above). Read in the code: `commands.rs` (`ask`,
  `retry`), `main.rs` (`detach_queued`, `start_queued_worker`, `go_and_report`), `reading.rs` (`queue_to_run`,
  `queue_request`), `work_decisions.rs` (`approve_work`) and `steward.rs` (`queued_work`). Ran:
  `cargo test -p athena-cli --test detach` (the three new tests and `every_run_command_starts_a_detached_session_leader_worker_and_returns`)
  and `cargo test -p athena-cli retry_and_approve_work_help`. Job 20261104-062100-0mm4 is cited as the case and is not
  re-judged here.
