# Hades: failure, retirement and the five cuts

Status: proposed, for Sri to approve. Docs only: no code changes with this note. Each cut is built as a later job.

## Request

Sri's request of 15 December: add Hades, the role for failure and retirement, that keeps the bitter lesson in mind
and cuts. On 17 December Sri approved five cuts after three independent reviews of Athena's records, decisions and
code, and asked that Hades go to the front of the line.

## Role

Hades is the pantheon role for failure and retirement (requirement OLY-2-13 in `docs/spec.toml`): rollback,
abandonment, cleanup, deprecation and safe termination. Today the mechanism is small: `crates/athena-core/src/manage.rs`
closes a job with a reason and stops work with the kill switch. Nothing removes a rule, a check or a stage once it is
added. Hades fills that gap. Its first duty is to propose cuts: the removal or relaxation of an existing rule,
mechanism or spend, never a new rule.

Where Hestia (`docs/design/hestia.md`) keeps knowledge and operational health, Hades retires what no longer earns
its cost. A cut is a proposal that goes through the same reading, plan, verify and landing path as any other work.

## Audience

Sri, who approves cuts and decides priority, and the verifier and later agents, who need to know which rules are
meant to go and how to tell when one has.

## Principle: the bitter lesson

Rich Sutton, "The Bitter Lesson" (13 March 2019): general methods that leverage computation beat methods that build
in human knowledge, because building in how we think we think helps in the short term, then plateaus and inhibits
progress. We should build in only meta-methods that find and capture complexity, and leave the finding to search and
learning. Applied here, a rule written by hand after one failure (a refusal over a label or a keyword) is built-in
human knowledge; a model reader and a check on the outcome (spend, landing rate) are the general methods. Hades
therefore asks of each rule: does it still pay for itself in measured outcomes, or can a general method replace it?

## Method: evidence first

Sri's guidance (relayed): everything tracks against movement in the system; when something fails, find out why,
digging through it without an opinion until the evidence supports one; then store the opinion and watch for more
evidence. Evidence based. "Movement" here means a measurable change in Athena's records: spend, landing rate,
refusal counts and queue wait. No new metric is built. This method is prose-only: no code enforces it yet.

1. **Name the movement.** Every cut names the movement it should change (spend, landing rate, refusals or queue
   wait) and the records source it is read from (for example job records and landing records under `records/`, and
   the `athena status` report). A cut with no named movement is not proposed.
2. **Diagnose before cutting.** A failure is diagnosed from the records for why it failed (the job's reviews,
   refusals and landing record) before any cut is proposed. A cut that rests on a figure with no records source says
   so and labels the figure an estimate.
3. **Hold no verdict early.** Until the evidence supports one, Hades states findings and no verdict. Once it does,
   the verdict is stored with its evidence: the records read, the counts, and what was not measured.
4. **Revisit on new evidence.** A stored verdict is reopened when new evidence arrives. The later outcome is
   recorded against the movement the cut was meant to change, whether it moved, did not move, or moved the wrong way.

A "never fires" claim about a rule counts against a complete list of gates: every check in the check config and
every rule in the admission rule registry. The `gate_counts` figure of gates the verifier overruled is not a measure
of how much a rule overlaps the verifier, and is not used as one.

## The five cuts

Every figure below is relayed from Sri's three reviews of 17 December. This job did not re-measure any of them; the
records snapshot was not recounted.

### Cut 1: stop turning every failure into a new refusing rule

- Relayed evidence: of 657 error reviews, 651 proposed something new and none proposed a cut; retries and
  repeated-failure fixes took about $1,190, nearly half of all spend.
- Cut: an error review must also consider removing or relaxing the rule it is about, and Hades reviews rules that
  have never fired or that refuse more than they catch.
- Check once built: share of error reviews that propose a cut (now 0 of 657); spend on retries and repeated-failure
  fixes as a share of all spend (now about half).
- Movement and records: spend and the share of reviews that propose a cut; read from the job records' review and
  cost entries in the `records/` snapshot.

### Cut 2: relax reading rules that refuse over labels and keywords

- Relayed evidence: a line starting "Code survey:" naming a code path refused 89-93 readings; a "Timeline:" line
  with certain words refused 33-37. A setup bug that stopped 9 drain runs sat refused 2.5 days, then landed for $0.69
  once reworded. Sri asked for common sense over rigid rules.
- Cut: turn label and keyword refusals into information in the reader's brief, or drop them, so a model judges the
  reading against the request.
- Check once built: replay accepted and refused readings through the base and candidate builds; count readings
  refused for label or keyword reasons (now 89-93 and 33-37 for the two named); time a refused request spends
  waiting before it lands.
- Movement and records: refusals and queue wait; read from the readings and refusal entries in job records, and the
  replay of accepted readings Athena runs on a code change.

### Cut 3: shrink the planner and critic loop

- Relayed evidence: 44% of all spend (60% in December) against about 20% for the producer; 77 jobs stopped in
  planning before any code ($215); `athena status` prints a keep-rule breach (planned jobs land 57% against a 64%
  baseline).
- Movement and records: spend and landing rate; read from job cost entries by stage and the landing records, as
  `athena status` reports them.
- Cut: plan less, or skip the critic loop, for small jobs, so more of the money reaches the producer.
- Check once built: planning share of spend against producer share; jobs stopped in planning; landing rate of
  planned against unplanned jobs in `athena status`.

### Cut 4: a misread verdict no longer ends a whole job by itself

- Relayed evidence: a critic or verifier judged the request misread in 54 jobs ($114), including Sri's own request
  about increasing intelligence when the plan thrashes.
- Cut: D202 already reads the request again once after a plan critic's misread verdict; extend that to a verifier's
  verdict, and let a user's own request go to Sri rather than end. This cut is the review of whether D202 is enough.
- Check once built: jobs ended by a misread verdict and their spend (now 54 and $114); share of those that land
  after the reread.
- Movement and records: spend and landing rate; read from the verdict and end reasons in job records and the
  linked retry jobs of D202.

### Cut 5: Sri's requests go ahead of Athena's own work

- Relayed evidence: 61 of 63 high-priority items are self-filed; 125 November items never ran; Sri's Hades request
  sat at about 159 of 203.
- Cut: see "Queue order" below.
- Check once built: position in the queue of each request from Sri against the self-filed items; count of
  self-filed items ahead of a request from Sri (now about 158 for Hades); count of high-priority items that are
  self-filed (now 61 of 63).
- Movement and records: queue wait; read from request and start times in job records and the drain's plan output.

## Queue order

Decision: this Hades request goes ahead of Athena's self-filed items. Today nothing enforces it. The drain orders
work in `crates/athena-cli/src/drain.rs` (the header comment and the plan-ordering step before the wave loop in the
drain run): dependency, then a `Priority:` line in the request, then higher ladder rung, then age. The `Priority:`
line is read in `crates/athena-core/src/plan.rs`. No term in that order says who filed an item, so a self-filed item
can outrank a request from Sri. Until a later job adds that term, this ordering is **prose-only**: Sri or a person
running Athena sets the `Priority:` line on the Hades request, and no code guarantees it.

The practical way to put Hades first today is the existing record `athena priority <job> <level>`. In
`crates/athena-cli/src/main.rs` its help says a later priority record wins over a `Priority:` line in the request's
words, and that an item whose priority a person set with `athena priority` is never demoted by the tier caps
(`[priority_caps]`). In `crates/athena-cli/src/drain.rs` the plan order reads priority records (the plan-ordering
step and the `priority_caps` step). So one record of level urgent on the Hades job orders it ahead today. Ordering
by who filed an item stays **prose-only**.

The follow-up job for Cut 5 would add the filer to the sort key ahead of rung and age, with a test that a request
from Sri outranks a self-filed item of the same priority and a higher rung.

## Alternatives considered

- Build Hades and all five cuts in one job: too large to review; the cuts touch refusal rules, the plan loop and the
  queue, each with its own tests and replay.
- Add more rules to guard against over-ruling: the pattern the first cut names; it adds a rule to remove rules.
- Leave retirement to Hestia: Hestia's passes only add review requests, and the spec gives retirement its own owner.
- Only stop spending on the loops, by lowering budgets: cuts cost without asking whether the rule works.

## Not done

No code, no refusal rule, no queue change. Expected 0% of newly refused readings. Whether each cut will work is not
measured; the checks above are what a later job measures.
